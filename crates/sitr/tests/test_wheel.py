"""Checks the installed standalone wheel's syntax-query interface."""

import unittest

import sitr


class SitrWheelTest(unittest.TestCase):
    def test_languages_and_queries(self):
        result = sitr.languages()
        self.assertTrue(result["ok"])
        self.assertIn("python", result["value"])
        self.assertIn("rust", result["value"])
        self.assertTrue(sitr.queries("python")["ok"])

    def test_query_and_run(self):
        source = "def example():\n    pass\n"
        result = sitr.query("python", source, "(function_definition) @function")
        self.assertTrue(result["ok"])
        self.assertFalse(sitr.run("python", "unknown-query", source)["ok"])

    def test_bad_arguments_keep_typed_error(self):
        result = sitr.languages(bad=True)
        self.assertFalse(result["ok"])
        self.assertEqual(result["error"]["id"], "sc_agent_py.invalid_option")


if __name__ == "__main__":
    unittest.main()
