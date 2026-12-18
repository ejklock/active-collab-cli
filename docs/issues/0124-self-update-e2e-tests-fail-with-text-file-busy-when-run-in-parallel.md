---
type: Issue
title: Self-update e2e tests fail with Text file busy when run in parallel
description: Self-update e2e tests exec a freshly written copy of the binary and hit ETXTBSY when another test thread forks; parallel runs fail at random.
status: closed
timestamp: 2026-12-18T00:11:14Z
---

## 0124. Self-update e2e tests fail with Text file busy when run in parallel

## Problem

Run in parallel, `cargo test --test cli_e2e` sometimes fails a `self_update_e2e` test with `Os { code: 26, kind: ExecutableFileBusy, message: "Text file busy" }` at `tests/cli_e2e.rs:901`, where `self_update_through` executes the copy of the binary the test just wrote. This is the Linux `ETXTBSY` race: while one test thread holds the copy open for writing, another thread forks a child that inherits that descriptor, and executing the copy fails until the child execs. Seen on 2026-12-17: 1 of 4 parallel runs failed one test, and an earlier run failed four. CI runs `--test-threads=1` and does not hit it.

## Scope

Included: the self-update e2e tests passing under a parallel `cargo test`.

## Acceptance

- A1 — `cargo test --test cli_e2e` passes in parallel, repeatedly.

## Decision

- `self_update_through` retries the exec while it fails with `ExecutableFileBusy`, every 10 ms for up to 200 tries, the usual remedy for this Linux race (rust-lang/rust issue 114554; the window closes once the forked child execs). Not taken: copying the binary through an external `cp`, which leaves the in-process copy pattern to every future caller. With the race gone, CI runs `cargo test` without `--test-threads=1`. Proof: 12 parallel runs of `cargo test --test cli_e2e` failed 4 times on main, all with `ExecutableFileBusy`, and 0 times with the retry; the full `cargo test` passed 5 of 5 parallel runs (6 test targets).
- The `git` stand-in of `tests/mcp_stdio.rs` (`current_on_branch`) is the same class, except that `ac` execs it, so the test cannot retry: a `sh` child now writes it, and this process never holds its write descriptor. This one was found by review, not reproduced; `cargo test --test mcp_stdio` passes 31 of 31.
