---
type: Issue
title: install.sh leaves its temp file behind when the download fails
description: install.sh exits on a failed or interrupted download without removing its mktemp file; an EXIT trap now removes it on every path.
status: closed
timestamp: 2026-12-17T21:26:19Z
---

## 0119. install.sh leaves its temp file behind when the download fails

## Problem

`install.sh` downloads the binary into a `mktemp` file and, under `set -eu`, exits as soon as `curl` fails, leaving that partial file in the temp directory. An interrupt (Ctrl-C) during the download leaves it too. Reproduced on 2026-12-17 with a stub `curl` that exits 22: `tmp.JBvkbmfpXh` stayed in the scratch `TMPDIR`. Found by the review of [issue 0115](0115-install-sh-refuses-linux-arm64-although-the-release-publishes-it.md).

## Scope

Included: removing the temp file on every exit path of `install.sh`.

Excluded: the installed binary's permissions and the download itself.

## Decision

- An `EXIT` trap removes the temp file, and `HUP`, `INT` and `TERM` exit 1 so the `EXIT` trap runs; after the final `mv` the file is gone, so the trap removes nothing on success. Proof: with stub `uname` and `curl`, the failing download (exit 22), the successful install and an interrupt each leave the scratch `TMPDIR` empty; `shellcheck install.sh` is clean.

## Acceptance

- A1 — A failed or interrupted download leaves no file in the temp directory.
