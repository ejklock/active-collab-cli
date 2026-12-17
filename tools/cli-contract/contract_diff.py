#!/usr/bin/env python3
"""Compare two CLI schemas (`<cli> schema` output) and classify every change.

breaking  -> needs a major version bump (minor while version is 0.x)
warning   -> behavior change worth a changelog line
additive  -> safe

Usage:
  git show origin/main:contract/schema.json > /tmp/old.json
  python3 contract_diff.py --old /tmp/old.json --new contract/schema.json
  python3 contract_diff.py --old old.json --new new.json --json

Exit codes: 0 no unapproved breaking changes, 1 breaking changes without the
required version bump (or invalid input), 2 usage error. Stdlib only.
"""
import argparse
import json
import re
import sys


def semver(v):
    m = re.match(r"^v?(\d+)\.(\d+)\.(\d+)", v or "")
    return tuple(int(x) for x in m.groups()) if m else None


def by(items, key):
    return {i[key]: i for i in items or []}


def norm_types(t):
    return sorted([t] if isinstance(t, str) else (t or []))


def diff_output(old, new, where, out):
    """Changes to a JSON Schema of command output: removing/retyping fields breaks consumers."""
    if old is None:
        if new is not None:
            out.append(("additive", where, "output schema added"))
        return
    if new is None:
        out.append(("breaking", where, "output schema removed"))
        return
    ot, nt = norm_types(old.get("type")), norm_types(new.get("type"))
    if ot and nt and not set(ot) <= set(nt):
        out.append(("breaking", where, f"type {ot} -> {nt}"))
    for key in set(new.get("required", [])) - set(old.get("required", [])):
        if key not in old.get("properties", {}):
            out.append(("additive", where, f"new required field `{key}`"))
    for key in set(old.get("required", [])) - set(new.get("required", [])):
        out.append(("breaking", where, f"field `{key}` is no longer guaranteed"))
    op, np_ = old.get("properties", {}), new.get("properties", {})
    for key in op:
        if key not in np_:
            out.append(("breaking", f"{where}.{key}", "field removed or renamed"))
        else:
            diff_output(op[key], np_[key], f"{where}.{key}", out)
    for key in np_:
        if key not in op:
            out.append(("additive", f"{where}.{key}", "field added"))
    if "items" in old or "items" in new:
        diff_output(old.get("items"), new.get("items"), f"{where}[]", out)


def diff_flags(old, new, where, out):
    of, nf = by(old, "name"), by(new, "name")
    for name, f in of.items():
        w = f"{where} --{name}"
        if name not in nf:
            out.append(("breaking", w, "flag removed or renamed"))
            continue
        g = nf[name]
        if f.get("short") and f.get("short") != g.get("short"):
            out.append(("breaking", w, f"short flag -{f['short']} changed to {g.get('short')!r}"))
        if f.get("takes_value") != g.get("takes_value"):
            out.append(("breaking", w, "changed between boolean and value flag"))
        if f.get("type") and g.get("type") and f["type"] != g["type"]:
            out.append(("breaking", w, f"type {f['type']} -> {g['type']}"))
        if not f.get("required") and g.get("required"):
            out.append(("breaking", w, "became required"))
        if f.get("env") and f.get("env") != g.get("env"):
            out.append(("breaking", w, f"env var {f['env']} changed to {g.get('env')!r}"))
        if f.get("default") != g.get("default"):
            out.append(("warning", w, f"default {f.get('default')!r} -> {g.get('default')!r}"))
    for name, g in nf.items():
        if name not in of:
            level = "breaking" if g.get("required") and not g.get("env") else "additive"
            out.append((level, f"{where} --{name}", "new required flag" if level == "breaking" else "flag added"))


def diff(old, new):
    out = []
    if old.get("schema_version") != new.get("schema_version"):
        out.append(("warning", "schema", f"schema_version {old.get('schema_version')} -> {new.get('schema_version')}"))
    oe, ne = old.get("exit_codes", {}), new.get("exit_codes", {})
    for code, meaning in oe.items():
        if code not in ne:
            out.append(("breaking", f"exit {code}", "exit code removed"))
        elif ne[code] != meaning:
            out.append(("breaking", f"exit {code}", f"meaning {meaning} -> {ne[code]}"))
    for code in ne.keys() - oe.keys():
        out.append(("additive", f"exit {code}", f"exit code added ({ne[code]})"))
    diff_flags(old.get("global_flags"), new.get("global_flags"), "global", out)

    oc, nc = by(old.get("commands"), "path"), by(new.get("commands"), "path")
    for path, c in oc.items():
        if path not in nc:
            out.append(("breaking", path, "command removed or renamed"))
            continue
        d = nc[path]
        oa, na = c.get("args", []), d.get("args", [])
        for i, arg in enumerate(oa):
            if i >= len(na):
                out.append(("breaking", path, f"positional <{arg['name']}> removed"))
            elif not arg.get("required") and na[i].get("required"):
                out.append(("breaking", path, f"positional <{na[i]['name']}> became required"))
        for arg in na[len(oa):]:
            out.append(("breaking" if arg.get("required") else "additive", path,
                        f"positional <{arg['name']}> added" + (" (required)" if arg.get("required") else "")))
        diff_flags(c.get("flags"), d.get("flags"), path, out)
        if not c.get("mutating") and d.get("mutating"):
            out.append(("warning", path, "became mutating"))
        added = set(d.get("requires", [])) - set(c.get("requires", []))
        if added:
            out.append(("warning", path, f"needs new capabilities {sorted(added)} (sandbox configs may need updating)"))
        diff_output(c.get("output"), d.get("output"), f"{path} output", out)
    for path in nc.keys() - oc.keys():
        out.append(("additive", path, "command added"))
    return out


def required_bump_ok(old_v, new_v):
    o, n = semver(old_v), semver(new_v)
    if not o or not n:
        return False
    if o[0] == 0:
        return n[0] > 0 or n[1] > o[1]
    return n[0] > o[0]


def main(argv=None):
    p = argparse.ArgumentParser(description="Classify changes between two CLI schemas")
    p.add_argument("--old", required=True)
    p.add_argument("--new", required=True)
    p.add_argument("--json", action="store_true")
    a = p.parse_args(argv)
    try:
        with open(a.old) as f:
            old = json.load(f)
        with open(a.new) as f:
            new = json.load(f)
    except (OSError, json.JSONDecodeError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1

    changes = diff(old, new)
    breaking = [c for c in changes if c[0] == "breaking"]
    bump_ok = required_bump_ok(old.get("version"), new.get("version"))
    blocked = bool(breaking) and not bump_ok

    if a.json:
        print(json.dumps({
            "old_version": old.get("version"), "new_version": new.get("version"),
            "breaking": len(breaking), "version_bump_ok": bump_ok, "blocked": blocked,
            "changes": [{"level": l, "where": w, "change": c} for l, w, c in changes],
        }, indent=2))
    else:
        order = {"breaking": 0, "warning": 1, "additive": 2}
        for level, where, change in sorted(changes, key=lambda c: order[c[0]]):
            print(f"{level.upper():8}  {where}: {change}")
        if not changes:
            print("no contract changes")
        if blocked:
            print(f"\nerror: {len(breaking)} breaking change(s) but version {old.get('version')} -> "
                  f"{new.get('version')} is not a major bump (minor while 0.x)", file=sys.stderr)
    return 1 if blocked else 0


if __name__ == "__main__":
    sys.exit(main())
