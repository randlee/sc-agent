"""Exercise the public imports from the installed standalone SITR wheel."""

import os
import tempfile
import unittest
from importlib import resources
from unittest.mock import patch

from sitr import Logger, languages, queries, query, run


class StandaloneSitrWheel(unittest.TestCase):
    def test_public_bindings_run_from_the_installed_wheel(self):
        self.assertEqual(Logger.__module__, "sitr")
        self.assertTrue(resources.files("sitr").joinpath("_sitr.pyi").is_file())
        self.assertTrue(resources.files("sitr").joinpath("py.typed").is_file())
        with tempfile.TemporaryDirectory() as log_root:
            with patch.dict(os.environ, {"SITR_LOG_ROOT": log_root}):
                results = (
                    languages(),
                    queries("python"),
                    query("python", "x = 1", "(identifier) @name"),
                    run("python", "absent", "x = 1"),
                )
        for result in results[:3]:
            self.assertTrue(result["ok"], result)
        self.assertFalse(results[3]["ok"], results[3])
        self.assertEqual(results[3]["error"]["id"], "treesitter.unknown_query")
