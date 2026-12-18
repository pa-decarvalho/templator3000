//! Which templates may run commands on this machine (#159): `--trust`, or a prefix of their
//! source in `trusted_sources` of the user's config.

use std::path::PathBuf;

use miette::{IntoDiagnostic, Result, WrapErr, miette};

/// `$XDG_CONFIG_HOME/tpl3k/config.toml`, else `~/.config/tpl3k/config.toml`, on every system.
pub fn config_path() -> Option<PathBuf> {
    Some(user_dir("XDG_CONFIG_HOME", ".config")?.join("config.toml"))
}

/// `$<xdg>/tpl3k`, else `~/<fallback>/tpl3k`, on every system. A relative value is ignored, as
/// XDG says: it would name a folder of the project, which a cloned project can bring.
pub fn user_dir(xdg: &str, fallback: &str) -> Option<PathBuf> {
    let var = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|v| v.is_absolute())
    };
    let dir = var(xdg).or_else(|| {
        var("HOME")
            .or_else(|| var("USERPROFILE"))
            .map(|h| h.join(fallback))
    })?;
    Some(dir.join("tpl3k"))
}

/// Whether the config trusts `src`: one of its `trusted_sources` starts it.
pub fn trusted(src: &str) -> Result<bool> {
    let Some(path) = config_path() else {
        return Ok(false);
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => {
            return Err(e)
                .into_diagnostic()
                .wrap_err_with(|| format!("cannot read {}", path.display()));
        }
    };
    let bad = |why: &str| miette!("{}: {why}", path.display());
    let config: toml::Table = text.parse().map_err(|e| bad(&format!("{e}")))?;
    let mut prefixes = Vec::new();
    for (key, value) in &config {
        if key != "trusted_sources" {
            return Err(bad(&format!("unknown key {key:?}")));
        }
        let list = value.as_array();
        for prefix in list.ok_or_else(|| bad("trusted_sources is a list of texts"))? {
            let prefix = prefix.as_str();
            prefixes.push(prefix.ok_or_else(|| bad("trusted_sources is a list of texts"))?);
        }
    }
    Ok(allowed(&prefixes, src))
}

/// Whether one of `prefixes` starts `src`.
fn allowed(prefixes: &[&str], src: &str) -> bool {
    // Git resolves `..` and `%2e` before it fetches: a path with them could leave the prefix.
    let dots = src.split(['/', '\\']).any(|s| s == ".." || s == ".");
    if dots || src.to_lowercase().contains("%2e") {
        return false;
    }
    // `git+` says how to fetch, not where.
    let bare = |s: &str| s.strip_prefix("git+").unwrap_or(s).to_owned();
    let src = bare(src);
    prefixes
        .iter()
        .any(|prefix| !prefix.is_empty() && src.starts_with(&bare(prefix)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_prefix_of_the_source() {
        let allowed = |src| super::allowed(&["https://github.com/org/"], src);
        assert!(allowed("https://github.com/org/tpl"));
        assert!(allowed("git+https://github.com/org/tpl"));
        assert!(!allowed("https://github.com/org-evil/tpl"));
        assert!(!allowed("https://github.com/org/../evil/tpl"));
        assert!(!allowed("https://github.com/org/%2E%2E/evil/tpl"));
        assert!(!super::allowed(&[""], "anything"));
    }
}
