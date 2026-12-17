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
- Own code plus the `self-replace` crate: the release lookup and download use the project's `reqwest` through a separate client with no token that follows GitHub's download redirect (the instance client refuses redirects to protect the token); `self-replace` does the atomic swap, including a running `.exe` on Windows. Not taken: the `self_update` crate (raw-binary assets unconfirmed, blocking reqwest, its own asset naming); shelling out to `install.sh`/`install.ps1` (needs sh, curl or PowerShell, verifies nothing).
- Integrity: the download's SHA-256 must equal the `digest` the GitHub releases API reports for the asset; a missing or mismatched digest replaces nothing and exits 1. Not taken: also publishing `SHA256SUMS` (changes the release, same trust root); our own minisign or zipsign signature (key management in CI).
- The notice reads the last known latest version from the settings store, refreshed in the background at most once a day with a short timeout so no command waits on it; it is written to stderr only when stderr is a terminal, never with `--json`, in `ac mcp`, `ac schema`, `ac skill`, `ac self-update` or while the TUI owns the screen; `AC_NO_UPDATE_CHECK=1` turns it off. Not taken: a synchronous check on every command (latency, fails offline); the TUI header only (CLI users never see it).
- Cheap choices made by the session: the replaced file is the real path of the running executable (a symlink such as `ac` is followed, so it keeps pointing at the new binary); the latest release is GitHub's `releases/latest` (pre-releases ignored), compared as semver; the asset is picked by the same OS and architecture mapping as `install.sh`; an install that is already current exits 0 saying so; an unwritable install location exits 1 naming the path and suggesting a re-run with the needed rights or the installer; `--json` prints a typed result (current version, latest version, whether it replaced the binary) whose schema `ac schema` reports, and the command is `mutating` with `requires` network and fs.

### Acceptance

- A1 — Running the update command on an outdated install leaves the newest release's binary at the same path, `ac --version` reports the new version, and the `ac` alias still works.
- A2 — An outdated install tells a person at a terminal that a newer version exists, and never writes the notice into `--json` output or the `ac mcp` protocol stream.

### Plan

Playback confirmed by the owner on 2026-12-16. Starts after issue 0112's S2 merges, from the updated main.

- S1: `ac self-update` and `--check` — look up GitHub's latest release, pick the platform asset, download through a token-free client that follows the redirect, check the SHA-256 against the asset `digest`, swap with `self-replace`; `--json` typed result in `ac schema` | files: src/self_update.rs (create), src/cli.rs, src/main.rs, src/contract.rs, Cargo.toml, contract/schema.json | after: none | demo: against a mocked GitHub, an old binary becomes the release's; a wrong digest replaces nothing and exits 1
- S2: version notice — cached latest version in the settings store, refreshed in the background at most once a day, stderr only on a terminal, silent with `--json`, `ac mcp`, `schema`, `skill`, `self-update` and the TUI, `AC_NO_UPDATE_CHECK=1` | files: src/self_update.rs, src/main.rs, src/store/settings.rs | after: S1 | demo: `ac mine` in a pty prints the notice; `ac mine --json` does not
