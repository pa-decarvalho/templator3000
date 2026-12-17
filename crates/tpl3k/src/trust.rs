//! Which templates may run commands on this machine (#159): `--trust`, or a prefix of their
//! source in `trusted_sources` of the user's config.

use std::path::PathBuf;

use miette::{IntoDiagnostic, Result, WrapErr, miette};

/// `$XDG_CONFIG_HOME/tpl3k/config.toml`, else `~/.config/tpl3k/config.toml`, on every system.
pub fn config_path() -> Option<PathBuf> {
    let var = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let dir = var("XDG_CONFIG_HOME").or_else(|| {
        var("HOME")
            .or_else(|| var("USERPROFILE"))
            .map(|h| h.join(".config"))
    })?;
    Some(dir.join("tpl3k").join("config.toml"))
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
        let list = value.as_array().filter(|_| key == "trusted_sources");
        let list = list.ok_or_else(|| bad(&format!("unknown key {key:?}")))?;
        for prefix in list {
            let prefix = prefix.as_str();
            prefixes.push(prefix.ok_or_else(|| bad("trusted_sources holds texts"))?);
        }
    }
    Ok(prefixes
        .iter()
        .any(|prefix| !prefix.is_empty() && src.starts_with(prefix)))
}
