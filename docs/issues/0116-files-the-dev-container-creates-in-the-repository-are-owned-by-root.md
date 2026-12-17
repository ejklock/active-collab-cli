---
type: Issue
title: Files the dev container creates in the repository are owned by root
description: Files the root dev container creates in the bind-mounted repository end up owned by root and block git switch; a make contract target regenerates the snapshots and hands them back to the host user.
status: closed
timestamp: 2026-12-17T02:55:40Z
---

## 0116. Files the dev container creates in the repository are owned by root

## Problem

The `dev` service of `docker-compose.yml` runs as root, so a file the container creates in the bind-mounted repository (a regenerated `contract/schema.json` or `contract/mcp-tools.json`, a rewritten `Cargo.lock`) is owned by root on the host. A later `git switch` cannot unlink it and fails, and the owner has to run `docker compose run --rm dev chown 1000:1000 <file>` by hand.

## Scope

Included: a Makefile target that regenerates the contract snapshots and hands their ownership back to the invoking host user, and the docs that name the regeneration command.

Excluded: running the container as the host user; other files cargo may create as root.

## Decision

- A `make contract` target runs the snapshot regeneration (`AC_UPDATE_CONTRACT=1 cargo test committed_`) and then `chown`s `contract/` to the host user's `id -u`/`id -g` in the same container run, and the README and the project guide name it as the way to regenerate. Not taken: running the `dev` service as the host UID/GID (the cargo cache volumes belong to root, so the image and volumes would change and the first build would refetch everything); leaving the manual `chown`.

## Acceptance

- A1 — After `make contract` the regenerated snapshots are owned by the host user and a `git switch` that removes them succeeds.
