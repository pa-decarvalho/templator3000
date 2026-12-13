use std::fs;
use std::path::Path;
use std::process::Command as Process;

use assert_cmd::Command;

fn tpl3k(dir: &Path, args: &[&str], code: i32) -> String {
    let out = Command::cargo_bin("tpl3k")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .assert()
        .code(code);
    String::from_utf8(out.get_output().stdout.clone()).unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Process::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

/// Commits the template with `line` in hello.txt, tagged `tag`.
fn release(repo: &Path, line: &str, tag: &str) {
    fs::write(
        repo.join("files/hello.txt.j2"),
        format!("{{{{ greeting }}}}\n-\n-\n{line}\n"),
    )
    .unwrap();
    git(repo, &["add", "."]);
    git(repo, &["add", "--chmod=+x", "files/run.sh"]);
    git(repo, &["commit", "-qm", tag]);
    git(repo, &["tag", tag]);
}

fn manifest(project: &Path, src: &str, version: &str) {
    let text = format!("[[layers]]\nsrc = \"git+{src}\"\nversion = \"{version}\"\n");
    fs::create_dir_all(project.join(".tpl3k")).unwrap();
    fs::write(project.join(".tpl3k/project.toml"), text).unwrap();
}

/// A fresh clone: only the manifest and the lock left in `.tpl3k/`.
fn clone_only(project: &Path) {
    for local in ["cache", "git", ".gitignore"] {
        let path = project.join(".tpl3k").join(local);
        if path.is_file() {
            fs::remove_file(path).unwrap();
        } else if path.exists() {
            fs::remove_dir_all(path).unwrap();
        }
    }
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap()
}

#[test]
fn syncs_from_a_git_template() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, project) = (dir.path().join("tpl"), dir.path().join("project"));
    fs::create_dir_all(repo.join("files")).unwrap();
    fs::create_dir_all(repo.join(".tpl3k")).unwrap();
    fs::create_dir(&project).unwrap();
    let src = repo.to_string_lossy().replace('\\', "/");
    let spec =
        "[template]\nname = \"t\"\n[questions.greeting]\ntype = \"string\"\ndefault = \"hello\"\n";
    fs::write(repo.join(".tpl3k/template.toml"), spec).unwrap();
    fs::write(repo.join("files/run.sh"), "echo hi\n").unwrap();
    git(&repo, &["init", "-q"]);
    release(&repo, "v1.0", "v1.0.0");
    release(&repo, "v1.1", "v1.1.0");

    // The highest tag in the range, pinned in the lock; executable from Git's mode.
    manifest(&project, &src, "~1.0");
    tpl3k(&project, &["sync"], 0);
    assert_eq!(read(&project, "hello.txt"), "hello\n-\n-\nv1.0\n");
    let lock = read(&project, ".tpl3k/project.lock");
    assert!(
        lock.contains("resolved_version = \"v1.0.0\"\ncommit = \""),
        "{lock}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(project.join("run.sh"))
            .unwrap()
            .permissions()
            .mode();
        assert!(mode & 0o100 != 0, "{mode:o}");
    }

    // A new tag in the range: the lock keeps the project where it is.
    manifest(&project, &src, "^1");
    assert_eq!(tpl3k(&project, &["sync"], 0), "Up to date.\n");

    // A range the locked tag leaves: resolved again; the local change is merged.
    fs::write(project.join("hello.txt"), "hi\n-\n-\nv1.0\n").unwrap();
    manifest(&project, &src, "1.1.0");
    let out = tpl3k(&project, &["sync"], 0);
    assert!(out.contains("merge     hello.txt"), "{out}");
    assert_eq!(read(&project, "hello.txt"), "hi\n-\n-\nv1.1\n");

    // Without the cache, the base is rendered again from the locked commit.
    release(&repo, "v1.2", "v1.2.0");
    clone_only(&project);
    manifest(&project, &src, "^1.2");
    let out = tpl3k(&project, &["sync"], 0);
    assert!(out.contains("merge     hello.txt"), "{out}");
    assert_eq!(read(&project, "hello.txt"), "hi\n-\n-\nv1.2\n");

    // A release that only takes the executable bit off run.sh.
    git(&repo, &["update-index", "--chmod=-x", "files/run.sh"]);
    git(&repo, &["commit", "-qm", "v1.3.0"]);
    git(&repo, &["tag", "v1.3.0"]);
    manifest(&project, &src, "^1.3");
    let out = tpl3k(&project, &["sync"], 0);
    assert_eq!(out, "chmod     run.sh (-x)\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(project.join("run.sh"))
            .unwrap()
            .permissions()
            .mode();
        assert!(mode & 0o111 == 0, "{mode:o}");
    }

    // A relative source is read from the project's root; a fetch made by check alone
    // leaves the folder ignored by Git.
    clone_only(&project);
    manifest(&project, "../tpl", "^1.3");
    tpl3k(dir.path(), &["--project", "project", "sync"], 0);
    clone_only(&project);
    let out = tpl3k(dir.path(), &["--project", "project", "check"], 0);
    assert_eq!(out, "In line with the templates.\n");
    assert_eq!(read(&project, ".tpl3k/.gitignore"), "/cache/\n/git/\n");

    // --offline: nothing to fetch from.
    clone_only(&project);
    tpl3k(&project, &["--offline", "sync"], 1);
    manifest(&project, &src, "^9");
    tpl3k(&project, &["sync"], 1);
}

#[test]
fn outdated_and_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, project) = (dir.path().join("tpl"), dir.path().join("project"));
    fs::create_dir_all(repo.join("files")).unwrap();
    fs::create_dir_all(repo.join(".tpl3k")).unwrap();
    fs::create_dir(&project).unwrap();
    let src = repo.to_string_lossy().replace('\\', "/");
    let spec =
        "[template]\nname = \"t\"\n[questions.greeting]\ntype = \"string\"\ndefault = \"hello\"\n";
    fs::write(repo.join(".tpl3k/template.toml"), spec).unwrap();
    fs::write(repo.join("files/run.sh"), "echo hi\n").unwrap();
    git(&repo, &["init", "-q"]);
    release(&repo, "v1.0", "v1.0.0");
    manifest(&project, &src, "^1");
    tpl3k(&project, &["sync"], 0);
    release(&repo, "v1.1", "v1.1.0");
    release(&repo, "v2.0", "v2.0.0");

    let out = tpl3k(&project, &["outdated"], 0);
    assert_eq!(out, "tpl: v1.0.0 -> v1.1.0 (latest v2.0.0)\n");

    // Within the range: the lock moves, the manifest stays.
    tpl3k(&project, &["upgrade"], 0);
    assert!(read(&project, "hello.txt").ends_with("v1.1\n"));
    assert!(read(&project, ".tpl3k/project.toml").contains("version = \"^1\""));
    let out = tpl3k(&project, &["--format", "json", "outdated"], 0);
    assert!(
        out.contains("\"current\": \"v1.1.0\"") && out.contains("\"latest\": \"v2.0.0\""),
        "{out}"
    );

    // --latest: the manifest's version too.
    let out = tpl3k(&project, &["upgrade", "--latest"], 0);
    assert!(out.starts_with("tpl: version = \"^2.0.0\"\n"), "{out}");
    assert!(read(&project, ".tpl3k/project.toml").contains("version = \"^2.0.0\""));
    assert!(read(&project, "hello.txt").ends_with("v2.0\n"));
    assert_eq!(
        tpl3k(&project, &["outdated"], 0),
        "Every layer is up to date.\n"
    );
    let out = tpl3k(&project, &["--offline", "outdated"], 0);
    assert_eq!(out, "Every layer is up to date.\n");
    assert!(!tpl3k(&project, &["upgrade", "--latest"], 0).contains("version ="));
    tpl3k(&project, &["upgrade", "nope"], 1);

    // No release tag: the default branch, compared by commit.
    git(&repo, &["tag", "-d", "v1.0.0", "v1.1.0", "v2.0.0"]);
    let text = format!("[[layers]]\nsrc = \"git+{src}\"\n");
    fs::write(project.join(".tpl3k/project.toml"), text).unwrap();
    tpl3k(&project, &["sync"], 0);
    fs::write(repo.join("files/run.sh"), "echo new\n").unwrap();
    git(&repo, &["commit", "-qam", "next"]);
    let out = tpl3k(&project, &["outdated"], 0);
    assert!(
        out.starts_with("tpl: ") && !out.contains("up to date"),
        "{out}"
    );
}

#[test]
fn init_pins_the_major_version() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, project) = (dir.path().join("tpl"), dir.path().join("project"));
    fs::create_dir_all(repo.join("files")).unwrap();
    fs::create_dir_all(repo.join(".tpl3k")).unwrap();
    fs::create_dir(&project).unwrap();
    let src = format!("git+{}", repo.to_string_lossy().replace('\\', "/"));
    let spec =
        "[template]\nname = \"t\"\n[questions.greeting]\ntype = \"string\"\ndefault = \"hello\"\n";
    fs::write(repo.join(".tpl3k/template.toml"), spec).unwrap();
    fs::write(repo.join("files/run.sh"), "echo hi\n").unwrap();
    git(&repo, &["init", "-q"]);
    release(&repo, "v1.0", "v1.0.0");

    let out = tpl3k(&project, &["init", &src], 0);
    assert!(
        out.ends_with("version = \"^1.0.0\" in .tpl3k/project.toml\n"),
        "{out}"
    );
    assert!(read(&project, ".tpl3k/project.toml").contains("version = \"^1.0.0\""));

    // The template is read once from Git, even when the bases are rebuilt from it.
    fs::remove_dir_all(project.join(".tpl3k/cache")).unwrap();
    fs::write(project.join("hello.txt"), "hi\n-\n-\nv1.0\n").unwrap();
    let out = Command::cargo_bin("tpl3k")
        .unwrap()
        .current_dir(&project)
        .args(["--verbose", "sync"])
        .assert()
        .success();
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert_eq!(stderr.matches("ls-tree").count(), 1, "{stderr}");

    // A new major release: upgrade stays on 1.x.
    release(&repo, "v2.0", "v2.0.0");
    assert_eq!(tpl3k(&project, &["upgrade"], 0), "Up to date.\n");
}
