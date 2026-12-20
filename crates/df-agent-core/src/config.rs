//! The TOML file that says which files become which tables.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{Error, Result};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub limits: Limits,
    #[serde(default, rename = "table")]
    pub tables: Vec<Table>,
    #[serde(default, rename = "view")]
    pub views: Vec<View>,
}

/// What one query may use. 1 MB is 1024 * 1024 bytes.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// Memory that DataFusion accounts for. Above it, operators that can do so
    /// go on with temporary files.
    pub memory_mb: u64,
    /// Temporary files.
    pub temp_disk_mb: u64,
    /// Bytes read from data files.
    pub scan_mb: u64,
    /// Seconds, waiting for another query included.
    pub time_s: u64,
    /// Memory of the whole server, for what DataFusion does not account for.
    pub process_mb: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            memory_mb: 1024,
            temp_disk_mb: 8 * 1024,
            scan_mb: 4 * 1024,
            // Claude Code gives up on a tool call after 60 s.
            time_s: 45,
            process_mb: 4 * 1024,
        }
    }
}

impl Limits {
    fn check(&self) -> Result<()> {
        let all = [
            ("memory_mb", self.memory_mb),
            ("temp_disk_mb", self.temp_disk_mb),
            ("scan_mb", self.scan_mb),
            ("time_s", self.time_s),
            ("process_mb", self.process_mb),
        ];
        match all.iter().find(|(_, value)| *value == 0) {
            Some((name, _)) => Err(Error::Other(format!("limits: {name} must be above 0"))),
            None => Ok(()),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub name: String,
    /// A file, or a folder of files of one format. Relative to the config file.
    pub path: PathBuf,
    /// Parquet only: read binary columns as text.
    #[serde(default)]
    pub binary_as_string: bool,
    /// Only there for views to build on. The agent does not see it.
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub name: String,
    /// A SELECT. May use every table, and the views above this one.
    pub sql: String,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| Error::Other(format!("{}: {e}", path.display())))?;
        let config: Config =
            toml::from_str(&text).map_err(|e| Error::Other(format!("{}: {e}", path.display())))?;
        config.limits.check()?;
        Ok(config)
    }
}
