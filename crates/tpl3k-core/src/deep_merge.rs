//! `deep-merge`: the layers' renderings of one TOML or JSON file put together, tables merged
//! recursively, the last layer's scalar winning, lists as the file's `lists` says
//! (docs/design.md, #69). The result is then merged with the local file as text.

use serde::Deserialize;

use crate::Error;

/// How the lists of later layers join the earlier ones.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lists {
    /// The last layer's list.
    #[default]
    Replace,
    /// Every layer's items, in order.
    Extend,
    /// Every layer's items, each once.
    Union,
}

/// `layers`: each layer's name and rendering, in the manifest's order.
pub fn compose<'a>(
    path: &str,
    layers: &[(&str, &'a [u8])],
    lists: Lists,
) -> Result<Vec<u8>, Error> {
    let invalid = |layer: &str, reason: String| {
        Error::InvalidTemplate(format!("{path} (layer {layer:?}): {reason}"))
    };
    let text = |layer: &str, content: &'a [u8]| -> Result<&'a str, Error> {
        std::str::from_utf8(content).map_err(|_| invalid(layer, "not UTF-8".to_owned()))
    };
    if path.ends_with(".toml") {
        let mut docs = layers.iter().map(|l| {
            let doc: toml_edit::DocumentMut = text(l.0, l.1)?
                .parse()
                .map_err(|e| invalid(l.0, format!("{e}")))?;
            Ok::<_, Error>(doc)
        });
        let mut first = docs.next().expect("one layer at least")?;
        for doc in docs {
            toml_table(first.as_table_mut(), doc?.as_table(), lists);
        }
        Ok(first.to_string().into_bytes())
    } else if path.ends_with(".json") {
        let mut docs = layers.iter().map(|l| {
            serde_json::from_str::<serde_json::Value>(text(l.0, l.1)?)
                .map_err(|e| invalid(l.0, format!("{e}")))
        });
        let mut first = docs.next().expect("one layer at least")?;
        for doc in docs {
            json(&mut first, doc?, lists);
        }
        let mut out = serde_json::to_string_pretty(&first).expect("serializable");
        out.push('\n');
        Ok(out.into_bytes())
    } else {
        Err(Error::InvalidTemplate(format!(
            "{path}: deep-merge takes a .toml or a .json file"
        )))
    }
}

fn toml_table(into: &mut dyn toml_edit::TableLike, from: &dyn toml_edit::TableLike, lists: Lists) {
    use toml_edit::{Item, Value};
    for (key, item) in from.iter() {
        let Some(old) = into.get_mut(key) else {
            let mut item = item.clone();
            // A table from a later layer: one blank line above its header, as the others.
            if let Item::Table(table) = &mut item {
                table.decor_mut().set_prefix("\n");
            }
            into.insert(key, item);
            continue;
        };
        if let (Some(a), Some(b)) = (old.as_table_like_mut(), item.as_table_like()) {
            toml_table(a, b, lists);
            continue;
        }
        match (old, item) {
            (Item::Value(Value::Array(a)), Item::Value(Value::Array(b))) => {
                // Without its spacing: compared as a value, pushed with the default spacing.
                let bare = |v: &Value| {
                    let mut v = v.clone();
                    v.decor_mut().clear();
                    v
                };
                match lists {
                    Lists::Replace => *a = b.clone(),
                    Lists::Extend | Lists::Union => {
                        for v in b.iter().map(bare) {
                            let seen = a.iter().any(|x| bare(x).to_string() == v.to_string());
                            if lists == Lists::Extend || !seen {
                                a.push(v);
                            }
                        }
                    }
                }
            }
            (Item::ArrayOfTables(a), Item::ArrayOfTables(b)) => match lists {
                Lists::Replace => *a = b.clone(),
                Lists::Extend | Lists::Union => {
                    for t in b {
                        let same = |x: &toml_edit::Table| x.to_string() == t.to_string();
                        if lists == Lists::Extend || !a.iter().any(same) {
                            a.push(t.clone());
                        }
                    }
                }
            },
            // A scalar, or a value whose kind changed: the last layer's, the old comment kept.
            (Item::Value(a), Item::Value(b)) => {
                let decor = a.decor().clone();
                *a = b.clone();
                *a.decor_mut() = decor;
            }
            (old, item) => *old = item.clone(),
        }
    }
}

fn json(into: &mut serde_json::Value, from: serde_json::Value, lists: Lists) {
    use serde_json::Value;
    match (into, from) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in b {
                match a.get_mut(&key) {
                    Some(old) => json(old, value, lists),
                    None => {
                        a.insert(key, value);
                    }
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => match lists {
            Lists::Replace => *a = b,
            Lists::Extend => a.extend(b),
            Lists::Union => {
                for v in b {
                    if !a.contains(&v) {
                        a.push(v);
                    }
                }
            }
        },
        (old, value) => *old = value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(path: &str, layers: &[&str], lists: Lists) -> String {
        let layers: Vec<_> = layers
            .iter()
            .enumerate()
            .map(|(i, c)| (["a", "b", "c"][i], c.as_bytes()))
            .collect();
        String::from_utf8(compose(path, &layers, lists).unwrap()).unwrap()
    }

    #[test]
    fn merges_toml_keeping_the_first_layers_comments() {
        let a = "# mine\n[project]\nname = \"x\" # the name\ndeps = [\"a\"]\n\n[tool.ruff]\nline-length = 88\n";
        let b = "[project]\nname = \"y\"\ndeps = [\"a\", \"b\"]\n\n[tool.mypy]\nstrict = true\n";
        assert_eq!(
            run("pyproject.toml", &[a, b], Lists::Union),
            "# mine\n[project]\nname = \"y\" # the name\ndeps = [\"a\", \"b\"]\n\n[tool.ruff]\nline-length = 88\n\n[tool.mypy]\nstrict = true\n"
        );
        let extended = run("p.toml", &[a, b], Lists::Extend);
        assert!(
            extended.contains("deps = [\"a\", \"a\", \"b\"]"),
            "{extended}"
        );
        assert!(run("p.toml", &[a, b], Lists::Replace).contains("deps = [\"a\", \"b\"]"));
    }

    #[test]
    fn merges_json_in_order() {
        let a = r#"{"z": 1, "a": {"x": [1]}}"#;
        let b = r#"{"a": {"x": [2], "y": true}, "b": 2}"#;
        assert_eq!(
            run("package.json", &[a, b], Lists::Extend),
            "{\n  \"z\": 1,\n  \"a\": {\n    \"x\": [\n      1,\n      2\n    ],\n    \"y\": true\n  },\n  \"b\": 2\n}\n"
        );
    }

    #[test]
    fn refuses_what_does_not_parse() {
        let layers = [("a", &b"{"[..])];
        assert!(
            matches!(compose("x.json", &layers, Lists::Replace), Err(Error::InvalidTemplate(m)) if m.contains("\"a\""))
        );
        assert!(matches!(
            compose("x.toml", &[("a", &b"= 1"[..])], Lists::Replace),
            Err(Error::InvalidTemplate(_))
        ));
        assert!(matches!(
            compose("x.yaml", &[("a", &b""[..])], Lists::Replace),
            Err(Error::InvalidTemplate(_))
        ));
    }
}
