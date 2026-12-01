"""Check the public imports in a fresh interpreter using the installed wheel."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


class WheelImports(unittest.TestCase):
    def test_lazy_submodules_and_public_inventory(self):
        subprocess.run(
            [
                sys.executable,
                "-c",
                """
import sys
from importlib.metadata import version

import sc_agent

assert sc_agent.__version__ == version("sc-agent")
assert "sc_agent.decidr" not in sys.modules
assert "sc_agent.sitr" not in sys.modules
assert "sc_agent.agent" not in sys.modules
assert "sc_agent._native" not in sys.modules

from sc_agent.sitr import languages, queries, query, run
assert all(callable(item) for item in (languages, queries, query, run))
assert "sc_agent.decidr" not in sys.modules

import sc_agent.agent
from sc_agent import _native, decidr
assert sc_agent.agent.__name__ == "sc_agent.agent"
assert _native.agent.__name__ == "agent"
from sc_agent.decidr import (
    Bounds, BoxAnswer, CategoryInfo, ChoiceAnswer, Database, Logger, MessageRow,
    NoulAnswer, Reader, ResponseRow, Run, RunEntryRecord, RunEntryRow, RunRecord,
    RunRow, ScoreAnswer, SessionRecord, TYPESAFE, categories, database, digest,
    doctor, flush, log, logger, models, provider_keys, reader, request_digest,
    typed_answer, validate_answers,
)
assert "sc_agent.decidr" in sys.modules
assert set(decidr.__all__) == {
    "Bounds", "BoxAnswer", "CategoryInfo", "ChoiceAnswer", "Database", "Logger",
    "MessageRow", "NoulAnswer", "Reader", "ResponseRow", "Run", "RunEntryRecord",
    "RunEntryRow", "RunRecord", "RunRow", "ScoreAnswer", "SessionRecord", "TYPESAFE",
    "categories", "database", "digest", "doctor", "flush", "log", "logger", "models",
    "provider_keys", "reader", "request_digest", "typed_answer", "validate_answers",
}
""",
            ],
            check=True,
        )


    def test_decidr_handle_is_used_by_sitr(self):
        from sc_agent import _native, decidr, sitr

        with tempfile.TemporaryDirectory() as root, patch.dict(
            os.environ, {"SHARED_LOG_ROOT": root},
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
            actions = {json.loads(line)["action"] for line in path.read_text().splitlines()}
            self.assertEqual(actions, {"test.shared", "sitr.languages"})


if __name__ == "__main__":
    unittest.main()
