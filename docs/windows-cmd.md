# Windows CMD maintenance branch

`windows-cmd` carries the Windows CLI changes. The fork's `main` tracks
`QwinkleTee/fastsh`. The initial base is v1.5.0. Check `fastsh --version`
for the `+windows-cmd.15` suffix. The upstream self-updater can replace this
build with an upstream binary.

## Examples in cmd.exe

```bat
fastsh.exe run --quiet -- "type src\main.rs | head -5"
fastsh.exe batch -- "cd" "git diff --check"
fastsh.exe run --quiet -- git diff --check -- src/main.rs
fastsh.exe batch -- "dir /a /b src" "rg --files -g '*.toml' | head -5"
fastsh.exe batch -- "dir /s /b src\exec.rs" "dir /b /ad src"
```

- `type` shares the existing `cat` implementation, file access checks and
  failure status. It does not emulate every CMD switch.
- `copy source destination` copies one file to a new file or into an
  existing directory. It uses the same path checks as `cp`. An existing
  file is never overwritten. Switches, concatenation and device names
  such as `NUL` are unsupported. Use `cp` for POSIX copy behavior.
- Standalone CLI `del sub\file.txt` removes one regular file. Use single
  quotes for spaces, as in `del 'sub\old file.txt'`. The CLI validates
  the literal path before dispatch and uses the guarded `rm --regular-file`
  mode. Switches, wildcard patterns, multiple operands, directories and
  links are rejected. Invalid syntax stops the batch before it starts.
- A standalone CLI `cd` prints the working directory. Directory changes
  in compound shell commands retain upstream behavior.
- `dir` uses the same filesystem checks and traversal as `ls`. It supports
  `/b` for bare names, `/s` for recursion, `/a` to include dotfiles,
  `/ad` or `/a:d` for directories only, `/a-d` or `/a:-d` for files only,
  `/-c` for ungrouped sizes, and
  `/t:w` or `/tw` for the default last write time. A filename mask such as
  `src\sh*` lists matching directory names without opening those directories.
  Use `/od` or `/o:d` for oldest first, `/o-d` or `/o:-d` for newest first.
  Both sort by last write time and use ascending names for ties.
  Use `/on` or `/o:n` for ascending names, `/o-n` or `/o:-n` for descending
  names. Name sorting ignores ASCII case. Separate sort switches apply
  left to right, so `dir /b /o-d /o-n` lists newest files first and uses
  descending names for equal timestamps.
  With `/s`, a filename or a mask such as `src\*.rs` is matched at every
  depth below its parent. An existing directory lists its contents.
  `/b /s` prints full paths. The default output follows `ls -l` formatting.
  Other CMD switches and attribute filters are outside this subset.
- In a pipeline, `find /c /v text` counts lines without the literal text.
  The two switches can be reversed. Use `find /c /v ''` to count all lines.
  This form takes no file operands. For other filters use `grep`.
- Plain `rg` and `grep` patterns like `/\s*7\D` stay regex arguments
  instead of expanding as Windows network paths. Quote complex patterns
  with single quotes. UNC file globs must put wildcards below the share.
- In static `rg` and `grep -E` patterns, escapes such as `call\(`, `map\[`,
  `\{`, `\+\+` and doubled backslashes survive when shell expansion would
  produce an invalid regex. Valid expressions and fixed strings are unchanged.
- `rg` handles its own `-g` and `--glob` wildcards. A trailing separator in
  an unquoted Windows directory such as `rg --files src\shell\ -g *.rs`
  stays separate from the glob flag. The same applies before `-m`, `-M`,
  `-A`, `-B`, `-C`, their long forms and `--max-depth` when the next word
  is a decimal number. For example, `rg -e fn src\shell\ -m 1` limits
  matches per file. Quote paths containing spaces.
- For legacy .NET Framework `csc.exe`, absolute and relative `.cs` source
  paths use Windows separators so the compiler retains the source directory.
  This conversion skips switches and `@response` arguments.
- Pass each command as a single argument. The CLI also accepts simple split
  Git arguments after `run --`. If a launcher escapes the outer quotes
  around every command, fastsh checks the original Windows command line
  against the argument list before restoring the groups. Single-quoted
  text retains its spacing. Put spaces around pipeline separators and
  single-quote search patterns to protect them from shell glob expansion.
  A `#` inside a word such as `^###?` or `issue#42` stays literal. Recovery
  rejects an unquoted `#` at the start of a word to avoid a shell comment.
  Recovery rejects nested double quotes, unquoted redirects, command chains
  and substitutions before dispatch. Use normal quoted commands for those.
  No command is retried. The parent shell still handles its own escaping.

## Weekly upstream checks

Fetch both remotes. Compare the newest stable upstream release with
`windows-cmd`. Inspect the changes, especially dependencies, build scripts
and workflows. Use an isolated checkout to merge the release tag into the
maintenance branch. Never rewrite history. Prefer the stable upstream implementation
and adapt CMD behavior on top of its checks. Stop on unresolved conflicts or failing checks. Keep `main` free of fork-specific changes and fast-forward it only.

Run these checks on Windows with the pinned Rust toolchain.

```powershell
cargo test --locked --test windows_cli
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
.\target\release\fastsh.exe doctor
```

Publish only to the fork after verification. For authorized maintenance, verify the published
tree and back up the installed executable before deploying. Never push to the upstream repository.
