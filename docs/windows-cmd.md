# Windows CMD maintenance branch

`windows-cmd` carries the Windows CLI changes. The fork's `main` tracks
`QwinkleTee/fastsh`. The initial base is v1.5.0. Check `fastsh --version`
for the `+windows-cmd.1` suffix. The upstream self-updater can replace this
build with an upstream binary.

## Examples in cmd.exe

```bat
fastsh.exe run --quiet -- "type src\main.rs | head -5"
fastsh.exe batch -- "cd" "git diff --check"
fastsh.exe run --quiet -- git diff --check -- src/main.rs
```

- `type` shares the existing `cat` implementation, file access checks and
  failure status. It does not emulate every CMD switch.
- A standalone CLI `cd` prints the working directory. Directory changes
  in compound shell commands retain upstream behavior.
- Pass each command as a single argument. The CLI also accepts simple split
  Git arguments after `run --` and repairs plain command groups split by
  literal double quotes after `--`. Ambiguous split groups fail before
  dispatch. Use normal quoted commands for pipes and complex arguments.
  No command is retried. The parent shell still handles its own escaping.

## Weekly upstream checks

Fetch both remotes. Compare the newest stable upstream release with
`windows-cmd`. Inspect the changes, especially dependencies, build scripts
and workflows. Use an isolated checkout to merge the release tag into the
maintenance branch. Never rewrite history. Stop on conflicts or failing
checks. Keep `main` free of fork-specific changes and fast-forward it only.

Run these checks on Windows with the pinned Rust toolchain.

```powershell
cargo test --locked --test windows_cli
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
.\target\release\fastsh.exe doctor
```

Publish only to the fork after verification. Keep the installed executable
unchanged until a deployment is requested. Never push to the upstream repository.
