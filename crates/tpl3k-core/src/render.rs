//! Rendering: a template's files and answers in, the project's files out, all in memory.
//! Deterministic, so a base can be rendered again from the lock (#8).

use minijinja::syntax::SyntaxConfig;
use minijinja::value::Serde;
use minijinja::{Environment, UndefinedBehavior};

use crate::Error;
use crate::model::{FileEntry, TemplateSpec, Tree};

/// Renders `files` (keyed by source path in `template/`) with the resolved `answers`, and the
/// template's exports. `layers`: the earlier layers' exports, by layer name.
/// Only `.j2` files go through the engine, which drops the suffix; the others are copied as
/// is. Paths are rendered too, then checked: relative, inside the project.
pub fn render(
    spec: &TemplateSpec,
    files: &Tree,
    answers: &toml::Table,
    layers: &toml::Table,
) -> Result<(Tree, toml::Table), Error> {
    let env = env();
    let mut ctx = answers.clone();
    ctx.insert("layers".to_owned(), layers.clone().into());
    for (name, expr) in &spec.computed {
        let value = eval(&env, expr, &ctx, &format!("computed.{name}"))?;
        ctx.insert(name.clone(), value);
    }
    let mut exports = toml::Table::new();
    for (name, expr) in &spec.exports {
        let value = eval(&env, expr, &ctx, &format!("exports.{name}"))?;
        exports.insert(name.clone(), value);
    }
    for key in spec.files.keys() {
        if !files.contains_key(key) && !files.contains_key(&format!("{key}.j2")) {
            return Err(Error::InvalidTemplate(format!(
                "[files.{key:?}] matches no file"
            )));
        }
    }

    let mut out = Tree::new();
    for (source, entry) in files {
        let jinja = source.strip_suffix(".j2");
        let key = jinja.unwrap_or(source);
        if let Some(when) = spec.files.get(key).and_then(|r| r.when.as_ref()) {
            let keep = match eval(&env, when, &ctx, source)? {
                toml::Value::Boolean(b) => b,
                toml::Value::String(s) if matches!(s.trim(), "true" | "True") => true,
                toml::Value::String(s) if matches!(s.trim(), "false" | "False") => false,
                other => {
                    return Err(Error::InvalidTemplate(format!(
                        "`when` of {key:?} gives {other}, not true or false"
                    )));
                }
            };
            if !keep {
                continue;
            }
        }
        let path = render_str(&env, key, &ctx, source)?;
        check_path(&path)?;
        let content = match jinja {
            Some(_) => {
                let text = std::str::from_utf8(&entry.content)
                    .map_err(|_| Error::NotUtf8(source.clone()))?;
                render_str(&env, text, &ctx, source)?.into_bytes()
            }
            None => entry.content.clone(),
        };
        let new = FileEntry {
            content,
            executable: entry.executable,
            source: source.clone(),
        };
        if let Some(old) = out.insert(path.clone(), new) {
            return Err(Error::PathCollision {
                path,
                first: old.source,
                second: source.clone(),
            });
        }
    }
    // A file cannot also be a folder: `a` and `a/b`.
    for (path, entry) in &out {
        let folder = format!("{path}/");
        if let Some((inner, other)) = out.range(folder.clone()..).next()
            && inner.starts_with(&folder)
        {
            return Err(Error::PathCollision {
                path: path.clone(),
                first: entry.source.clone(),
                second: other.source.clone(),
            });
        }
    }
    Ok((out, exports))
}

/// No loader (templates cannot read other files) and no access to the environment: the
/// engine sees the answers only. Undefined variables are errors, not empty strings.
fn env() -> Environment<'static> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_syntax(
        SyntaxConfig::builder()
            .keep_trailing_newline(true)
            .build()
            .expect("syntax"),
    );
    env
}

/// `"{{ expr }}"` alone is evaluated as an expression and keeps its type (a computed `false`
/// stays false); any other text renders to a string.
fn eval(env: &Environment, text: &str, ctx: &toml::Table, at: &str) -> Result<toml::Value, Error> {
    let inner = text
        .trim()
        .strip_prefix("{{")
        .and_then(|s| s.strip_suffix("}}"));
    let Some(expr) = inner.filter(|e| !e.contains("{{") && !e.contains("}}")) else {
        return Ok(render_str(env, text, ctx, at)?.into());
    };
    let value = env
        .compile_expression_owned(expr.to_owned())
        .and_then(|e| e.eval(Serde(ctx)))
        .map_err(|source| Error::Render {
            at: at.to_owned(),
            source,
        })?;
    toml::Value::try_from(&value)
        .map_err(|e| Error::InvalidTemplate(format!("{at}: {value} is not a TOML value: {e}")))
}

fn render_str(env: &Environment, text: &str, ctx: &toml::Table, at: &str) -> Result<String, Error> {
    env.render_str(text, Serde(ctx))
        .map_err(|source| Error::Render {
            at: at.to_owned(),
            source,
        })
}

/// A rendered path stays inside the project: relative, `/` separated, no `.` or `..`.
pub(crate) fn check_path(path: &str) -> Result<(), Error> {
    let bad = path.starts_with('/')
        || path.contains(['\\', ':'])
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
        // tpl3k's own folder, in any case: macOS and Windows ignore it.
        || path.split('/').next().is_some_and(|first| first.eq_ignore_ascii_case(".tpl3k"));
    if bad {
        return Err(Error::InvalidPath(path.to_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A first layer: no earlier exports.
    fn render(spec: &TemplateSpec, files: &Tree, answers: &toml::Table) -> Result<Tree, Error> {
        super::render(spec, files, answers, &toml::Table::new()).map(|(tree, _)| tree)
    }

    #[test]
    fn exports_reach_the_later_layers() {
        let first = TemplateSpec::parse(
            "[template]\nname = \"py\"\n[computed]\npkg = \"my_app\"\n[exports]\npkg = \"{{ pkg }}\"\n",
        )
        .unwrap();
        let (_, exports) = super::render(
            &first,
            &Tree::new(),
            &toml::Table::new(),
            &toml::Table::new(),
        )
        .unwrap();
        assert_eq!(exports["pkg"].as_str(), Some("my_app"));

        let ci = TemplateSpec::parse("[template]\nname = \"ci\"\n").unwrap();
        let files = tree(&[("ci.yml.j2", "{{ layers.py.pkg }}\n")]);
        let mut layers = toml::Table::new();
        layers.insert("py".into(), exports.into());
        let (out, _) = super::render(&ci, &files, &toml::Table::new(), &layers).unwrap();
        assert_eq!(out["ci.yml"].content, b"my_app\n");
        // A layer that is not before this one: an error.
        let r = super::render(&ci, &files, &toml::Table::new(), &toml::Table::new());
        assert!(matches!(r, Err(Error::Render { .. })), "{r:?}");
        let reserved = "[template]\nname = \"t\"\n[computed]\nlayers = \"x\"\n";
        assert!(matches!(
            TemplateSpec::parse(reserved),
            Err(Error::InvalidTemplate(_))
        ));
    }

    const SPEC: &str = r#"
[template]
name = "t"

[computed]
package = "{{ name | replace('-', '_') }}"
module = "{{ package }}.cli"

[files."src/{{ package }}/cli.py"]
when = "{{ click }}"
"#;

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

    fn answers(click: bool) -> toml::Table {
        toml::from_str(&format!("name = \"my-app\"\nclick = {click}")).unwrap()
    }

    fn text(out: &Tree, path: &str) -> String {
        String::from_utf8(out[path].content.clone()).unwrap()
    }

    #[test]
    fn renders_j2_files_and_paths_copies_the_others() {
        let spec = TemplateSpec::parse(SPEC).unwrap();
        let files = tree(&[
            ("src/{{ package }}/cli.py.j2", "# {{ module }}\n"),
            (
                "src/{{ package }}/__init__.py.j2",
                "{% if click %}import click{% endif %}\n",
            ),
            (".gitlab-ci.yml", "script: echo ${{ CI_JOB }}\n"),
        ]);
        let out = render(&spec, &files, &answers(true)).unwrap();
        assert_eq!(text(&out, "src/my_app/cli.py"), "# my_app.cli\n");
        assert_eq!(
            out["src/my_app/cli.py"].source,
            "src/{{ package }}/cli.py.j2"
        );
        assert_eq!(text(&out, "src/my_app/__init__.py"), "import click\n");
        assert_eq!(text(&out, ".gitlab-ci.yml"), "script: echo ${{ CI_JOB }}\n");
        // Deterministic: the base of a 3-way merge is this same rendering again.
        assert_eq!(render(&spec, &files, &answers(true)).unwrap(), out);

        let out = render(&spec, &files, &answers(false)).unwrap();
        assert!(!out.contains_key("src/my_app/cli.py"));
        assert_eq!(text(&out, "src/my_app/__init__.py"), "\n");
    }

    #[test]
    fn computed_values_keep_their_type() {
        let spec = TemplateSpec::parse(
            "[template]\nname = \"t\"\n[computed]\nlib = \"{{ not click }}\"\nn = \"{{ 1 + 1 }}\"\n",
        )
        .unwrap();
        let files = tree(&[("x.j2", "{% if lib %}lib{% endif %}{{ n * 2 }}")]);
        let out = render(&spec, &files, &answers(true)).unwrap();
        assert_eq!(text(&out, "x"), "4");
    }

    #[test]
    fn when_must_give_a_boolean() {
        let spec = |when: &str| {
            TemplateSpec::parse(&format!(
                "[template]\nname = \"t\"\n[files.x]\nwhen = {when:?}\n"
            ))
            .unwrap()
        };
        let files = tree(&[("x", "")]);
        assert!(
            render(&spec("{{ click }}"), &files, &answers(true))
                .unwrap()
                .contains_key("x")
        );
        assert!(
            render(
                &spec("{% if click %}true{% else %}false{% endif %}"),
                &files,
                &answers(true)
            )
            .unwrap()
            .contains_key("x")
        );
        assert!(
            render(&spec("{{ not click }}"), &files, &answers(true))
                .unwrap()
                .is_empty()
        );
        for bad in ["click", "{{ name }}", "{{ [1] }}"] {
            let r = render(&spec(bad), &files, &answers(true));
            assert!(matches!(r, Err(Error::InvalidTemplate(_))), "{bad}");
        }
        let r = render(&spec("{{ click }}"), &tree(&[("y", "")]), &answers(true));
        assert!(
            matches!(r, Err(Error::InvalidTemplate(_))),
            "[files] key with no file"
        );
    }

    #[test]
    fn refuses_bad_renderings() {
        let spec = TemplateSpec::parse("[template]\nname = \"t\"\n").unwrap();
        let a = answers(true);
        for path in [
            "../x",
            "/etc/x",
            "a//b",
            "./a",
            "a\\b",
            "C:/x",
            "{{ name }}/../../x",
            ".tpl3k/cache/x",
            ".TPL3K/project.lock",
        ] {
            let r = render(&spec, &tree(&[(path, "")]), &a);
            assert!(matches!(r, Err(Error::InvalidPath(_))), "{path}");
        }
        let r = render(&spec, &tree(&[("x.j2", "{{ undefined }}")]), &a);
        assert!(matches!(r, Err(Error::Render { .. })));
        let r = render(&spec, &tree(&[("x.j2", ""), ("x", "")]), &a);
        assert!(matches!(r, Err(Error::PathCollision { .. })));
        let r = render(
            &spec,
            &tree(&[("{{ name }}", ""), ("my-app/x", ""), ("my-app-2", "")]),
            &a,
        );
        assert!(matches!(r, Err(Error::PathCollision { .. })));
        let mut files = tree(&[("x.j2", "")]);
        files.get_mut("x.j2").unwrap().content = vec![0xff];
        assert!(matches!(render(&spec, &files, &a), Err(Error::NotUtf8(_))));
        // No file loader: a template cannot include another file.
        let r = render(
            &spec,
            &tree(&[("x.j2", "{% include 'y' %}"), ("y", "")]),
            &a,
        );
        assert!(matches!(r, Err(Error::Render { .. })));
    }
}
