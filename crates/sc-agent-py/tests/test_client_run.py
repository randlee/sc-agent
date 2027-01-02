"""The rendered consumer client on one Run per command, against a loopback server."""

import _thread
import importlib.metadata
import importlib.resources
import importlib.util
import json
import os
import signal
import subprocess
import sys
import tempfile
import threading
import types
import unittest
from contextlib import chdir
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from unittest.mock import Mock, patch

import jsonschema
from sc_agent import decidr

BACKSTOP_SECONDS = 30  # bounds a broken test; no assertion depends on elapsed time
CLIENT = "plan-anchor"
TABLE = "CREATE TABLE plan_anchor_verdicts(run_id TEXT NOT NULL, session_id TEXT, verdict TEXT NOT NULL)"


def request(state):
    question = {"type": "noul", "instructions": "score", "criteria": ["score"]}
    return {"state": state, "questions": {"q": question}}


class Runner:
    """A loopback model server: counts requests; ``hold`` interrupts the client and keeps the reply back."""

    def __init__(self):
        self.received = []
        self.release = threading.Event()
        runner = self

        class Handler(BaseHTTPRequestHandler):
            timeout = BACKSTOP_SECONDS

            def log_message(self, *_args):
                pass

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                runner.received.append(body)
                if body["state"] == "hold":
                    _thread.interrupt_main()
                    runner.release.wait(BACKSTOP_SECONDS)
                    return
                if body["state"] == "unauthorized":
                    status, reply = 401, {"error": "controlled auth refusal"}
                else:
                    answers = {"q": {"type": "noul", "noul": 0.75}}
                    status, reply = 200, {"model": "loopback", "answers": answers}
                encoded = json.dumps(reply).encode()
                self.send_response(status)
                self.send_header("Content-Length", str(len(encoded)))
                self.end_headers()
                self.wfile.write(encoded)

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.thread = threading.Thread(target=self.server.serve_forever)

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *_args):
        self.release.set()
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(BACKSTOP_SECONDS)


def render(root, client, sitr, script_runner=None):
    # A folder of its own: a ``<client>.json`` in the config folder is read as configuration.
    destination = root / "rendered"
    destination.mkdir(exist_ok=True)
    templates = Path(str(importlib.resources.files("sc_agent") / "templates"))
    variables = destination / f"{client}.json"
    inputs = {
        "client_name": client,
        "sitr": sitr,
        "tool_version": "9.9.9",
        "sc_decidr_version": importlib.metadata.version("sc-decidr"),
    }
    if script_runner is not None:
        inputs["script_runner"] = script_runner
    variables.write_text(json.dumps(inputs))
    output = destination / (client.replace("-", "_") + "_client.py")
    subprocess.run(
        ["sc-compose", "render", "--root", str(templates), "--file", "consumer.py.j2"]
        + ["--var-file", str(variables), "--strict", "--output", str(output)],
        check=True,
        env={**os.environ, "SC_COMPOSE_LOG_ROOT": str(destination)},
        timeout=BACKSTOP_SECONDS,
    )
    return output


class ConsumerTemplateRunner(unittest.TestCase):
    def test_settings_command_uses_optional_script_runner(self):
        with tempfile.TemporaryDirectory() as directory:
            for runner, expected in (
                (None, "python3"),
                ("uv run --script", "uv run --script"),
            ):
                with self.subTest(runner=runner):
                    output = render(Path(directory), CLIENT, False, runner)
                    self.assertIn(
                        f'REMOTE_JUDGE_SET = "{expected} scripts/plan_anchor_settings.py '
                        'set allow_remote_judge true|false"',
                        output.read_text().splitlines(),
                    )


class ClientRun(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        home = patch.dict(os.environ, {"SC_AGENT_HOME": str(self.root / "home")})
        home.start()
        self.addCleanup(home.stop)
        self.path = render(self.root, CLIENT, False)
        spec = importlib.util.spec_from_file_location(self.path.stem, self.path)
        self.client = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.client)

        self.consent_asked = []
        self.consent = True
        settings = types.ModuleType("plan_anchor_settings")
        settings.find_repo_root = lambda path: types.SimpleNamespace(
            ok=True, value=path
        )

        def remote_judge_consent(path):
            self.consent_asked.append(path)
            return types.SimpleNamespace(ok=True, value=self.consent)

        settings.remote_judge_consent = remote_judge_consent

        # Both keys are set, so no lookup reaches the OS keychain.
        environment = {
            "PATH": os.environ["PATH"],
            "HOME": str(self.root),
            "SC_AGENT_HOME": str(self.root / "home"),
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CEILING_DIRECTORIES": str(self.root.parent),
            "PLAN_ANCHOR_LOG_ROOT": str(self.root),
            "FAKE_PROVIDER_KEY": "loopback-secret",
            "TYPESAFE_API_KEY": "fake-typesafe-key",
        }
        self.runner = Runner()
        self.runner.__enter__()
        self.addCleanup(self.runner.__exit__)
        host, port = self.runner.server.server_address
        config = {
            "providers": {
                "fake": {
                    "base_url": f"http://{host}:{port}/v1",
                    "wire": "systemone",
                    "key": "FAKE_PROVIDER_KEY",
                    "timeout_secs": BACKSTOP_SECONDS,
                }
            },
            "models": [
                {
                    "short": "loopback",
                    "provider": "fake",
                    "id": "laya:en",
                    "released": "2026-01-01",
                }
            ],
        }
        (self.root / "sc-agent.json").write_text(json.dumps(config))
        for patcher in (
            patch.dict(os.environ, environment, clear=True),
            patch.dict(sys.modules, {"plan_anchor_settings": settings}),
        ):
            patcher.start()
            self.addCleanup(patcher.stop)
        previous = signal.signal(signal.SIGINT, signal.default_int_handler)
        self.addCleanup(signal.signal, signal.SIGINT, previous)
        directory = chdir(self.root)
        directory.__enter__()
        self.addCleanup(directory.__exit__, None, None, None)
        self.addCleanup(self.flush_logger)

    def flush_logger(self):
        if self.client._logger_handle is not None:
            decidr.flush(self.client._logger_handle)

    def value(self, record):
        self.assertTrue(record["ok"], record)
        return record["value"]

    def open_run(self, mode="quality", model="loopback", **options):
        return self.client.open_run(
            mode,
            model=model,
            project="phase-p",
            config_dir=str(self.root),
            repository_root=str(self.root),
            **options,
        )

    def store(self):
        return self.value(self.client.open_store("1", [TABLE]))

    def rows(self, sql, *parameters):
        return self.value(self.store().query(sql, list(parameters)))

    def test_selected_auth_error_cancels_only_when_requested(self):
        failure = {
            "ok": False,
            "error": {"id": "auth", "category": "auth", "message": "refused"},
        }
        run = Mock()
        run.run_id = {"value": "test-run"}
        run.send.return_value = failure
        result = self.client.call_result(run, {}, abort_on=frozenset({"auth"}))
        self.assertEqual(result["error"].code, "AUTH.CREDENTIALS")
        run.cancel.assert_called_once_with()
        run.cancel.reset_mock()
        result = self.client.call_result(run, {})
        self.assertEqual(result["error"].code, "AUTH.CREDENTIALS")
        run.cancel.assert_not_called()

    def test_batch_maps_errors_cancels_and_forwards_callbacks(self):
        auth = {
            "ok": False,
            "error": {"id": "auth", "category": "auth", "message": "refused"},
        }
        other = {
            "ok": False,
            "error": {"id": "other", "category": "other", "message": "other"},
        }
        run = Mock()
        run.run_id = {"value": "test-run"}

        def send_batch(requests, *, on_result, cache):
            self.assertEqual(requests, [{"n": 0}, {"n": 1}])
            on_result(1, auth)
            on_result(0, other)
            return {
                "ok": True,
                "value": [{"index": 0, "result": other}, {"index": 1, "result": auth}],
            }

        run.send_batch.side_effect = send_batch
        seen = []
        result = self.client.call_batch_results(
            run,
            [{"n": 0}, {"n": 1}],
            abort_on=frozenset({"auth"}),
            on_result=seen.append,
        )
        self.assertTrue(result["ok"], result)
        self.assertEqual(
            [(row["position"], row["error"].code) for row in seen],
            [(1, "AUTH.CREDENTIALS"), (0, "DECIDR.ERROR")],
        )
        self.assertEqual(
            [(row["position"], row["error"].code) for row in result["value"]],
            [(0, "DECIDR.ERROR"), (1, "AUTH.CREDENTIALS")],
        )
        run.cancel.assert_called_once_with()

    def test_run_identity_remains_readable_after_close(self):
        run = self.value(self.open_run())
        before = self.value(run.identity)
        self.value(self.client.close_run(run))
        self.assertEqual(self.value(run.identity), before)

    def test_abort_on_auth_refuses_later_sends_on_the_real_run(self):
        run = self.value(self.open_run())
        refused = self.client.call_result(
            run, request("unauthorized"), abort_on=frozenset({"auth"})
        )
        self.assertEqual(refused["error"].code, "AUTH.CREDENTIALS")
        later = self.client.call_result(run, request("later"))
        self.assertEqual(later["error"].code, "CANCELED")
        self.assertEqual(len(self.runner.received), 1)
        self.value(self.client.close_run(run))

    def test_one_run_row_per_command(self):
        run = self.value(self.open_run("quality"))
        run_id = self.value(run.run_id)
        first = self.client.call_result(run, request("one"))
        batch = self.value(
            self.client.call_batch_results(run, [request("two"), request("three")])
        )
        self.value(self.client.close_run(run))
        for record in [first, *batch]:
            self.assertTrue(record["ok"], record)
            self.assertEqual(record["run_id"], run_id)
        self.assertEqual(
            self.rows("SELECT run_id, tool, mode FROM runs"),
            [[run_id, CLIENT, "quality"]],
        )
        self.assertEqual(self.rows("SELECT run_id FROM run_ends"), [[run_id]])
        self.assertEqual(
            self.rows("SELECT entry_seq FROM run_entries ORDER BY entry_seq"),
            [[0], [1], [2]],
        )

    def test_open_run_records_the_repository_root_it_was_given(self):
        other = self.root / "other"
        other.mkdir()
        origin = "https://example.invalid/org/other.git"
        for command in (["init", "--quiet"], ["remote", "add", "origin", origin]):
            subprocess.run(["git", *command], cwd=other, check=True, timeout=20)
        run = self.value(
            self.client.open_run(
                "quality",
                model="loopback",
                project="phase-p",
                config_dir=str(self.root),
                repository_root=str(other),
            )
        )
        self.assertEqual(self.value(run.identity)["repo"], "example.invalid/org/other")
        self.value(self.client.close_run(run))

    def test_a_request_that_is_not_json_is_returned_and_nothing_is_sent(self):
        run = self.value(self.open_run())
        bad = {**request("one"), "state": {"not", "json"}}
        single = self.client.call_result(run, bad)
        batch = self.client.call_batch_results(run, [request("two"), bad])
        self.value(self.client.close_run(run))
        for made in (single, batch):
            self.assertFalse(made["ok"], made)
            self.assertEqual(made["error"].code, "DECIDR.VALIDATION")
            self.assertIn("not JSON serializable", made["error"].message)
        self.assertEqual(self.runner.received, [])

    def test_consent_is_asked_only_for_typesafe(self):
        local = self.value(self.open_run())
        self.value(self.client.close_run(local))
        self.assertEqual(self.consent_asked, [])

        remote = self.value(self.open_run(model="jev"))
        self.value(self.client.close_run(remote))
        self.assertEqual(len(self.consent_asked), 1)

        self.consent = False
        refused = self.open_run("refused", model="jev")
        self.assertFalse(refused["ok"], refused)
        self.assertEqual(refused["error"].code, "POLICY.REMOTE_JUDGE_DISABLED")
        self.assertNotIn("close_error", refused)
        self.assertEqual(len(self.consent_asked), 2)
        self.assertEqual(
            self.rows(
                "SELECT mode FROM runs JOIN run_ends USING(run_id) WHERE mode = 'refused'"
            ),
            [["refused"]],
        )
        self.assertEqual(self.runner.received, [])

    def test_a_run_that_cannot_be_created_is_returned_as_an_error(self):
        failed = self.open_run(model="no-such-model")
        self.assertFalse(failed["ok"], failed)
        self.assertEqual(failed["error"].code, "DECIDR.VALIDATION")
        self.assertEqual(self.consent_asked, [])

    def test_a_run_without_a_project_is_closed_and_returned(self):
        refused = self.client.open_run(
            "unprojected",
            model="jev",
            config_dir=str(self.root),
            repository_root=str(self.root),
        )
        self.assertFalse(refused["ok"], refused)
        self.assertEqual(refused["error"].data["id"], "config.missing_project")
        self.assertNotIn("close_error", refused)
        self.assertEqual(self.consent_asked, [])
        self.assertEqual(self.runner.received, [])
        self.assertEqual(
            self.rows(
                "SELECT mode FROM runs JOIN run_ends USING(run_id) "
                "WHERE mode = 'unprojected'"
            ),
            [["unprojected"]],
        )

    def test_canceled_is_false_when_a_refused_key_cancelled_the_rest(self):
        run = self.value(self.open_run())
        refused = self.client.call_result(run, request("unauthorized"))["error"]
        run.cancel()
        stopped = self.client.call_result(run, request("one"))["error"]
        self.value(self.client.close_run(run))
        self.assertTrue(self.client.canceled([stopped]))
        self.assertFalse(self.client.canceled([stopped, refused]))
        self.assertFalse(self.client.canceled([refused]))
        self.assertFalse(self.client.canceled([]))

    def test_check_answers_types_good_answers_and_refuses_bad_ones(self):
        questions = request("one")["questions"]
        typed = self.value(self.client.check_answers(questions, {"q": {"noul": 0.5}}))
        self.assertIsInstance(typed["q"], self.client.NoulAnswer)
        self.assertEqual(typed["q"].noul, 0.5)
        refused = self.client.check_answers(questions, {"q": {"noul": "half"}})
        self.assertFalse(refused["ok"], refused)
        self.assertEqual(refused["error"].code, "DECIDR.RESPONSE_INVALID")
        self.assertEqual(self.runner.received, [])

    def test_an_uncached_re_ask_reaches_the_provider(self):
        run = self.value(self.open_run())
        first = self.client.call_result(run, request("same"))
        cached = self.client.call_result(run, request("same"))
        self.assertEqual(len(self.runner.received), 1)
        self.assertEqual(cached["session_id"], first["session_id"])

        again = self.client.call_result(run, request("same"), cache=False)
        self.assertEqual(len(self.runner.received), 2)
        self.assertNotEqual(again["session_id"], first["session_id"])

        batch = self.value(
            self.client.call_batch_results(run, [request("same")], cache=False)
        )
        self.assertEqual(len(self.runner.received), 3)
        self.assertNotEqual(batch[0]["session_id"], again["session_id"])
        self.value(self.client.close_run(run))

    def test_a_signal_during_a_call_cancels_the_run(self):
        run = self.value(self.open_run())
        interrupted = self.client.call_result(run, request("hold"))
        later = self.client.call_result(run, request("later"))
        for record in (interrupted, later):
            self.assertFalse(record["ok"], record)
            self.assertEqual(record["error"].code, "CANCELED")
        self.assertEqual(len(self.runner.received), 1)

    def test_an_interrupt_raised_by_a_call_cancels_the_run(self):
        run = self.value(self.open_run())

        def interrupt(*_args, **_options):
            raise KeyboardInterrupt

        interrupting = types.SimpleNamespace(
            send=interrupt, send_batch=interrupt, cancel=run.cancel, run_id=run.run_id
        )
        for record in (
            self.client.call_result(interrupting, request("one")),
            self.client.call_batch_results(interrupting, [request("one")]),
        ):
            self.assertFalse(record["ok"], record)
            self.assertEqual(record["error"].code, "CANCELED")
        later = self.client.call_result(run, request("later"))
        self.assertEqual(later["error"].code, "CANCELED")
        self.assertEqual(self.runner.received, [])

    def test_an_interrupt_in_on_result_stops_the_rest_of_the_batch(self):
        run = self.value(self.open_run(workers=1))

        def stop(_record):
            raise KeyboardInterrupt

        records = self.value(
            self.client.call_batch_results(
                run, [request("one"), request("two")], on_result=stop
            )
        )
        self.assertTrue(records[0]["ok"], records[0])
        self.assertEqual(records[1]["error"].code, "CANCELED")
        self.assertEqual(len(self.runner.received), 1)

    def batch_job(self, body, questions=None):
        client = self.client
        settings = client.BatchSettings(
            gate="plan",
            model="loopback",
            repeat=1,
            prefix="p",
            threshold=0.6,
            timeout=30.0,
            max_workers=1,
            dry_run=False,
        )
        questions = body["questions"] if questions is None else questions
        job = client.BatchJob(
            "item", None, "c", 1, "p/item/c/r1", body, questions, {}, "quality"
        )
        return job, settings

    def test_live_failed_and_fixture_lines_validate_against_the_shipped_schema(self):
        client = self.client
        schema = json.loads(
            (
                importlib.resources.files("sc_agent")
                / "templates"
                / "jev-batch-result.schema.json"
            ).read_text()
        )
        jsonschema.Draft202012Validator.check_schema(schema)
        validator = jsonschema.Draft202012Validator(schema)
        body = request("one")
        job, settings = self.batch_job(body)

        def verdict(_job, _settings, raw):
            if raw is None:
                return {}
            score = raw["answers"]["q"].noul
            return {"verdict": "yes", "min_confidence": score, "extra": "dropped"}

        def line(raw, error=None, settings=settings):
            made = client.result_line(
                job, settings, raw, error, project="phase-p", result_fields=verdict
            )
            written = json.loads(client.encode_result_line(made))
            validator.validate(written)
            return written

        run = self.value(self.open_run())
        run_id = self.value(run.run_id)
        sent = client.call_result(run, body)
        refused = client.call_result(run, request("unauthorized"))
        self.assertFalse(refused["ok"], refused)
        self.value(client.close_run(run))

        live = line(sent)
        self.assertEqual(
            (live["run_id"], live["session_id"]), (run_id, sent["session_id"])
        )
        self.assertIsNotNone(live["session_id"])
        self.assertEqual(
            (live["verdict"], live["min_confidence"], live["tool_version"]),
            ("yes", 0.75, "9.9.9"),
        )
        failed = line(refused)
        self.assertEqual((failed["run_id"], failed["session_id"]), (run_id, None))
        self.assertEqual(
            (failed["ok"], failed["error"]["code"], failed["error"]["category"]),
            (False, "AUTH.CREDENTIALS", "auth"),
        )
        self.assertEqual(line(None, refused["error"]), failed)
        fixture = line(
            self.value(client.fixture_attempt(job, {"*": {"q": {"noul": 0.5}}}, 1))
        )
        dry = line(None, settings=settings._replace(dry_run=True))
        self.assertEqual(dry["request"], body)
        for made in (live, failed, fixture):
            self.assertNotIn("request", made)
        for made in (fixture, dry):
            self.assertEqual((made["run_id"], made["session_id"]), (None, None))
        self.assertEqual((fixture["ok"], dry["ok"], dry["error"]), (True, False, None))
        self.assertEqual(
            client.streamed_result([live, failed, fixture, dry]).failed, [failed]
        )

        sessions = self.value(
            client.sessions_for([sent["session_id"], None, sent["session_id"]])
        )
        self.assertEqual(
            sessions,
            {
                sent["session_id"]: {
                    "answers": sent["value"],
                    "request": body,
                    "model_answered": "loopback",
                }
            },
        )
        self.assertIsInstance(
            sessions[sent["session_id"]]["answers"]["q"], client.NoulAnswer
        )
        self.assertEqual(self.value(client.sessions_for([None])), {})
        missing = client.sessions_for(["no-such-session"])
        self.assertFalse(missing["ok"], missing)

    def test_redaction_reaches_the_request_of_a_dry_run_line(self):
        client = self.client
        secret = "sk-fake-not-a-real-key"
        job, settings = self.batch_job(request(f"evidence {secret}"))

        def redact(value):
            if isinstance(value, dict):
                return {key: redact(item) for key, item in value.items()}
            if isinstance(value, list):
                return [redact(item) for item in value]
            if isinstance(value, str):
                return value.replace(secret, "[redacted]")
            return value

        made = client.result_line(
            job, settings._replace(dry_run=True), None, project="phase-p"
        )
        written = client.encode_result_line(made, redact=redact)
        self.assertNotIn(secret, written)
        self.assertEqual(json.loads(written)["request"]["state"], "evidence [redacted]")

    def test_fixture_answers_are_checked_by_the_wheel(self):
        client = self.client
        questions = {
            "c": {"criteria": {"a": "x", "b": "y"}},
            "s": {"type": "score", "criteria": ["low", "high"]},
            "b": {"type": "box"},
        }
        job, _settings = self.batch_job(request("one"), questions)
        halves = {"0": 0.5, "1": 0.5}
        answers = {
            "c": {"choice": "a", "confidence": 1, "probabilities": {"a": 1, "b": 0}},
            "s": {
                "score": 1,
                "confidence": 0.5,
                "legend": {"0": "low", "1": "high"},
                "probabilities": halves,
            },
            "b": {
                "box": {"top": 1, "bottom": 2, "left": 3, "right": 4},
                "confidence": None,
            },
        }
        typed = self.value(client.fixture_attempt(job, {"*": answers}, 1))["answers"]
        self.assertEqual(
            [type(typed[key]) for key in "csb"],
            [decidr.ChoiceAnswer, decidr.ScoreAnswer, decidr.BoxAnswer],
        )
        self.assertEqual(
            client.json_answers(typed),
            {
                "c": {"type": "choice", **answers["c"]},
                "s": {"type": "score", **answers["s"]},
                "b": {"type": "box", **answers["b"]},
            },
        )
        for key, value in (
            ("c", {**answers["c"], "extra": 1}),
            ("c", {**answers["c"], "choice": "z"}),
            ("s", {**answers["s"], "confidence": float("nan")}),
            ("s", {**answers["s"], "probabilities": {"low": 1}}),
            ("b", {"box": None}),
        ):
            refused = client.fixture_attempt(job, {"*": {**answers, key: value}}, 1)
            self.assertFalse(refused["ok"], value)
            self.assertEqual(refused["error"].code, "DECIDR.RESPONSE_INVALID", value)

    def test_a_consumer_table_row_joins_to_its_run(self):
        store = self.store()
        self.assertEqual(
            self.rows(
                "SELECT owner, schema_version FROM schema_versions WHERE owner = ?",
                CLIENT,
            ),
            [[CLIENT, "1"]],
        )
        run = self.value(self.open_run("tree"))
        record = self.client.call_result(run, request("one"))
        self.value(
            store.execute(
                "INSERT INTO plan_anchor_verdicts VALUES(?, ?, ?)",
                [record["run_id"], record["session_id"], "satisfied"],
            )
        )
        self.value(self.client.close_run(run))
        self.assertEqual(
            self.rows(
                "SELECT r.tool, r.mode, v.verdict FROM plan_anchor_verdicts v "
                "JOIN runs r ON r.run_id = v.run_id "
                "JOIN responses s ON s.session_id = v.session_id"
            ),
            [[CLIENT, "tree", "satisfied"]],
        )

        upgraded = self.client.open_store(
            "2",
            [TABLE],
            [("1", "2", ["ALTER TABLE plan_anchor_verdicts ADD COLUMN path TEXT"])],
        )
        self.value(upgraded)
        stale = self.client.open_store("1", [TABLE])
        self.assertFalse(stale["ok"], stale)


if __name__ == "__main__":
    unittest.main()
