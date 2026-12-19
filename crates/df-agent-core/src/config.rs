//! The TOML file that says which files become which tables.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{Error, Result};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default, rename = "table")]
    pub tables: Vec<Table>,
    #[serde(default, rename = "view")]
    pub views: Vec<View>,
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
        toml::from_str(&text).map_err(|e| Error::Other(format!("{}: {e}", path.display())))
    }
}
