"""Check release manifest names against the approved registry reservations."""

from pathlib import Path
import re
import subprocess
import tempfile
import tomllib
import unittest


# 1 Dec 2026 registry check: crates.io decidr, sitr and sc-agent are ours.
# PyPI sitr and sc-decidr are ours, and sc-agent was free.
# The Python wheel publishes as sc-decidr; nothing publishes sc-agent to PyPI.
# Bring additions to this list to Rand for a naming decision.
# Append-only: never remove or edit an entry; each addition needs Rand's sign-off.
TAKEN_NAMES = (
    ("crates.io", "agent", "another owner"),
    ("PyPI", "decidr", "devanmolsharma/decidr"),
    ("PyPI", "agent", "another owner"),
)


def read_manifest(path):
    with path.open("rb") as manifest:
        return tomllib.load(manifest)


def package_names(root):
    cargo = root / "Cargo.toml"
    manifest = read_manifest(cargo)
    workspace = manifest.get("workspace", {})
    members = {
        path for pattern in workspace.get("members", []) for path in root.glob(pattern)
    }
    excluded = {
        path for pattern in workspace.get("exclude", []) for path in root.glob(pattern)
    }
    cargo_manifests = {path / "Cargo.toml" for path in members - excluded}
    if "package" in manifest:
        cargo_manifests.add(cargo)

    for path in sorted(cargo_manifests):
        package = read_manifest(path)["package"]
        publish = package.get("publish")
        if publish == {"workspace": True}:
            publish = workspace.get("package", {}).get("publish")
        if publish is not False:
            yield "crates.io", package["name"], path.relative_to(root)

    for path in sorted(root.rglob("pyproject.toml")):
        name = read_manifest(path).get("project", {}).get("name")
        if name is not None:
            yield "PyPI", name, path.relative_to(root)


def taken_names(root):
    owners = {(registry, name): holder for registry, name, holder in TAKEN_NAMES}
    collisions = []
    for registry, name, path in package_names(root):
        normalized = (
            re.sub(r"[-_.]+", "-", name).lower() if registry == "PyPI" else name
        )
        holder = owners.get((registry, normalized))
        if holder is not None:
            collisions.append(f"{path}: {registry} name {name!r} is held by {holder}")
    return collisions


class RegistryNamesTest(unittest.TestCase):
    def test_root_default_members_keep_python_out_of_cli_dependencies(self):
        result = subprocess.run(
            ["cargo", "tree", "--locked", "-e", "normal", "--prefix", "none"],
            cwd=Path(__file__).resolve().parents[1],
            capture_output=True,
            text=True,
            check=True,
        )
        packages = {
            line.split(maxsplit=1)[0]
            for line in result.stdout.splitlines()
            if line.strip()
        }
        self.assertIn("decidr", packages)
        self.assertIn("sitr", packages)
        self.assertNotIn("pyo3", packages)

    def test_published_names_are_available_to_the_project(self):
        root = Path(__file__).resolve().parents[1]
        collisions = taken_names(root)
        self.assertEqual(collisions, [], "\n".join(collisions))

    def test_taken_name_is_reported_with_its_manifest(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "Cargo.toml").write_text('[workspace]\nmembers = ["crate"]\n')
            (root / "crate").mkdir()
            cargo = root / "crate/Cargo.toml"
            cargo.write_text('[package]\nname = "agent"\npublish = false\n')
            (root / "pyproject.toml").write_text('[project]\nname = "Decidr"\n')
            pypi_collision = (
                "pyproject.toml: PyPI name 'Decidr' is held by devanmolsharma/decidr"
            )
            self.assertEqual(taken_names(root), [pypi_collision])

            cargo.write_text('[package]\nname = "agent"\n')
            self.assertEqual(
                taken_names(root),
                [
                    "crate/Cargo.toml: crates.io name 'agent' is held by another owner",
                    pypi_collision,
                ],
            )
