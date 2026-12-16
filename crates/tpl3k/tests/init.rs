use assert_cmd::Command;

#[test]
fn init_writes_a_valid_manifest_once() {
    let dir = tempfile::tempdir().unwrap();
    let tpl3k = || {
        let mut cmd = Command::cargo_bin("tpl3k").unwrap();
        cmd.current_dir(dir.path());
        cmd
    };
    // Without a template: the manifest only (with one, init syncs: tests/sync.rs).
    tpl3k().arg("init").assert().success();
    let text = std::fs::read_to_string(dir.path().join(".tpl3k/project.toml")).unwrap();
    let manifest = tpl3k_core::model::ManifestFile::parse(&text).unwrap();
    assert!(manifest.manifest().layers.is_empty());
    assert!(!dir.path().join(".tpl3k/project.lock").exists());
    assert_eq!(manifest.to_string(), text);

    // A second init leaves the manifest alone.
    tpl3k().arg("init").assert().failure().code(1);
    assert_eq!(
        std::fs::read_to_string(dir.path().join(".tpl3k/project.toml")).unwrap(),
        text
    );
}

#[test]
fn no_sync_writes_the_questions_only() {
    let dir = tempfile::tempdir().unwrap();
    let template = |name: &str, questions: &str| {
        let t = dir.path().join(name);
        std::fs::create_dir_all(t.join(".tpl3k")).unwrap();
        std::fs::create_dir_all(t.join("template")).unwrap();
        let spec = format!("[template]\nname = \"{name}\"\n{questions}");
        std::fs::write(t.join(".tpl3k/template.toml"), spec).unwrap();
        std::fs::write(t.join(format!("template/{name}.txt.j2")), "{{ who }}\n").unwrap();
    };
    template("a", "[questions.who]\ntype = \"string\"\n");
    template("b", "[questions.who]\ntype = \"string\"\ndefault = \"b\"\n");
    let run = |args: &[&str], code: i32| {
        let mut cmd = Command::cargo_bin("tpl3k").unwrap();
        cmd.current_dir(dir.path()).args(["--project", "p"]);
        cmd.args(args).assert().code(code);
    };
    let project = dir.path().join("p");
    let manifest = project.join(".tpl3k/project.toml");

    // A template that cannot be read: no manifest.
    run(&["init", "missing", "--no-sync"], 1);
    assert!(!manifest.exists());

    run(&["init", "a", "--no-sync"], 0);
    run(&["add", "b", "--no-sync"], 0);
    run(&["init", "a", "--no-sync"], 1);
    let text = std::fs::read_to_string(&manifest).unwrap();
    assert!(text.contains("# who =  # required: string\n"), "{text}");
    assert!(text.contains("# who = \"b\"\n"), "{text}");
    assert!(!project.join(".tpl3k/project.lock").exists());
    assert!(!project.join("a.txt").exists());

    // The required one is still missing, then answered.
    run(&["sync", "--no-input"], 1);
    let text = text.replace("# who =  #", "who = \"me\"  #");
    std::fs::write(&manifest, text).unwrap();
    run(&["sync", "--no-input"], 0);
    let read = |f: &str| std::fs::read_to_string(project.join(f)).unwrap();
    assert_eq!(
        (read("a.txt"), read("b.txt")),
        ("me\n".into(), "b\n".into())
    );
}

#[test]
fn refused_answers_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "t/.tpl3k/template.toml",
        "[template]\nname = \"t\"\n\
         [questions.ci]\ntype = \"string\"\ndefault = \"github\"\n\
         [[checks]]\nwhen = \"{{ ci == 'no' }}\"\nerror = \"not {{ ci }}\"\n",
    );
    write("t/template/a.txt.j2", "{{ ci }}\n");
    let run = |args: &[&str], code: i32| {
        let mut cmd = Command::cargo_bin("tpl3k").unwrap();
        cmd.current_dir(dir.path()).args(["--project", "p"]);
        let out = cmd.args(args).assert().code(code);
        String::from_utf8(out.get_output().stderr.clone()).unwrap()
    };
    run(&["init", "t"], 0);
    let read = |f: &str| std::fs::read_to_string(dir.path().join("p").join(f)).unwrap();
    let before = (read("a.txt"), read(".tpl3k/project.toml"));
    let err = run(&["set", "t.ci=no"], 1);
    assert!(err.contains("- not no"), "{err}");
    assert_eq!((read("a.txt"), read(".tpl3k/project.toml")), before);
}
