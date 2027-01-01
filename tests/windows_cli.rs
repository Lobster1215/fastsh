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

#[cfg(windows)]
fn launcher(tail: &str) -> Output {
    use std::os::windows::process::CommandExt;
    Command::new(env!("CARGO_BIN_EXE_fastsh"))
        .raw_arg(tail)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("FASTSH_NO_METRICS", "1")
        .env_remove("FASTSH_ROOT")
        .output()
        .unwrap()
}

#[cfg(windows)]
#[test]
fn escaped_launch_preserves_quotes_pipes_and_formats() {
    let out = launcher(r#"run --quiet -- \"echo '名称·示例、甲  乙' | grep -E '^(名称|编号)'\""#);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        "名称·示例、甲  乙"
    );
    let out = launcher(
        r#"batch -- \"echo --format=%h:%s\" \"rg --files -g '*.toml'\" \"cd\" \"dir /b *.toml\""#,
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success(), "{text}");
    assert!(text.contains("--format=%h:%s") && text.contains("Cargo.toml"));
    assert!(text.contains("=== [3] pwd") && !text.contains("=== [5]"));
    assert_eq!(text.lines().filter(|line| *line == "Cargo.toml").count(), 2);
}

#[cfg(windows)]
#[test]
fn escaped_launch_preserves_hash_inside_words() {
    let out = launcher(r#"run --quiet -- \"echo '##topic' | rg ^###?topic\""#);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "##topic");
    let out = launcher(r#"batch -- \"echo issue#42\" \"echo page.md#section\""#);
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.lines().any(|line| line == "issue#42"));
    assert!(text.lines().any(|line| line == "page.md#section"));
}

#[cfg(windows)]
#[test]
fn escaped_launch_rejects_ambiguous_commands_before_dispatch() {
    for args in [
        r##"batch -- \"echo BAD\" \"#comment\""##,
        r#"batch -- \"echo BAD\" \"echo ok #comment\""#,
        r#"batch -- \"echo BAD\" \"echo ok | #comment\""#,
        r#"batch -- \"echo BAD\" \"echo a#b; echo c\""#,
        r#"batch -- \"echo BAD\" \"echo a && echo b\""#,
        r#"batch -- \"echo BAD\" \"echo a |\""#,
        r#"batch -- \"echo BAD\" \"echo 'unfinished\""#,
        r#"batch -- \"echo BAD\" \"echo a || echo b\""#,
        r#"batch -- \"echo BAD\" \"echo a > file\""#,
        r#"batch -- \"echo BAD\" \"echo a; echo b\""#,
    ] {
        let out = launcher(args);
        assert!(
            !out.status.success() && out.stdout.is_empty(),
            "{args} {out:?}"
        );
    }
}

#[test]
fn dir_supports_bare_listing_and_recursion() {
    let text = ok(&["run", "--quiet", "--", "dir /A /b"]);
    assert!(text.lines().any(|line| line == "src"), "{text}");
    assert!(text.lines().any(|line| line == ".gitignore"));
    assert!(!text.lines().any(|line| line == "." || line == ".."));
    assert_eq!(
        ok(&["run", "--quiet", "--", "dir /b src/main.rs"]).trim(),
        "main.rs"
    );
    let piped = ok(&["run", "--quiet", "--", "dir /b src | grep main.rs"]);
    assert_eq!(piped.trim(), "main.rs");
    let recursive = ok(&["run", "--quiet", "--", "dir /s /b src"]);
    assert!(
        recursive
            .lines()
            .any(|line| line.ends_with(r"\src\shell\exec.rs")),
        "{recursive}"
    );
    assert!(
        !run(&["run", "--quiet", "--", "dir /b missing-folder-1999"])
            .status
            .success()
    );
}

#[test]
fn cmd_compat_dir_masks_list_matches_without_opening_them() {
    for cmd in [r"dir /b src\sh*", "dir /b src/SH?LL | cat"] {
        assert_eq!(ok(&["run", "--quiet", "--", cmd]).trim(), "shell");
    }
    let text = ok(&["run", "--quiet", "--", "dir /b src/*"]);
    assert!(text.lines().any(|s| s == "shell"));
    assert!(text.lines().any(|s| s == "main.rs"));
    assert!(!text.lines().any(|s| s == "exec.rs"));
    let out = run(&["run", "--quiet", "--", "dir /b src/missing-*.xyz"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8(out.stderr)
        .unwrap()
        .contains("dir: no matches"));
}

#[test]
fn cmd_compat_dir_write_time_is_the_default() {
    let ordinary = ok(&["run", "--quiet", "--", "dir Cargo.toml"]);
    assert_eq!(ok(&["run", "--quiet", "--", "dir /tw Cargo.toml"]), ordinary);
    assert_eq!(
        ok(&["run", "--quiet", "--", "dir /T:W Cargo.toml"]),
        ordinary
    );
    assert!(!run(&["run", "--quiet", "--", "dir /t:x Cargo.toml"])
        .status
        .success());
}

#[test]
fn dir_can_list_only_files() {
    for flag in ["/a-d", "/A:-D"] {
        let text = ok(&["run", "--quiet", "--", &format!("dir /b {flag} src")]);
        assert!(text.lines().any(|line| line == "main.rs"), "{text}");
        assert!(!text.lines().any(|line| line == "shell"), "{text}");
        let cmd = format!(r"dir /s /b {flag} src\plan.rs");
        let recursive = ok(&["run", "--quiet", "--", &cmd]);
        assert!(recursive.trim().ends_with(r"\src\shell\plan.rs"), "{recursive}");
    }
}

#[test]
fn rg_windows_directory_before_numeric_options() {
    let search = r"rg -n -e restore_search_escapes";
    for option in [
        "-m 1", "--max-count 1", "-A 1", "--after-context 1", "-B 1",
        "--before-context 1", "-C 1", "--context 1", "-M 200",
        "--max-columns 200", "--max-depth 2",
    ] {
        let plain = format!(r"{search} src\shell {option} -g plan.rs");
        let trailing = format!(r"{search} src\shell\ {option} -g plan.rs");
        let expected = ok(&["run", "--quiet", "--", &plain]);
        assert!(expected.contains("restore_search_escapes"), "{plain}");
        assert_eq!(ok(&["run", "--quiet", "--", &trailing]), expected, "{trailing}");
    }
    let first = format!(r"{search} src\shell\ -m 1 -g plan.rs");
    let second = r"rg --files src\shell\ --max-depth 1 -g plan.rs";
    let batch = ok(&["batch", "--", &first, second]);
    assert!(batch.lines().any(|s| s.replace('\\', "/") == "src/shell/plan.rs"));
    assert!(batch.lines().any(|s| s.contains("fn restore_search_escapes")));
}

#[test]
fn rg_windows_directory_before_glob_keeps_the_flag_separate() {
    for cmd in [
        r"rg --files src\shell\ -g plan.rs",
        r"rg --files src\shell\ --glob plan.rs",
        r"rg --files src\shell\ -g *.rs",
        r"rg --files src\shell -g *.rs",
    ] {
        let text = ok(&["run", "--quiet", "--", cmd]).replace('\\', "/");
        assert!(text.lines().any(|l| l == "src/shell/plan.rs"), "{cmd}: {text}");
    }
    let cmd = r"rg -l -e restore_search_escapes src\shell\ -g plan.rs";
    let text = ok(&["run", "--quiet", "--", cmd]).replace('\\', "/");
    assert_eq!(text.trim(), "src/shell/plan.rs");
}

#[test]
fn dir_can_list_only_directories() {
    for flag in ["/ad", "/A:D"] {
        let cmd = format!("dir /b {flag} src");
        let text = ok(&["run", "--quiet", "--", &cmd]);
        assert!(text.lines().any(|line| line == "shell"), "{text}");
        assert!(!text.lines().any(|line| line == "main.rs"), "{text}");
        let glob = format!("dir /b {flag} src/*");
        assert_eq!(ok(&["run", "--quiet", "--", &glob]), text);
    }
    let out = run(&["run", "--quiet", "--", "dir /b /ad src/main.rs"]);
    assert!(!out.status.success() && out.stdout.is_empty());
}

#[test]
fn dir_recursive_matches_names_at_every_depth() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shell/exec.rs");
    for command in [r"dir /s /b src\EXEC.RS", "dir /b src/*xec.?s /S"] {
        let text = ok(&["run", "--quiet", "--", command]);
        assert_eq!(std::path::Path::new(text.trim()), path, "{text}");
    }
    let text = ok(&[
        "run",
        "--quiet",
        "--",
        "dir /s /b src/*.rs | grep -E '(main|exec)[.]rs$'",
    ]);
    assert!(text.lines().any(|line| line.ends_with(r"\src\main.rs")));
    assert!(text
        .lines()
        .any(|line| line.ends_with(r"\src\shell\exec.rs")));
    let out = run(&["run", "--quiet", "--", "dir /s src/missing-test-1999.zz"]);
    assert!(!out.status.success() && out.stdout.is_empty());
    let text = ok(&["run", "--quiet", "--", "dir /s /b src/main.rs src/exec.rs"]);
    assert_eq!(text.lines().count(), 2, "{text}");
}

#[test]
fn dir_respects_root() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for cmd in [
        "dir /b ..",
        "dir /b ../*.toml",
        "dir /s /b ../Cargo.toml",
        "dir /s /b ../*.toml",
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_fastsh"))
            .args(["run", "--quiet", "--", cmd])
            .current_dir(&src)
            .env("FASTSH_ROOT", &src)
            .env("FASTSH_NO_METRICS", "1")
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn dir_name_order_applies_to_recursive_masks() {
    let text = ok(&["run", "--quiet", "--", r"dir /s /b /o-n src\p*.rs"]);
    let names: Vec<_> = text.lines()
        .filter_map(|line| {
            let path = std::path::Path::new(line);
            if path.parent()?.ends_with("shell") {
                path.file_name()?.to_str()
            } else {
                None
            }
        })
        .collect();
    assert!(names.contains(&"plan.rs") && names.contains(&"preprocess.rs"));
    assert!(names.windows(2).all(|pair| pair[0].to_ascii_lowercase() >= pair[1].to_ascii_lowercase()));
}

#[test]
fn dir_orders_by_name_and_write_time() {
    use std::{
        fs,
        time::{Duration, UNIX_EPOCH},
    };
    let base = std::env::temp_dir().join(format!("dir-order-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    for (name, day) in [("z.txt", 1), ("a.txt", 2), ("b.txt", 3), ("c.txt", 3)] {
        fs::File::create_new(base.join(name))
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000 + day * 86400))
            .unwrap();
    }
    let oldest = ["z.txt", "a.txt", "b.txt", "c.txt"];
    let newest = ["b.txt", "c.txt", "a.txt", "z.txt"];
    let by_name = ["a.txt", "b.txt", "c.txt", "z.txt"];
    let descending = ["z.txt", "c.txt", "b.txt", "a.txt"];
    for (cmd, expected) in [
        ("dir /b /o-n", descending),
        ("dir /B /O:-N /a:-d *.txt | cat", descending),
        ("dir /b /on", by_name),
        ("dir /b /O:N *.txt", by_name),
        ("dir /b /o-n /od", descending),
        ("dir /b /on /o-d", by_name),
        ("dir /b /od /o-n", ["z.txt", "a.txt", "c.txt", "b.txt"]),
        ("dir /b /o-d /o-n", ["c.txt", "b.txt", "a.txt", "z.txt"]),
        ("dir /b /o-n /on", descending),
        ("ls -r", descending),
        ("dir /b /od", oldest),
        ("dir /O:D /b /t:w *.txt", oldest),
        ("dir /b /o-d", newest),
        ("dir /b /O:-D *.txt | cat", newest),
        ("ls -t", newest),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_fastsh"))
            .args(["run", "--quiet", "--", cmd])
            .current_dir(&base)
            .env("FASTSH_ROOT", &base)
            .env("FASTSH_NO_METRICS", "1")
            .output()
            .unwrap();
        assert!(out.status.success(), "{cmd}: {out:?}");
        let text = String::from_utf8(out.stdout).unwrap();
        assert_eq!(text.lines().collect::<Vec<_>>(), expected, "{cmd}");
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn copy_creates_binary_files_without_overwriting_or_escaping_root() {
    use std::fs;
    let base = std::env::temp_dir().join(format!("copy-cli-{}", std::process::id()));
    let root = base.join("root");
    fs::create_dir(&base).unwrap();
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("sub")).unwrap();
    let data = [0, 26, 255, 13, 10];
    fs::write(root.join("src.bin"), data).unwrap();
    fs::write(base.join("outside.bin"), b"private").unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_fastsh"))
            .args(args)
            .current_dir(&root)
            .env("FASTSH_ROOT", &root)
            .env("FASTSH_NO_METRICS", "1")
            .output()
            .unwrap()
    };
    let out = invoke(&["run", "--quiet", "--", "copy src.bin dst.bin"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(fs::read(root.join("dst.bin")).unwrap(), data);
    let batch = invoke(&["batch", "--", "copy src.bin '副本 1.bin'", "copy src.bin sub"]);
    assert!(batch.status.success(), "{batch:?}");
    for path in ["副本 1.bin", "sub/src.bin"] {
        assert_eq!(fs::read(root.join(path)).unwrap(), data);
    }
    fs::write(root.join("dst.bin"), b"keep").unwrap();
    for cmd in [
        "copy src.bin dst.bin",
        "copy /y src.bin dst.bin",
        "copy src*.bin leak.bin",
        r"copy src.bin absent\leak.bin",
        "copy src.bin ../escape.bin",
        "copy ../outside.bin leak.bin",
        "copy missing.bin leak.bin",
        "copy src.bin dst.bin sub",
        "copy sub leak.bin",
        "copy nul dst.bin",
        "copy src.bin+dst.bin leak.bin",
    ] {
        let out = invoke(&["run", "--quiet", "--", cmd]);
        assert!(!out.status.success(), "{cmd}: {out:?}");
    }
    assert_eq!(fs::read(root.join("dst.bin")).unwrap(), b"keep");
    assert!(!root.join("leak.bin").exists());
    assert!(!root.join("absentleak.bin").exists());
    assert!(!base.join("escape.bin").exists());
    assert!(!root.join("sub/dst.bin").exists());
    let cp = invoke(&["run", "--quiet", "--", "cp src.bin dst.bin"]);
    assert!(cp.status.success(), "{cp:?}");
    assert_eq!(fs::read(root.join("dst.bin")).unwrap(), data);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn del_only_removes_one_literal_file_inside_root() {
    use std::fs;
    let base = std::env::temp_dir().join(format!("del-cli-{}", std::process::id()));
    let root = base.join("root");
    fs::create_dir(&base).unwrap();
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("sub")).unwrap();
    fs::create_dir(root.join("empty")).unwrap();
    fs::write(base.join("outside.txt"), b"keep").unwrap();
    for name in ["sub/test.bin", "临时 文件.txt", "keep.txt", "only.tmp"] {
        fs::write(root.join(name), b"data").unwrap();
    }
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_fastsh"))
            .args(args)
            .current_dir(&root)
            .env("FASTSH_ROOT", &root)
            .env("FASTSH_NO_METRICS", "1")
            .output()
            .unwrap()
    };
    let invalid = invoke(&["batch", "--", "del keep.txt", "del *.tmp"]);
    assert!(!invalid.status.success());
    assert!(root.join("keep.txt").exists() && root.join("only.tmp").exists());
    let batch = invoke(&["batch", "--", r"del sub\test.bin", "echo ok"]);
    assert!(batch.status.success(), "{batch:?}");
    assert!(!root.join("sub/test.bin").exists());
    let single = invoke(&["run", "--quiet", "--", "DEL '临时 文件.txt'"]);
    assert!(single.status.success(), "{single:?}");
    assert!(!root.join("临时 文件.txt").exists());
    for cmd in [
        "del missing.txt",
        "del ../outside.txt",
        "del empty",
        "del sub",
        "del *.tmp",
        "del /s keep.txt",
        "del -rf sub",
        "del keep.txt only.tmp",
        "del keep.txt && echo ok",
        "del keep.txt; echo ok",
        "del 'keep.txt' 'only.tmp'",
        "del $TEST_FILE",
        "del 'keep.txt:stream'",
        "rm --regular-file -r sub",
        "rm --regular-file keep.txt only.tmp",
    ] {
        let out = invoke(&["run", "--quiet", "--", cmd]);
        assert!(!out.status.success(), "{cmd}: {out:?}");
        assert!(root.join("empty").is_dir() && root.join("sub").is_dir());
        assert!(root.join("keep.txt").exists() && root.join("only.tmp").exists());
        assert!(base.join("outside.txt").exists());
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn escaped_regex_operators_survive_shell_expansion() {
    let brace = r"echo 'tag.{key' | rg tag.\{key";
    let plus = r"echo 'C++' | rg -e missing -e \+\+";
    let mixed = r"echo '  a = []' | rg -e '^'\s*a\ =\ \[\]";
    let batch = ok(&["batch", "--", brace, plus, mixed]);
    for line in ["tag.{key", "C++", "  a = []"] {
        assert!(batch.lines().any(|s| s == line), "{batch}");
    }
    for (cmd, expected) in [
        (r"echo 'test {' | grep -E t.*\{", "test {"),
        (r"echo 'a+b' | rg -F a\+b", "a+b"),
        (r"echo 'aaab' | rg a\+b", "aaab"),
        (r"echo 'a+b' | rg 'a\+b'", "a+b"),
        (r"echo '字?' | rg \?", "字?"),
        (r"echo 'a*b' | rg \*", "a*b"),
        (r"echo 'src\lib\main' | rg -e ignore -e src\\lib\\main", r"src\lib\main"),
    ] {
        assert_eq!(ok(&["run", "--quiet", "--", cmd]).trim(), expected, "{cmd}");
    }
}

#[test]
fn escaped_openers_in_search_patterns_survive_shell_expansion() {
    let call = r"echo 'call(value' | rg -e call\(";
    let map = r"echo 'map[key' | rg -n -e missing -e map\[";
    for (cmd, expected) in [
        (call, "call(value"),
        (map, "1:map[key"),
        (r"echo '列表[甲' | rg 列表\[", "列表[甲"),
        (r"echo 'call(value' | grep -E call\(", "call(value"),
        (r"echo 'call(value' | rg -F call\(", "call(value"),
        (r"echo 'call(value' | rg -e call\( --fixed-strings", "call(value"),
        (r"echo 'call(value' | grep call\(", "call(value"),
        (r"echo 'call(value' | rg 'call\('", "call(value"),
        (r"echo 'abc' | rg a\(b\)c", "abc"),
        (r"echo 'foo bar' | rg foo\ bar", "foo bar"),
    ] {
        assert_eq!(ok(&["run", "--quiet", "--", cmd]).trim(), expected, "{cmd}");
    }
    let batch = ok(&["batch", "--", call, map, "echo ready"]);
    for line in ["call(value", "1:map[key", "ready"] {
        assert!(batch.lines().any(|s| s == line), "{batch}");
    }
    let invalid = run(&["run", "--quiet", "--", "echo abc | rg 'abc('"]);
    assert_eq!(invalid.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid pattern"));
}

#[test]
fn slash_regex_does_not_expand_as_a_windows_share() {
    let pattern = r"echo 'value/  7X' | rg -e /\s*7\D";
    let quoted = ok(&["run", "--quiet", "--", r"echo 'value/  7X' | rg -e '/\s*7\D'"]);
    assert!(quoted.contains("value/  7X"));
    assert_eq!(ok(&["run", "--quiet", "--", pattern]), quoted);
    let batch = ok(&["batch", "--", pattern, r"echo 'line/  7X' | grep /\s*7\D", "echo done"]);
    assert!(batch.lines().any(|line| line.ends_with("value/  7X")));
    assert!(batch.lines().any(|line| line.ends_with("line/  7X")));
    assert!(batch.contains("3 jobs") && !batch.contains("panicked"));
    let out = run(&["run", "--quiet", "--", "echo //bad*/share"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("UNC") && !err.contains("panicked"), "{err}");
}

#[test]
fn piped_cmd_find_count_never_walks_drive_letters() {
    let cwd = env!("CARGO_MANIFEST_DIR");
    let invoke = |cmd: &str| {
        Command::new(env!("CARGO_BIN_EXE_fastsh"))
            .args(["run", "--quiet", "--", cmd])
            .current_dir(cwd)
            .env("FASTSH_ROOT", cwd)
            .env("FASTSH_NO_METRICS", "1")
            .output()
            .unwrap()
    };
    for (cmd, count, status) in [
        (r"printf 'one\nomit.me\nomitXme' | find /c /v omit.me", "2", 0),
        (r"printf '甲\n乙\n' | FIND /V /C 甲", "1", 0),
        (r"printf 'a\n\nb\n' | find /c /v ''", "3", 0),
        ("echo abc | find /c /v abc", "0", 1),
    ] {
        let out = invoke(cmd);
        assert_eq!(out.status.code(), Some(status), "{cmd}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), count, "{cmd}");
        assert!(out.stderr.is_empty(), "{cmd}: {out:?}");
    }
    let fenced = invoke("echo ok | find /c -name example");
    assert!(!fenced.status.success());
    assert!(String::from_utf8_lossy(&fenced.stderr).contains("blocked by --root"));
    let files = invoke("echo ok | find src -name main.rs");
    assert!(files.status.success() && String::from_utf8_lossy(&files.stdout).contains("main.rs"));
}

#[test]
fn cmd_stdin_and_failure_status() {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_fastsh"))
        .args(["run", "--quiet", "--stdin", "--", "cat | head -1"])
        .env("FASTSH_NO_METRICS", "1")
        .env_remove("FASTSH_ROOT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all("中文 input\nnext\n".as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "中文 input");

    let missing = "missing-cmd-compat.zz";
    let ls = run(&["run", "--quiet", "--", &format!("ls {missing}")]);
    assert_eq!(ls.status.code(), Some(2), "{ls:?}");
    let batch = run(&["batch", "--", "dir /b missing-cmd-compat.zz", "echo still-ran"]);
    assert_eq!(batch.status.code(), Some(1), "{batch:?}");
    let text = String::from_utf8_lossy(&batch.stdout);
    assert!(text.contains("still-ran") && text.contains("[1] dir /b missing-cmd-compat.zz"));
}
