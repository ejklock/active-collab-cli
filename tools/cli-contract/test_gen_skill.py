"""Tests for gen_skill.py against a small inline schema and header.

Run: python3 -I -m unittest discover -s tools/cli-contract -p 'test_gen_skill.py' -v
"""
import contextlib
import copy
import io
import json
import tempfile
import unittest
from pathlib import Path

import gen_skill

HEADER = """---
name: active-collab
description: Read tasks from the tracker.
---

# Using the tool

Hand-written prose.
"""

SCHEMA = {
    "name": "ac",
    "version": "1.2.3",
    "schema_version": 1,
    "global_flags": [],
    "exit_codes": {"10": "TEN", "2": "INVALID_USAGE", "0": "SUCCESS"},
    "commands": [
        {
            "path": "get",
            "summary": "Fetch one task",
            "mutating": False,
            "requires": ["network"],
            "args": [{"name": "ref", "required": True, "description": "Task reference"}],
            "flags": [
                {"name": "json", "short": None, "required": False, "env": None, "takes_value": False, "default": None, "description": "Print JSON"},
            ],
            "examples": ["ac get 1/2 --json", "ac get 1/2"],
        },
        {
            "path": "comment",
            "summary": "Post a comment",
            "mutating": True,
            "requires": ["network", "fs"],
            "args": [{"name": "task_ref", "required": False, "description": "Task reference"}],
            "flags": [
                {"name": "message", "short": "m", "required": True, "env": None, "takes_value": True, "default": None, "description": "Comment body"},
                {"name": "instance", "short": None, "required": False, "env": "AC_INSTANCE", "takes_value": True, "default": None, "description": "Pick an instance"},
                {"name": "format", "short": None, "required": False, "env": None, "takes_value": True, "default": "xlsx", "description": "Output file format"},
            ],
            "examples": ["ac comment 1/2 -m hi"],
        },
    ],
}


class GenSkillCase(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.dir = Path(scratch.name)

    def run_main(self, schema=SCHEMA, header=HEADER, extra=(), out_name="SKILL.md"):
        schema_path = self.dir / "schema.json"
        header_path = self.dir / "header.md"
        schema_path.write_text(json.dumps(schema))
        header_path.write_text(header)
        out = self.dir / out_name
        argv = ["--schema", str(schema_path), "--header", str(header_path), "--out", str(out), *extra]
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            code = gen_skill.main(argv)
        return code, err.getvalue(), out

    def generate(self, schema=SCHEMA, header=HEADER):
        code, err, out = self.run_main(schema, header)
        self.assertEqual(code, 0, err)
        return out.read_text()


class RenderTest(GenSkillCase):
    def test_header_name_may_differ_from_the_cli_name(self):
        text = self.generate()
        self.assertIn("name: active-collab\n", text)
        self.assertIn("- `ac get <ref>`", text)
        self.assertIn("Hand-written prose.", text)

    def test_description_is_kept_as_the_header_wrote_it(self):
        text = self.generate()
        self.assertIn("description: Read tasks from the tracker.\n", text)

    def test_description_needing_quotes_is_quoted(self):
        header = HEADER.replace("Read tasks from the tracker.", "Use when: a task is needed")
        text = self.generate(header=header)
        self.assertIn('description: "Use when: a task is needed"\n', text)

    def test_header_without_a_description_is_refused(self):
        header = "---\nname: active-collab\n---\n\nBody\n"
        code, err, out = self.run_main(header=header)
        self.assertEqual(code, 1)
        self.assertIn("description", err)
        self.assertFalse(out.exists())

    def test_header_description_over_1024_characters_is_refused(self):
        header = HEADER.replace("Read tasks from the tracker.", "x" * 1025)
        code, err, out = self.run_main(header=header)
        self.assertEqual(code, 1)
        self.assertIn("1024", err)
        self.assertFalse(out.exists())

    def test_header_without_frontmatter_is_refused(self):
        code, err, _ = self.run_main(header="# No frontmatter\n")
        self.assertEqual(code, 1)
        self.assertIn("frontmatter", err)

    def test_mutating_command_is_tagged_without_a_dry_run_hint(self):
        text = self.generate()
        comment = next(line for line in text.splitlines() if line.startswith("- `ac comment"))
        self.assertIn("mutating: changes ActiveCollab or local files", comment)
        self.assertNotIn("dry-run", text)
        get = next(line for line in text.splitlines() if line.startswith("- `ac get"))
        self.assertNotIn("mutating", get)
        self.assertIn("needs network", get)

    def test_each_flag_line_carries_its_description_short_and_required(self):
        lines = self.generate().splitlines()
        self.assertIn("  - `--json` — Print JSON", lines)
        self.assertIn("  - `-m/--message <value>` (required) — Comment body", lines)
        self.assertIn("  - `--instance <value>` (env AC_INSTANCE) — Pick an instance", lines)

    def test_valued_flag_shows_a_placeholder_and_its_default_and_a_switch_shows_neither(self):
        lines = self.generate().splitlines()
        self.assertIn("  - `--format <value>` (default xlsx) — Output file format", lines)
        self.assertIn("  - `--json` — Print JSON", lines)

    def test_flag_lines_sit_under_their_own_command(self):
        lines = self.generate().splitlines()
        comment = next(i for i, line in enumerate(lines) if line.startswith("- `ac comment"))
        self.assertTrue(lines[comment + 1].startswith("  - `-m/--message "))
        self.assertTrue(lines[comment + 2].startswith("  - `--instance "))
        self.assertTrue(lines[comment + 3].startswith("  - `--format "))
        self.assertEqual(lines[comment + 4], "  - e.g. `ac comment 1/2 -m hi`")

    def test_only_the_first_example_is_listed(self):
        text = self.generate()
        self.assertIn("e.g. `ac get 1/2 --json`", text)
        self.assertNotIn("`ac get 1/2`\n", text)

    def test_required_positional_is_angle_and_optional_is_square(self):
        text = self.generate()
        self.assertIn("- `ac get <ref>` — Fetch one task", text)
        self.assertIn("- `ac comment [task_ref]` — Post a comment", text)

    def test_empty_global_flags_print_no_global_flags_section(self):
        self.assertNotIn("## Global flags", self.generate())

    def test_global_flags_are_listed_with_their_description(self):
        schema = copy.deepcopy(SCHEMA)
        schema["global_flags"] = [
            {"name": "verbose", "short": "v", "required": False, "env": None, "description": "Chatty output"}
        ]
        text = self.generate(schema=schema)
        self.assertIn("## Global flags", text)
        self.assertIn("- `-v/--verbose` — Chatty output", text)

    def test_exit_codes_are_listed_in_numeric_order(self):
        text = self.generate()
        rows = [line for line in text.splitlines() if line.startswith("| ") and line[2].isdigit()]
        self.assertEqual(rows, ["| 0 | SUCCESS |", "| 2 | INVALID_USAGE |", "| 10 | TEN |"])

    def test_generated_index_follows_the_header_under_one_commands_heading(self):
        text = self.generate()
        self.assertEqual(text.count("\n## Commands\n"), 1)
        self.assertLess(text.index("Hand-written prose."), text.index("## Commands"))
        self.assertTrue(text.endswith("\n"))


class CheckTest(GenSkillCase):
    def test_check_passes_on_a_matching_file(self):
        self.generate()
        code, err, out = self.run_main(extra=["--check"])
        self.assertEqual(code, 0, err)

    def test_check_names_a_stale_file_and_leaves_it_untouched(self):
        out = self.dir / "SKILL.md"
        out.write_text("old\n")
        code, err, _ = self.run_main(extra=["--check"])
        self.assertEqual(code, 1)
        self.assertIn(str(out), err)
        self.assertEqual(out.read_text(), "old\n")

    def test_check_names_a_missing_file_and_does_not_create_it(self):
        code, err, out = self.run_main(extra=["--check"], out_name="missing/SKILL.md")
        self.assertEqual(code, 1)
        self.assertIn(str(out), err)
        self.assertFalse(out.exists())
        self.assertFalse(out.parent.exists())

    def test_check_fails_after_a_flag_description_changes(self):
        self.generate()
        edited = copy.deepcopy(SCHEMA)
        edited["commands"][0]["flags"][0]["description"] = "Print JSON now"
        code, err, out = self.run_main(schema=edited, extra=["--check"])
        self.assertEqual(code, 1)
        self.assertIn("SKILL.md", err)

    def test_generating_writes_every_repeated_output(self):
        schema_path = self.dir / "schema.json"
        header_path = self.dir / "header.md"
        schema_path.write_text(json.dumps(SCHEMA))
        header_path.write_text(HEADER)
        first, second = self.dir / "a" / "SKILL.md", self.dir / "b" / "SKILL.md"
        with contextlib.redirect_stderr(io.StringIO()):
            code = gen_skill.main(
                ["--schema", str(schema_path), "--header", str(header_path), "--out", str(first), "--out", str(second)]
            )
        self.assertEqual(code, 0)
        self.assertEqual(first.read_text(), second.read_text())


if __name__ == "__main__":
    unittest.main()
