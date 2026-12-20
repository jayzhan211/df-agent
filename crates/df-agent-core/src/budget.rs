//! Limits on one query. Memory that DataFusion accounts for, temporary files and
//! bytes read are limited here. Time and the memory of the whole process are for
//! the caller to watch: a query that does not yield can only be stopped from
//! outside of its process.

use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use datafusion::error::DataFusionError;
use datafusion::execution::disk_manager::{DiskManager, DiskManagerMode};
use datafusion::execution::memory_pool::{
    FairSpillPool, MemoryConsumer, MemoryLimit, MemoryPool, MemoryReservation, TrackConsumersPool,
};
use datafusion::execution::session_state::SessionStateBuilder;
use datafusion::prelude::SessionContext;
use serde_json::{Map, Value, json};

use crate::config::Limits;
use crate::metered::{MeteredRegistry, Scan};
use crate::{Error, Result, output};

const MB: u64 = 1 << 20;
/// Operators named in the error when memory runs out.
const TOP_CONSUMERS: usize = 3;
const MAX_DETAIL_CHARS: usize = 600;

/// Why a query was stopped. Displayed as the JSON that the agent gets.
#[derive(Debug)]
pub struct OverBudget {
    code: &'static str,
    message: String,
    hint: &'static str,
    /// DataFusion's own words.
    detail: Option<String>,
    stats: Value,
}

impl std::fmt::Display for OverBudget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut error = Map::new();
        error.insert("code".into(), json!(self.code));
        error.insert("message".into(), json!(self.message));
        error.insert("hint".into(), json!(self.hint));
        if let Some(detail) = &self.detail {
            error.insert("detail".into(), json!(detail));
        }
        write!(f, "{}", json!({"error": error, "stats": self.stats}))
    }
}

impl OverBudget {
    fn new(code: &'static str, message: String, hint: &'static str, stats: Value) -> Self {
        OverBudget {
            code,
            message,
            hint,
            detail: None,
            stats,
        }
    }

    pub fn time(limits: &Limits, stats: Value) -> Self {
        let message = format!("The query was stopped after {} s.", limits.time_s);
        Self::new("TIMEOUT", message, TIME_HINT, stats)
    }

    /// Another query had the server for all of the time.
    pub fn never_started(limits: &Limits, stats: Value) -> Self {
        let message = format!(
            "The query did not start: for {} s the server was busy with another one.",
            limits.time_s
        );
        Self::new("TIMEOUT", message, "Send one query at a time.", stats)
    }

    /// `used`: bytes, or None if the operating system stopped the process.
    pub fn process_memory(limits: &Limits, used: Option<u64>, stats: Value) -> Self {
        let message = match used {
            Some(used) => format!(
                "The query was stopped: its process used {} MB of memory, more than the {} MB it \
                 may use.",
                used / MB,
                limits.process_mb
            ),
            None => "The operating system stopped the query, most likely because the machine ran \
                     out of memory."
                .into(),
        };
        Self::new("BUDGET_MEMORY", message, MEMORY_HINT, stats)
    }
}

const MEMORY_HINT: &str = "No result was returned, and the same query will fail again. Hold less \
     at once: filter earlier, aggregate before joining, select fewer and shorter columns, avoid \
     sorting or joining whole tables, or go through the data in parts. If only an approximate or \
     partial answer is possible, say so.";
const SCAN_HINT: &str = "No result was returned, and the same query will fail again. Read less: \
     select fewer columns, read each table once, or filter on a column that the data is sorted \
     by. If only a partial answer is possible, say so.";
const TIME_HINT: &str = "No result was returned, and the same query will fail again. Do less \
     work: filter earlier, aggregate before joining, avoid joins that multiply rows, or go \
     through the data in parts. If only an approximate or partial answer is possible, say so.";

/// What one query uses.
pub struct Usage {
    limits: Limits,
    start: Instant,
    scan: Arc<Scan>,
    peak_memory: Arc<AtomicUsize>,
}

impl Usage {
    pub fn new(limits: Limits) -> Self {
        Usage {
            limits,
            start: Instant::now(),
            scan: Arc::new(Scan::new(limits.scan_mb * MB)),
            peak_memory: Arc::default(),
        }
    }

    /// The same tables and caches, with a memory pool, file reader and
    /// temporary files of its own.
    pub fn session(&self, ctx: &SessionContext, temp_dir: &Path) -> Result<SessionContext> {
        let pool = PeakPool {
            inner: FairSpillPool::new((self.limits.memory_mb * MB) as usize),
            peak: self.peak_memory.clone(),
        };
        let top = NonZeroUsize::new(TOP_CONSUMERS).expect("not zero");
        let disk = DiskManager::builder()
            .with_mode(DiskManagerMode::Directories(vec![temp_dir.into()]))
            .with_max_temp_directory_size(self.limits.temp_disk_mb * MB);
        let state = ctx.state();
        let mut env = state.runtime_env().as_ref().clone();
        env.memory_pool = Arc::new(TrackConsumersPool::new(pool, top));
        env.disk_manager = Arc::new(disk.build()?);
        env.object_store_registry = Arc::new(MeteredRegistry {
            inner: env.object_store_registry,
            scan: self.scan.clone(),
        });
        let state = SessionStateBuilder::new_from_existing(state).with_runtime_env(Arc::new(env));
        Ok(SessionContext::new_with_state(state.build()))
    }

    pub fn stats(&self) -> Value {
        let seconds = self.start.elapsed().as_secs_f64();
        let scanned = self.scan.bytes() as f64 / MB as f64;
        json!({
            "seconds": (seconds * 100.0).round() / 100.0,
            "scanned_mb": (scanned * 10.0).round() / 10.0,
            "peak_memory_mb": self.peak_memory.load(Ordering::Relaxed) as u64 / MB,
        })
    }

    /// Tell a limit that was hit from a mistake in the query.
    pub fn explain(&self, error: Error) -> Error {
        let Error::DataFusion(error) = error else {
            return error;
        };
        let limits = &self.limits;
        if self.scan.is_over() {
            let message = format!(
                "The query was stopped: it read more than {} MB.",
                limits.scan_mb
            );
            return OverBudget::new("BUDGET_SCAN", message, SCAN_HINT, self.stats()).into();
        }
        // DataFusion has no error of its own for a full disk: some operators
        // pass it on as running out of memory, others as a failed write.
        let text = error.find_root().to_string();
        let full_disk = text.contains("used disk space during the spilling process has exceeded");
        if !full_disk && !matches!(error.find_root(), DataFusionError::ResourcesExhausted(_)) {
            return Error::DataFusion(error);
        }
        let mut message = format!(
            "The query was stopped: it needed more than {} MB of memory",
            limits.memory_mb
        );
        if full_disk {
            let disk = limits.temp_disk_mb;
            message += &format!(", and then more than {disk} MB of temporary disk space");
        }
        message.push('.');
        let over = OverBudget::new("BUDGET_MEMORY", message, MEMORY_HINT, self.stats());
        OverBudget {
            detail: (!full_disk).then(|| output::cut(text, MAX_DETAIL_CHARS).0),
            ..over
        }
        .into()
    }
}

impl From<OverBudget> for Error {
    fn from(e: OverBudget) -> Self {
        Error::OverBudget(Box::new(e))
    }
}

/// Remembers the most that was ever reserved.
#[derive(Debug)]
struct PeakPool {
    inner: FairSpillPool,
    peak: Arc<AtomicUsize>,
}

impl PeakPool {
    fn note(&self) {
        let reserved = self.inner.reserved();
        self.peak.fetch_max(reserved, Ordering::Relaxed);
    }
}

impl std::fmt::Display for PeakPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.inner.fmt(f)
    }
}

impl MemoryPool for PeakPool {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn register(&self, consumer: &MemoryConsumer) {
        self.inner.register(consumer);
    }

    fn unregister(&self, consumer: &MemoryConsumer) {
        self.inner.unregister(consumer);
    }

    fn grow(&self, reservation: &MemoryReservation, additional: usize) {
        self.inner.grow(reservation, additional);
        self.note();
    }

    fn shrink(&self, reservation: &MemoryReservation, shrink: usize) {
        self.inner.shrink(reservation, shrink);
    }

    fn try_grow(
        &self,
        reservation: &MemoryReservation,
        additional: usize,
    ) -> datafusion::error::Result<()> {
        self.inner.try_grow(reservation, additional)?;
        self.note();
        Ok(())
    }

    fn reserved(&self) -> usize {
        self.inner.reserved()
    }

    fn memory_limit(&self) -> MemoryLimit {
        self.inner.memory_limit()
    }
}
