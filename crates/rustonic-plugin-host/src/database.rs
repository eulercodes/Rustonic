use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

/// Database schema version this build understands.
pub const SUPPORTED_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Vst3,
    Clap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    LoadFailed,
    MissingEntryPoint,
    Crashed,
    TimedOut,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginEntry {
    pub name: String,
    #[serde(default)]
    pub vendor: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    pub format: Format,
    /// The file or bundle folder as the user sees it.
    pub path: PathBuf,
    /// The shared library inside it that gets loaded.
    pub binary: PathBuf,
    #[serde(default)]
    pub unique_id: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    pub status: Status,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginDatabase {
    pub schema_version: u32,
    #[serde(default)]
    pub scanner_version: String,
    #[serde(default)]
    pub plugins: Vec<PluginEntry>,
}

#[derive(Debug)]
pub enum DatabaseError {
    Io(std::io::Error),
    Parse(serde_json::Error),
    UnsupportedSchema(u32),
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "could not read the plugin database: {e}"),
            Self::Parse(e) => write!(f, "the plugin database is not valid JSON: {e}"),
            Self::UnsupportedSchema(v) => write!(
                f,
                "plugin database schema {v} is not supported (expected {SUPPORTED_SCHEMA}); \
                 update Rustonic or rescan with a matching RustonicScanner"
            ),
        }
    }
}

impl std::error::Error for DatabaseError {}

impl From<std::io::Error> for DatabaseError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<serde_json::Error> for DatabaseError {
    fn from(e: serde_json::Error) -> Self {
        Self::Parse(e)
    }
}

impl PluginDatabase {
    pub fn from_json(text: &str) -> Result<Self, DatabaseError> {
        let db: Self = serde_json::from_str(text)?;
        if db.schema_version != SUPPORTED_SCHEMA {
            return Err(DatabaseError::UnsupportedSchema(db.schema_version));
        }
        Ok(db)
    }

    pub fn load(path: &Path) -> Result<Self, DatabaseError> {
        Self::from_json(&std::fs::read_to_string(path)?)
    }

    /// Plugins that passed the scan and are safe to offer in the plugin browser.
    pub fn usable(&self) -> impl Iterator<Item = &PluginEntry> {
        self.plugins.iter().filter(|p| p.status == Status::Ok)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "schema_version": 1,
        "scanner_version": "0.1.0",
        "plugins": [
            {"name": "Good", "format": "vst3", "path": "/a/Good.vst3", "binary": "/a/Good.vst3/x", "status": "ok"},
            {"name": "Bad", "format": "clap", "path": "/a/Bad.clap", "binary": "/a/Bad.clap", "status": "crashed"}
        ]
    }"#;

    #[test]
    fn parses_and_filters_usable() {
        let db = PluginDatabase::from_json(SAMPLE).unwrap();
        assert_eq!(db.plugins.len(), 2);
        let names: Vec<_> = db.usable().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Good"]);
    }

    #[test]
    fn rejects_unknown_schema() {
        let err = PluginDatabase::from_json(r#"{"schema_version": 99}"#).unwrap_err();
        assert!(matches!(err, DatabaseError::UnsupportedSchema(99)));
    }
}
