import contextlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from types import SimpleNamespace


SCRIPT = Path(__file__).resolve().parents[1] / "crate_size_report.py"
spec = importlib.util.spec_from_file_location("crate_size_report", SCRIPT)
reporter = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reporter)


class CrateSizeReportTest(unittest.TestCase):
    def test_constants_excluded_but_other_files_count(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            src = root / "crates" / "example" / "src"
            src.mkdir(parents=True)
            (root / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/example"]\n')
            (src.parent / "Cargo.toml").write_text('[package]\nname = "example"\nversion = "0.1.0"\n')
            (root / "sc-lint.toml").write_text('[line_counts]\n[tool.sc-agent.crate-size-limits]\nexample = 10\n')
            (src / "constants.rs").write_text('pub const EXAMPLE: u32 = 1;\n')
            (src / "lib.rs").write_text('pub const OTHER: u32 = 2;\n')
            original = reporter.ROOT
            try:
                reporter.ROOT = root
                output = io.StringIO()
                payload = {"ok": True, "data": {
                    "crate_totals": [{"crate": "example", "prod": 2}],
                    "files": [
                        {"crate": "example", "path": "crates/example/src/constants.rs", "prod": 1},
                        {"crate": "example", "path": "crates/example/src/lib.rs", "prod": 1},
                    ],
                }}
                completed = SimpleNamespace(returncode=0, stdout=json.dumps(payload))
                with patch.object(reporter.subprocess, "run", return_value=completed), contextlib.redirect_stdout(output):
                    result = reporter.main()
                self.assertEqual(result, 0)
                self.assertIn('OK example: 1/10 production lines', output.getvalue())
            finally:
                reporter.ROOT = original


if __name__ == "__main__":
    unittest.main()
