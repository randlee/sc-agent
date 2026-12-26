"""Keep checked-in CLI metadata synchronized with the Cargo workspace release."""

from pathlib import Path
import re
import importlib.metadata
import subprocess
import sys
import tempfile
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[2]


class VersionSync(unittest.TestCase):
    def test_checked_in_cli_versions_match_workspace(self):
        version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"][
            "package"
        ]["version"]
        agent_package = tomllib.loads(
            (ROOT / "crates/sc-agent/Cargo.toml").read_text()
        )["package"]
        self.assertEqual(agent_package["version"], {"workspace": True})
        checks = {
            "Cargo.toml": [r'sc-treesitter\s*=.*?version\s*=\s*"([^"]+)"'],
            # The release kit (sync-python-version) rewrites a literal
            # [project].version, so the wheel version stays a literal, not dynamic.
            "crates/sc-agent-py/pyproject.toml": [r'^version\s*=\s*"([^"]+)"'],
            "fixtures/cli/decidr-cli-model.json": [r'"version"\s*:\s*"([^"]+)"'],
            "fixtures/cli/sitr-cli-model.json": [r'"version"\s*:\s*"([^"]+)"'],
            "site/cli/decidr/index.html": [
                r"Version ([0-9][^< ]*)",
                r'"version":"([^"]+)"',
            ],
            "site/cli/sitr/index.html": [
                r"Version ([0-9][^< ]*)",
                r'"version":"([^"]+)"',
            ],
        }
        mismatches = []
        for relative, patterns in checks.items():
            path = ROOT / relative
            for pattern in patterns:
                matches = [
                    (number, match.group(1))
                    for number, line in enumerate(path.read_text().splitlines(), 1)
                    if (match := re.search(pattern, line))
                ]
                self.assertTrue(
                    matches, f"{relative}: no version field matched {pattern}"
                )
                mismatches.extend(
                    f"{relative}:{number}: {actual!r} != workspace {version!r}"
                    for number, actual in matches
                    if actual != version
                )
        self.assertFalse(
            mismatches, "Version literals are out of sync:\n" + "\n".join(mismatches)
        )

    def test_installed_wheel_license_summary_and_version_rewrite(self):
        # The gate installs the wheel it just built before running this suite.
        distribution = importlib.metadata.distribution("sc-decidr")
        metadata = distribution.metadata
        source = (ROOT / "crates/sc-agent-py/pyproject.toml").read_text()
        project = tomllib.loads(source)["project"]
        self.assertEqual(metadata["License-Expression"], "MIT")
        self.assertIn("LICENSE", metadata.get_all("License-File", []))
        self.assertTrue(metadata["Summary"])
        self.assertEqual(metadata["Summary"], project["description"])
        self.assertEqual(
            distribution.read_text("licenses/LICENSE"), (ROOT / "LICENSE").read_text()
        )
        with tempfile.TemporaryDirectory() as temporary:
            pyproject = Path(temporary) / "pyproject.toml"
            pyproject.write_text(
                source.replace(
                    f'version = "{project["version"]}"', 'version = "0.0.0"', 1
                )
            )
            rewritten = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / ".github/scripts/release_artifacts.py"),
                    "sync-python-version",
                    "--workspace-toml",
                    str(ROOT / "Cargo.toml"),
                    "--pyproject",
                    str(pyproject),
                ],
                text=True,
                capture_output=True,
                timeout=20,
            )
            self.assertEqual(
                rewritten.returncode, 0, rewritten.stdout + rewritten.stderr
            )
            self.assertEqual(pyproject.read_text(), source)
