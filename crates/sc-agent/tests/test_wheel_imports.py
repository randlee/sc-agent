"""Check the public imports in a fresh interpreter using the installed wheel."""
import subprocess
import sys
import unittest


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
assert "sc_agent._native" not in sys.modules

from sc_agent.sitr import languages, queries, query, run
assert all(callable(item) for item in (languages, queries, query, run))
assert "sc_agent.decidr" not in sys.modules

from sc_agent import decidr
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


if __name__ == "__main__":
    unittest.main()
