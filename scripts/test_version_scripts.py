#!/usr/bin/env python3
"""Unit tests for OpenQB scripts (bump_version.py, check_version.py, check_markdown.py, check_docs.py)."""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bump_version
import check_docs
import check_markdown
import check_version


def make_fixture_repo(td: Path, version: str = "0.1.0") -> None:
    (td / "crates" / "foo").mkdir(parents=True)
    (td / "docs").mkdir(parents=True)
    (td / "packaging" / "macos").mkdir(parents=True)
    (td / "Cargo.toml").write_text(
        f"""[workspace]
members = ["crates/foo"]

[workspace.package]
version = "{version}"
edition = "2024"
""",
        encoding="utf-8",
    )
    (td / "crates" / "foo" / "Cargo.toml").write_text(
        """[package]
name = "foo"
version.workspace = true
edition.workspace = true
""",
        encoding="utf-8",
    )
    (td / "crates" / "foo" / "lib.rs").write_text(
        'pub const ENV: &str = "OPENQC_BIN"; pub const FLG: &str = "--version";\n',
        encoding="utf-8",
    )
    (td / "Cargo.lock").write_text(
        f"""[[package]]
name = "foo"
version = "{version}"
""",
        encoding="utf-8",
    )
    (td / "CHANGELOG.md").write_text(
        f"""# Changelog

## [{version}] - 2026-12-22

### Changed

- Initial entry.
""",
        encoding="utf-8",
    )
    (td / "README.md").write_text(
        f"# Test\n\nVersion: <!-- version -->{version}<!-- /version -->\n",
        encoding="utf-8",
    )
    (td / "docs" / "ENVIRONMENT_VARIABLES.md").write_text(
        "# Environment Variables\n\n- `OPENQC_BIN`\n- `--version`\n",
        encoding="utf-8",
    )
    (td / "packaging" / "macos" / "Info.plist").write_text(
        f"<dict><key>CFBundleVersion</key><string>{version}</string></dict>\n",
        encoding="utf-8",
    )


class TestOpenqbScripts(unittest.TestCase):
    def test_check_passes_on_consistent_repo(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_fixture_repo(root, "0.1.0")
            self.assertEqual(check_version.check_repo(root), [])
            self.assertEqual(check_docs.check_docs(root), [])

    def test_bump_dry_run_is_idempotent(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_fixture_repo(root, "0.1.0")
            before = (root / "Cargo.toml").read_text(encoding="utf-8")
            rc = bump_version.main(
                ["--root", str(root), "--note", "Test bump", "--dry-run", "--skip-cargo-lock"]
            )
            self.assertEqual(rc, 0)
            self.assertEqual((root / "Cargo.toml").read_text(encoding="utf-8"), before)

    def test_bump_updates_all_files_and_check_detects_lock_mismatch(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_fixture_repo(root, "0.1.0")
            rc = bump_version.main(
                [
                    "--root",
                    str(root),
                    "--note",
                    "Added feature",
                    "--section",
                    "Added",
                    "--date",
                    "2026-12-23",
                    "--skip-cargo-lock",
                ]
            )
            self.assertEqual(rc, 0)
            self.assertIn('version = "0.1.1"', (root / "Cargo.toml").read_text(encoding="utf-8"))
            self.assertIn("## [0.1.1] - 2026-12-23", (root / "CHANGELOG.md").read_text(encoding="utf-8"))
            self.assertIn("<!-- version -->0.1.1<!-- /version -->", (root / "README.md").read_text(encoding="utf-8"))
            errs = check_version.check_repo(root)
            self.assertTrue(any("Cargo.lock foo" in e for e in errs))
            (root / "Cargo.lock").write_text(
                '[[package]]\nname = "foo"\nversion = "0.1.1"\n', encoding="utf-8"
            )
            self.assertEqual(check_version.check_repo(root), [])

    def test_markdown_checks_list_and_table_blank_lines(self) -> None:
        bad = "# Title\n\nIntro:\n- item 1\n"
        self.assertTrue(any("missing blank line before list" in i for i in check_markdown.check_markdown_text(bad, "x.md")))
        good = "# Title\n\nIntro:\n\n- item 1\n"
        self.assertEqual(check_markdown.check_markdown_text(good, "x.md"), [])


if __name__ == "__main__":
    unittest.main()
