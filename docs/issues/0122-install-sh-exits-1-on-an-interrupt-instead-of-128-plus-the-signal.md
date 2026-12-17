---
type: Issue
title: install.sh exits 1 on an interrupt instead of 128 plus the signal
description: install.sh's signal traps exit 1; they now exit 128 plus the signal number (129, 130, 143) and still remove the temp file.
status: closed
timestamp: 2026-12-17T22:11:54Z
---

## 0122. install.sh exits 1 on an interrupt instead of 128 plus the signal

## Problem

The signal traps added by [issue 0119](0119-install-sh-leaves-its-temp-file-behind-when-the-download-fails.md) exit 1 on `HUP`, `INT` and `TERM`, so a caller cannot tell an interrupted install from a failed one. The shell convention is 128 plus the signal number (129, 130, 143). Found by the post-merge review of issue 0111.

## Scope

Included: the exit status of the three traps. Excluded: the cleanup, which already works.

## Acceptance

- A1 — An install interrupted by `HUP`, `INT` or `TERM` exits 129, 130 or 143 and leaves no temp file.

## Decision

- `HUP`, `INT` and `TERM` exit 129, 130 and 143. Proof: stub `curl` signalling the script under dash and bash gives those codes with the scratch `TMPDIR` empty each time; `shellcheck -s sh install.sh` is clean.
