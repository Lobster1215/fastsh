//! Compatibility at the CLI boundary only. Never retry a command after dispatch.
use std::ffi::OsString;

const QUOTE_ERROR: &str =
    "ambiguous command arguments; pass each command as one double-quoted string after --";

fn simple_word(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || r"_./\:+@=-".contains(c))
}

// Some Windows launchers pass \"git diff\" as two arguments with literal quote
// characters. Never let a fragment become an independent batch job. Reassemble
// only plain words, never operators, substitutions or nested shell syntax.
fn groups(parts: &[&str]) -> anyhow::Result<Vec<String>> {
    let mut result = Vec::new();
    let mut iter = parts.iter().copied();
    while let Some(first) = iter.next() {
        let Some(start) = first.strip_prefix('"').filter(|s| !s.contains('"')) else {
            result.push(first.to_owned());
            continue;
        };
        anyhow::ensure!(simple_word(start), QUOTE_ERROR);
        let mut group = start.to_owned();
        loop {
            let word = iter.next().ok_or_else(|| anyhow::anyhow!(QUOTE_ERROR))?;
            let end = word.strip_suffix('"');
            let literal = end.unwrap_or(word);
            anyhow::ensure!(simple_word(literal), QUOTE_ERROR);
            group.push(' ');
            group.push_str(literal);
            if end.is_some() {
                break;
            }
        }
        result.push(group);
    }
    Ok(result)
}

// Recover the spaces that argv discarded inside single-quoted patterns. Only
// accept a complete sequence of launcher-escaped groups that matches argv.
#[cfg(windows)]
fn launcher_commands(parts: &[&str]) -> anyhow::Result<Option<Vec<String>>> {
    use windows_sys::Win32::System::Environment::GetCommandLineW;
    // SAFETY: Windows owns this process-lifetime, NUL-terminated UTF-16 string.
    let raw = unsafe {
        let ptr = GetCommandLineW();
        if ptr.is_null() {
            return Ok(None);
        }
        let mut len = 0;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf16(std::slice::from_raw_parts(ptr, len))?
    };
    let Some((_, tail)) = raw.split_once(" -- ") else {
        return Ok(None);
    };
    let mut tail = tail.trim_start_matches([' ', '\t']);
    let marker = r#"\""#;
    if !tail.starts_with(marker) {
        return Ok(None);
    }
    let mut commands = Vec::new();
    while !tail.is_empty() {
        let (cmd, rest) = tail
            .strip_prefix(marker)
            .and_then(|s| s.split_once(marker))
            .ok_or_else(|| anyhow::anyhow!(QUOTE_ERROR))?;
        anyhow::ensure!(
            rest.is_empty() || rest.starts_with([' ', '\t']),
            QUOTE_ERROR
        );
        validate_launcher_command(cmd)?;
        commands.push(cmd.to_owned());
        tail = rest.trim_start_matches([' ', '\t']);
    }
    let reconstructed = commands
        .iter()
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>();
    anyhow::ensure!(
        reconstructed
            .iter()
            .flat_map(|s| s.split_ascii_whitespace())
            .eq(parts.iter().copied()),
        QUOTE_ERROR
    );
    Ok(Some(commands))
}

// Accept literal patterns and simple pipelines. Keep ambiguous syntax out of
// recovery, and validate every job before dispatching even the first one.
#[cfg(windows)]
fn validate_launcher_command(cmd: &str) -> anyhow::Result<()> {
    let mut quoted = false;
    let mut stage_start = 0;
    for (i, c) in cmd.char_indices() {
        match c {
            '"' | '\r' | '\n' => anyhow::bail!(QUOTE_ERROR),
            '\'' => {
                anyhow::ensure!(!cmd[..i].ends_with('\\'), QUOTE_ERROR);
                quoted = !quoted;
            }
            _ if quoted => {}
            '|' => {
                anyhow::ensure!(
                    cmd[..i].ends_with([' ', '\t']) && cmd[i + 1..].starts_with([' ', '\t']),
                    QUOTE_ERROR
                );
                anyhow::ensure!(!cmd[stage_start..i].trim().is_empty(), QUOTE_ERROR);
                stage_start = i + 1;
            }
            // A hash starts a comment only at the beginning of a shell word.
            '#' if i == 0 || cmd[..i].ends_with(char::is_whitespace) => anyhow::bail!(QUOTE_ERROR),
            ';' | '&' | '<' | '>' | '$' | '\x60' | '(' | ')' => anyhow::bail!(QUOTE_ERROR),
            _ => {}
        }
    }
    anyhow::ensure!(
        !quoted && !cmd[stage_start..].trim().is_empty(),
        QUOTE_ERROR
    );
    Ok(())
}

pub(super) fn argv(mut args: Vec<OsString>) -> anyhow::Result<Vec<OsString>> {
    let run = match args.get(1).and_then(|s| s.to_str()) {
        Some("run") => true,
        Some("batch") => false,
        _ => return Ok(args),
    };
    let Some(pos) = args.iter().position(|s| s == "--") else {
        return Ok(args);
    };
    let tail = &args[pos + 1..];
    if tail.is_empty() || (tail.len() == 1 && !tail[0].to_string_lossy().starts_with('"')) {
        return Ok(args);
    }
    let parts: Vec<_> = tail
        .iter()
        .map(|a| a.to_str().ok_or_else(|| anyhow::anyhow!(QUOTE_ERROR)))
        .collect::<anyhow::Result<_>>()?;
    #[cfg(windows)]
    if parts[0].starts_with('"') {
        if let Some(commands) = launcher_commands(&parts)? {
            anyhow::ensure!(!run || commands.len() == 1, QUOTE_ERROR);
            args.truncate(pos + 1);
            args.extend(commands.into_iter().map(OsString::from));
            return Ok(args);
        }
    }
    let commands = if run && parts[0] == "git" {
        // An unquoted Git argv has already been tokenized. Keep literal paths
        // with spaces in one argument. Never reinterpret shell metacharacters.
        let mut cmd = String::from("git");
        for word in &parts[1..] {
            anyhow::ensure!(
                !word.contains(['\'', '\r', '\n']) && word.split(' ').all(simple_word),
                QUOTE_ERROR
            );
            cmd.push_str(" '");
            cmd.push_str(word);
            cmd.push('\'');
        }
        vec![cmd]
    } else {
        groups(&parts)?
    };
    anyhow::ensure!(!run || commands.len() == 1, QUOTE_ERROR);
    args.truncate(pos + 1);
    args.extend(commands.into_iter().map(OsString::from));
    Ok(args)
}

pub(super) fn standalone(cmd: &str) -> anyhow::Result<Option<String>> {
    if cmd.trim().eq_ignore_ascii_case("cd") {
        return Ok(Some("pwd".into()));
    }
    let trimmed = cmd.trim_start_matches([' ', '\t']);
    let (verb, rest) = trimmed.split_once([' ', '\t']).unwrap_or((trimmed, ""));
    // Keep CLI file commands on the guarded built-ins. The upstream planner
    // still handles shell scripts and MCP calls in their original dialect.
    let alias = match verb.to_ascii_lowercase().as_str() {
        "type" if !rest.trim_start().starts_with('-') && !rest.is_empty() => "cat",
        "dir" => "cmd-dir",
        "copy" => "cmd-copy",
        _ => "",
    };
    if !alias.is_empty() {
        return Ok(Some(format!("{alias} {rest}")));
    }
    if !verb.eq_ignore_ascii_case("del") {
        return Ok(None);
    }

    // Validate before shell expansion. Even a glob with just one match must
    // not turn into an apparently safe single-file delete.
    let raw = rest.trim_start_matches([' ', '\t']);
    let quoted = raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\''));
    let path = quoted.unwrap_or(raw);
    let relative = match path.as_bytes() {
        [drive, b':', b'/' | b'\\', ..] if drive.is_ascii_alphabetic() => &path[3..],
        _ => path,
    };
    anyhow::ensure!(
        !path.starts_with(['/', '\\', '-'])
            && !relative.contains(':')
            && !path.ends_with(['/', '\\', '.', ' '])
            && (simple_word(path)
                || (quoted.is_some() && path.split(' ').all(simple_word))),
        "del: expected one literal file path without switches or wildcards"
    );
    if let Some(opt_out) = std::env::var_os("FASTSH_NO_BUILTIN") {
        let value = opt_out.to_string_lossy();
        anyhow::ensure!(
            !crate::shell::parse_no_builtin_opt_out(&value, "rm")
                && !crate::shell::parse_no_builtin_opt_out(&value, "del"),
            "del: guarded file removal is disabled"
        );
    }
    // simple_word excludes quotes and operators. Reuse the guarded unlink
    // path, including --root, cache invalidation and blocking I/O isolation.
    Ok(Some(format!("rm --regular-file -- '{path}'")))
}
