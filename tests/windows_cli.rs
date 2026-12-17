use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fastsh"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("FASTSH_NO_METRICS", "1")
        .env_remove("FASTSH_ROOT")
        .output()
        .unwrap()
}

fn ok(args: &[&str]) -> String {
    let out = run(args);
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn type_reads_windows_paths_and_pipes() {
    let plain = ok(&["run", "--quiet", "--", "cat src/shell/mod.rs"]);
    assert_eq!(
        ok(&["run", "--quiet", "--", r"type src\shell\mod.rs"]),
        plain
    );
    assert_eq!(
        ok(&["run", "--quiet", "--", "type src/shell/mod.rs | head -1"]).trim(),
        "mod batch;"
    );
    assert!(!run(&["run", "--quiet", "--", "type no-such-test-file.zz"])
        .status
        .success());
}

#[test]
fn type_obeys_root() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let out = Command::new(env!("CARGO_BIN_EXE_fastsh"))
        .args(["run", "--quiet", "--", "type ../Cargo.toml"])
        .current_dir(&src)
        .env("FASTSH_ROOT", &src)
        .env("FASTSH_NO_METRICS", "1")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
}

#[test]
fn bare_cd_reports_cwd_only_for_standalone_cli() {
    let pwd = ok(&["run", "--quiet", "--", "pwd"]);
    assert!(!pwd.trim().is_empty());
    assert_eq!(ok(&["run", "--quiet", "--", "cd"]), pwd);
    assert!(ok(&["batch", "--", "cd", "echo OK"]).contains(pwd.trim()));
    assert!(ok(&["run", "--quiet", "--", "cd src && pwd"])
        .trim()
        .ends_with("src"));
}

#[test]
fn git_argv_and_escaped_batch() {
    assert_eq!(
        ok(&["run", "--quiet", "--", "git", "--version"]),
        ok(&["run", "--quiet", "--", "git --version"])
    );
    let text = ok(&["batch", "--", "\"git", "--version\"", "\"echo", "CHECK-A\""]);
    assert!(text.contains("git version") && text.contains("CHECK-A"));
    assert!(!text.contains("=== [3]"));
}

#[test]
fn malformed_groups_do_not_run_fragments() {
    for args in [
        vec!["batch", "--", "\"git", "echo SHOULD_NOT_RUN"],
        vec![
            "batch",
            "--",
            "\"git",
            "--version",
            ";",
            "echo",
            "SHOULD_NOT_RUN\"",
        ],
        vec![
            "run",
            "--quiet",
            "--",
            "git",
            "--version",
            "&&",
            "echo",
            "SHOULD_NOT_RUN",
        ],
    ] {
        let out = run(&args);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
}
