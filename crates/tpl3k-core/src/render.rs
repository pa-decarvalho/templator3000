//! Rendering: a template's files and answers in, the project's files out, all in memory.
//! Deterministic, so a base can be rendered again from the lock (#8).

use minijinja::syntax::SyntaxConfig;
use minijinja::value::Serde;
use minijinja::{Environment, UndefinedBehavior};

use crate::Error;
use crate::model::{FileEntry, TemplateSpec, Tree};

/// Renders `files` (keyed by source path in `files/`) with the resolved `answers`.
/// Only `.j2` files go through the engine, which drops the suffix; the others are copied as
/// is. Paths are rendered too, then checked: relative, inside the project.
pub fn render(spec: &TemplateSpec, files: &Tree, answers: &toml::Table) -> Result<Tree, Error> {
    let env = env();
    let mut ctx = answers.clone();
    for (name, expr) in &spec.computed {
        let value = render_str(&env, expr, &ctx, name)?;
        ctx.insert(name.clone(), value.into());
    }

    let mut out = Tree::new();
    for (source, entry) in files {
        let jinja = source.strip_suffix(".j2");
        let key = jinja.unwrap_or(source);
        if let Some(when) = spec.files.get(key).and_then(|r| r.when.as_ref()) {
            let rendered = render_str(&env, when, &ctx, source)?;
            if !matches!(rendered.trim(), "true" | "True") {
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
    Ok(out)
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

fn render_str(env: &Environment, text: &str, ctx: &toml::Table, at: &str) -> Result<String, Error> {
    env.render_str(text, Serde(ctx))
        .map_err(|source| Error::Render {
            at: at.to_owned(),
            source,
        })
}

/// A rendered path stays inside the project: relative, `/` separated, no `.` or `..`.
fn check_path(path: &str) -> Result<(), Error> {
    let bad = path.starts_with('/')
        || path.contains(['\\', ':'])
        || path.split('/').any(|s| matches!(s, "" | "." | ".."));
    if bad {
        return Err(Error::InvalidPath(path.to_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        ] {
            let r = render(&spec, &tree(&[(path, "")]), &a);
            assert!(matches!(r, Err(Error::InvalidPath(_))), "{path}");
        }
        let r = render(&spec, &tree(&[("x.j2", "{{ undefined }}")]), &a);
        assert!(matches!(r, Err(Error::Render { .. })));
        let r = render(&spec, &tree(&[("x.j2", ""), ("x", "")]), &a);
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
