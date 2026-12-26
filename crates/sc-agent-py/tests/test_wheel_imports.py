"""Check the public imports in a fresh interpreter using the installed wheel."""

import ast
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


class WheelImports(unittest.TestCase):
    def setUp(self):
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        environment = patch.dict(os.environ, {"SC_AGENT_HOME": home.name})
        environment.start()
        self.addCleanup(environment.stop)

    def test_stub_reexports_request_and_envelope(self):
        from importlib.resources import files

        stub = files("sc_agent").joinpath("__init__.pyi").read_text()
        tree = ast.parse(stub)
        aliases = {
            (alias.name, alias.asname)
            for node in tree.body
            if isinstance(node, ast.ImportFrom)
            and node.level == 1
            and node.module == "_native"
            for alias in node.names
        }
        self.assertTrue({("Envelope", "Envelope"), ("Request", "Request")} <= aliases)

    def test_installed_user_docs_and_help(self):
        from importlib.resources import files

        docs = files("sc_agent").joinpath("docs")
        expected = {
            "README.md",
            "decision-models.md",
            "llms.md",
            "local-llm.md",
            "models-and-timeouts.md",
            "cache.md",
            "proxy.md",
        }
        self.assertEqual({path.name for path in docs.iterdir()}, expected)
        completed = subprocess.run(
            [sys.executable, "-m", "sc_agent", "help"],
            check=True,
            capture_output=True,
            text=True,
            timeout=10,
        )
        self.assertIn(
            f"Installed user docs: {docs.joinpath('README.md')}", completed.stdout
        )

    def test_root_calls_and_public_inventory(self):
        subprocess.run(
            [
                sys.executable,
                "-c",
                """
import sys
from importlib.metadata import version

import sc_agent

assert sc_agent.__version__ == version("sc-decidr")
assert set(sc_agent.__all__) == {
    "Cancel", "decidr", "digest", "flush", "log", "logger", "send", "send_batch", "sitr",
}
for name in ("Cancel", "digest", "flush", "log", "logger", "send", "send_batch"):
    assert getattr(sc_agent, name) is getattr(sc_agent._native, name), name
assert "sc_agent.agent" not in sys.modules

from sc_agent.sitr import languages, queries, query, run
assert all(callable(item) for item in (languages, queries, query, run))

from sc_agent import _native, decidr
assert not hasattr(sc_agent, "agent")
assert not hasattr(_native, "agent")
from sc_agent.decidr import (
    Bounds, BoxAnswer, CategoryInfo, ChoiceAnswer, Database, Logger, MessageRow,
    NoulAnswer, Reader, ResponseRow, Run, RunEntryRecord, RunEntryRow, RunRecord,
    RunRow, ScoreAnswer, SessionRecord, TYPESAFE, categories, database, digest,
    flush, log, logger, provider_keys, reader,
    check_answers, typed_answer,
)
assert set(decidr.__all__) == {
    "Bounds", "BoxAnswer", "CategoryInfo", "ChoiceAnswer", "Database", "Logger",
    "MessageRow", "NoulAnswer", "Reader", "ResponseRow", "Run", "RunEntryRecord",
    "RunEntryRow", "RunRecord", "RunRow", "ScoreAnswer", "SessionRecord", "TYPESAFE",
    "categories", "database", "digest", "flush", "log", "logger",
    "provider_keys", "reader", "check_answers", "typed_answer",
}
""",
            ],
            check=True,
            timeout=20,
        )

    def test_decidr_handle_is_used_by_sitr(self):
        from sc_agent import _native, decidr, sitr

        with (
            tempfile.TemporaryDirectory() as root,
            patch.dict(
                os.environ,
                {"SHARED_LOG_ROOT": root},
            ),
        ):
            opened = decidr.logger("shared")
            self.assertTrue(opened["ok"], opened)
            handle = opened["value"]
            self.assertIs(type(handle), decidr.Logger)
            self.assertIs(decidr.Logger, _native.Logger)
            self.assertIs(decidr.Logger, _native.decidr.Logger)
            logged = decidr.log(handle, {"action": "test.shared"})
            self.assertTrue(logged["ok"], logged)
            queried = sitr.languages(general_log=handle)
            self.assertTrue(queried["ok"], queried)
            flushed = decidr.flush(handle)
            self.assertTrue(flushed["ok"], flushed)
            path = Path(root) / "logs/shared.log.jsonl"
            actions = {
                json.loads(line)["action"] for line in path.read_text().splitlines()
            }
            self.assertEqual(actions, {"test.shared", "sitr.languages"})


if __name__ == "__main__":
    unittest.main()
