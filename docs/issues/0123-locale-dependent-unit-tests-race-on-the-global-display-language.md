---
type: Issue
title: Locale-dependent unit tests race on the global display language
description: Locale-dependent unit tests flaked in parallel because the display language is process-global; test builds now keep it per thread.
status: closed
timestamp: 2026-12-18T00:11:08Z
---

## 0123. Locale-dependent unit tests race on the global display language

## Problem

The display language is one process-global value (`src/i18n.rs`), and unit tests switch it with `set_language`. Four separate test mutexes (`LANG_MUTEX` in `tests/unit/commands.rs` and `tests/unit/tui_render.rs`, `DUE_LANG_MUTEX`, `MINE_HOURS_LANG`, `NOTICE_LANGUAGE`) do not exclude each other, and many tests read the language with no lock at all, so a parallel `cargo test` fails at random: with the old code, 8 of 10 parallel runs of `cargo test --bin ac i18n` failed (for example `t_translates_known_keys_under_pt_br` got `Title` for `Título`). CI was not affected, since it runs `--test-threads=1`; the bare `cargo test` the project guide documents was.

## Scope

Included: making the language-dependent unit tests safe to run in parallel.

Excluded: the production language handling, which stays process-global; removing the now-redundant test mutexes and dropping `--test-threads=1` from CI, each its own change.

## Decision

- Test builds keep the display language per thread (`thread_local!` under `cfg(test)` in `src/i18n.rs`), so each test, which runs on its own thread, sees only the language it set; production builds keep the global `RwLock`. Not taken: one shared test mutex for every setter, which leaves the tests that read the language without a lock exposed; the `serial_test` crate, a new dependency with the same gap. Proof: `a_language_set_by_one_test_thread_does_not_reach_another` failed on the old code (`("pt_BR", "Título")`) and passes; `cargo test --bin ac i18n` in parallel passed 10 of 10 runs (old code: 2 of 10); `cargo test --bin ac` in parallel passed 5 of 5 runs (2269 tests); `cargo test --test cli_e2e` builds the binary without `cfg(test)`, so the production path is unchanged.

## Acceptance

- A1 — `cargo test --bin ac` passes in parallel, repeatedly, and a language set by one test thread does not reach another.
