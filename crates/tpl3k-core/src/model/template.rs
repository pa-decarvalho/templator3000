//! A template: `.tpl3k/template.toml` and the files of its `template/` folder (docs/design.md, #3).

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
    /// Keyed by source path in `template/`, without `.j2`.
    #[serde(default)]
    pub files: BTreeMap<String, TemplateFileRule>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateInfo {
    pub name: String,
    pub min_tool_version: Option<String>,
    /// The folder of the template that holds what it generates.
    #[serde(default = "default_folder")]
    pub folder: String,
}

fn default_folder() -> String {
    "template".to_owned()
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
    /// `X in Y`: the file is rendered once per item of the list `Y`.
    #[serde(rename = "for")]
    pub each: Option<String>,
}

/// Files in memory, keyed by their path relative to the root (`/` separated).
pub type Tree = BTreeMap<String, FileEntry>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub content: Vec<u8>,
    pub executable: bool,
    /// Path of the file in the template's `template/`, stable across renames.
    pub source: String,
}

impl TemplateSpec {
    /// Whether one source gives a file per item of a list: a loop in its name, or `for`.
    pub fn is_loop(&self, source: &str) -> bool {
        let key = source.strip_suffix(".j2").unwrap_or(source);
        source.contains("endfor") || self.files.get(key).is_some_and(|f| f.each.is_some())
    }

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
        let folder = &spec.template.folder;
        crate::render::check_path(folder).map_err(|_| {
            Error::InvalidTemplate(format!(
                "`folder` {folder:?} is not a path inside the template, as \"template\""
            ))
        })?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_stays_inside_the_template() {
        let parse = |line: &str| TemplateSpec::parse(&format!("[template]\nname = \"t\"\n{line}"));
        assert_eq!(parse("").unwrap().template.folder, "template");
        let other = parse("folder = \"src/skeleton\"").unwrap();
        assert_eq!(other.template.folder, "src/skeleton");
        for bad in ["", ".", "..", "../x", "/x", "x/", ".tpl3k", "C:/x"] {
            let err = parse(&format!("folder = \"{bad}\"")).unwrap_err();
            assert!(matches!(err, Error::InvalidTemplate(_)), "{bad}: {err}");
        }
    }
}
