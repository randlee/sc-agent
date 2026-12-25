"""Checks the installed standalone wheel's syntax-query interface."""

import unittest

import sitr


class SitrWheelTest(unittest.TestCase):
    def test_languages_and_queries(self):
        result = sitr.languages()
        self.assertTrue(result["ok"])
        self.assertEqual(result["value"], ["c", "csharp", "go", "python", "rust"])
        for language in result["value"]:
            listed = sitr.queries(language)
            self.assertTrue(listed["ok"])
            if language == "go":
                self.assertEqual(listed["value"], [])
            else:
                self.assertTrue(listed["value"])
            for entry in listed["value"]:
                self.assertEqual(
                    set(entry), {"language", "name", "description", "query"}
                )
                self.assertEqual(entry["language"], language)
                for field in ("name", "description", "query"):
                    self.assertTrue(entry[field])

    def test_additional_grammars(self):
        for language, source, query, expected in (
            ("c", "struct Thing { int n; };", "(type_identifier) @name", "Thing"),
            (
                "csharp",
                "struct Thing {}",
                "(struct_declaration name: (_) @name)",
                "Thing",
            ),
            ("go", "package example", "(package_identifier) @name", "example"),
        ):
            with self.subTest(language=language):
                result = sitr.query(language, source, query)
                self.assertTrue(result["ok"], result)
                self.assertEqual(
                    [capture["text"] for capture in result["value"]], [expected]
                )

    def test_query_and_run(self):
        source = "def example():\n    pass\n"
        result = sitr.query("python", source, "(function_definition) @function")
        self.assertTrue(result["ok"])
        self.assertFalse(sitr.run("python", "unknown-query", source)["ok"])

    def test_bad_arguments_keep_typed_error(self):
        result = sitr.languages(bad=True)
        self.assertFalse(result["ok"])
        self.assertEqual(result["error"]["id"], "sitr.invalid_option")


if __name__ == "__main__":
    unittest.main()
