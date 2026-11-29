import ast
import contextlib
import importlib.util
import io
import json
import re
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

GATE = Path(__file__).resolve().parents[2] / "scripts/gate"


def load(name):
    spec = importlib.util.spec_from_file_location(name, GATE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


reporter = load("crate_size_report")


def load_mask_rust():
    """rewrite.py runs the gate at import, so take only its mask_rust function."""
    tree = ast.parse((GATE / "rewrite.py").read_text())
    node = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == "mask_rust")
    namespace = {"re": re}
    exec(compile(ast.Module([node], []), "rewrite.py", "exec"), namespace)
    return namespace["mask_rust"]


mask_rust = load_mask_rust()


class CrateSizeReportTests(unittest.TestCase):
    def test_reports_excess_and_unknown_without_a_failure(self):
        rows = reporter.report(
            [{"crate": "small", "prod": 5}, {"crate": "large", "prod": 11},
             {"crate": "unconfigured", "prod": 900}],
            {"small": 5, "large": 10},
        )
        self.assertEqual(rows, [
            "OK small: 5/5 production lines",
            "WARNING large: 11 production lines exceeds 10; address after wave or phase",
            "INFO unconfigured: 900 production lines; no limit selected",
        ])

    def test_constants_excluded_but_other_files_count(self):
        payload = {"ok": True, "data": {
            "crate_totals": [{"crate": "example", "prod": 2}],
            "files": [
                {"crate": "example", "path": "crates/example/src/constants.rs", "prod": 1},
                {"crate": "example", "path": "crates/example/src/lib.rs", "prod": 1},
            ],
        }}
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "sc-lint.toml").write_text('[tool.sc-agent.crate-size-limits]\nexample = 10\n')
            output = io.StringIO()
            completed = SimpleNamespace(returncode=0, stdout=json.dumps(payload))
            with patch.object(reporter, "ROOT", root), \
                    patch.object(reporter.subprocess, "run", return_value=completed) as run, \
                    contextlib.redirect_stdout(output):
                self.assertEqual(reporter.main(), 0)
        self.assertIn("OK example: 1/10 production lines", output.getvalue())
        command = run.call_args.args[0]
        self.assertEqual(command[1:4], [str(root / ".sc-lint" / "bootstrap.py"), "exec", "--config"])


class MaskRustTests(unittest.TestCase):
    def test_escaped_char_literals_do_not_hide_a_function(self):
        for literal in (r"'\x41'", r"'\u{41}'", r"'\u{4_1}'", r"'\u{00_00_41}'", r"'\u{41_}'", r"'\u{000041_______}'", r"'\n'", "'a'"):
            text = "const C: [char; 2] = [" + literal + r",'\"'];" + "\npub fn hidden() {}\nconst S: &str = \"x\";\n"
            self.assertIn("fn hidden", mask_rust(text), literal)


if __name__ == "__main__":
    unittest.main()
