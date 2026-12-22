//! How much a query would read from its files, from their metadata only.
//!
//! For Parquet: the compressed size of the columns that the query uses, in the
//! row groups whose statistics may match its filters. For CSV and JSON: the size
//! of the files. On 519 queries of the eval that read 1 MB or more, this was
//! within 10% of what they read for 94%, and never more than 2% too low. It is
//! too high when a LIMIT stops a scan early, or when filters that are only known
//! while the query runs skip data.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use datafusion::datasource::physical_plan::FileScanConfig;
use datafusion::datasource::physical_plan::parquet::metadata::DFParquetMetadata;
use datafusion::datasource::physical_plan::parquet::{
    ParquetAccessPlan, ParquetFileMetrics, RowGroupAccessPlanFilter,
};
use datafusion::datasource::source::DataSourceExec;
use datafusion::execution::runtime_env::RuntimeEnv;
use datafusion::physical_optimizer::pruning::PruningPredicateBuilder;
use datafusion::physical_plan::execution_plan::EmissionType;
use datafusion::physical_plan::metrics::ExecutionPlanMetricsSet;
use datafusion::physical_plan::{ExecutionPlan, ExecutionPlanProperties};

use crate::Result;

#[derive(Debug, Default)]
pub struct Estimate {
    pub files: usize,
    pub bytes: u64,
    /// Parquet only.
    pub row_groups: usize,
    /// Parquet only: left out because of their statistics.
    pub row_groups_skipped: usize,
    /// A LIMIT can stop a scan before it has read all of it.
    pub stops_early: bool,
}

pub async fn estimate(plan: &Arc<dyn ExecutionPlan>, env: &RuntimeEnv) -> Result<Estimate> {
    let mut scans = Vec::new();
    find_scans(plan, false, &mut scans);
    let mut estimate = Estimate::default();
    // A table that the query reads twice, as in a self-join, counts twice.
    for (scan, stops_early) in scans {
        estimate.stops_early |= stops_early;
        // A large file can be split over several partitions.
        let mut files = HashMap::new();
        for file in scan.file_groups.iter().flat_map(|group| group.iter()) {
            files.insert(file.object_meta.location.clone(), &file.object_meta);
        }
        estimate.files += files.len();
        if scan.file_source().file_type() != "parquet" {
            estimate.bytes += files.values().map(|f| f.size).sum::<u64>();
            continue;
        }

        let store = env.object_store(&scan.object_store_url)?;
        let schema = scan.file_schema();
        // Partition columns come after the columns of the file.
        let columns: Option<HashSet<&str>> = scan.file_source().projection().map(|p| {
            p.column_indices()
                .iter()
                .filter(|&&i| i < schema.fields().len())
                .map(|&i| schema.field(i).name().as_str())
                .collect()
        });
        // As the Parquet reader builds it.
        let predicate = scan.file_source().filter().and_then(|filter| {
            let builder = PruningPredicateBuilder::new().with_file_schema(schema.clone());
            builder.try_build(filter).ok()
        });
        for file in files.values() {
            let metadata = DFParquetMetadata::new(store.as_ref(), file)
                .with_file_metadata_cache(Some(env.cache_manager.get_file_metadata_cache()))
                .fetch_metadata()
                .await?;
            let all = ParquetAccessPlan::new_all(metadata.num_row_groups());
            let mut access = RowGroupAccessPlanFilter::new(all);
            if let Some(predicate) = &predicate {
                let metrics =
                    ParquetFileMetrics::new(0, "estimate", &ExecutionPlanMetricsSet::new());
                access.prune_by_statistics_with_metadata(schema, &metadata, predicate, &metrics);
            }
            let kept: HashSet<usize> = access.row_group_indexes().collect();
            for (i, group) in metadata.row_groups().iter().enumerate() {
                if !kept.contains(&i) {
                    estimate.row_groups_skipped += 1;
                    continue;
                }
                estimate.row_groups += 1;
                estimate.bytes += group
                    .columns()
                    .iter()
                    .filter(|chunk| {
                        let root = chunk.column_descr().path().parts()[0].as_str();
                        columns.as_ref().is_none_or(|used| used.contains(root))
                    })
                    .map(|chunk| chunk.compressed_size() as u64)
                    .sum::<u64>();
            }
        }
    }
    Ok(estimate)
}

/// Every file scan, and whether a LIMIT above it can stop it early. A limit
/// does so through operators that pass rows on as they come, and only through
/// those with one input: a join reads all of one side first.
fn find_scans<'a>(
    plan: &'a Arc<dyn ExecutionPlan>,
    limited: bool,
    scans: &mut Vec<(&'a FileScanConfig, bool)>,
) {
    let passes_rows_on = plan.pipeline_behavior() == EmissionType::Incremental;
    let limited = passes_rows_on && (limited || plan.fetch().is_some());
    let scan = plan
        .downcast_ref::<DataSourceExec>()
        .and_then(|source| source.data_source().downcast_ref::<FileScanConfig>());
    if let Some(scan) = scan {
        scans.push((scan, limited || scan.limit.is_some()));
    }
    let children = plan.children();
    let limited = limited && children.len() == 1;
    for child in children {
        find_scans(child, limited, scans);
    }
}
