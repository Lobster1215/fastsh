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
    if tail.len() < 2 {
        return Ok(args);
    }
    let parts: Vec<_> = tail
        .iter()
        .map(|a| a.to_str().ok_or_else(|| anyhow::anyhow!(QUOTE_ERROR)))
        .collect::<anyhow::Result<_>>()?;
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

pub(super) fn standalone(cmd: &str) -> &str {
    if cmd.trim().eq_ignore_ascii_case("cd") {
        "pwd"
    } else {
        cmd
    }
}
