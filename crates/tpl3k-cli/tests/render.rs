use std::path::Path;

use assert_cmd::Command;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/python");

/// Every file under `dir`, sorted, with its content.
fn listing(dir: &Path) -> String {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path
                    .strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                files.push(format!(
                    "== {rel}\n{}",
                    std::fs::read_to_string(&path).unwrap()
                ));
            }
        }
    }
    files.sort();
    files.concat()
}

#[test]
fn renders_the_python_fixture() {
    let dest = tempfile::tempdir().unwrap();
    Command::cargo_bin("tpl3k")
        .unwrap()
        .args(["render", FIXTURE])
        .arg(dest.path())
        .assert()
        .success();
    insta::assert_snapshot!(listing(dest.path()));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &str| {
            std::fs::metadata(dest.path().join(p))
                .unwrap()
                .permissions()
                .mode()
        };
        assert_ne!(mode("scripts/run.sh") & 0o111, 0);
        assert_eq!(mode("pyproject.toml") & 0o111, 0);
    }

    // A second rendering into the same folder overwrites nothing.
    Command::cargo_bin("tpl3k")
        .unwrap()
        .args(["render", FIXTURE])
        .arg(dest.path())
        .assert()
        .failure();
}
