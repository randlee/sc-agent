"""REQ-SAG-0018: render the installed wheel's client for each consumer and check returned failures."""

import importlib.metadata
import importlib.resources
import importlib.util
import os
from pathlib import Path
import sys
import tempfile
import threading
import types
import unittest
from unittest.mock import Mock, patch

import sc_agent
from sc_agent import decidr

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
from check_consumer_template import render_consumers


class RenderedClient(unittest.TestCase):
    def setUp(self):
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        environment = patch.dict(os.environ, {"SC_AGENT_HOME": home.name})
        environment.start()
        self.addCleanup(environment.stop)

    def render_clients(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        for path in render_consumers(Path(directory.name)):
            spec = importlib.util.spec_from_file_location(path.stem, path)
            client = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(client)
            yield client

    def test_redaction_shares_key_names_and_preserves_types_and_order(self):
        key_cache = (threading.Lock(), [])
        configured = {"ok": True, "value": ["PROVIDER_ONE", "PROVIDER_TWO", "DISABLED"]}
        with (
            patch.dict(vars(decidr), {"_client_redaction_cache": key_cache}),
            patch.object(decidr, "provider_keys", return_value=configured) as names,
            patch.dict(
                os.environ,
                {
                    "PROVIDER_ONE": "prefix",
                    "PROVIDER_TWO": "prefix-tail",
                    "DISABLED": "",
                },
            ),
        ):
            clients = list(self.render_clients())
            for client in clients:
                with self.subTest(consumer=client.CLIENT_NAME):
                    data = {
                        "z": ("prefix-tail", 3, None),
                        "a": "prefix BeArEr a.token # intact",
                    }
                    redacted = client.redact_sensitive(data)
                    self.assertEqual(list(redacted), ["z", "a"])
                    self.assertEqual(redacted["z"], ("<redacted>", 3, None))
                    self.assertEqual(
                        redacted["a"], "<redacted> BeArEr <redacted> # intact"
                    )
                    nested = "prefix-tail"
                    for _ in range(1000):
                        nested = [nested]
                    redacted = client.redact_sensitive(nested)
                    for _ in range(1000):
                        redacted = redacted[0]
                    self.assertEqual(redacted, "<redacted>")
            with patch.dict(os.environ, {"PROVIDER_ONE": "changed"}):
                self.assertEqual(
                    clients[0].redact_sensitive("changed prefix"), "<redacted> prefix"
                )
            names.assert_called_once_with()

    def test_redaction_falls_back_when_provider_key_discovery_fails(self):
        for failed in (
            Mock(return_value={"ok": False}),
            Mock(side_effect=RuntimeError("failed")),
        ):
            with (
                patch.dict(
                    vars(decidr), {"_client_redaction_cache": (threading.Lock(), [])}
                ),
                patch.object(decidr, "provider_keys", failed),
                patch.dict(
                    os.environ,
                    {"TYPESAFE_API_KEY": "fallback-secret", "OTHER_KEY": "keep"},
                ),
            ):
                for client in self.render_clients():
                    self.assertEqual(
                        client.redact_sensitive("fallback-secret keep"),
                        "<redacted> keep",
                    )
                failed.assert_called_once_with()

    def test_strict_loads_and_bound_depth_at_the_limits(self):
        for client in self.render_clients():
            with self.subTest(consumer=client.CLIENT_NAME):
                self.assertEqual(
                    client.strict_loads('{"ok": true}'),
                    {"ok": True, "value": {"ok": True}},
                )
                for invalid, detail in (
                    ("NaN", "NaN is not a JSON number"),
                    ("Infinity", "Infinity is not a JSON number"),
                    ("-Infinity", "-Infinity is not a JSON number"),
                    ('"\\ud800"', "surrogates not allowed"),
                    ("[", "Expecting value"),
                    ("[" * 501 + "0" + "]" * 501, "deeper than 500 levels"),
                ):
                    with self.subTest(detail=detail):
                        failed = client.strict_loads(invalid)
                        self.assertFalse(failed["ok"])
                        self.assertEqual(failed["error"].code, "INPUT.MALFORMED")
                        self.assertIn(detail, failed["error"].message)
                parsed = client.strict_loads("[" * 500 + "0" + "]" * 500)
                self.assertTrue(parsed["ok"], parsed)
                for depth in (100, 101):
                    value = 7
                    for _ in range(depth):
                        value = [value]
                    bounded = client.bound_depth(value)
                    for _ in range(100):
                        bounded = bounded[0]
                    self.assertEqual(
                        bounded,
                        7
                        if depth == 100
                        else "<truncated: nested deeper than 100 levels>",
                    )

    def test_open_results_registers_empty_shared_tables(self):
        for client in self.render_clients():
            with self.subTest(consumer=client.CLIENT_NAME):
                opened = client.open_results()
                self.assertTrue(opened["ok"], opened)
                database = opened["value"]
                for table in ("result_runs", "results", "result_sessions"):
                    self.assertEqual(
                        database.query(f"SELECT * FROM {table}"),
                        {"ok": True, "value": []},
                    )

    def test_consumer_variables_public_helpers_and_returned_failures(self):
        package = importlib.resources.files("sc_agent")
        self.assertTrue((package / "_native.pyi").is_file())
        self.assertTrue((package / "py.typed").is_file())
        with tempfile.TemporaryDirectory() as directory:
            for path in render_consumers(Path(directory)):
                with self.subTest(consumer=path.stem):
                    spec = importlib.util.spec_from_file_location(path.stem, path)
                    client = importlib.util.module_from_spec(spec)
                    spec.loader.exec_module(client)
                    self.assertEqual(
                        client.CLIENT_NAME,
                        path.stem.removesuffix("_client").replace("_", "-"),
                    )
                    # The 0.3.1 prerelease shipped a client and __version__ that both said 0.3.0.
                    installed = importlib.metadata.version("sc-decidr")
                    self.assertEqual(
                        (client.SC_DECIDR_VERSION, sc_agent.__version__),
                        (installed, installed),
                    )
                    self.assertIn(
                        f"Generated by sc-decidr {installed};", path.read_text()
                    )
                    self.assertEqual(
                        hasattr(client, "extract"), client.CLIENT_NAME == "judge-jev"
                    )
                    for name in (
                        "result_line",
                        "safe_id",
                        "fixture_attempt",
                        "json_answers",
                        "open_run",
                        "sessions_for",
                    ):
                        self.assertTrue(callable(getattr(client, name)))
                    for name in (
                        "NoulAnswer",
                        "ChoiceAnswer",
                        "ScoreAnswer",
                        "BoxAnswer",
                    ):
                        self.assertIs(getattr(client, name), getattr(decidr, name))
                    settings = client.batch_settings(
                        types.SimpleNamespace(
                            model="jev", timeout=1.0, max_workers=1, dry_run=False
                        ),
                        "prefix",
                        check_threshold=lambda value: types.SimpleNamespace(
                            ok=True, value=value
                        ),
                    )
                    self.assertTrue(settings["ok"], settings)
                    self.assertNotIn("max_request_bytes", client.BatchSettings._fields)
                    for value in (
                        None,
                        1,
                        [],
                        {},
                        "not JSON",
                        {"ok": "yes", "value": {"answers": {}}},
                        {"ok": True, "value": {"answers": None}},
                        {"ok": True, "value": {"answers": {"q": {"type": "unknown"}}}},
                        {"ok": False, "error": []},
                    ):
                        failed = client.decode_result(value)
                        self.assertFalse(failed["ok"])
                        self.assertEqual(failed["error"].code, "DECIDR.INVALID_RESULT")
                    for abort in (None, 42, [{}], {"unknown"}, {"quota"}):
                        for call, request in (
                            (client.call_result, "{}"),
                            (client.call_batch_results, ["{}"]),
                        ):
                            with self.subTest(call=call.__name__, abort=abort):
                                result = call(None, request, abort_on=abort)
                                self.assertFalse(result["ok"])
                                self.assertEqual(
                                    result["error"].code, "DECIDR.INVALID_OPTION"
                                )
                    run = Mock()
                    run.run_id = {"value": "test-run"}
                    for category, codes, expected in (
                        ("unmapped", None, "DECIDR.ERROR"),
                        ("auth", None, client.DECIDR_CATEGORY_CODES["auth"]),
                        ("auth", {"auth": "CUSTOM.AUTH"}, "CUSTOM.AUTH"),
                    ):
                        with self.subTest(category=category, codes=codes):
                            run.send.return_value = {
                                "ok": False,
                                "error": {
                                    "id": "refused",
                                    "category": category,
                                    "message": "refused",
                                },
                            }
                            result = client.call_result(run, {}, category_codes=codes)
                            self.assertFalse(result["ok"])
                            self.assertEqual(result["error"].code, expected)
                    for value in (object(), None, "x"):
                        error = client.from_tool_error(value)
                        self.assertIsInstance(error, client.ClientError)
                        self.assertEqual(
                            (error.code, error.message),
                            ("DECIDR.ERROR", "Unknown tool error"),
                        )
                    error = client.ClientError("TEST.ERROR", "failed call", attempts=2)
                    failed = {"ok": False, "error": error, "attempts": 2}
                    job = client.BatchJob(
                        "item", None, "candidate", 1, "request", {}, {}, {}, "directive"
                    )
                    settings = client.BatchSettings(
                        "plan", "jev", 1, "prefix", 0.6, 1, 1, False
                    )
                    line = client.result_line(job, settings, failed, project=None)
                    self.assertFalse(line["ok"])
                    self.assertNotIn("answers", line)
                    self.assertEqual(line["error"]["code"], "TEST.ERROR")
                    self.assertEqual(line["error"]["attempts"], 2)
                    for detail in (
                        {"code": "PLAIN.ERROR", "message": "plain failure"},
                        {},
                    ):
                        record = {"ok": False, "error": detail, "attempts": 2}
                        line = client.result_line(job, settings, record, project=None)
                        self.assertFalse(line["ok"])
                        self.assertNotIn("answers", line)
                        self.assertEqual(
                            line["error"]["code"], detail.get("code", "DECIDR.ERROR")
                        )
                        self.assertEqual(
                            line["error"]["message"],
                            detail.get("message", "Unknown tool error"),
                        )
