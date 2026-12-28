"""Contract cases pinned from both consumers before moving their verdict code."""

import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import patch

from sc_agent import _native, judging


class JudgingVerdicts(unittest.TestCase):
    def setUp(self):
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        environment = patch.dict("os.environ", {"SC_AGENT_HOME": home.name})
        environment.start()
        self.addCleanup(environment.stop)

    def test_verdicts_match_both_released_consumers(self):
        cases = (
            ("directive", "no", "yes", "no", "yes", "not_applicable"),
            ("directive", "yes", "yes", "yes", "yes", "contradicted"),
            ("directive", "unclear", "yes", "no", "yes", "underspecified"),
            ("directive", "yes", "no", "no", "yes", "not_addressed"),
            ("directive", "yes", "yes", "no", "no", "asserted_only"),
            ("directive", "yes", "yes", "no", "yes", "satisfied"),
            ("prohibition", "no", "yes", "no", "yes", "not_applicable"),
            ("prohibition", "yes", "yes", "yes", "yes", "contradicted"),
            ("prohibition", "yes", "yes", "unclear", "yes", "underspecified"),
            ("prohibition", "yes", "yes", "no", "no", "asserted_only"),
            ("prohibition", "yes", "yes", "no", "yes", "satisfied"),
        )
        roles = {
            name: name for name in ("relevance", "compliance", "conflict", "evidence")
        }
        for kind, relevance, compliance, conflict, evidence, expected in cases:
            answers = {
                name: SimpleNamespace(choice=choice, confidence=0.8)
                for name, choice in zip(
                    roles, (relevance, compliance, conflict, evidence)
                )
            }
            with self.subTest(kind=kind, expected=expected):
                self.assertEqual(
                    judging.decide(answers, roles, 0.7, kind), (expected, 0.8)
                )

    def test_threshold_boundaries_and_unclear_answers_match_both_apps(self):
        roles = {
            name: name for name in ("relevance", "compliance", "conflict", "evidence")
        }
        expected = {
            "relevance": (("underspecified", 0.6), ("asserted_only", 0.7)),
            "compliance": (("underspecified", 0.6), ("asserted_only", 0.7)),
            "conflict": (("underspecified", 0.6), ("asserted_only", 0.7)),
            "evidence": (("satisfied", 0.8), ("asserted_only", 0.8)),
        }
        for role, pair in expected.items():
            for confidence, wanted in zip((0.6, 0.7), pair):
                answers = {
                    name: SimpleNamespace(choice=choice, confidence=0.8)
                    for name, choice in zip(roles, ("yes", "yes", "no", "no"))
                }
                answers[role].confidence = confidence
                with self.subTest(role=role, confidence=confidence):
                    self.assertEqual(judging.decide(answers, roles, 0.7), wanted)
        answers = {
            name: SimpleNamespace(choice=choice, confidence=0.8)
            for name, choice in zip(roles, ("yes", "yes", "no", "yes"))
        }
        for role in ("compliance", "conflict"):
            original = answers[role].choice
            answers[role].choice = "unclear"
            self.assertEqual(
                judging.decide(answers, roles, 0.7), ("underspecified", 0.8)
            )
            answers[role].choice = original
        answers["relevance"] = SimpleNamespace(choice="no", confidence=0.0)
        self.assertEqual(judging.decide(answers, roles, 0), ("not_applicable", 0.0))
        answers["relevance"] = SimpleNamespace(choice="yes", confidence=0.8)
        del roles["evidence"]
        self.assertEqual(judging.decide(answers, roles, 0.7), ("satisfied", 0.8))
        answers["compliance"].confidence = 0.0
        self.assertEqual(
            judging.decide(answers, roles, 0.7, "prohibition"), ("satisfied", 0.8)
        )

    def test_answer_choice_uses_wheel_typed_floats(self):
        from sc_agent import decidr

        for answer, expected in (
            ({"type": "noul", "noul": 0.75}, ("yes", 0.5)),
            ({"type": "noul", "noul": 0.25}, ("no", 0.5)),
            (
                {
                    "type": "choice",
                    "choice": "yes",
                    "confidence": 0.75,
                    "probabilities": {"yes": 0.75, "no": 0.25},
                },
                ("yes", 0.75),
            ),
        ):
            typed = decidr.typed_answer(answer)
            self.assertTrue(typed["ok"], typed)
            got = judging.answer_choice(typed["value"])
            self.assertEqual(got, expected)
            self.assertIs(type(got[1]), float)

    def test_noul_and_state_preserve_values(self):
        self.assertEqual(
            judging.answer_choice(SimpleNamespace(noul=0.75)), ("yes", 0.5)
        )
        self.assertEqual(judging.answer_choice(SimpleNamespace(noul=0.25)), ("no", 0.5))
        self.assertEqual(
            judging.build_state(
                {"id": "a", "statement": "s"}, {"id": "i", "text": "t"}
            ),
            {
                "anchor": {"id": "a", "statement": "s", "scope": ""},
                "item": {"id": "i", "title": "", "text": "t"},
            },
        )


# Verbatim CREATE tuples from the two released consumer templates.
JUDGE_CREATE = (
    "CREATE TABLE judge_jev_results (\n  run_id TEXT NOT NULL,\n  seq INTEGER NOT NULL,\n  item_id TEXT NOT NULL,\n  anchor_id TEXT,\n  candidate_id TEXT,\n  repeat INTEGER NOT NULL,\n  questions_id TEXT,\n  questions_sha256 TEXT NOT NULL,\n  attempts INTEGER,\n  path_json TEXT,\n  threshold REAL,\n  verdict TEXT,\n  min_confidence REAL,\n  leaning TEXT,\n  error_json TEXT,\n  detail_json TEXT NOT NULL,\n  PRIMARY KEY (run_id, seq)\n) STRICT",
    "CREATE TABLE judge_jev_result_sessions (\n  run_id TEXT NOT NULL,\n  seq INTEGER NOT NULL,\n  ordinal INTEGER NOT NULL,\n  session_id TEXT NOT NULL,\n  role TEXT NOT NULL,\n  PRIMARY KEY (run_id, seq, ordinal)\n) STRICT",
    "CREATE TABLE judge_jev_runs (\n  run_id TEXT NOT NULL PRIMARY KEY,\n  repo TEXT NOT NULL,\n  project TEXT NOT NULL,\n  status TEXT NOT NULL CHECK (status IN ('complete', 'failed', 'canceled')),\n  summary_json TEXT NOT NULL\n) STRICT",
)
PLAN_CREATE = (
    "CREATE TABLE plan_anchor_runs (\n  run_id TEXT PRIMARY KEY NOT NULL,\n  repo TEXT NOT NULL,\n  project TEXT NOT NULL,\n  status TEXT NOT NULL CHECK (status IN ('complete', 'failed', 'canceled')),\n  summary_json TEXT NOT NULL\n) STRICT",
    "CREATE TABLE plan_anchor_results (\n  run_id TEXT NOT NULL,\n  seq INTEGER NOT NULL,\n  gate TEXT,\n  item_id TEXT NOT NULL,\n  anchor_id TEXT,\n  candidate_id TEXT,\n  repeat INTEGER NOT NULL,\n  questions_sha256 TEXT,\n  question_set_version TEXT,\n  attempts INTEGER,\n  threshold REAL,\n  verdict TEXT,\n  min_confidence REAL,\n  leaning TEXT,\n  error_json TEXT,\n  detail_json TEXT NOT NULL,\n  PRIMARY KEY (run_id, seq)\n) STRICT",
    "CREATE TABLE plan_anchor_result_sessions (\n  run_id TEXT NOT NULL,\n  seq INTEGER NOT NULL,\n  ordinal INTEGER NOT NULL,\n  session_id TEXT NOT NULL,\n  role TEXT NOT NULL CHECK (role IN ('first', 'confirm', 'triage')),\n  PRIMARY KEY (run_id, seq, ordinal)\n) STRICT",
)


class JudgingStore(unittest.TestCase):
    def setUp(self):
        from sc_agent import decidr

        self.home = tempfile.TemporaryDirectory()
        self.addCleanup(self.home.cleanup)
        self.environment = patch.dict("os.environ", {"SC_AGENT_HOME": self.home.name})
        self.environment.start()
        self.addCleanup(self.environment.stop)
        self.api = decidr
        self.db = self.value(decidr.database(tool="plan-anchor"))

    def value(self, envelope):
        self.assertTrue(envelope["ok"], envelope)
        return envelope["value"]

    def execute(self, sql, params=()):
        return self.value(self.db.execute(sql, list(params)))

    def query(self, sql, params=()):
        return self.value(self.db.query(sql, list(params)))

    def core_run(self, run_id, tool="plan-anchor", mode="judge"):
        self.execute(
            "INSERT INTO runs (run_id, tool, mode) VALUES (?, ?, ?)",
            (run_id, tool, mode),
        )

    def old_schema(self, tool, create):
        self.value(self.db.register_schema(tool, "0.1.0", list(create)))

    def old_run(
        self, prefix, run_id, *, finish=True, item="item", detail='{"why":"old"}'
    ):
        self.core_run(run_id, "judge-jev" if prefix == "judge_jev_" else "plan-anchor")
        self.execute(
            f"INSERT INTO {prefix}results (run_id, seq, item_id, repeat, questions_sha256, detail_json) VALUES (?, 0, ?, 1, ?, ?)",
            (run_id, item, "sha", detail),
        )
        self.execute(
            f"INSERT INTO {prefix}result_sessions VALUES (?, 0, 0, ?, ?)",
            (run_id, "shared", "first"),
        )
        if finish:
            self.old_finish(prefix, run_id)

    def old_finish(self, prefix, run_id):
        self.execute(
            f"INSERT INTO {prefix}runs (run_id, repo, project, status, summary_json) VALUES (?, ?, ?, ?, ?)",
            (run_id, "repo", "project", "complete", '{"count":1}'),
        )

    def opened(self, tool="plan-anchor", prefix=None):
        return self.value(judging.open_results(tool=tool, old_prefix=prefix))

    def test_empty_store_and_finished_order_and_filters(self):
        db = self.opened()
        self.assertEqual(self.value(judging.read_runs(db, "plan-anchor")), [])
        for rid, tool in (
            ("same-ms-first", "plan-anchor"),
            ("same-ms-second", "plan-anchor"),
            ("unfinished", "plan-anchor"),
            ("other", "judge-jev"),
        ):
            self.core_run(rid, tool)
        row = {
            "item_id": "item",
            "repeat": 2,
            "detail": {"a": 1},
            "path": ["a"],
            "error": {"id": "bad"},
            "sessions": [("shared", "first"), ("shared", "confirm")],
        }
        identity = {"repo": "repo", "project": "project"}
        self.value(
            judging.insert_run(
                db, "same-ms-second", identity, "complete", {"n": 2}, [row]
            )
        )
        self.value(judging.insert_result(db, "same-ms-first", 0, row))
        self.value(
            judging.insert_run(db, "same-ms-first", identity, "failed", {"n": 1})
        )
        runs = self.value(judging.read_runs(db, "plan-anchor"))
        self.assertEqual(
            [r["run_id"] for r in runs],
            ["same-ms-second", "same-ms-first", "unfinished"],
        )
        self.assertEqual(runs[0]["summary"], {"n": 2})
        self.assertEqual(
            runs[2],
            {
                "run_id": "unfinished",
                "mode": "judge",
                "repo": None,
                "project": None,
                "status": None,
                "summary": None,
                "results": [],
            },
        )
        result = runs[0]["results"][0]
        self.assertEqual(
            result["sessions"],
            [
                {"session_id": "shared", "role": "first"},
                {"session_id": "shared", "role": "confirm"},
            ],
        )
        self.assertEqual(
            (result["path"], result["error"], result["detail"]),
            (["a"], {"id": "bad"}, {"a": 1}),
        )
        self.assertEqual(
            {
                name
                for name in result
                if name not in ("path", "error", "detail", "sessions")
            },
            set(_native.RESULT_COLUMNS) - {"path_json", "error_json", "detail_json"},
        )
        self.assertIsNone(result["anchor_id"])
        self.assertEqual(
            [
                r["run_id"]
                for r in self.value(
                    judging.read_runs(
                        db,
                        "plan-anchor",
                        mode="judge",
                        repos=["repo"],
                        projects=["project"],
                    )
                )
            ],
            ["same-ms-second", "same-ms-first"],
        )
        self.assertEqual(
            [
                r["run_id"]
                for r in self.value(
                    judging.read_runs(db, "plan-anchor", run_id="same-ms-first")
                )
            ],
            ["same-ms-first"],
        )

    def test_copy_both_released_schemas_and_later_completion_is_idempotent(self):
        self.old_schema("judge-jev", JUDGE_CREATE)
        self.old_schema("plan-anchor", PLAN_CREATE)
        self.old_run("judge_jev_", "j1")
        self.old_run("plan_anchor_", "p1", finish=False)
        versions_before = self.query(
            "SELECT owner, schema_version FROM schema_versions ORDER BY owner"
        )
        old_before = {
            table: self.query(f"SELECT * FROM {table} ORDER BY rowid")
            for table in (
                "judge_jev_runs",
                "judge_jev_results",
                "judge_jev_result_sessions",
                "plan_anchor_runs",
                "plan_anchor_results",
                "plan_anchor_result_sessions",
            )
        }
        judge_db = self.opened("judge-jev", "judge_jev_")
        plan_db = self.opened("plan-anchor", "plan_anchor_")
        self.assertEqual(
            self.value(judging.read_runs(judge_db, "judge-jev"))[0]["results"][0][
                "detail"
            ],
            {"why": "old"},
        )
        partial = self.value(judging.read_runs(plan_db, "plan-anchor"))[0]
        self.assertIsNone(partial["status"])
        self.assertEqual(
            partial["results"][0]["sessions"],
            [{"session_id": "shared", "role": "first"}],
        )
        self.assertEqual(
            old_before,
            {
                table: self.query(f"SELECT * FROM {table} ORDER BY rowid")
                for table in old_before
            },
        )
        versions_after = self.query(
            "SELECT owner, schema_version FROM schema_versions WHERE owner <> ? ORDER BY owner",
            ["sc-agent-results"],
        )
        self.assertEqual(versions_after, versions_before)
        again = self.opened("plan-anchor", "plan_anchor_")
        self.assertEqual(self.value(again.query("SELECT total_changes()")), [[0]])
        self.old_finish("plan_anchor_", "p1")
        self.old_run("plan_anchor_", "p2")
        after = self.opened("plan-anchor", "plan_anchor_")
        self.assertEqual(
            [r["run_id"] for r in self.value(judging.read_runs(after, "plan-anchor"))],
            ["p1", "p2"],
        )
        self.assertEqual(
            self.value(after.query("SELECT COUNT(*) FROM result_runs")), [[3]]
        )
        self.assertEqual(self.value(after.query("SELECT COUNT(*) FROM results")), [[3]])
        self.assertEqual(
            self.value(after.query("SELECT COUNT(*) FROM result_sessions")), [[3]]
        )

    def test_copy_preserves_all_columns_and_finish_order(self):
        self.old_schema("judge-jev", JUDGE_CREATE)
        self.old_schema("plan-anchor", PLAN_CREATE)
        self.old_run("judge_jev_", "z-older")
        self.old_run("judge_jev_", "a-newer")
        self.old_run("plan_anchor_", "p-full")
        for prefix, rid in (("judge_jev_", "z-older"), ("plan_anchor_", "p-full")):
            columns = {
                row[0]
                for row in self.query(
                    "SELECT name FROM pragma_table_info(?)", [prefix + "results"]
                )
            }
            values = {
                "anchor_id": "anchor",
                "candidate_id": "candidate",
                "questions_id": "questions",
                "question_set_version": "v1",
                "gate": "dev",
                "attempts": 3,
                "path_json": '["a"]',
                "threshold": 0.75,
                "verdict": "satisfied",
                "min_confidence": 0.8,
                "leaning": "yes",
                "error_json": '{"id":"e"}',
            }
            for name, value in values.items():
                if name in columns:
                    self.execute(
                        f"UPDATE {prefix}results SET {name} = ? WHERE run_id = ?",
                        (value, rid),
                    )
            self.execute(
                f"INSERT INTO {prefix}result_sessions VALUES (?, 0, 1, ?, ?)",
                (rid, "shared", "confirm"),
            )
        self.opened("judge-jev", "judge_jev_")
        self.opened("plan-anchor", "plan_anchor_")
        for prefix in ("judge_jev_", "plan_anchor_"):
            for suffix, target, order in (
                ("runs", "result_runs", "rowid"),
                ("results", "results", "run_id, seq"),
                ("result_sessions", "result_sessions", "run_id, seq, ordinal"),
            ):
                old = prefix + suffix
                names = [
                    row[0]
                    for row in self.query(
                        "SELECT name FROM pragma_table_info(?) ORDER BY cid", [old]
                    )
                ]
                columns = ", ".join(names)
                old_rows = self.query(f"SELECT {columns} FROM {old} ORDER BY {order}")
                ids = [row[0] for row in self.query(f"SELECT run_id FROM {prefix}runs")]
                marks = ", ".join("?" for _ in ids)
                new_order = "insert_seq" if suffix == "runs" else order
                new_rows = self.query(
                    f"SELECT {columns} FROM {target} WHERE run_id IN ({marks}) ORDER BY {new_order}",
                    ids,
                )
                self.assertEqual(new_rows, old_rows, (prefix, suffix))
        self.assertEqual(
            [r["run_id"] for r in self.value(judging.read_runs(self.db, "judge-jev"))],
            ["z-older", "a-newer"],
        )

    def test_two_handles_that_both_saw_missing_rows_copy_once(self):
        self.old_schema("plan-anchor", PLAN_CREATE)
        self.old_run("plan_anchor_", "r1")
        first = self.opened()
        second = self.value(self.api.database(tool="plan-anchor"))

        class Interleaved:
            def __init__(self):
                self.copied = None

            def query(proxy, sql, params=None):
                result = first.query(sql, params or [])
                if sql.startswith("SELECT EXISTS"):
                    proxy.copied = judging._copy_old(
                        second, "plan-anchor", "plan_anchor_"
                    )
                return result

            def execute_batch(proxy, statements):
                return first.execute_batch(statements)

        proxy = Interleaved()
        self.value(judging._copy_old(proxy, "plan-anchor", "plan_anchor_"))
        self.value(proxy.copied)
        for table in ("result_runs", "results", "result_sessions"):
            self.assertEqual(self.query(f"SELECT COUNT(*) FROM {table}"), [[1]])

    def test_unknown_old_column_refuses_copy_without_losing_data(self):
        self.old_schema("plan-anchor", PLAN_CREATE)
        self.old_run("plan_anchor_", "extra")
        self.execute("ALTER TABLE plan_anchor_results ADD COLUMN extension TEXT")
        self.execute("UPDATE plan_anchor_results SET extension = 'keep'")
        result = judging.open_results(tool="plan-anchor", old_prefix="plan_anchor_")
        self.assertFalse(result["ok"], result)
        self.assertEqual(self.query("SELECT COUNT(*) FROM result_runs"), [[0]])
        self.assertEqual(
            self.query("SELECT extension FROM plan_anchor_results"), [["keep"]]
        )

    def test_read_runs_uses_three_queries_for_any_number_of_runs(self):
        db = self.opened()
        for index in range(3):
            self.core_run(f"run-{index}")
            self.value(
                judging.insert_run(
                    db, f"run-{index}", {"repo": "r", "project": "p"}, "complete", {}
                )
            )

        class CountQueries:
            def __init__(proxy):
                proxy.count = 0

            def query(proxy, sql, params):
                proxy.count += 1
                return db.query(sql, params)

        proxy = CountQueries()
        self.assertEqual(len(self.value(judging.read_runs(proxy, "plan-anchor"))), 3)
        self.assertEqual(proxy.count, 3)

    def test_damaged_run_does_not_block_reading_another_run(self):
        db = self.opened()
        for rid in ("good", "bad"):
            self.core_run(rid)
            self.value(
                judging.insert_run(
                    db,
                    rid,
                    {"repo": "r", "project": "p"},
                    "complete",
                    {},
                    [{"item_id": rid, "repeat": 1, "detail": None}],
                )
            )
        self.execute(
            "UPDATE results SET detail_json = ? WHERE run_id = ?", ("{", "bad")
        )
        good = self.value(judging.read_runs(db, "plan-anchor", run_id="good"))
        self.assertEqual(good[0]["results"][0]["detail"], {})
        failure = judging.read_runs(db, "plan-anchor", run_id="bad")
        self.assertEqual(failure["error"]["id"], "log.sqlite_value")
        self.assertIn("bad", failure["error"]["message"])

    def test_insert_transactions_roll_back_results_and_sessions_on_failure(self):
        db = self.opened()
        self.core_run("one")
        failed = judging.insert_result(
            db, "one", 0, {"item_id": "a", "repeat": 1, "sessions": [(None, "first")]}
        )
        self.assertFalse(failed["ok"], failed)
        self.assertEqual(self.query("SELECT COUNT(*) FROM results"), [[0]])
        self.assertEqual(self.query("SELECT COUNT(*) FROM result_sessions"), [[0]])
        failed = judging.insert_run(
            db,
            "one",
            {"repo": "r", "project": "p"},
            "complete",
            {},
            [{"item_id": "a", "repeat": 1}, {"repeat": 1}],
        )
        self.assertFalse(failed["ok"], failed)
        self.assertEqual(self.query("SELECT COUNT(*) FROM result_runs"), [[0]])
        self.assertEqual(self.query("SELECT COUNT(*) FROM results"), [[0]])

    def test_missing_owner_and_corrupt_json_and_transaction_rollback(self):
        db = self.opened("nobody", "not_installed_")
        self.core_run("bad")
        self.value(
            judging.insert_run(
                db,
                "bad",
                {"repo": "r", "project": "p"},
                "complete",
                {},
                [{"item_id": "x", "repeat": 1}],
            )
        )
        self.execute(
            "UPDATE results SET detail_json = ? WHERE run_id = ?", ("{", "bad")
        )
        result = judging.read_runs(db, "plan-anchor")
        self.assertFalse(result["ok"])
        self.assertEqual(result["error"]["id"], "log.sqlite_value")
        self.assertIn("bad", result["error"]["message"])

        broken = tuple(
            sql.replace("item_id TEXT NOT NULL", "item_id TEXT") for sql in PLAN_CREATE
        )
        self.old_schema("old-tool", broken)
        self.core_run("rollback", "old-tool")
        self.execute(
            "INSERT INTO plan_anchor_runs VALUES (?, ?, ?, ?, ?)",
            ("rollback", "r", "p", "complete", "{}"),
        )
        self.execute(
            "INSERT INTO plan_anchor_results (run_id, seq, item_id, repeat, detail_json) VALUES (?, 0, NULL, 1, '{}')",
            ("rollback",),
        )
        failed = judging.open_results(tool="old-tool", old_prefix="plan_anchor_")
        self.assertFalse(failed["ok"], failed)
        self.assertEqual(
            self.query(
                "SELECT COUNT(*) FROM result_runs WHERE run_id = ?", ("rollback",)
            ),
            [[0]],
        )
        self.assertEqual(
            self.query("SELECT COUNT(*) FROM results WHERE run_id = ?", ("rollback",)),
            [[0]],
        )
