use std::fs;
use std::path::Path;

use assert_cmd::Command;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/python");

fn tpl3k(dir: &Path, args: &[&str]) -> String {
    let out = Command::cargo_bin("tpl3k")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .assert()
        .success();
    String::from_utf8(out.get_output().stdout.clone()).unwrap()
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap()
}

fn set_python(dir: &Path, version: &str) {
    let manifest = read(dir, "tpl3k.toml");
    let manifest = match manifest.find("[layers.answers]") {
        Some(i) => manifest[..i].to_string(),
        None => manifest,
    };
    let answers = format!("[layers.answers]\npython_version = \"{version}\"\n");
    fs::write(dir.join("tpl3k.toml"), manifest + &answers).unwrap();
}

#[test]
fn sync_writes_once_then_keeps_local_changes() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();

    let out = tpl3k(d, &["init", FIXTURE]);
    assert!(out.contains("write     pyproject.toml"), "{out}");
    assert!(read(d, "pyproject.toml").contains(">=3.12"));
    let lock = read(d, "tpl3k.lock");
    assert!(
        lock.contains("[files.\"src/my_app/__init__.py\"]"),
        "{lock}"
    );

    // Two syncs in a row: the second writes nothing.
    assert_eq!(tpl3k(d, &["sync"]), "Up to date.\n");
    assert_eq!(read(d, "tpl3k.lock"), lock);

    // A new answer: the dry run shows it, writes nothing; the sync writes it.
    set_python(d, "3.13");
    let out = tpl3k(d, &["sync", "--dry-run"]);
    assert!(out.contains("write     pyproject.toml"), "{out}");
    assert!(read(d, "pyproject.toml").contains(">=3.12"));
    tpl3k(d, &["sync"]);
    assert!(read(d, "pyproject.toml").contains(">=3.13"));

    // Changed locally and in the template: conflict, the local file is kept.
    fs::write(d.join("pyproject.toml"), "mine\n").unwrap();
    set_python(d, "3.11");
    let out = tpl3k(d, &["sync", "--no-input"]);
    assert!(out.contains("conflict  pyproject.toml"), "{out}");
    assert_eq!(read(d, "pyproject.toml"), "mine\n");

    // Deleted locally: reported once, never written again.
    fs::remove_file(d.join(".gitlab-ci.yml")).unwrap();
    let out = tpl3k(d, &["sync"]);
    assert!(
        out.contains("keep      .gitlab-ci.yml: deleted locally"),
        "{out}"
    );
    let out = tpl3k(d, &["sync"]);
    assert!(
        !out.contains(".gitlab-ci.yml") && !d.join(".gitlab-ci.yml").exists(),
        "{out}"
    );
}

#[test]
fn init_stores_src_from_the_manifest_folder() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::create_dir_all(d.join("tpl/files")).unwrap();
    fs::write(d.join("tpl/template.toml"), "[template]\nname = \"tpl\"\n").unwrap();
    fs::write(d.join("tpl/files/x"), "x\n").unwrap();
    fs::create_dir(d.join("proj")).unwrap();

    tpl3k(d, &["--manifest", "proj/tpl3k.toml", "init", "tpl"]);
    assert!(read(d, "proj/tpl3k.toml").contains("src = \"../tpl\""));
    assert_eq!(read(d, "proj/x"), "x\n");
    assert_eq!(tpl3k(&d.join("proj"), &["sync"]), "Up to date.\n");
}
