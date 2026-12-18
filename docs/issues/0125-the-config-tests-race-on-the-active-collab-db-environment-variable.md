---
type: Issue
title: The config tests race on the ACTIVE_COLLAB_DB environment variable
description: The config unit tests set and removed ACTIVE_COLLAB_DB while others read it, so they failed at random in parallel; load now takes the value as a parameter.
status: closed
timestamp: 2026-12-18T01:12:22Z
---

## 0125. The config tests race on the ACTIVE_COLLAB_DB environment variable

## Problem

`tests/unit/config.rs` set and removed the process-wide `ACTIVE_COLLAB_DB` variable while other tests in the same process read it through `config::load()`, so the config tests failed at random in parallel: run alone, `cargo test --bin ac config::tests` failed 296 of 500 times, both ways round. CI was shielded by `--test-threads=1` until [issue 0124](0124-self-update-e2e-tests-fail-with-text-file-busy-when-run-in-parallel.md) let it run in parallel; found by the review of that change.

## Scope

Included: the config tests no longer mutating the environment. Excluded: how `ac` resolves its database path.

## Decision

- `config::load()` reads `ACTIVE_COLLAB_DB` and passes it to `load_with`, which the tests call directly with `Some(path)` or `None`; production behavior is unchanged, including a non-Unicode value falling back to the home config dir. Not taken: a test mutex around the variable, which still races a `getenv` on another thread (the reason Rust 2024 makes `set_var` unsafe). Proof: 300 isolated runs of `cargo test --bin ac config::tests` all pass; the full `cargo test` passed 3 of 3 parallel runs.

## Acceptance

- A1 — No unit test mutates the process environment, and the config tests pass in parallel repeatedly.
