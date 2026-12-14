//! A template: `.tpl3k/template.toml` and the files of its `files/` folder (docs/design.md, #3).

use std::collections::BTreeMap;

use indexmap::IndexMap;
use serde::Deserialize;

use super::Strategy;
use crate::Error;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateSpec {
    pub template: TemplateInfo,
    /// In declaration order: the order of the questions.
    #[serde(default)]
    pub questions: IndexMap<String, Question>,
    /// Values computed from the answers, never asked, in declaration order.
    #[serde(default)]
    pub computed: IndexMap<String, String>,
    /// Values the layers after this one read as `layers.<name>.<key>`, rendered after
    /// `[computed]`.
    #[serde(default)]
    pub exports: IndexMap<String, String>,
    /// Keyed by source path in `files/`, without `.j2`.
    #[serde(default)]
    pub files: BTreeMap<String, TemplateFileRule>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateInfo {
    pub name: String,
    pub min_tool_version: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    #[serde(rename = "type")]
    pub kind: QuestionType,
    pub help: Option<String>,
    pub default: Option<toml::Value>,
    #[serde(default)]
    pub choices: Vec<toml::Value>,
    /// Regex a `string` answer must match.
    pub validate: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuestionType {
    String,
    Int,
    Bool,
    Choice,
    Multichoice,
    List,
    Table,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateFileRule {
    pub strategy: Option<Strategy>,
    /// deep-merge: how the later layers' lists join.
    pub lists: Option<crate::deep_merge::Lists>,
    /// Rendered: the file is rendered only when it gives `true`.
    pub when: Option<String>,
}

/// Files in memory, keyed by their path relative to the root (`/` separated).
pub type Tree = BTreeMap<String, FileEntry>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub content: Vec<u8>,
    pub executable: bool,
    /// Path of the file in the template's `files/`, stable across renames.
    pub source: String,
}

impl TemplateSpec {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let spec: Self = toml::from_str(text).map_err(Error::TemplateSpec)?;
        if let Some(min) = &spec.template.min_tool_version {
            let req = semver::VersionReq::parse(&format!(">={min}"))
                .map_err(|e| Error::InvalidTemplate(format!("min_tool_version {min:?}: {e}")))?;
            let current = semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("crate version");
            if !req.matches(&current) {
                return Err(Error::ToolVersion {
                    required: min.clone(),
                    current: current.to_string(),
                });
            }
        }
        for (name, q) in &spec.questions {
            if matches!(q.kind, QuestionType::Choice | QuestionType::Multichoice)
                && q.choices.is_empty()
            {
                return Err(Error::InvalidTemplate(format!(
                    "question {name:?} has no choices"
                )));
            }
            if let Some(re) = &q.validate {
                regex::Regex::new(re)
                    .map_err(|e| Error::InvalidTemplate(format!("question {name:?}: {e}")))?;
            }
            if let Some(default) = &q.default {
                crate::resolve::check(name, q, default).map_err(|e| {
                    Error::InvalidTemplate(format!("default of question {name:?}: {e}"))
                })?;
            }
        }
        if spec.questions.contains_key("layers") || spec.computed.contains_key("layers") {
            return Err(Error::InvalidTemplate(
                "\"layers\" is reserved for the earlier layers' exports".to_owned(),
            ));
        }
        if let Some(name) = spec
            .computed
            .keys()
            .find(|k| spec.questions.contains_key(*k))
        {
            return Err(Error::InvalidTemplate(format!(
                "{name:?} is both a question and computed"
            )));
        }
        Ok(spec)
    }
}
