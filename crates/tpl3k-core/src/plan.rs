//! The plan of a `sync`: what to write, delete or leave alone, and the new lock. Pure: the
//! CLI shows it (`--dry-run`) or applies it.
//!
//! Each generated file compares three states: the base (its hash in the old lock), the
//! target (the new rendering) and the local file. The 3-way text merge comes with #8: until
//! then, a file changed on both sides is a conflict and the local file is kept.

use std::collections::{BTreeMap, BTreeSet};

use globset::{Glob, GlobMatcher};
use indexmap::IndexMap;
use sha2::{Digest, Sha256};

use crate::Error;
use crate::model::{FileRule, Lock, LockFile, LockLayer, Strategy, TemplateSpec, Tree};

/// The rendered layer: its lock entry, its template and its files.
pub struct Target<'a> {
    pub layer: LockLayer,
    pub spec: &'a TemplateSpec,
    pub tree: &'a Tree,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Write {
        path: String,
        content: Vec<u8>,
        executable: bool,
        /// `overwrite` strategy: the local changes are replaced.
        replaces_changes: bool,
    },
    Delete {
        path: String,
    },
    /// Changed on both sides: nothing written, the local file is kept.
    Conflict {
        path: String,
        reason: &'static str,
    },
    /// Nothing written, the local file is kept: a warning.
    Skip {
        path: String,
        reason: &'static str,
    },
}

#[derive(Debug)]
pub struct Plan {
    pub actions: Vec<Action>,
    pub lock: Lock,
}

/// The paths whose local content `plan` needs: the generated ones, old and new.
pub fn paths(target: Option<&Target>, old: &Lock) -> BTreeSet<String> {
    let new = target.into_iter().flat_map(|t| t.tree.keys());
    old.files.keys().chain(new).cloned().collect()
}

/// `local` holds the files of `paths` that exist in the project.
pub fn plan(
    target: Option<Target>,
    rules: &IndexMap<String, FileRule>,
    old: &Lock,
    local: &BTreeMap<String, Vec<u8>>,
) -> Result<Plan, Error> {
    let rules = compile(rules)?;
    let mut actions = Vec::new();
    let mut files = BTreeMap::new();
    let empty = Tree::new();
    let tree = target.as_ref().map_or(&empty, |t| t.tree);

    if let Some(target) = &target {
        for (path, entry) in target.tree {
            let strategy = strategy(&rules, Some(target.spec), path, &entry.source);
            if strategy == Strategy::Ignore {
                continue;
            }
            let new = hash(&entry.content);
            let base = old.files.get(path);
            let local = local.get(path).map(|c| hash(c));
            let write = |replaces_changes| Action::Write {
                path: path.clone(),
                content: entry.content.clone(),
                executable: entry.executable,
                replaces_changes,
            };
            let mut skip = |reason| {
                actions.push(Action::Skip {
                    path: path.clone(),
                    reason,
                })
            };
            // The hash recorded in the new lock, and whether the file stays deleted.
            let (recorded, deleted) = match (base, local) {
                (None, None) => {
                    actions.push(write(false));
                    (Some(new), false)
                }
                (None, Some(l)) if l == new => (Some(new), false),
                (None, Some(l)) if strategy == Strategy::CreateOnly => (Some(l), false),
                (None, Some(_)) if strategy == Strategy::Overwrite => {
                    actions.push(write(true));
                    (Some(new), false)
                }
                (None, Some(_)) => {
                    let reason = "exists and differs from the template";
                    actions.push(Action::Conflict {
                        path: path.clone(),
                        reason,
                    });
                    (None, false)
                }
                (Some(b), None) => {
                    if !b.deleted {
                        skip("deleted locally: kept deleted");
                    }
                    (Some(b.hash.clone()), true)
                }
                (Some(b), Some(_)) if strategy == Strategy::CreateOnly => {
                    (Some(b.hash.clone()), false)
                }
                (Some(_), Some(l)) if l == new => (Some(new), false),
                (Some(b), Some(l)) if l == b.hash => {
                    actions.push(write(false));
                    (Some(new), false)
                }
                // Only the local file changed.
                (Some(b), Some(_)) if new == b.hash => (Some(new), false),
                (Some(_), Some(_)) if strategy == Strategy::Overwrite => {
                    actions.push(write(true));
                    (Some(new), false)
                }
                (Some(b), Some(_)) => {
                    let reason = "changed locally and in the template (3-way merge: #8)";
                    actions.push(Action::Conflict {
                        path: path.clone(),
                        reason,
                    });
                    (Some(b.hash.clone()), false)
                }
            };
            if let Some(hash) = recorded {
                let owners = vec![target.layer.name.clone()];
                let source = entry.source.clone();
                files.insert(
                    path.clone(),
                    LockFile {
                        owners,
                        strategy,
                        source,
                        hash,
                        deleted,
                    },
                );
            }
        }
    }

    // Generated before, not any more.
    for (path, base) in &old.files {
        if tree.contains_key(path) {
            continue;
        }
        let Some(content) = local.get(path) else {
            continue;
        };
        let ignored = strategy(&rules, None, path, "") == Strategy::Ignore;
        if ignored || base.strategy == Strategy::CreateOnly {
            continue;
        }
        if hash(content) == base.hash {
            actions.push(Action::Delete { path: path.clone() });
        } else {
            let reason = "no longer generated but changed locally: kept, no longer tracked";
            actions.push(Action::Skip {
                path: path.clone(),
                reason,
            });
        }
    }

    let layers = target.map(|t| t.layer).into_iter().collect();
    Ok(Plan {
        actions,
        lock: Lock {
            version: 1,
            layers,
            files,
        },
    })
}

pub fn hash(content: &[u8]) -> String {
    let digest = Sha256::digest(content);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

fn compile(rules: &IndexMap<String, FileRule>) -> Result<Vec<(GlobMatcher, Strategy)>, Error> {
    rules
        .iter()
        .filter_map(|(glob, rule)| rule.strategy.map(|s| (glob, s)))
        .map(|(glob, s)| {
            let matcher = Glob::new(glob)
                .map_err(|source| Error::Glob {
                    glob: glob.clone(),
                    source,
                })?
                .compile_matcher();
            Ok((matcher, s))
        })
        .collect()
}

/// The project's last matching `[files]` rule, else the template's, else `merge`.
fn strategy(
    rules: &[(GlobMatcher, Strategy)],
    spec: Option<&TemplateSpec>,
    path: &str,
    source: &str,
) -> Strategy {
    let project = rules
        .iter()
        .rev()
        .find(|(m, _)| m.is_match(path))
        .map(|(_, s)| *s);
    let template = || {
        let key = source.strip_suffix(".j2").unwrap_or(source);
        spec?.files.get(key)?.strategy
    };
    project.or_else(template).unwrap_or_default()
}

/// Applies a plan to files in memory: what the CLI does on disk. For tests.
#[cfg(test)]
pub(crate) fn apply(plan: &Plan, local: &mut BTreeMap<String, Vec<u8>>) {
    for action in &plan.actions {
        match action {
            Action::Write { path, content, .. } => {
                local.insert(path.clone(), content.clone());
            }
            Action::Delete { path } => {
                local.remove(path);
            }
            Action::Conflict { .. } | Action::Skip { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FileEntry;
    use proptest::prelude::{prop, prop_assert, prop_assert_eq, proptest};
    use proptest::strategy::Strategy as _;

    fn spec(files: &str) -> TemplateSpec {
        TemplateSpec::parse(&format!("[template]\nname = \"t\"\n{files}")).unwrap()
    }

    fn tree(files: &[(&str, &str)]) -> Tree {
        files
            .iter()
            .map(|(p, c)| {
                let entry = FileEntry {
                    content: c.as_bytes().to_vec(),
                    executable: false,
                    source: p.to_string(),
                };
                (p.to_string(), entry)
            })
            .collect()
    }

    fn layer() -> LockLayer {
        LockLayer {
            name: "t".into(),
            src: "../t".into(),
            resolved_version: None,
            commit: None,
            answers: toml::Table::new(),
        }
    }

    fn local(files: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
        files
            .iter()
            .map(|(p, c)| (p.to_string(), c.as_bytes().to_vec()))
            .collect()
    }

    fn rules(text: &str) -> IndexMap<String, FileRule> {
        let manifest: crate::model::Manifest = toml::from_str(text).unwrap();
        manifest.files
    }

    /// A sync: plan, then apply in memory.
    fn sync(
        spec: &TemplateSpec,
        t: &Tree,
        rules: &IndexMap<String, FileRule>,
        lock: &Lock,
        files: &mut BTreeMap<String, Vec<u8>>,
    ) -> Plan {
        let target = Target {
            layer: layer(),
            spec,
            tree: t,
        };
        let p = plan(Some(target), rules, lock, files).unwrap();
        apply(&p, files);
        p
    }

    fn kinds(p: &Plan) -> Vec<String> {
        p.actions
            .iter()
            .map(|a| match a {
                Action::Write {
                    path,
                    replaces_changes: false,
                    ..
                } => format!("write {path}"),
                Action::Write { path, .. } => format!("overwrite {path}"),
                Action::Delete { path } => format!("delete {path}"),
                Action::Conflict { path, .. } => format!("conflict {path}"),
                Action::Skip { path, .. } => format!("skip {path}"),
            })
            .collect()
    }

    #[test]
    fn follows_the_decision_table() {
        let s = spec("");
        let no_rules = IndexMap::new();
        let mut files = local(&[]);
        let v1 = tree(&[("a", "1"), ("b", "1"), ("c", "1"), ("d", "1"), ("e", "1")]);
        let p = sync(&s, &v1, &no_rules, &Lock::default(), &mut files);
        assert_eq!(
            kinds(&p),
            ["write a", "write b", "write c", "write d", "write e"]
        );
        assert_eq!(p.lock.files["a"].hash, hash(b"1"));

        // b changed locally only, c locally and in the template, d deleted locally,
        // e changed locally to the new content, a changed in the template only.
        files.insert("b".into(), b"local".to_vec());
        files.insert("c".into(), b"local".to_vec());
        files.remove("d");
        files.insert("e".into(), b"2".to_vec());
        let v2 = tree(&[("a", "2"), ("b", "1"), ("c", "2"), ("d", "1"), ("e", "2")]);
        let p2 = sync(&s, &v2, &no_rules, &p.lock, &mut files);
        assert_eq!(kinds(&p2), ["write a", "conflict c", "skip d"]);
        assert_eq!(files["b"], b"local");
        assert_eq!(files["c"], b"local");
        assert_eq!(
            p2.lock.files["c"].hash,
            hash(b"1"),
            "the base stays for the merge"
        );
        assert!(p2.lock.files["d"].deleted);

        // Again: the conflict stays, the deletion is not reported twice.
        let p3 = sync(&s, &v2, &no_rules, &p2.lock, &mut files);
        assert_eq!(kinds(&p3), ["conflict c"]);
        assert_eq!(p3.lock, p2.lock);

        // b and c no longer generated: changed locally, kept; a unchanged, deleted.
        let v3 = tree(&[("d", "1"), ("e", "2")]);
        let p4 = sync(&s, &v3, &no_rules, &p3.lock, &mut files);
        assert_eq!(kinds(&p4), ["delete a", "skip b", "skip c"]);
        assert_eq!(p4.lock.files.keys().collect::<Vec<_>>(), ["d", "e"]);
    }

    #[test]
    fn strategies_and_project_rules() {
        let s =
            spec("[files.o]\nstrategy = \"overwrite\"\n[files.k]\nstrategy = \"create-only\"\n");
        let r = rules(
            "[files.\"i*\"]\nstrategy = \"ignore\"\n[files.\"*2\"]\nstrategy = \"overwrite\"\n",
        );
        let mut files = local(&[("k", "mine"), ("m", "mine"), ("x2", "mine")]);
        let v1 = tree(&[
            ("o", "1"),
            ("k", "1"),
            ("m", "1"),
            ("i1", "1"),
            ("i2", "1"),
            ("x2", "1"),
        ]);
        let p = sync(&s, &v1, &r, &Lock::default(), &mut files);
        // k exists: adopted as is; m exists and differs: conflict; i1 ignored; i2: the
        // last matching rule wins, overwrite; x2 exists, overwrite: replaced.
        assert_eq!(
            kinds(&p),
            ["write i2", "conflict m", "write o", "overwrite x2"]
        );
        assert_eq!(files["k"], b"mine");
        assert!(!p.lock.files.contains_key("i1") && !p.lock.files.contains_key("m"));

        files.insert("o".into(), b"local".to_vec());
        files.insert("k".into(), b"local".to_vec());
        let v2 = tree(&[
            ("o", "2"),
            ("k", "2"),
            ("m", "1"),
            ("i1", "2"),
            ("i2", "1"),
            ("x2", "1"),
        ]);
        let p2 = sync(&s, &v2, &r, &p.lock, &mut files);
        assert_eq!(kinds(&p2), ["conflict m", "overwrite o"]);
        assert_eq!(files["o"], b"2");
        assert_eq!(files["k"], b"local", "create-only: never updated");
    }

    #[test]
    fn rejects_bad_globs() {
        let r = rules("[files.\"[\"]\nstrategy = \"ignore\"\n");
        let p = plan(None, &r, &Lock::default(), &local(&[]));
        assert!(matches!(p, Err(Error::Glob { .. })));
    }

    fn files_strategy() -> impl proptest::strategy::Strategy<Value = Vec<(String, String)>> {
        let path = prop::sample::select(vec!["a", "b", "c/d", "c/e"]);
        prop::collection::vec((path.prop_map(String::from), "[xy]{0,2}"), 0..5)
    }

    proptest! {
        /// Whatever the template versions and the local edits, a second sync in a row
        /// writes and deletes nothing, and leaves the lock as it is.
        #[test]
        fn a_second_sync_changes_nothing(
            v1 in files_strategy(),
            v2 in files_strategy(),
            before in files_strategy(),
            edits in files_strategy(),
            removed in prop::collection::vec(prop::sample::select(vec!["a", "b", "c/d", "c/e"]), 0..3),
        ) {
            let s = spec("");
            let no_rules = IndexMap::new();
            let as_tree = |v: &[(String, String)]| {
                let pairs: Vec<_> = v.iter().map(|(p, c)| (p.as_str(), c.as_str())).collect();
                tree(&pairs)
            };
            let mut files: BTreeMap<_, _> = before.iter().map(|(p, c)| (p.clone(), c.clone().into_bytes())).collect();
            let p1 = sync(&s, &as_tree(&v1), &no_rules, &Lock::default(), &mut files);
            for (p, c) in &edits {
                files.insert(p.clone(), c.clone().into_bytes());
            }
            for p in &removed {
                files.remove(*p);
            }
            let p2 = sync(&s, &as_tree(&v2), &no_rules, &p1.lock, &mut files);
            let p3 = sync(&s, &as_tree(&v2), &no_rules, &p2.lock, &mut files);
            prop_assert!(p3.actions.iter().all(|a| matches!(a, Action::Conflict { .. })), "{:?}", kinds(&p3));
            prop_assert_eq!(&p3.lock, &p2.lock);
        }
    }
}
