---
type: Issue
title: install.sh refuses Linux arm64 although the release publishes it
description: The one-line installer exits on Linux arm64 although release.yml publishes active-collab-linux-arm64; map Linux arm64/aarch64 to that asset.
status: closed
timestamp: 2026-12-17T02:55:40Z
---

## 0115. install.sh refuses Linux arm64 although the release publishes it

## Problem

`install.sh` exits 1 on Linux arm64 ("only x86_64 is distributed", lines 22–28), but `.github/workflows/release.yml` builds `aarch64-unknown-linux-gnu` and publishes it as `active-collab-linux-arm64`, the README's manual-download table lists it, and `ac self-update` already maps Linux aarch64 to it. A Linux arm64 user (a Raspberry Pi, an AWS Graviton host) cannot use the one-line installer.

## Scope

Included: `install.sh` maps Linux `arm64`/`aarch64` to the `arm64` asset, and its unsupported-architecture message lists what is published.

Excluded: `install.ps1` (Windows ships x86_64 only); new release targets.

## Decision

- Fix the mapping in `install.sh` only; the asset already exists, so nothing changes in the release.

## Acceptance

- A1 — On Linux arm64 the installer downloads `active-collab-linux-arm64`; on an unsupported architecture it still exits 1 naming the supported ones.
