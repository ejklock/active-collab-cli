---
type: Issue
title: The README says get --json bypasses the cache, but it reads the cache
description: The README flag row claimed get/current --json bypasses the cache; the JSON path reads the cache unless --refresh is given.
status: closed
timestamp: 2026-12-17T22:11:51Z
---

## 0121. The README says get --json bypasses the cache, but it reads the cache

## Problem

The README flag table says `--json` on `get`/`current` "always hits the API, bypasses cache". It does not: `do_get_task` passes `flags.refresh` to `load_task`, which reads the cache when `--refresh` is absent (`src/commands/task.rs:46-47`), and the JSON output is built from that task. The agent skill already says the JSON path is cache-aware. Found by the post-merge review of [issue 0111](0111-the-json-help-of-ac-get-and-ac-current-says-raw-task-json.md).

## Scope

Included: the README row. Excluded: the cache behavior itself.

## Acceptance

- A1 — The README describes `--json` as reading the cache, with `--refresh` to re-fetch.

## Decision

- The row now says the JSON reads the cache like the text output and `--refresh` re-fetches, which `load_task` (`src/commands/task.rs:46-47`) and the JSON branch of `do_get_task` show.
