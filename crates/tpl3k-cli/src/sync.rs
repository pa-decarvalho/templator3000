//! `tpl3k sync`: renders the manifest's layer, plans against the lock and the project, then
//! applies the plan. `apply` is the only code that writes into the project.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use miette::{IntoDiagnostic, Result, WrapErr, bail};
use tpl3k_core::model::{Lock, LockLayer, ManifestFile};
use tpl3k_core::plan::{self, Action, Inputs, Plan, Target};
use tpl3k_core::{render, resolve};

use crate::template;

/// Returns whether conflicts were written. `restore`: a path relative to the project root.
pub fn sync(
    manifest_path: &Path,
    dry_run: bool,
    no_input: bool,
    restore: Option<&str>,
) -> Result<bool> {
    let text = fs::read_to_string(manifest_path)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot read {}", manifest_path.display()))?;
    let mut manifest = ManifestFile::parse(&text)?;
    let root = match manifest_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let lock_path = root.join("tpl3k.lock");
    let old_text = match fs::read_to_string(&lock_path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            return Err(e)
                .into_diagnostic()
                .wrap_err_with(|| format!("cannot read {}", lock_path.display()));
        }
    };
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
    // The cache only gives bases: without it, files changed on both sides are conflicts.
    let cache = cache_dir();
    let mut bases = BTreeMap::new();
    for base in old.files.values() {
        let Some(cache) = &cache else { break };
        match fs::read(cache.join(blob_name(&base.hash))) {
            Ok(content) => {
                bases.insert(base.hash.clone(), content);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => eprintln!(
                "warning: cannot read the base of {} from the cache: {e}",
                base.source
            ),
        }
    }
    let inputs = Inputs {
        local: &local,
        bases: &bases,
        restore,
    };
    let plan = plan::plan(target, &manifest.manifest().files, &old, inputs)?;
    print(&plan);
    if dry_run {
        println!("Dry run: nothing written.");
        return Ok(false);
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
    // The renderings are the bases of the next sync.
    if let (Some((_, tree, _, _)), Some(cache)) = (&rendered, &cache) {
        for entry in tree.values() {
            let blob = cache.join(blob_name(&plan::hash(&entry.content)));
            if !blob.exists()
                && let Err(e) = write_atomic(&blob, &entry.content, false)
            {
                eprintln!("warning: {e:?}");
            }
        }
    }
    let lock_text = plan.lock.to_string();
    let empty = plan.lock.layers.is_empty() && plan.lock.files.is_empty();
    if old_text.as_deref() != Some(lock_text.as_str()) && !(old_text.is_none() && empty) {
        // Last: an interrupted sync can be run again.
        write_atomic(&lock_path, lock_text.as_bytes(), false)?;
    }
    if plan.has_conflicts() {
        println!("Conflicts written: fix the files (`tpl3k resolve` to close them: #8).");
    }
    Ok(plan.has_conflicts())
}

/// `TPL3K_CACHE_DIR`, else the user's cache folder (`~/.cache/tpl3k` on Linux).
fn cache_dir() -> Option<PathBuf> {
    let dir = match std::env::var_os("TPL3K_CACHE_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => directories::ProjectDirs::from("", "", "tpl3k")?
            .cache_dir()
            .to_path_buf(),
    };
    Some(dir.join("blobs"))
}

fn blob_name(hash: &str) -> &str {
    hash.strip_prefix("sha256:")
        .expect("checked by Lock::parse")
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
            Action::Merge { path, .. } => println!("merge     {path}"),
            Action::Delete { path } => println!("delete    {path}"),
            Action::Conflict { path, reason, .. } => println!("conflict  {path}: {reason}"),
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
            }
            | Action::Merge {
                path,
                content,
                executable,
            }
            | Action::Conflict {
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
            Action::Skip { .. } => {}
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
        let existing = fs::metadata(path).ok().map(|m| m.permissions());
        let mut builder = tempfile::Builder::new();
        if existing.is_none() {
            new_mode(&mut builder, executable);
        }
        let mut tmp = builder.tempfile_in(dir)?;
        tmp.write_all(content)?;
        if let Some(perms) = existing {
            tmp.as_file()
                .set_permissions(keep_mode(perms, executable))?;
        }
        tmp.persist(path)?;
        Ok(())
    })();
    wrote
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot write {}", path.display()))
}

/// A new file: 0666 (0777 if executable) less the umask, as any tool would create it.
#[cfg(unix)]
fn new_mode(builder: &mut tempfile::Builder, executable: bool) {
    use std::os::unix::fs::PermissionsExt;
    builder.permissions(fs::Permissions::from_mode(if executable {
        0o777
    } else {
        0o666
    }));
}

#[cfg(not(unix))]
fn new_mode(_: &mut tempfile::Builder, _: bool) {}

/// A replaced file keeps its mode, plus the executable bits where readable when asked.
#[cfg(unix)]
fn keep_mode(perms: fs::Permissions, executable: bool) -> fs::Permissions {
    use std::os::unix::fs::PermissionsExt;
    let mode = perms.mode();
    fs::Permissions::from_mode(if executable {
        mode | (mode & 0o444) >> 2
    } else {
        mode
    })
}

#[cfg(not(unix))]
fn keep_mode(perms: fs::Permissions, _: bool) -> fs::Permissions {
    perms
}
