use assert_cmd::Command;

#[test]
fn init_writes_a_valid_manifest_once() {
    let dir = tempfile::tempdir().unwrap();
    let tpl3k = || {
        let mut cmd = Command::cargo_bin("tpl3k").unwrap();
        cmd.current_dir(dir.path());
        cmd
    };
    tpl3k()
        .args(["init", "../templates/base"])
        .assert()
        .success();
    let text = std::fs::read_to_string(dir.path().join("tpl3k.toml")).unwrap();
    let manifest = tpl3k_core::model::ManifestFile::parse(&text).unwrap();
    assert_eq!(manifest.manifest().layers[0].name(), "base");
    assert_eq!(manifest.to_string(), text);

    // A second init leaves the manifest alone.
    tpl3k().arg("init").assert().failure().code(1);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("tpl3k.toml")).unwrap(),
        text
    );
}
