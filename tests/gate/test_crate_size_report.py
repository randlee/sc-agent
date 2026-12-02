import importlib.util
from pathlib import Path
import unittest

path = Path(__file__).resolve().parents[2] / "scripts/gate/crate_size_report.py"
spec = importlib.util.spec_from_file_location("crate_size_report", path)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class CrateSizeReportTests(unittest.TestCase):
    def test_reports_excess_and_unknown_without_a_failure(self):
        rows = module.report(
            [
                {"crate": "small", "prod": 5},
                {"crate": "large", "prod": 11},
                {"crate": "unconfigured", "prod": 900},
            ],
            {"small": 5, "large": 10},
        )
        self.assertEqual(
            rows,
            [
                "OK small: 5/5 production lines",
                "WARNING large: 11 production lines exceeds 10; address after wave or phase",
                "INFO unconfigured: 900 production lines; no limit selected",
            ],
        )


if __name__ == "__main__":
    unittest.main()
