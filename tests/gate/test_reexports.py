import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location(
    "reexports", Path(__file__).resolve().parents[2] / "scripts/gate/reexports.py"
)
reexports = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reexports)
CRATES = {"sc_agent_types", "serde", "std"}


def found(text):
    return list(reexports.reexports(text, CRATES))


class ReexportRule(unittest.TestCase):
    def test_own_module_reexport_passes(self):
        self.assertEqual(
            found(
                "mod schema;\npub use schema::Table;\npub use crate::x::Y;\npub use self::z::W;\n"
            ),
            [],
        )

    def test_other_crate_reexport_fails(self):
        self.assertEqual(
            found("pub use sc_agent_types::Error;\n"), [(1, "sc_agent_types")]
        )

    def test_restricted_and_absolute_paths_fail(self):
        self.assertEqual(
            found("pub(crate) use serde::Serialize;\npub use ::std::fmt;\n"),
            [(1, "serde"), (2, "std")],
        )

    def test_private_use_passes(self):
        self.assertEqual(found("use sc_agent_types::Error;\n"), [])


if __name__ == "__main__":
    unittest.main()
