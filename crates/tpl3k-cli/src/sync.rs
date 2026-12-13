//! `tpl3k sync`: renders the manifest's layer, plans against the lock and the project, then
//! applies the plan. `apply` is the only code that writes into the project.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use miette::{IntoDiagnostic, Result, WrapErr, bail};
use tpl3k_core::model::{Lock, LockLayer, ManifestFile};
use tpl3k_core::plan::{self, Action, Plan, Target};
use tpl3k_core::{render, resolve};

use crate::template;

pub fn sync(manifest_path: &Path, dry_run: bool, no_input: bool) -> Result<()> {
    let text = fs::read_to_string(manifest_path)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot read {}", manifest_path.display()))?;
    let mut manifest = ManifestFile::parse(&text)?;
    let root = match manifest_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let lock_path = root.join("tpl3k.lock");
    let old_text = fs::read_to_string(&lock_path).ok();
    let old = old_text
        .as_deref()
        .map(Lock::parse)
        .transpose()?
        .unwrap_or_default();

    let layers = &manifest.manifest().layers;
    if layers.len() > 1 {
        bail!("several layers are not supported yet (#10)");
    }
    let rendered = match layers.first() {
        None => None,
        Some(layer) => {
            if layer.src.starts_with("git+") || layer.src.contains("://") {
                bail!("{}: Git sources are not supported yet (#9)", layer.src);
            }
            let (spec, files) = template::read(&root.join(&layer.src))?;
            let mut asked = Vec::new();
            let ask = |name: &str, q: &_| {
                let value = if no_input {
                    None
                } else {
                    template::ask(name, q)
                };
                if let Some(v) = &value {
                    asked.push((name.to_owned(), v.clone()));
                }
                value
            };
            let answers =
                resolve::resolve_answers(&spec, &layer.answers, &manifest.manifest().vars, ask)?;
            let tree = render::render(&spec, &files, &answers)?;
            let lock_layer = LockLayer {
                name: layer.name().to_owned(),
                src: layer.src.clone(),
                resolved_version: None,
                commit: None,
                answers,
            };
            Some((spec, tree, lock_layer, asked))
        }
    };

    let target = rendered.as_ref().map(|(spec, tree, layer, _)| Target {
        layer: layer.clone(),
        spec,
        tree,
    });
    let mut local = BTreeMap::new();
    for path in plan::paths(target.as_ref(), &old) {
        let file = root.join(&path);
        if file.is_file() {
            let content = fs::read(&file)
                .into_diagnostic()
                .wrap_err_with(|| format!("cannot read {}", file.display()))?;
            local.insert(path, content);
        }
    }
    let plan = plan::plan(target, &manifest.manifest().files, &old, &local)?;
    print(&plan);
    if dry_run {
        println!("Dry run: nothing written.");
        return Ok(());
    }

    // Answers given at a prompt go to the manifest, so the next sync does not ask again.
    if let Some((_, _, _, asked)) = &rendered
        && !asked.is_empty()
    {
        for (name, value) in asked {
            manifest.set_answer(0, name, value);
        }
        write_atomic(manifest_path, manifest.to_string().as_bytes(), false)?;
    }
    apply(&root, &plan)?;
    let lock_text = plan.lock.to_string();
    let empty = plan.lock.layers.is_empty() && plan.lock.files.is_empty();
    if old_text.as_deref() != Some(lock_text.as_str()) && !(old_text.is_none() && empty) {
        // Last: an interrupted sync can be run again.
        write_atomic(&lock_path, lock_text.as_bytes(), false)?;
    }
    Ok(())
}

fn print(plan: &Plan) {
    if plan.actions.is_empty() {
        println!("Up to date.");
    }
    for action in &plan.actions {
        match action {
            Action::Write {
                path,
                replaces_changes: false,
                ..
            } => println!("write     {path}"),
            Action::Write { path, .. } => println!("overwrite {path} (local changes replaced)"),
            Action::Delete { path } => println!("delete    {path}"),
            Action::Conflict { path, reason } => println!("conflict  {path}: {reason}"),
            Action::Skip { path, reason } => println!("keep      {path}: {reason}"),
        }
    }
}

fn apply(root: &Path, plan: &Plan) -> Result<()> {
    for action in &plan.actions {
        match action {
            Action::Write {
                path,
                content,
                executable,
                ..
            } => {
                write_atomic(&root.join(path), content, *executable)?;
            }
            Action::Delete { path } => {
                let file = root.join(path);
                fs::remove_file(&file)
                    .into_diagnostic()
                    .wrap_err_with(|| format!("cannot delete {}", file.display()))?;
                // Folders left empty go too.
                let mut dir = file.parent();
                while let Some(d) = dir.filter(|d| *d != root && fs::remove_dir(d).is_ok()) {
                    dir = d.parent();
                }
            }
            Action::Conflict { .. } | Action::Skip { .. } => {}
        }
    }
    Ok(())
}

/// Writes into a temporary file next to `path`, then renames it over `path`: a reader sees
/// the old content or the new one, never half of it.
fn write_atomic(path: &Path, content: &[u8], executable: bool) -> Result<()> {
    let wrote = (|| -> std::io::Result<()> {
        let dir = path.parent().expect("has a parent");
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(content)?;
        set_mode(tmp.as_file(), path, executable)?;
        tmp.persist(path)?;
        Ok(())
    })();
    wrote
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot write {}", path.display()))
}

/// The temporary file is 0600: give it the mode of the file it replaces, else 0644, and
/// the executable bits when asked.
#[cfg(unix)]
fn set_mode(file: &fs::File, path: &Path, executable: bool) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let base = fs::metadata(path).map_or(0o644, |m| m.permissions().mode() & 0o7777);
    let mode = if executable {
        base | (base & 0o444) >> 2
    } else {
        base & !0o111
    };
    file.set_permissions(fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_mode(_: &fs::File, _: &Path, _: bool) -> std::io::Result<()> {
    Ok(())
}
