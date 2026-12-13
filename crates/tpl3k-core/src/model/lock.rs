//! The lockfile, `tpl3k.lock`: what the last successful `sync` applied. Written by the tool.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Strategy;
use crate::Error;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub version: u32,
    #[serde(default)]
    pub layers: Vec<LockLayer>,
    /// Keyed by generated path.
    #[serde(default)]
    pub files: BTreeMap<String, LockFile>,
}

impl Default for Lock {
    fn default() -> Self {
        Self {
            version: 1,
            layers: Vec::new(),
            files: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LockLayer {
    pub name: String,
    pub src: String,
    /// The tag and commit a Git source resolved to (#9); none for a local folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Every answer, defaults included.
    pub answers: toml::Table,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LockFile {
    pub owners: Vec<String>,
    pub strategy: Strategy,
    /// Path in the template's `files/`.
    pub source: String,
    /// `sha256:<hex>` of the content written at the last sync: the base of the next one.
    pub hash: String,
    /// Deleted locally: kept deleted, never written again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
}

impl Lock {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let lock: Self = toml::from_str(text).map_err(Error::Lock)?;
        if lock.version != 1 {
            return Err(Error::Lock(serde::de::Error::custom(format!(
                "version {} is not supported, this tpl3k reads version 1",
                lock.version
            ))));
        }
        Ok(lock)
    }
}

impl std::fmt::Display for Lock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&toml::to_string(self).map_err(|_| std::fmt::Error)?)
    }
}
