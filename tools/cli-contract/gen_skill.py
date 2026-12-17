#!/usr/bin/env python3
"""Generate an agent skill (SKILL.md) for a CLI from its `schema` output.

The skill = a hand-written header (when to use, preflight, invariants) + a
generated command index and exit-code table. Run it in CI after every build so
the skill never drifts from the binary.

Usage:
  mycli schema > contract/schema.json
  python3 gen_skill.py --schema contract/schema.json --header skill-header.md \
      --out skills/mycli/SKILL.md [--out src/mycli/SKILL.md]
  python3 gen_skill.py ... --check   # exit 1 if any --out file is stale

Exit codes: 0 ok, 1 stale (--check) or invalid input, 2 usage error.
Stdlib only.

Vendored from the cli-design skill's gen_skill.py and adapted for `ac`:
  - the header's `name` may differ from the CLI name; the CLI name in the
    generated text comes from the schema;
  - a mutating command is tagged as changing ActiveCollab or local files
    (`ac` has no `--dry-run`);
  - every flag is listed on its own line with its description, a `<value>`
    placeholder when it takes one, and its default;
  - an empty `global_flags` list prints no "Global flags" section;
  - the description is written as the header has it, so a reader that takes the
    raw `description:` line (the MCP skill resource) sees the same text.
"""
import argparse
import json
import re
import sys
from pathlib import Path

MAX_LINES = 500  # agentskills.io guidance: keep SKILL.md under ~500 lines


def split_frontmatter(text):
    m = re.match(r"^---\n(.*?)\n---\n?(.*)$", text, re.S)
    if not m:
        raise ValueError("header must start with YAML frontmatter (--- name/description ---)")
    fields = {}
    for line in m.group(1).splitlines():
        if ":" in line and not line.startswith(" "):
            key, _, value = line.partition(":")
            fields[key.strip()] = value.strip().strip('"')
    return fields, m.group(2).strip()


def flag_line(f):
    """One flag as `-s/--name <value>` plus its required, default and env notes, then its description."""
    label = f"--{f['name']}"
    if f.get("short"):
        label = f"-{f['short']}/{label}"
    if f.get("takes_value"):
        label += " <value>"
    notes = []
    if f.get("required"):
        notes.append("required")
    if f.get("default") is not None:
        notes.append(f"default {f['default']}")
    if f.get("env"):
        notes.append(f"env {f['env']}")
    note = f" ({', '.join(notes)})" if notes else ""
    return f"`{label}`{note} — {f.get('description', '')}"


def yaml_scalar(text):
    """The text as a one-line YAML scalar: plain unless a plain scalar would not parse."""
    needs_quotes = (
        ": " in text
        or " #" in text
        or text.endswith(":")
        or text[0] in "\"'`[]{}&*!|>%@#,?-"
    )
    return json.dumps(text, ensure_ascii=False) if needs_quotes else text


def render(schema, header_fields, header_body):
    name = schema["name"]
    skill_name = header_fields.get("name")
    if not skill_name:
        raise ValueError("header name is required")
    desc = header_fields.get("description", "")
    if not desc or len(desc) > 1024:
        raise ValueError("header description is required and must be <= 1024 characters")

    lines = [
        "---",
        f"name: {skill_name}",
        f"description: {yaml_scalar(desc)}",
        "metadata:",
        f'  cli-version: "{schema["version"]}"',
        f'  schema-version: "{schema["schema_version"]}"',
        '  generated-by: "gen_skill.py (do not edit; edit the header and regenerate)"',
        "---",
        "",
        header_body,
        "",
        "## Commands",
        "",
        f"Generated from `{name} schema` (v{schema['version']}). "
        f"Run `{name} <command> --help` for every flag and more examples.",
        "",
    ]
    for c in schema["commands"]:
        tags = []
        if c.get("mutating"):
            tags.append("mutating: changes ActiveCollab or local files")
        if c.get("requires"):
            tags.append("needs " + ", ".join(c["requires"]))
        args = " ".join(f"<{a['name']}>" if a.get("required") else f"[{a['name']}]" for a in c.get("args", []))
        head = f"- `{name} {c['path']}{(' ' + args) if args else ''}` — {c.get('summary', '')}"
        lines.append(head + (f" _({'; '.join(tags)})_" if tags else ""))
        lines += [f"  - {flag_line(f)}" for f in c.get("flags", [])]
        if c.get("examples"):
            lines.append(f"  - e.g. `{c['examples'][0]}`")
    if schema.get("global_flags"):
        lines += ["", "## Global flags", ""]
        lines += [f"- {flag_line(f)}" for f in schema["global_flags"]]
    lines += ["", "## Exit codes", "", "| Code | Meaning |", "|---|---|"]
    for code, meaning in sorted(schema.get("exit_codes", {}).items(), key=lambda kv: int(kv[0])):
        lines.append(f"| {code} | {meaning} |")
    lines.append("")
    return "\n".join(lines)


def main(argv=None):
    p = argparse.ArgumentParser(description="Generate SKILL.md from a CLI schema")
    p.add_argument("--schema", required=True, help="path to `mycli schema` JSON ('-' for stdin)")
    p.add_argument("--header", required=True, help="hand-written header with frontmatter")
    p.add_argument("--out", action="append", required=True, help="output path (repeatable)")
    p.add_argument("--check", action="store_true", help="don't write; exit 1 if any output is stale")
    a = p.parse_args(argv)

    try:
        raw = sys.stdin.read() if a.schema == "-" else Path(a.schema).read_text()
        schema = json.loads(raw)
        fields, body = split_frontmatter(Path(a.header).read_text())
        text = render(schema, fields, body)
    except (OSError, ValueError, KeyError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1

    n = text.count("\n")
    if n > MAX_LINES:
        print(f"warning: SKILL.md has {n} lines (> {MAX_LINES}); move detail to references/", file=sys.stderr)

    stale = []
    for out in a.out:
        path = Path(out)
        current = path.read_text() if path.exists() else None
        if current == text:
            continue
        if a.check:
            stale.append(out)
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
            print(f"wrote {out}", file=sys.stderr)
    if stale:
        print("error: stale skill files (run gen_skill.py without --check and commit): " + ", ".join(stale), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
