//! A template: `.tpl3k/template.toml` and the files of its `template/` folder (docs/design.md, #3).

use std::collections::BTreeMap;

use globset::{Glob, GlobMatcher};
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
    /// In declaration order, keyed by source path in `template/`, without `.j2`, or by a glob
    /// on the generated paths.
    #[serde(default)]
    pub files: IndexMap<String, TemplateFileRule>,
    /// The keys of `files` that can be a glob.
    #[serde(skip)]
    globs: BTreeMap<String, GlobMatcher>,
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

/// A source path's key in `[files]`.
fn key(source: &str) -> &str {
    source.strip_suffix(".j2").unwrap_or(source)
}

impl TemplateSpec {
    /// The last rule that sets `field` for a generated file: by its source, or by a glob.
    pub fn rule<T>(
        &self,
        path: &str,
        source: &str,
        field: impl Fn(&TemplateFileRule) -> Option<T>,
    ) -> Option<T> {
        let glob = |k: &String| self.globs.get(k).is_some_and(|g| g.is_match(path));
        let mut rules = self.files.iter().rev();
        rules.find_map(|(k, rule)| (k == key(source) || glob(k)).then(|| field(rule))?)
    }

    /// Each `[files]` key names one of the sources, or is a glob that can match what they
    /// generate: a typo is an error. The answers are not known here, so the names are compared
    /// without their `{% %}`, and one with an `else` may be anything.
    pub fn check_files<'a>(
        &self,
        sources: impl Iterator<Item = &'a String> + Clone,
    ) -> Result<(), Error> {
        let tag = regex::Regex::new(r"\{%.*?%\}").expect("regex");
        let bad = |k: &str, why: &str| Err(Error::InvalidTemplate(format!("[files.{k:?}] {why}")));
        for (k, rule) in &self.files {
            if sources.clone().any(|s| key(s) == k) {
                continue;
            }
            let matches = self.globs.get(k).is_some_and(|glob| {
                sources.clone().any(|s| {
                    s.contains("{% el")
                        || s.contains("{%- el")
                        || glob.is_match(&*tag.replace_all(key(s), ""))
                })
            });
            if !matches {
                return bad(k, "matches no file");
            }
            if rule.when.is_some() || rule.each.is_some() {
                return bad(k, "is a pattern: `when` and `for` need one source path");
            }
        }
        Ok(())
    }

    /// Whether one source gives a file per item of a list: a loop in its name, or `for`.
    pub fn is_loop(&self, source: &str) -> bool {
        source.contains("endfor")
            || self
                .files
                .get(key(source))
                .is_some_and(|f| f.each.is_some())
    }

    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut spec: Self = toml::from_str(text).map_err(Error::TemplateSpec)?;
        // A source path may not be a valid glob, as `[id`: then it is only that.
        let globs = spec
            .files
            .keys()
            .filter(|k| !k.contains("{{") && !k.contains("{%"));
        spec.globs = globs
            .filter_map(|k| Some((k.clone(), Glob::new(k).ok()?.compile_matcher())))
            .collect();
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
