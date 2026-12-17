---
type: Issue
title: ac updates itself from the latest release and tells you when one is available
description: Add a command that replaces the running ac binary with the latest GitHub Release for its platform, plus a notice that a newer version exists, so users stop re-running the installer and stop running stale binaries without knowing.
status: open
timestamp: 2026-12-17T00:43:43Z
---

## 0114. ac updates itself from the latest release and tells you when one is available

### Problem

Updating `ac` means re-running `curl … install.sh | sh` (or `install.ps1` on Windows), which fetches the latest GitHub Release and overwrites the `active-collab` binary that the `ac` symlink points to. Nothing tells a user that a newer version exists, so an outdated binary keeps serving the CLI and `ac mcp` for agents. Releases publish one raw binary per platform (`active-collab-linux-x86_64`, `-linux-arm64`, `-macos-x86_64`, `-macos-arm64`, `-windows-x86_64.exe`) with no checksum or signature (`.github/workflows/release.yml`).

### Scope

Included: `ac self-update` (with `--check` and `--json`) replacing the running binary with the latest release for its platform after checking the GitHub digest; a once-a-day version notice on stderr for a person at a terminal.

Excluded: package managers (Homebrew, cargo-binstall, npm) and the `active-collab-agent` npm package's own versioning; pre-release channels; downgrading to a chosen version (the installer's `VERSION=` keeps covering it).

### Decision

- The work solves both the manual update and the missing notice: an explicit update command plus a version notice. Not taken: the command alone (the session's recommendation); the notice alone, pointing at the installer; documenting "re-run the installer" with no code.
- The command is `ac self-update`, with `--check` to only report whether a newer release exists; it joins `KNOWN_COMMANDS` so it is never read as a task reference. Not taken: `ac update` (ambiguous next to `task set`), `ac upgrade`.
- Own code plus the `self-replace` crate: the release lookup and download use the project's `reqwest` through a separate client with no token that follows GitHub's download redirect (the instance client refuses redirects to protect the token); on Linux and macOS our own code stages the verified bytes beside the canonical path of the running executable, copies its permissions and renames over it (one atomic rename, so a chain of symlinks still updates the real binary and the Linux tests cover the macOS path); `self-replace` does the swap only on Windows, where a running `.exe` cannot be overwritten. Not taken, after review found that `self-replace` on Unix follows one symlink level and resolves a relative target from the working directory: `self-replace` on every platform with a working-directory workaround (a chain such as `~/bin/ac → ~/.local/bin/ac → active-collab` overwrote the middle link and kept the old binary); the same plus a manually dispatched macOS CI job (proves the single-link install, the chain stays wrong). Not taken originally: the `self_update` crate (raw-binary assets unconfirmed, blocking reqwest, its own asset naming); shelling out to `install.sh`/`install.ps1` (needs sh, curl or PowerShell, verifies nothing).
- Integrity: the download's SHA-256 must equal the `digest` the GitHub releases API reports for the asset; a missing or mismatched digest replaces nothing and exits 1. Not taken: also publishing `SHA256SUMS` (changes the release, same trust root); our own minisign or zipsign signature (key management in CI).
- The notice reads the last known latest version from the settings store, refreshed in the background at most once a day with a short timeout so no command waits on it; it is written to stderr only when stderr is a terminal, never with `--json`, in `ac mcp`, `ac schema`, `ac skill`, `ac self-update` or while the TUI owns the screen; `AC_NO_UPDATE_CHECK=1` turns it off. Not taken: a synchronous check on every command (latency, fails offline); the TUI header only (CLI users never see it).
- Cheap choices made by the session: the replaced file is the real path of the running executable (a symlink such as `ac` is followed, so it keeps pointing at the new binary); the latest release is GitHub's `releases/latest` (pre-releases ignored), compared as semver; an install that is already current exits 0 saying so; an unwritable install location exits 1 naming the path and suggesting a re-run with the needed rights or the installer; `--json` prints a typed result (current version, latest version, whether it replaced the binary) whose schema `ac schema` reports, and the command is `mutating` with `requires` network and fs.
- Cheap choices made by the session for S1: the asset is picked from the build's OS and architecture by the names `release.yml` publishes, which is `install.sh`'s mapping plus `linux-arm64` and `windows-x86_64.exe` (`install.sh` still refuses Linux arm64, a separate defect); versions are parsed as `MAJOR.MINOR.PATCH` with an optional `v` by own code rather than the `semver` crate (not in the tree; `releases/latest` never returns a pre-release), and any other tag exits 1 replacing nothing; a newer-or-equal running version replaces nothing and exits 0; `--check` exits 0 whether or not a newer release exists; the hashing uses `sha2`, already in the lockfile through a dependency; the API base defaults to `https://api.github.com/repos/ejklock/active-collab-cli` and `AC_SELF_UPDATE_URL` overrides it, the seam the tests use against a mock server.

### Acceptance

- A1 — Running the update command on an outdated install leaves the newest release's binary at the same path, `ac --version` reports the new version, and the `ac` alias still works.
- A2 — An outdated install tells a person at a terminal that a newer version exists, and never writes the notice into `--json` output or the `ac mcp` protocol stream.

### Plan

Playback confirmed by the owner on 2026-12-16. Starts after issue 0112's S2 merges, from the updated main.

- S1: `ac self-update` and `--check` — look up GitHub's latest release, pick the platform asset, download through a token-free client that follows the redirect, check the SHA-256 against the asset `digest`, swap with `self-replace`; `--json` typed result in `ac schema` | files: src/self_update.rs (create), src/cli.rs, src/main.rs, src/contract.rs, Cargo.toml, contract/schema.json | after: none | demo: against a mocked GitHub, an old binary becomes the release's; a wrong digest replaces nothing and exits 1
- S2: version notice — cached latest version in the settings store, refreshed in the background at most once a day, stderr only on a terminal, silent with `--json`, `ac mcp`, `schema`, `skill`, `self-update` and the TUI, `AC_NO_UPDATE_CHECK=1` | files: src/self_update.rs, src/main.rs, src/store/settings.rs | after: S1 | demo: `ac mine` in a pty prints the notice; `ac mine --json` does not
