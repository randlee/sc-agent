"""Product contracts. Only loopback HTTP, controlled synchronization and temporary files."""

import importlib
import inspect
import io
import _thread
import signal
import json
import os
import socket
import sys
from pathlib import Path
import subprocess
import tempfile
import threading
import tomllib
import traceback
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from contextlib import chdir, contextmanager
from unittest.mock import patch
import unittest


REQUEST = {
    "state": "evidence",
    "questions": {
        "q": {
            "type": "choice",
            "instructions": "True?",
            "criteria": {"yes": "true", "no": "false"},
        }
    },
}
ANSWER = {
    "model": "jev-1.14.0",
    "answers": {
        "q": {
            "type": "choice",
            "choice": "yes",
            "confidence": 0.73123456789,
            "probabilities": {"yes": 0.73123456789, "no": 0.26876543211},
        }
    },
}
INTERRUPT_CHILD = os.environ.get("SC_INTERRUPT_CHILD") == "1"
SESSION_DATABASE = "sessions.sqlite3"  # in SC_AGENT_HOME, one per computer
SESSION_SQL = (
    "SELECT r.session_id, r.repo, r.project, r.agent_role, r.result_json, m.request_json "
    "FROM responses r JOIN messages m ON m.request_sha256 = r.request_sha256 ORDER BY r.insert_seq"
)


def configure_fake_provider(
    directory, url, wire="systemone", model_id="jev-latest", filename="decidr.json"
):
    path = Path(directory) / filename
    config = json.loads(path.read_text()) if path.exists() else {}
    config.setdefault("providers", {})["fake"] = {
        "base_url": url,
        "wire": wire,
        "key": "FAKE_PROVIDER_KEY",
        "timeout_secs": 30,
    }
    config.setdefault("models", []).append(
        {
            "short": "fake-model",
            "provider": "fake",
            "id": model_id,
            "released": "2026-01-01",
        }
    )
    path.write_text(json.dumps(config))


def stored_sessions(root):
    """Stored session rows, one dict per `responses` row (one per successful reply), oldest first.

    Read only through the product's read path (sc_agent.decidr.reader); `ok` is true when the typed
    Reader.session lookup decodes the row. `result` is the stored reply (old result.value),
    `request` the stored message (old row["request"]).
    """
    api = importlib.import_module("sc_agent.decidr")
    if not (Path(root) / SESSION_DATABASE).is_file():
        raise AssertionError(f"no session database at {Path(root) / SESSION_DATABASE}")
    opened = api.reader(str(root))
    if not opened["ok"]:
        raise AssertionError(f"reader failed: {opened!r}")
    reader = opened["value"]
    got = reader.query(SESSION_SQL)
    if not got["ok"]:
        raise AssertionError(f"reader.query failed: {got!r}")
    rows = []
    for session_id, repo, project, agent_role, result_json, request_json in got[
        "value"
    ]:
        result = json.loads(result_json)
        rows.append(
            {
                "session_id": session_id,
                "repo": repo,
                "project": project,
                "agent_role": agent_role,
                "ok": reader.session(session_id)["ok"],
                "result": result,
                "request": json.loads(request_json),
                "question_digests": result.get("question_digests"),
            }
        )
    return rows


def session_diagnostics(root):
    try:
        return stored_sessions(root)
    except AssertionError as error:
        return f"unreadable: {error}"


# REQ-SAG-0601 holdoffs live as long as the process, keyed by endpoint, so no two
# test servers may share one, even after the first server has closed its port.
USED_PORTS = set()


class IPv6ThreadingHTTPServer(ThreadingHTTPServer):
    address_family = socket.AF_INET6


@contextmanager
def server(replies, respond=None, host="127.0.0.1", handled=None, errors=None):
    received = []
    lock = threading.Lock()
    handler_lock = threading.Lock()
    handlers_done = threading.Event()
    handlers_done.set()
    handler_errors = errors if errors is not None else []
    active_handlers = 0

    def handler_finished():
        nonlocal active_handlers
        with handler_lock:
            active_handlers -= 1
            if active_handlers == 0:
                handlers_done.set()

    class Handler(BaseHTTPRequestHandler):
        timeout = 5

        def log_message(self, *args):
            pass

        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            with lock:
                index = len(received)
                received.append(
                    (
                        self.path,
                        {key.lower(): value for key, value in self.headers.items()},
                        body,
                    )
                )
            response = respond(body) if respond else replies[index]
            if response is None:
                self.close_connection = True
                return
            status, headers, answer = response
            if status is None:
                self.close_connection = True
                self.connection.shutdown(socket.SHUT_RDWR)
                return
            data = json.dumps(answer).encode()
            self.send_response(status)
            self.send_header("Content-Length", str(len(data)))
            for key, value in headers.items():
                self.send_header(key, value)
            self.end_headers()
            self.wfile.write(data)

    server_class = IPv6ThreadingHTTPServer if ":" in host else ThreadingHTTPServer

    class ObservedServer(server_class):
        daemon_threads = True

        def process_request(self, request, client_address):
            nonlocal active_handlers
            with handler_lock:
                active_handlers += 1
                handlers_done.clear()
            try:
                super().process_request(request, client_address)
            except BaseException:
                handler_finished()
                raise

        def process_request_thread(self, request, client_address):
            try:
                super().process_request_thread(request, client_address)
            finally:
                handler_finished()

        def handle_error(self, request, client_address):
            handler_errors.append(traceback.format_exc())

        def shutdown_request(self, request):
            super().shutdown_request(request)
            if handled is not None:
                handled.set()  # The handler thread has recorded any error by now.

    http, spares = ObservedServer((host, 0), Handler), []
    while http.server_port in USED_PORTS:
        spares.append(http)
        http = ObservedServer((host, 0), Handler)
    USED_PORTS.add(http.server_port)
    for spare in spares:
        spare.server_close()
    thread = threading.Thread(target=http.serve_forever, daemon=True)
    thread.start()
    try:
        url_host = f"[{host}]" if ":" in host else host
        yield f"http://{url_host}:{http.server_port}/v1", received
    finally:
        shutdown_failures = []
        shutdown_errors = []

        def shutdown():
            try:
                http.shutdown()
            except BaseException:
                shutdown_errors.append(traceback.format_exc())

        shutdown_thread = threading.Thread(target=shutdown, daemon=True)
        shutdown_thread.start()
        shutdown_thread.join(timeout=15)
        if shutdown_thread.is_alive():
            shutdown_failures.append("http.shutdown backstop expired")
        if shutdown_errors:
            shutdown_failures.append("http.shutdown failed")
        if not handlers_done.wait(timeout=15):
            shutdown_failures.append("handlers_done.wait(15) backstop expired")
        http.server_close()
        thread.join(timeout=15)
        if thread.is_alive():
            shutdown_failures.append("serve thread.join(15) backstop expired")
        if shutdown_failures:
            raise AssertionError(
                f"{'; '.join(shutdown_failures)}; received={received!r}; "
                f"shutdown_thread_alive={shutdown_thread.is_alive()}; "
                f"serve_thread_alive={thread.is_alive()}; "
                f"shutdown_errors={shutdown_errors!r}; active_handlers={active_handlers}; "
                f"handler_errors={handler_errors!r}"
            )


class Isolated(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        previous = os.getcwd()
        os.chdir(self.directory.name)
        self.addCleanup(os.chdir, previous)
        environment = {
            "PATH": os.defpath,
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CEILING_DIRECTORIES": str(Path(self.directory.name).parent.resolve()),
            "SC_AGENT_HOME": self.directory.name,
            "DECIDR_LOG_ROOT": self.directory.name,
            "SITR_LOG_ROOT": self.directory.name,
            "SC_LOG_ROOT": self.directory.name,
            "SC_COMPOSE_LOG_ROOT": self.directory.name,
        }
        self.environment = patch.dict(os.environ, environment, clear=True)
        self.environment.start()
        self.addCleanup(self.environment.stop)


class Wheel(Isolated):
    @classmethod
    def setUpClass(cls):
        cls.api = importlib.import_module("sc_agent.decidr")
        cls.sitr = importlib.import_module("sc_agent.sitr")

    def error(self, value):
        self.assertIsInstance(value, dict)
        self.assertIs(value.get("ok"), False)
        for field in ("id", "message", "action"):
            self.assertIsInstance(value["error"][field], str)
        return value["error"]

    def test_installed_user_docs_are_packaged_and_help_points_to_them(self):
        package = importlib.import_module("sc_agent")
        docs = Path(package.__file__).parent / "docs"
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
        source_docs = (
            Path(__file__).resolve().parents[2]
            / "crates"
            / "sc-agent-py"
            / "python"
            / "sc_agent"
            / "docs"
        )
        self.assertEqual({path.name for path in source_docs.iterdir()}, expected)
        for name in expected:
            self.assertEqual(
                (docs / name).read_bytes(), (source_docs / name).read_bytes()
            )
        completed = subprocess.run(
            [sys.executable, "-m", "sc_agent", "help"],
            cwd=self.directory.name,
            text=True,
            capture_output=True,
            check=True,
            timeout=10,
        )
        self.assertIn(f"Installed user docs: {docs / 'README.md'}", completed.stdout)

    def test_run_call_signatures_keep_timeout_and_workers_on_the_run(self):
        run = self.api.Run(
            tool="decidr",
            project="contract",
            agent_role="contract",
            config_dir=self.directory.name,
            timeout_secs=10,
            workers=2,
        )
        try:
            for call in (run.send, run.send_batch):
                with self.subTest(call=call.__name__):
                    parameters = inspect.signature(call).parameters
                    self.assertIn("cache", parameters)
                    self.assertNotIn("timeout_secs", parameters)
                    self.assertNotIn("workers", parameters)
        finally:
            self.assertTrue(run.close()["ok"])

    def test_run_sends_through_loopback_and_closes(self):
        with (
            server([(200, {}, ANSWER)]) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
            ) as run:
                value = run.send(REQUEST)
                self.assertTrue(value["ok"], value)
            self.assertEqual(len(received), 1)
            detail = self.error(run.send("not JSON"))
            self.assertEqual(detail["id"], "decision.request_parse")
            self.assertIn("log.write", detail["message"])
            self.assertIn("log.flush", detail["message"])

    def test_an_ended_run_refuses_to_send(self):
        lines = []
        with (
            server([]) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            for injected in (False, True):
                logger = self.api.logger("decidr")["value"] if injected else None
                run = self.api.Run(
                    tool="decidr",
                    model="fake-model",
                    project="contract",
                    agent_role="contract",
                    config_dir=self.directory.name,
                    general_log=logger,
                )
                self.assertEqual(run.close(), {"ok": True, "value": None})
                for call in (
                    lambda: run.send(REQUEST),
                    lambda: run.send_batch(
                        [REQUEST], on_result=lambda _, line: lines.append(line)
                    ),
                ):
                    with self.subTest(injected=injected):
                        detail = self.error(call())
                        self.assertEqual(detail["id"], "sc_agent.run_ended")
                        self.assertEqual(detail["category"], "validation")
        self.assertEqual(received, [])
        self.assertEqual(lines, [])
        reader = self.api.reader()["value"]
        for table in ("responses", "run_entries"):
            stored = reader.query(f"SELECT COUNT(*) FROM {table}")
            self.assertEqual(stored, {"ok": True, "value": [[0]]})

    def test_close_is_idempotent_and_ends_the_run(self):
        run = self.api.Run(
            tool="decidr",
            project="contract",
            agent_role="contract",
            config_dir=self.directory.name,
        )
        run_id = run.run_id["value"]
        events = []
        with patch.object(sys, "unraisablehook", events.append):
            self.assertEqual(run.close(), {"ok": True, "value": None})
            self.assertEqual(run.close(), {"ok": True, "value": None})
            self.assertFalse(run.__exit__(None, None, None))
        self.assertEqual(events, [])
        self.assertTrue(self.api.reader()["value"].run(run_id)["value"].ended)

    def test_a_failure_to_end_a_run_is_returned(self):
        package = importlib.import_module("sc_agent")
        options = {
            "model": "fake-model",
            "project": "contract",
            "agent_role": "contract",
            "config_dir": self.directory.name,
        }
        # A trigger in the real store makes writing the run end fail.
        store = self.api.database()["value"]
        trigger = store.execute(
            "CREATE TRIGGER refuse_run_end BEFORE INSERT ON run_ends "
            "BEGIN SELECT RAISE(ABORT, 'controlled run end refusal'); END"
        )
        self.assertTrue(trigger["ok"], trigger)
        with (
            server([(200, {}, ANSWER)] * 3) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            run = self.api.Run(tool="decidr", **options)
            self.assertTrue(run.send(REQUEST)["ok"])
            closed = run.close()
            self.assertEqual(self.error(closed)["id"], "run.close")
            self.assertIn("controlled run end refusal", self.error(closed)["message"])
            self.assertEqual(run.close(), closed)
            events = []
            with patch.object(sys, "unraisablehook", events.append):
                self.assertFalse(run.__exit__(None, None, None))
            self.assertEqual([event.object for event in events], [closed])

            sent = package.send(REQUEST, **options)
            self.assertEqual(self.error(sent)["id"], closed["error"]["id"])
            self.assertIn("controlled run end refusal", sent["error"]["message"])
            lines = []
            batch = package.send_batch(
                [REQUEST],
                on_result=lambda index, line: lines.append(line),
                **options,
            )
            self.assertEqual(self.error(batch)["id"], closed["error"]["id"])
            self.assertEqual([line["ok"] for line in lines], [True])
        self.assertEqual(len(received), 3)

    def test_one_shot_calls_are_not_cached_unless_the_caller_asks(self):
        package = importlib.import_module("sc_agent")
        options = {
            "model": "fake-model",
            "project": "contract",
            "agent_role": "contract",
            "config_dir": self.directory.name,
        }
        with (
            server([(200, {}, ANSWER)] * 2) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            for _ in range(2):
                self.assertTrue(package.send(REQUEST, **options)["ok"])
            self.assertEqual(len(received), 2)
            self.assertTrue(package.send(REQUEST, cache=True, **options)["ok"])
        self.assertEqual(len(received), 2)

    def test_one_shot_calls_pass_the_callers_run_options_to_the_run(self):
        package = importlib.import_module("sc_agent")
        given = {"tool": "other-tool", "tool_version": "9.9.9", "mode": "custom"}
        with (
            server([(200, {}, ANSWER)] * 2) as (url, received),
            patch.dict(
                os.environ,
                {
                    "FAKE_PROVIDER_KEY": "contract-secret",
                    "OTHER_TOOL_LOG_ROOT": self.directory.name,
                },
            ),
        ):
            # The shared layer, which every tool name reads.
            configure_fake_provider(self.directory.name, url, filename="sc-agent.json")
            options = {
                "model": "fake-model",
                "project": "contract",
                "agent_role": "contract",
                "config_dir": self.directory.name,
                "workers": 1,
                **given,
            }
            sent = package.send(REQUEST, **options)
            self.assertTrue(sent["ok"], sent)
            sent = package.send_batch([REQUEST], **options)
            self.assertTrue(sent["ok"], sent)
        self.assertEqual(len(received), 2)
        reader = self.api.reader()["value"]
        for sql, row in (
            ("SELECT tool, tool_version FROM responses", ["other-tool", "9.9.9"]),
            ("SELECT tool, mode FROM runs", ["other-tool", "custom"]),
        ):
            with self.subTest(sql=sql):
                stored = reader.query(sql)
                self.assertTrue(stored["ok"], stored)
                self.assertEqual(stored["value"], [row] * 2)

    def test_one_shot_calls_return_an_unknown_keyword_as_a_value(self):
        package = importlib.import_module("sc_agent")
        for call, argument in (
            (package.send, REQUEST),
            (package.send_batch, [REQUEST]),
        ):
            for keyword in ("provider", "bogus"):
                with self.subTest(function=call.__name__, keyword=keyword):
                    detail = self.error(
                        call(argument, agent_role="contract", **{keyword: "x"})
                    )
                    self.assertEqual(detail["id"], "sc_agent.invalid_option")
                    self.assertIn(keyword, detail["message"])
        rows = [
            json.loads(line)
            for line in (Path(self.directory.name) / "logs/decidr.log.jsonl")
            .read_text()
            .splitlines()
        ]
        self.assertEqual(
            sum(row["fields"].get("id") == "sc_agent.invalid_option" for row in rows),
            4,
        )
        for invalid in ({"general_log": object()}, {"tool": 42}, {"tool": ""}):
            with self.subTest(invalid=invalid):
                detail = self.error(
                    package.send(REQUEST, agent_role="contract", bogus="x", **invalid)
                )
                self.assertEqual(detail["id"], "sc_agent.invalid_option")
                self.assertIn("bogus", detail["message"])

    def test_run_cancel_from_on_result_cancels_the_rest(self):
        with (
            server([(200, {}, ANSWER)]) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                workers=1,
            ) as run:

                def completed(index, value):
                    if index == 0:
                        self.assertTrue(value["ok"], value)
                        self.assertTrue(run.cancel()["ok"])

                value = run.send_batch([REQUEST] * 3, on_result=completed)
                self.assertTrue(value["ok"], value)
                self.assertEqual(
                    [item["result"]["error"]["id"] for item in value["value"][1:]],
                    ["decision.cancelled"] * 2,
                )
                self.assertEqual(
                    self.error(run.send(REQUEST))["id"], "decision.cancelled"
                )
            self.assertEqual(len(received), 1)

    def test_run_identity_and_method_misuse_raise_type_error(self):
        for options, message in (
            ({}, "tool|agent_role"),
            ({"tool": False, "agent_role": "contract"}, "str"),
            ({"general_log": None}, "tool|agent_role"),
        ):
            with (
                self.subTest(options=options),
                self.assertRaisesRegex(TypeError, message),
            ):
                self.api.Run(**options)
        self.assertFalse((Path(self.directory.name) / "logs").exists())
        with self.api.Run(
            tool="decidr", agent_role="contract", config_dir=self.directory.name
        ) as run:
            for function, args, kwargs, message in (
                (run.send, (REQUEST, "extra"), {}, "positional"),
                (run.send, (REQUEST,), {"workers": 2}, "workers"),
                (run.send_batch, ([],), {"timeout_secs": 1}, "timeout_secs"),
                (run.cancel, (1,), {}, "argument"),
                (run.sends_to, (1,), {}, "str"),
                (run.sends_to, (), {}, "provider"),
                (run.sends_to, ("typesafe", 1), {}, "positional"),
                (run.sends_to, ("typesafe",), {"bogus": 1}, "bogus"),
            ):
                with (
                    self.subTest(method=function.__name__),
                    self.assertRaisesRegex(TypeError, message),
                ):
                    function(*args, **kwargs)
        with self.assertRaisesRegex(TypeError, "provider"):
            self.api.Run(tool="decidr", agent_role="contract", provider="openai")

    def test_a_refused_run_returns_its_setup_error_from_every_call(self):
        for options, identifier, message in (
            ({"tool": ""}, "config.invalid", "application name"),
            (
                {"tool": "decidr", "sleep": 42},
                "sc_agent.invalid_option",
                "callback must be callable",
            ),
            (
                {"tool": "decidr", "keyring_lookup": 42},
                "sc_agent.invalid_option",
                "callback must be callable",
            ),
        ):
            with self.subTest(options=options):
                run = self.api.Run(
                    agent_role="contract", config_dir=self.directory.name, **options
                )
                for result in (
                    run.send(REQUEST),
                    run.send_batch([REQUEST]),
                    run.run_id,
                    run.identity,
                    run.close(),
                ):
                    detail = self.error(result)
                    self.assertEqual(detail["id"], identifier)
                    self.assertIn(message, detail["message"])

    def test_run_identity_misuse_does_not_write_to_an_injected_logger(self):
        logger = self.api.logger("decidr")["value"]
        for options, message in (
            ({}, "tool|agent_role"),
            ({"tool": False, "agent_role": "contract"}, "str"),
        ):
            with (
                self.subTest(options=options),
                self.assertRaisesRegex(TypeError, message),
            ):
                self.api.Run(general_log=logger, **options)
        path = Path(self.directory.name) / "logs/decidr.log.jsonl"
        rows = [
            json.loads(line)
            for line in (path.read_text() if path.exists() else "").splitlines()
        ]
        self.assertFalse(
            any(row["fields"].get("id") == "sc_agent.invalid_option" for row in rows)
        )

    def test_identity_type_error_precedes_logger_configuration(self):
        with self.assertRaisesRegex(TypeError, "tool|agent_role"):
            self.api.Run(general_log=object())

    def test_run_model_errors(self):
        with self.api.Run(
            tool="decidr",
            agent_role="contract",
            config_dir=self.directory.name,
            model="not-a-model",
        ) as run:
            failed = run.send(REQUEST)
            self.assertEqual(self.error(failed)["id"], "types.unknown_short_name")
            self.assertEqual(run.send_batch([]), failed)
            self.assertEqual(run.cancel(), failed)
        rows = [
            json.loads(line)
            for line in (Path(self.directory.name) / "logs/decidr.log.jsonl")
            .read_text()
            .splitlines()
        ]
        self.assertEqual(
            sum(row["fields"].get("id") == "types.unknown_short_name" for row in rows),
            1,
        )

    def test_provider_keys_typesafe_and_run_sends_to(self):
        binary = Path(__file__).resolve().parents[2] / "target/debug/decidr"
        found = subprocess.run(
            [str(binary), "--config-dir", self.directory.name, "models"],
            capture_output=True,
            text=True,
            timeout=20,
        )
        self.assertEqual(found.returncode, 0, found.stdout + found.stderr)
        catalog = json.loads(found.stdout)
        self.assertTrue(catalog["ok"], catalog)
        self.assertEqual(
            self.api.provider_keys(),
            {
                "ok": True,
                "value": [row["key"] for row in catalog["value"] if row["key"]],
            },
        )
        for bad_call in (
            lambda: self.api.provider_keys(1),
            lambda: self.api.provider_keys(bogus=1),
        ):
            with self.assertRaisesRegex(TypeError, "argument|bogus"):
                bad_call()
        self.assertEqual(self.api.TYPESAFE, "typesafe")
        with patch.dict(os.environ, {"ANTHROPIC_API_KEY": "contract-secret"}):
            with self.api.Run(
                tool="decidr",
                model="haiku",
                agent_role="contract",
                config_dir=self.directory.name,
                keyring_lookup=lambda name: "",
            ) as run:
                self.assertEqual(run.sends_to("anthropic"), {"ok": True, "value": True})
                self.assertEqual(
                    run.sends_to(self.api.TYPESAFE), {"ok": True, "value": False}
                )
        with self.api.Run(
            tool="decidr",
            model="haiku",
            agent_role="contract",
            config_dir=self.directory.name,
            keyring_lookup=lambda name: "",
        ) as run:
            self.assertEqual(
                self.error(run.sends_to(self.api.TYPESAFE))["id"], "secrets.key_missing"
            )

    def test_decidr_models_lists_seed_and_configured_rows(self):
        binary = Path(__file__).resolve().parents[2] / "target/debug/decidr"
        model_config = Path(self.directory.name) / "decidr.json"
        model_config.write_text(
            json.dumps(
                {
                    "models": [
                        {
                            "short": "luna",
                            "provider": "nous",
                            "id": "openai/gpt-6.1-luna",
                            "released": "2026-11-20",
                        }
                    ]
                }
            )
        )
        found = subprocess.run(
            [str(binary), "--config-dir", self.directory.name, "models"],
            capture_output=True,
            text=True,
            timeout=20,
            cwd=self.directory.name,
        )
        self.assertEqual(found.returncode, 0, found.stdout + found.stderr)
        cli_catalog = json.loads(found.stdout)
        self.assertTrue(cli_catalog["ok"], cli_catalog)
        providers = {
            provider["name"]: provider["models"] for provider in cli_catalog["value"]
        }
        self.assertIn(["luna", "gpt-6-luna", "2026-09-22"], providers["openai"])
        for provider in ("openrouter", "together", "nous"):
            self.assertIn(
                ["luna", "openai/gpt-6-luna", "2026-09-22"], providers[provider]
            )
        self.assertIn(["luna", "openai/gpt-6.1-luna", "2026-11-20"], providers["nous"])

    def test_module_exports_only_the_run_api(self):
        self.assertEqual(
            set(self.api.__all__),
            {
                "Bounds",
                "BoxAnswer",
                "CategoryInfo",
                "ChoiceAnswer",
                "NoulAnswer",
                "ScoreAnswer",
                "categories",
                "check_answers",
                "typed_answer",
                "Database",
                "Logger",
                "MessageRow",
                "Reader",
                "ResponseRow",
                "Run",
                "RunEntryRecord",
                "RunEntryRow",
                "RunRecord",
                "RunRow",
                "SessionRecord",
                "TYPESAFE",
                "database",
                "digest",
                "flush",
                "log",
                "logger",
                "provider_keys",
                "reader",
            },
        )
        for old in (
            "Cancel",
            "send",
            "send_batch",
            "_new_cancel",
            "_cancel",
            "doctor",
            "models",
            "request_digest",
            "validate_answers",
        ):
            self.assertFalse(hasattr(self.api, old), old)
        logger = self.api.logger("decidr")["value"]
        self.assertIsInstance(logger, self.api.Logger)
        self.assertTrue(self.api.flush(logger)["ok"])

    def test_native_stub_declares_every_export(self):
        import ast

        native = importlib.import_module("sc_agent._native")
        source = (Path(self.api.__file__).parent / "_native.pyi").read_text()
        tree = ast.parse(source)
        declared = {
            node.name
            for node in tree.body
            if isinstance(node, (ast.ClassDef, ast.FunctionDef))
        }
        declared.update(
            node.target.id
            for node in tree.body
            if isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name)
        )
        exports = {name for name in dir(native) if not name.startswith("_")}
        self.assertLessEqual(exports, declared)
        run = next(
            node
            for node in tree.body
            if isinstance(node, ast.ClassDef) and node.name == "Run"
        )
        self.assertEqual(
            {node.name for node in run.body if isinstance(node, ast.FunctionDef)},
            {
                "__init__",
                "__enter__",
                "__exit__",
                "close",
                "run_id",
                "identity",
                "sends_to",
                "cancel",
                "send",
                "send_batch",
            },
        )

    def test_stubs_declare_the_keywords_the_wheel_accepts(self):
        import ast

        package = importlib.import_module("sc_agent")
        source = (Path(package.__file__).parent / "_native.pyi").read_text()
        body = ast.parse(source).body
        declared = {
            node.name: [arg.arg for arg in node.args.kwonlyargs]
            for node in body
            if isinstance(node, ast.FunctionDef)
        }
        run = next(
            node
            for node in body
            if isinstance(node, ast.ClassDef) and node.name == "Run"
        )
        options = next(
            {arg.arg for arg in node.args.kwonlyargs}
            for node in run.body
            if isinstance(node, ast.FunctionDef) and node.name == "__init__"
        )
        # The one-shot calls declare every Run option.
        self.assertEqual(set(declared["send"]), options)
        self.assertEqual(set(declared["send_batch"]), options | {"on_result"})
        # Every declared keyword is accepted: the wheel would name a refused one.
        for name, argument in (("send", REQUEST), ("send_batch", [REQUEST])):
            for keyword in declared[name]:
                with self.subTest(function=name, keyword=keyword):
                    result = getattr(package, name)(argument, **{keyword: None})
                    self.assertNotIn(
                        "unexpected keyword", self.error(result)["message"]
                    )

    def test_sc_agent_home_supplies_wheel_config_and_project(self):
        root = Path(self.directory.name)
        user = root / "user"
        user.mkdir()
        (user / "decidr.local.json").write_text('{"project":"from-home","workers":2}')
        with (
            server([(200, {}, ANSWER)]) as (url, received),
            patch.dict(
                os.environ,
                {"SC_AGENT_HOME": str(user), "FAKE_PROVIDER_KEY": "contract-secret"},
            ),
        ):
            configure_fake_provider(user, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                agent_role="contract",
                general_log=self.api.logger("decidr")["value"],
            ) as run_2:
                got = run_2.send(REQUEST)
        self.assertTrue(got["ok"], got)
        self.assertEqual(len(received), 1)
        rows = stored_sessions(user)
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]["project"], "from-home")

    def test_run_uses_its_own_timeout_and_worker_count(self):
        barrier = threading.Barrier(2, timeout=10)

        def hold_both(_body):
            barrier.wait()
            return (200, {}, ANSWER)

        options = dict(
            tool="decidr",
            model="fake-model",
            project="contract",
            agent_role="contract",
            config_dir=self.directory.name,
            cache=False,
        )
        with (
            server([], respond=hold_both) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            run = self.api.Run(workers=2, **options)
            result = run.send_batch([REQUEST, REQUEST])
            self.assertTrue(result["ok"], result)
            self.assertTrue(run.close()["ok"])
            self.assertEqual(len(received), 2)

        release = threading.Event()

        def hold_reply(_body):
            release.wait()
            return None

        with (
            server([], respond=hold_reply) as (url, _received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            config_path = Path(self.directory.name) / "decidr.json"
            config = json.loads(config_path.read_text())
            config["max_sends"] = 1
            config_path.write_text(json.dumps(config))
            run = self.api.Run(timeout_secs=1, **options)
            try:
                result = run.send(REQUEST)
                self.assertEqual(self.error(result)["id"], "http.network")
                self.assertIn("timeout", result["error"]["message"].lower())
            finally:
                release.set()
                run.close()
            # Whether the server received the request before timeout depends on load.

    def test_a_loopback_base_url_receives_a_keyed_providers_request(self):
        options = dict(
            tool="decidr",
            model="fake-model",
            project="contract",
            agent_role="contract",
            config_dir=self.directory.name,
            cache=False,
        )
        with (
            server([(200, {}, ANSWER)]) as (provider_url, provider_received),
            server([(200, {}, ANSWER)]) as (override_url, override_received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "loopback-test-secret"}),
        ):
            configure_fake_provider(self.directory.name, provider_url)
            run = self.api.Run(base_url=override_url, **options)
            result = run.send(REQUEST)
            self.assertTrue(result["ok"], result)
            self.assertTrue(run.close()["ok"])
            self.assertEqual(provider_received, [])
            self.assertEqual(len(override_received), 1)
            self.assertEqual(
                override_received[0][1]["authorization"], "Bearer loopback-test-secret"
            )

    def test_the_log_root_is_not_the_home_folder(self):
        package = importlib.import_module("sc_agent")
        with (
            tempfile.TemporaryDirectory() as home,
            tempfile.TemporaryDirectory() as logroot,
        ):
            with (
                server([(200, {}, ANSWER)]) as (url, _),
                patch.dict(
                    os.environ,
                    {
                        "SC_AGENT_HOME": home,
                        "DECIDR_LOG_ROOT": logroot,
                        "FAKE_PROVIDER_KEY": "contract-secret",
                    },
                ),
            ):
                configure_fake_provider(self.directory.name, url)
                result = package.send(
                    REQUEST,
                    model="fake-model",
                    project="contract",
                    agent_role="contract",
                    config_dir=self.directory.name,
                )
                self.assertTrue(result["ok"], result)
            self.assertTrue((Path(logroot) / "logs/decidr.log.jsonl").is_file())
            self.assertFalse((Path(home) / "logs/decidr.log.jsonl").exists())

    def test_run_identity_is_what_a_response_row_holds(self):
        root = Path(self.directory.name)
        (root / "decidr.local.json").write_text('{"project":"from-config"}')
        options = {
            "tool": "decidr",
            "agent_role": "contract",
            "config_dir": str(root),
        }
        lookups = []
        # No key is in the environment yet, so any key lookup would reach the keyring.
        with self.api.Run(model="jev", keyring_lookup=lookups.append, **options) as run:
            keyless = run.identity
        self.assertEqual(lookups, [])
        with (
            server([(200, {}, ANSWER)]) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(root, url)
            run = self.api.Run(
                model="fake-model", keyring_lookup=lookups.append, **options
            )
            identity = run.identity
            self.assertEqual(received, [])
            got = run.send(REQUEST)
            self.assertTrue(run.close()["ok"])
        self.assertTrue(got["ok"], got)
        rows = stored_sessions(root)
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]["project"], "from-config")
        self.assertTrue(rows[0]["repo"])
        expected = {
            "ok": True,
            "value": {"repo": rows[0]["repo"], "project": "from-config"},
        }
        self.assertEqual(identity, expected)
        self.assertEqual(keyless, expected)
        self.assertEqual(run.identity, expected)
        self.assertEqual(lookups, [])

    def test_run_identity_without_a_project_returns_the_error(self):
        lookups = []
        with self.api.Run(
            tool="decidr",
            model="jev",
            agent_role="contract",
            config_dir=self.directory.name,
            keyring_lookup=lookups.append,
        ) as run:
            self.assertEqual(self.error(run.identity)["id"], "config.missing_project")
        self.assertEqual(lookups, [])

    def git_repository(self, name):
        root = Path(self.directory.name) / name
        settings = root / ".sc" / "sc-agent"
        settings.mkdir(parents=True)
        for command in (
            ["init", "--quiet"],
            ["remote", "add", "origin", f"https://example.invalid/org/{name}.git"],
        ):
            subprocess.run(["git", *command], cwd=root, check=True, timeout=20)
        (settings / "decidr.json").write_text(
            json.dumps({"project": f"project-{name}"})
        )
        return root

    def test_run_repository_root_names_the_recorded_repository(self):
        working, named = self.git_repository("working"), self.git_repository("named")
        with (
            server([(200, {}, ANSWER)]) as (url, _received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
            chdir(working),
        ):
            # A provider address is accepted only from global configuration.
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                agent_role="contract",
                repository_root=str(named),
            ) as run:
                identity = run.identity
                got = run.send(REQUEST)
        self.assertTrue(got["ok"], got)
        repository = "example.invalid/org/named"
        self.assertEqual(
            identity,
            {"ok": True, "value": {"repo": repository, "project": "project-named"}},
        )
        rows = stored_sessions(self.directory.name)
        self.assertEqual(
            [(row["repo"], row["project"]) for row in rows],
            [(repository, "project-named")],
        )

    def test_a_repository_root_that_is_not_a_directory_is_returned(self):
        root = Path(self.directory.name)
        (root / "file").write_text("")
        for name in ("missing", "file"):
            with self.subTest(name=name):
                run = self.api.Run(
                    tool="decidr",
                    agent_role="contract",
                    project="contract",
                    repository_root=str(root / name),
                )
                for result in (run.identity, run.send(REQUEST), run.close()):
                    detail = self.error(result)
                    self.assertEqual(detail["id"], "config.repo")
                    self.assertIn(name, detail["message"])
        self.assertFalse((root / SESSION_DATABASE).exists())

    def check_bad_requests(self, send_batch):
        def failing():
            yield REQUEST
            raise ValueError("controlled iteration failure")

        for requests, extra, message in (
            (7, {}, "iterable"),
            ([REQUEST, 7], {}, "Request"),
            (failing(), {}, "controlled iteration failure"),
            ([REQUEST], {"on_result": 7}, "callable"),
        ):
            with self.subTest(message=message):
                detail = self.error(send_batch(requests, **extra))
                self.assertEqual(detail["id"], "sc_agent.invalid_option")
                self.assertIn(message, detail["message"])

    def test_run_send_batch_returns_bad_requests_as_values(self):
        with self.api.Run(
            tool="decidr",
            project="contract",
            agent_role="contract",
            config_dir=self.directory.name,
        ) as run:
            self.check_bad_requests(run.send_batch)

    def test_one_shot_send_batch_returns_bad_requests_as_values(self):
        package = importlib.import_module("sc_agent")
        options = {
            "project": "contract",
            "agent_role": "contract",
            "config_dir": self.directory.name,
        }
        self.check_bad_requests(
            lambda requests, **extra: package.send_batch(requests, **extra, **options)
        )

    def test_run_send_returns_a_wrong_typed_request_as_a_value(self):
        with self.api.Run(
            tool="decidr",
            project="contract",
            agent_role="contract",
            config_dir=self.directory.name,
        ) as run:
            detail = self.error(run.send(7))
        self.assertEqual(detail["id"], "sc_agent.invalid_option")
        self.assertIn("Request", detail["message"])

    def test_one_shot_send_returns_a_constructor_refusal_as_a_value(self):
        package = importlib.import_module("sc_agent")
        detail = self.error(
            package.send(REQUEST, agent_role="contract", sleep="not callable")
        )
        self.assertEqual(detail["id"], "sc_agent.invalid_option")
        self.assertIn("callback must be callable", detail["message"])

    def test_one_shot_send_returns_a_wrong_typed_request_as_a_value(self):
        package = importlib.import_module("sc_agent")
        detail = self.error(
            package.send(7, agent_role="contract", config_dir=self.directory.name)
        )
        self.assertEqual(detail["id"], "sc_agent.invalid_option")

    def test_config_dir_does_not_move_the_database(self):
        root = Path(self.directory.name)
        config, home = root / "config", root / "home"
        config.mkdir()
        with (
            server([(200, {}, ANSWER)]) as (url, received),
            patch.dict(
                os.environ,
                {"SC_AGENT_HOME": str(home), "FAKE_PROVIDER_KEY": "contract-secret"},
            ),
        ):
            configure_fake_provider(config, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                project="contract",
                agent_role="contract",
                config_dir=str(config),
            ) as run:
                self.assertTrue(run.send(REQUEST)["ok"])
            default = self.api.reader()["value"].query(
                "SELECT session_id FROM responses"
            )
        self.assertEqual(len(default["value"]), 1, default)
        self.assertTrue((home / SESSION_DATABASE).is_file())
        self.assertEqual(list(config.rglob("*.sqlite3")), [])

    def test_bad_call_signatures_return_errors(self):
        run = self.api.Run(
            tool="decidr", agent_role="contract", config_dir=self.directory.name
        )
        self.addCleanup(run.__exit__, None, None, None)
        functions = [
            self.api.logger,
            self.api.log,
            self.api.flush,
            self.api.digest,
            run.send,
            run.send_batch,
            self.sitr.languages,
            self.sitr.queries,
            self.sitr.query,
            self.sitr.run,
            run.cancel,
        ]
        for function in functions:
            for args, kwargs in [((), {"bogus": 1}), ((None,) * 20, {})]:
                with self.subTest(function=function.__name__, args=args, kwargs=kwargs):
                    if function in (
                        self.sitr.languages,
                        self.sitr.queries,
                        self.sitr.query,
                        self.sitr.run,
                    ):
                        self.assertEqual(
                            self.error(function(*args, **kwargs))["id"],
                            "sc_agent.invalid_option",
                        )
                    else:
                        with self.assertRaisesRegex(
                            TypeError, "argument|positional|bogus"
                        ):
                            function(*args, **kwargs)
        for function, args, kwargs in [
            (run.send, ({},), {"bogus": 1}),
            (run.send_batch, ([],), {"bogus": 1}),
            (run.send, ({},), {"request": {}}),
            (run.send_batch, ([{}],), {"requests": [{}]}),
            (run.sends_to, ("x",), {"provider": "x"}),
            (self.api.log, (None, {}, None), {}),
            (self.sitr.languages, (1,), {}),
            (self.api.logger, ("a", "b"), {}),
            (self.api.digest, ({},), {"request": {}}),
        ]:
            with self.subTest(function=function.__name__):
                if function is self.sitr.languages:
                    self.assertEqual(
                        self.error(function(*args, **kwargs))["id"],
                        "sc_agent.invalid_option",
                    )
                else:
                    with self.assertRaisesRegex(
                        TypeError, "argument|positional|multiple|bogus"
                    ):
                        function(*args, **kwargs)

    def test_run_methods_explicitly_flush_success_and_error_results(self):
        run = self.api.Run(
            tool="decidr",
            project="contract",
            agent_role="contract",
            config_dir=self.directory.name,
        )
        run.__exit__(
            None, None, None
        )  # Closed sink: background writes cannot produce this oracle.
        self.assertEqual(self.error(run.cancel())["id"], "log.flush")
        for value in (run.send("not JSON"), run.send_batch(["not JSON"])):
            detail = self.error(value)
            self.assertEqual(detail["id"], "decision.request_parse")
            self.assertIn("log.flush", detail["message"])
        self.assertEqual(
            self.error(run.send_batch(None))["id"], "sc_agent.invalid_option"
        )
        detail = self.error(run.send(None))
        self.assertEqual(detail["id"], "sc_agent.invalid_option")
        self.assertIn("log.flush", detail["message"])
        for function, message in ((run.sends_to, "str"),):
            with self.assertRaisesRegex(TypeError, message):
                function(None)

    def test_signature_error_survives_an_invalid_logger(self):
        detail = self.error(self.sitr.queries(bogus=1, general_log=object()))
        self.assertEqual(detail["id"], "sc_agent.invalid_option")
        self.assertIn("bogus", detail["message"])
        self.assertIn("Logger", detail["message"])
        self.assertIn("log.write", detail["message"])

    def test_invalid_logger_preserves_run_creation_error(self):
        run = self.api.Run(
            tool="decidr",
            tool_version="test",
            model="no-such-model",
            agent_role="contract",
            general_log=object(),
        )
        result = run.send({})
        detail = self.error(result)
        self.assertEqual(detail["id"], "config.logger")
        self.assertIn("Logger", detail["message"])

    def test_bad_signature_raises_without_logging_to_injected_logger(self):
        logger = self.api.logger("decidr")["value"]
        with self.assertRaisesRegex(TypeError, "bogus"):
            self.api.Run(
                tool="decidr", bogus=1, general_log=logger, agent_role="contract"
            )
        path = Path(self.directory.name) / "logs/decidr.log.jsonl"
        rows = [
            json.loads(line)
            for line in (path.read_text() if path.exists() else "").splitlines()
        ]
        self.assertFalse(
            any(row["fields"].get("id") == "sc_agent.invalid_option" for row in rows)
        )

    def test_failed_request_uses_general_log_root_without_session_rows(self):
        root = Path(self.directory.name)
        (root / "decidr.json").write_text(json.dumps({"project": "contract"}))
        code = r"""
import json, sys
from pathlib import Path
import sc_agent.decidr as sc_agent
import sc_agent.sitr as sitr
root = Path(sys.argv[1])
with sc_agent.Run(tool="decidr", model="jev", project="contract", agent_role="contract", config_dir=str(root), keyring_lookup=lambda *args: "") as run_1:
    result = run_1.send({})
assert not result["ok"], result
assert (root / "logs/decidr.log.jsonl").is_file()
opened = sc_agent.reader(str(root))
assert opened["ok"], opened
got = opened["value"].query("SELECT session_id FROM responses")
assert got == {"ok": True, "value": []}, got
events = [json.loads(line) for line in (root / "logs/decidr.log.jsonl").read_text().splitlines()]
assert sum(event["fields"].get("id") == result["error"]["id"] for event in events) == 1, events
"""
        got = subprocess.run(
            [sys.executable, "-c", code, str(root)],
            env=dict(os.environ),
            cwd=root,
            text=True,
            capture_output=True,
            timeout=20,
        )
        self.assertEqual(got.returncode, 0, got.stderr)

    def test_default_logs_and_option_errors_once(self):
        code = r"""
import json, sys
from pathlib import Path
import sc_agent.decidr as sc_agent
import sc_agent.sitr as sitr
root = Path(sys.argv[1])
def send():
    with sc_agent.Run(tool="decidr", project="test", agent_role="test", config_dir=str(root)) as run:
        return run.send("not JSON")
calls = [send, sitr.languages]
if sys.argv[2] == "sitr-first": calls.reverse()
for call in calls: call()
with sc_agent.Run(tool="decidr", timeout_secs=float("nan"), agent_role="test", config_dir=str(root)) as run_1:
    run_1.send("{}")
with sc_agent.Run(tool="decidr", workers=0, agent_role="test", config_dir=str(root)) as run_2:
    run_2.send_batch([])
for name in ("decidr", "sitr"):
    assert (root / "logs" / (name + ".log.jsonl")).is_file()
rows = [json.loads(line) for line in (root / "logs/decidr.log.jsonl").read_text().splitlines()]
for identity in ("decision.request_parse", "decidr.invalid_request_timeout", "decidr.invalid_workers"):
    assert sum(row["fields"].get("id") == identity for row in rows) == 1, rows
"""
        for order in ("decidr-first", "sitr-first"):
            with self.subTest(order=order), tempfile.TemporaryDirectory() as folder:
                env = {
                    "PATH": os.defpath,
                    "GIT_CEILING_DIRECTORIES": str(
                        Path(self.directory.name).parent.resolve()
                    ),
                    "SC_AGENT_HOME": folder,
                    "DECIDR_LOG_ROOT": folder,
                    "SITR_LOG_ROOT": folder,
                }
                got = subprocess.run(
                    [sys.executable, "-c", code, folder, order],
                    env=env,
                    cwd=folder,
                    text=True,
                    capture_output=True,
                    timeout=20,
                )
                self.assertEqual(got.returncode, 0, got.stderr)

    def test_callback_exception_is_a_returned_error_with_its_message(self):
        # REQ-SAG-0016: caller exceptions must not vanish behind an ok return.
        def completed(index, value):
            raise ValueError("controlled caller failure")

        with (
            server([(200, {}, ANSWER)]) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                workers=1,
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=self.api.logger("decidr")["value"],
            ) as run_3:
                got = run_3.send_batch([REQUEST] * 3, on_result=completed)
        error = self.error(got)
        self.assertEqual(error["id"], "sc_agent.callback")
        self.assertIn("ValueError: controlled caller failure", error["message"])
        self.assertEqual(len(received), 1)
        rows = stored_sessions(Path.cwd())
        self.assertEqual(len(rows), 1)
        self.assertTrue(rows[0]["ok"])
        self.assertEqual(rows[0]["result"]["answers"], ANSWER["answers"])

    def test_a_result_python_cannot_load_is_an_error_value(self):
        # REQ-SAG-0002: the loader's error is returned, not dropped as None.
        with patch("json.loads", side_effect=ValueError("controlled loader failure")):
            got = self.sitr.languages()
        error = self.error(got)
        self.assertEqual(error["id"], "sc_agent.result_load")
        self.assertEqual(set(error), {"id", "message", "action", "category"})
        self.assertIn("controlled loader failure", error["message"])
        self.assertIn('"ok":true', error["message"])

    def test_a_key_is_never_sent_to_a_plain_http_host_that_is_not_loopback(self):
        # REQ-SAG-0013. The refusal comes before any connection or keyring lookup.
        lookups = []
        configure_fake_provider(self.directory.name, "http://192.0.2.1/v1")
        with patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}):
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=self.api.logger("decidr")["value"],
                keyring_lookup=lookups.append,
            ) as run_4:
                got = run_4.send(json.dumps(REQUEST))
        error = self.error(got)
        self.assertEqual(error["id"], "http.key_on_plain_http")
        self.assertNotIn("contract-secret", json.dumps(got))
        self.assertEqual(lookups, [])

    def test_cancel_ends_a_send_whose_reply_has_not_arrived(self):
        # REQ-SAG-0011: a send in flight is abandoned on cancel, not waited out to its timeout.
        release, arrived, expired = (
            threading.Event(),
            threading.Event(),
            threading.Event(),
        )

        def respond(body):
            arrived.set()
            if not release.wait(timeout=20):
                expired.set()
                expired_backstops.append("respond release.wait(20)")
            return 200, {}, ANSWER

        results = []
        expired_backstops = []
        with (
            server([None], respond) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=self.api.logger("decidr")["value"],
                timeout_secs=60.0,
            ) as run:

                def send():
                    results.append(run.send(json.dumps(REQUEST)))

                call = threading.Thread(target=send, daemon=True)

                def diagnostics():
                    sessions = session_diagnostics(self.directory.name)
                    return f"received={received!r}; results={results!r}; sessions={sessions!r}"

                try:
                    call.start()
                    self.assertTrue(
                        arrived.wait(timeout=10),
                        f"arrived.wait(10) backstop expired; {diagnostics()}",
                    )
                    run.cancel()
                    call.join(timeout=5)
                    self.assertFalse(
                        call.is_alive(),
                        f"call.join(5) backstop expired; {diagnostics()}",
                    )
                finally:
                    run.cancel()
                    release.set()
                    if call.is_alive():
                        call.join(timeout=10)
                        self.assertFalse(
                            call.is_alive(),
                            f"cleanup call.join(10) backstop expired; {diagnostics()}; "
                            f"expired_backstops={expired_backstops!r}",
                        )
        state = f"{diagnostics()}; expired_backstops={expired_backstops!r}"
        self.assertFalse(
            expired.is_set(), f"respond release.wait(20) backstop expired; {state}"
        )
        self.assertEqual(len(received), 1)
        self.assertEqual(len(results), 1)
        self.assertEqual(self.error(results[0])["id"], "decision.cancelled")

    def test_log_returns_an_event_the_logger_refuses(self):
        # REQ-SAG-0002: the logger's refusal is returned, not reported as ok.
        logger = self.api.logger("decidr")["value"]
        error = self.error(
            self.api.log(logger, {"service": "not-decidr", "action": "contract"})
        )
        self.assertEqual(error["id"], "log.write")
        self.assertIn("service", error["message"])
        self.assertTrue(self.api.log(logger, {"action": "contract"})["ok"])

    def test_oversized_requests_and_nonpositive_workers_are_typed_refusals(self):
        calls = []

        def keyring(name):
            calls.append(name)
            return "unused"

        kwargs = dict(
            project="contract",
            agent_role="contract",
            config_dir=self.directory.name,
            general_log=self.api.logger("decidr")["value"],
            base_url="http://127.0.0.1:1/v1",
            keyring_lookup=keyring,
        )
        for workers in (-1, 0):
            with self.api.Run(tool="decidr", workers=workers, **kwargs) as run_24:
                self.assertEqual(
                    self.error(run_24.send_batch([]))["id"], "decidr.invalid_workers"
                )
        with self.assertRaisesRegex(TypeError, "real number"):
            self.api.Run(tool="decidr", timeout_secs="bad", **kwargs)
        self.assertEqual(calls, [])

    def test_key_precedence_and_redaction_through_send(self):
        keyring_calls = []

        def keyring(name):
            keyring_calls.append(name)
            return "keyring-key"

        logger = self.api.logger("decidr")["value"]
        dotenv = Path.cwd() / ".env"
        dotenv.write_text("FAKE_PROVIDER_KEY=dotenv-key\n")
        for source, expected in (
            ("env", "env-key"),
            ("dotenv", "dotenv-key"),
            ("keyring", "keyring-key"),
        ):
            if source == "env":
                os.environ["FAKE_PROVIDER_KEY"] = expected
            else:
                os.environ.pop("FAKE_PROVIDER_KEY", None)
            if source == "keyring":
                dotenv.unlink()
            with server([(200, {}, ANSWER)]) as (url, received):
                configure_fake_provider(self.directory.name, url)
                with self.api.Run(
                    tool="decidr",
                    model="fake-model",
                    project="contract",
                    agent_role="contract",
                    config_dir=self.directory.name,
                    general_log=logger,
                    keyring_lookup=keyring,
                    cache=False,
                ) as run_16:
                    value = run_16.send(json.dumps(REQUEST))
            self.assertTrue(value["ok"], value)
            self.assertEqual(received[0][1]["authorization"], "Bearer " + expected)
            self.assertNotIn(expected, json.dumps(value))
        self.assertEqual(keyring_calls, ["FAKE_PROVIDER_KEY"])
        for log in Path.cwd().rglob("*.jsonl"):
            for secret in ("env-key", "dotenv-key", "keyring-key"):
                self.assertNotIn(secret, log.read_text())

    def test_missing_project_sends_nothing_and_writes_no_session(self):
        with (
            patch.dict(os.environ, {"TYPESAFE_API_KEY": "contract-secret"}),
            server([], respond=lambda body: (200, {}, ANSWER)) as (url, received),
        ):
            with self.api.Run(
                tool="decidr", agent_role="contract", config_dir=self.directory.name
            ) as run_6:
                result = run_6.send(REQUEST)
        self.assertEqual(self.error(result)["id"], "config.missing_project")
        self.assertEqual(received, [])
        self.assertEqual(stored_sessions(self.directory.name), [])

    def test_project_precedence_through_session_paths(self):
        initialized = subprocess.run(
            ["git", "init", "--quiet"], capture_output=True, text=True, timeout=20
        )
        self.assertEqual(initialized.returncode, 0, initialized.stderr)
        root = Path.cwd()
        local = root / ".sc/sc-agent"
        global_dir = root / "global"
        local.mkdir(parents=True)
        global_dir.mkdir()
        places = [
            (local / "decidr.json", "local-cli"),
            (local / "sc-agent.json", "local-shared"),
            (global_dir / "decidr.json", "global-cli"),
            (global_dir / "sc-agent.json", "global-shared"),
        ]
        for path, project in places:
            path.write_text(json.dumps({"project": project}))
        os.environ["FAKE_PROVIDER_KEY"] = "contract-secret"
        logger = self.api.logger("decidr")["value"]
        observed = []
        with server([(200, {}, ANSWER)] * 6) as (url, received):
            configure_fake_provider(global_dir, url, filename="sc-agent.json")
            for i, project in enumerate(
                (
                    "flag",
                    "environment",
                    "local-cli",
                    "local-shared",
                    "global-cli",
                    "global-shared",
                )
            ):
                if i < 2:
                    os.environ["SC_PROJECT"] = "environment"
                else:
                    os.environ.pop("SC_PROJECT", None)
                if i >= 3:
                    places[i - 3][0].unlink()
                with self.api.Run(
                    tool="decidr",
                    model="fake-model",
                    project="flag" if i == 0 else None,
                    agent_role="contract",
                    config_dir=str(global_dir),
                    general_log=logger,
                    cache=False,
                ) as run_17:
                    result = run_17.send(json.dumps(REQUEST))
                self.assertTrue(result["ok"], result)
                observed.append(project)
            places[-1][0].unlink()
            with self.api.Run(
                tool="decidr",
                agent_role="contract",
                config_dir=str(global_dir),
                general_log=logger,
            ) as run_18:
                error = self.error(run_18.send(json.dumps(REQUEST)))
        for place in ("--project", "SC_PROJECT", "decidr.json", "sc-agent.json"):
            self.assertIn(place, error["message"])
        rows = stored_sessions(root)
        self.assertEqual(sorted(row["project"] for row in rows), sorted(observed))

    def test_bad_input_types_raise_for_decidr_and_return_values_for_sitr(self):
        with self.api.Run(
            tool="decidr", agent_role="contract", config_dir=self.directory.name
        ) as run:
            for function, args in (
                (self.api.digest, (None,)),
                (self.api.logger, (None,)),
                (self.api.log, (None, None)),
            ):
                with self.subTest(function=function.__name__):
                    with self.assertRaisesRegex(TypeError, "argument|str|dict"):
                        function(*args)
            for send in (run.send, run.send_batch):
                self.assertEqual(
                    self.error(send(None))["id"], "sc_agent.invalid_option"
                )
        self.error(self.sitr.languages(general_log=42))
        self.error(self.sitr.query(None, None, None))

    def test_sitr_capture_contract(self):
        with patch.dict(os.environ, {"SITR_LOG_ROOT": self.directory.name}):
            logger = self.api.logger("sitr")["value"]
            source = (
                "fn choose(x: Option<i32>) { match x { Some(0) => (), None => () } }"
            )
            result = self.sitr.run("rust", "match-arms", source, general_log=logger)
            self.assertTrue(result["ok"], result)
            self.assertEqual([c["text"] for c in result["value"]], ["Some(0)", "None"])
            self.assertEqual(
                set(result["value"][0]),
                {"name", "text", "start_line", "end_line", "start_byte", "end_byte"},
            )
            self.assertEqual(result["value"][0]["start_line"], 1)
            arbitrary = self.sitr.query(
                "rust",
                source,
                "(function_item name: (identifier) @name)",
                general_log=logger,
            )
            self.assertTrue(arbitrary["ok"], arbitrary)
            self.assertEqual(arbitrary["value"][0]["text"], "choose")
            self.assertEqual(
                self.error(self.sitr.queries("cobol", general_log=logger))["id"],
                "treesitter.unknown_language",
            )
        self.error(self.sitr.queries(None))
        self.error(self.sitr.query(None, None, None))
        self.error(self.sitr.run(None, None, None))

    def test_bad_provider_and_options(self):
        with self.assertRaisesRegex(TypeError, "provider"):
            self.api.Run(tool="decidr", agent_role="contract", provider="unknown")
        for options in (
            {"timeout_secs": -1},
            {"timeout_secs": float("nan")},
            {"model": "unknown"},
        ):
            with self.api.Run(
                tool="decidr",
                project="test",
                agent_role="contract",
                config_dir=self.directory.name,
                **options,
            ) as run_19:
                self.error(run_19.send(json.dumps(REQUEST)))
        for workers in (-1, 0):
            with self.api.Run(
                tool="decidr", workers=workers, agent_role="contract"
            ) as run_20:
                self.error(run_20.send_batch([]))

    def test_typed_answers(self):
        cases = (
            ({"type": "noul"}, {"type": "noul", "noul": 0.1234567890123}),
            (
                {"type": "score", "criteria": ["low", "high"]},
                {
                    "type": "score",
                    "score": 0.73123456789,
                    "confidence": 0.8123456789,
                    "legend": {"0": "low", "1": "high"},
                    "probabilities": {"0": 0.3, "1": 0.7},
                },
            ),
            (
                {"type": "box"},
                {
                    "type": "box",
                    "box": {
                        "top": 0.123456789,
                        "bottom": 0.9,
                        "left": 0.2,
                        "right": 0.8,
                    },
                    "confidence": None,
                },
            ),
        )
        for question, answer in cases:
            with (
                self.subTest(question=question),
                server([(200, {}, {"answers": {"q": answer}})]) as (url, received),
                patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
            ):
                configure_fake_provider(self.directory.name, url)
                with self.api.Run(
                    tool="decidr",
                    model="fake-model",
                    project="contract",
                    agent_role="contract",
                    config_dir=self.directory.name,
                    general_log=self.api.logger("decidr")["value"],
                ) as run_21:
                    got = run_21.send(
                        json.dumps({"state": "evidence", "questions": {"q": question}})
                    )
                self.assertTrue(got["ok"], got)
                self.assertEqual(got["value"]["answers"]["q"], answer)

    def test_digest_contains_information_and_only_selected_question(self):
        got = self.api.digest(REQUEST, "q")
        self.assertTrue(got["ok"])
        changed = {**REQUEST, "state": "different"}
        self.assertNotEqual(got, self.api.digest(changed, "q"))
        with_other = {
            **REQUEST,
            "questions": {**REQUEST["questions"], "other": REQUEST["questions"]["q"]},
        }
        self.assertEqual(got, self.api.digest(with_other, "q"))

    def test_caller_tool_names_default_binding_logs(self):
        with (
            tempfile.TemporaryDirectory() as folder,
            patch.dict(
                os.environ,
                {
                    "MY_TOOL_LOG_ROOT": folder,
                    "BORROWED_LOG_ROOT": folder,
                    "DECIDR_LOG_ROOT": folder,
                    "SITR_LOG_ROOT": folder,
                },
            ),
        ):
            self.assertTrue(self.api.digest(REQUEST, "q", tool="my-tool")["ok"])
            self.assertTrue(self.sitr.languages(tool="my-tool")["ok"])
            self.assertTrue(self.sitr.queries("rust", tool="my-tool")["ok"])
            self.assertTrue(
                self.sitr.query(
                    "rust", "fn f() {}", "(function_item) @f", tool="my-tool"
                )["ok"]
            )
            self.assertTrue(
                self.sitr.run("rust", "match-arms", "fn f() {}", tool="my-tool")["ok"]
            )
            with self.assertRaisesRegex(TypeError, "str"):
                self.api.logger(None, tool="my-tool")
            with self.assertRaisesRegex(TypeError, "Logger"):
                self.api.flush(None, tool="my-tool")
            with self.assertRaisesRegex(TypeError, "dict"):
                self.api.digest(None, "q", tool="my-tool")
            self.assertEqual(
                self.error(self.sitr.queries("not-a-language", tool="my-tool"))["id"],
                "treesitter.unknown_language",
            )
            for function in (self.api.logger, self.api.log, self.api.flush):
                with self.subTest(function=function.__name__):
                    with self.assertRaisesRegex(TypeError, "bogus"):
                        function(bogus=1, tool="my-tool")
            log = Path(folder) / "logs/my-tool.log.jsonl"
            events = [json.loads(line) for line in log.read_text().splitlines()]
            self.assertTrue(events)
            self.assertTrue(all(event["service"] == "my-tool" for event in events))
            self.assertFalse((Path(folder) / "logs/decidr.log.jsonl").exists())
            self.assertFalse((Path(folder) / "logs/sitr.log.jsonl").exists())
            borrowed = self.api.logger("borrowed")["value"]
            self.assertTrue(
                self.sitr.languages(general_log=borrowed, tool="my-tool")["ok"]
            )
            self.assertTrue(self.api.flush(borrowed)["ok"])
            events = [
                json.loads(line)
                for line in (Path(folder) / "logs/borrowed.log.jsonl")
                .read_text()
                .splitlines()
            ]
            self.assertTrue(events)
            self.assertTrue(all(event["service"] == "borrowed" for event in events))

    def test_native_logger_shared_with_sitr(self):
        with tempfile.TemporaryDirectory() as folder:
            previous = os.environ.get("T_LOG_ROOT")
            os.environ["T_LOG_ROOT"] = folder
            try:
                logger = self.api.logger("t")["value"]
                self.assertTrue(
                    self.api.log(
                        logger,
                        {
                            "action": "python.own",
                            "target": "consumer",
                            "correlation_id": "contract-id",
                            "fields": {"source": "python"},
                        },
                    )["ok"]
                )
                with self.api.Run(
                    tool="decidr",
                    config_dir=folder,
                    project="contract",
                    agent_role="contract",
                    general_log=logger,
                ) as run_23:
                    self.error(run_23.send("not JSON"))
                self.assertTrue(self.sitr.languages(general_log=logger)["ok"])
                self.assertTrue(self.api.flush(logger)["ok"])
                text = (Path(folder) / "logs/t.log.jsonl").read_text()
                own = next(
                    json.loads(line)
                    for line in text.splitlines()
                    if json.loads(line)["action"] == "python.own"
                )
                self.assertEqual(
                    (own["target"], own["correlation_id"]), ("consumer", "contract-id")
                )
                self.assertIn("sitr", text)
                self.assertIn("decision.request_parse", text)
                self.assertFalse((Path(folder) / "logs/decidr.log.jsonl").exists())
                self.assertFalse((Path(folder) / "logs/sitr.log.jsonl").exists())
            finally:
                if previous is None:
                    del os.environ["T_LOG_ROOT"]
                else:
                    os.environ["T_LOG_ROOT"] = previous

    def test_provider_wire_shapes(self):
        cases = (
            ("typesafe", "jev", ANSWER, "/v1/systemone"),
            (
                "anthropic",
                "haiku",
                {"content": [{"type": "text", "text": json.dumps(ANSWER)}]},
                "/v1/messages",
            ),
            (
                "openai",
                "luna",
                {"choices": [{"message": {"content": json.dumps(ANSWER)}}]},
                "/v1/chat/completions",
            ),
            (
                "openrouter",
                "haiku",
                {"choices": [{"message": {"content": json.dumps(ANSWER)}}]},
                "/v1/chat/completions",
            ),
            (
                "together",
                "luna",
                {"choices": [{"message": {"content": json.dumps(ANSWER)}}]},
                "/v1/chat/completions",
            ),
            (
                "nous",
                "custom-id",
                {"choices": [{"message": {"content": json.dumps(ANSWER)}}]},
                "/v1/chat/completions",
            ),
        )
        for provider, model, answer, path in cases:
            with (
                self.subTest(provider=provider),
                tempfile.TemporaryDirectory() as directory,
                server([(200, {}, answer)]) as (url, received),
            ):
                variable = "FAKE_PROVIDER_KEY"
                with patch.dict(
                    os.environ,
                    {"DECIDR_LOG_ROOT": directory, variable: "contract-secret"},
                ):
                    expected_id = {
                        "typesafe": "jev-latest",
                        "anthropic": "claude-haiku-5-5",
                        "openai": "gpt-6-luna",
                        "openrouter": "anthropic/claude-haiku-5.5",
                        "together": "openai/gpt-6-luna",
                        "nous": "custom-id",
                    }[provider]
                    wire = (
                        "systemone"
                        if provider == "typesafe"
                        else "messages"
                        if provider == "anthropic"
                        else "chat/completions"
                    )
                    configure_fake_provider(
                        directory, url, wire=wire, model_id=expected_id
                    )
                    model = "fake-model"
                    with self.api.Run(
                        tool="decidr",
                        model=model,
                        project="contract",
                        agent_role="contract",
                        config_dir=directory,
                        general_log=self.api.logger("decidr")["value"],
                    ) as run:
                        result = run.send(json.dumps(REQUEST))
                self.assertTrue(result["ok"], result)
                self.assertEqual(result["value"]["answers"], ANSWER["answers"])
                self.assertEqual(received[0][0], path)
                body = received[0][2]
                expected = {
                    "typesafe": "jev-latest",
                    "anthropic": "claude-haiku-5-5",
                    "openai": "gpt-6-luna",
                    "openrouter": "anthropic/claude-haiku-5.5",
                    "together": "openai/gpt-6-luna",
                    "nous": "custom-id",
                }
                self.assertEqual(body["model"], expected[provider])
                if provider == "anthropic":
                    self.assertIn("output_config", body)
                elif provider != "typesafe":
                    self.assertIn("response_format", body)
                self.assertNotIn("contract-secret", json.dumps(result))
                for log in Path(directory).rglob("*.jsonl"):
                    self.assertNotIn("contract-secret", log.read_text())

    def test_busy_retry_and_auth_quota_redaction(self):
        for status, body, expected in (
            (429, {"error": {"type": "insufficient_quota"}}, "http.quota_exhausted"),
            (401, {"error": "bad contract-secret"}, "http.auth"),
        ):
            with (
                self.subTest(status=status),
                tempfile.TemporaryDirectory() as directory,
                server([(status, {}, body)]) as (url, received),
                patch.dict(
                    os.environ,
                    {
                        "DECIDR_LOG_ROOT": directory,
                        "FAKE_PROVIDER_KEY": "contract-secret",
                    },
                ),
            ):
                configure_fake_provider(directory, url)
                with self.api.Run(
                    tool="decidr",
                    model="fake-model",
                    project="contract",
                    agent_role="contract",
                    config_dir=directory,
                    general_log=self.api.logger("decidr")["value"],
                ) as run_22:
                    result = run_22.send(json.dumps(REQUEST))
                error = self.error(result)
                self.assertEqual(error["id"], expected)
                self.assertEqual(
                    error["category"], "auth" if status == 401 else "quota"
                )
                self.assertEqual(len(received), 1)
                self.assertNotIn("contract-secret", json.dumps(result))
        waits = []
        with (
            tempfile.TemporaryDirectory() as directory,
            server(
                [(429, {"Retry-After": "0.125"}, {"error": "busy"}), (200, {}, ANSWER)]
            ) as (url, received),
            patch.dict(
                os.environ,
                {"DECIDR_LOG_ROOT": directory, "FAKE_PROVIDER_KEY": "contract-secret"},
            ),
        ):
            configure_fake_provider(directory, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                project="contract",
                agent_role="contract",
                config_dir=directory,
                general_log=self.api.logger("decidr")["value"],
                sleep=waits.append,
            ) as run_8:
                got = run_8.send(json.dumps(REQUEST))
            self.assertTrue(got["ok"], got)
            self.assertEqual(waits, [0.125])
            self.assertEqual(received[0][2], received[1][2])

    def test_sleep_callback_failure_only_fails_its_batch_request(self):
        waits = []

        def rejected(delay):
            waits.append(delay)
            raise ValueError("controlled sleep callback refusal")

        replies = [
            (429, {"Retry-After": "0"}, {"error": "provider busy lower body"}),
            (200, {}, ANSWER),
        ]
        with (
            server(replies) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                workers=1,
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=self.api.logger("decidr")["value"],
                sleep=rejected,
            ) as run:
                result = run.send_batch([REQUEST, REQUEST])
        self.assertTrue(result["ok"], result)
        first, second = [item["result"] for item in result["value"]]
        error = self.error(first)
        self.assertEqual(error["id"], "http.provider_busy")
        self.assertEqual(error["attempts"], 1)
        self.assertTrue(error["session_id"])
        self.assertIn("provider busy lower body", error["message"])
        self.assertIn("controlled sleep callback refusal", error["message"])
        self.assertTrue(second["ok"], second)
        self.assertEqual(waits, [0.0])
        self.assertEqual(len(received), 2)
        rows = stored_sessions(self.directory.name)
        self.assertEqual(len(rows), 1)

    def test_sleep_callback_failure_preserves_send_error_without_session_row(self):
        def rejected(_):
            raise ValueError("controlled sleep callback refusal")

        with (
            server(
                [(429, {"Retry-After": "0"}, {"error": "provider busy lower body"})]
            ) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=self.api.logger("decidr")["value"],
                sleep=rejected,
            ) as run:
                result = run.send(REQUEST)
        error = self.error(result)
        self.assertEqual(error["id"], "http.provider_busy")
        self.assertEqual(error["attempts"], 1)
        self.assertTrue(error["session_id"])
        self.assertIn("provider busy lower body", error["message"])
        self.assertIn("controlled sleep callback refusal", error["message"])
        self.assertEqual(len(received), 1)
        self.assertEqual(stored_sessions(self.directory.name), [])

    def test_busy_holdoff_is_per_host_and_exponential(self):
        entered, finished = threading.Event(), threading.Event()
        waits, completed_during_holdoff, results = [], [], []
        logger = self.api.logger("decidr")["value"]

        def sleep(delay):
            waits.append(delay)
            entered.set()
            completed_during_holdoff.append(finished.wait(timeout=10))

        def send(url, wait):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=logger,
                sleep=wait,
            ) as run_9:
                return run_9.send(json.dumps(REQUEST))

        def diagnostics():
            sessions = session_diagnostics(self.directory.name)
            return (
                f"first requests={first_received!r}; second requests={second_received!r}; "
                f"waits={waits!r}; results={results!r}; "
                f"completed_during_holdoff={completed_during_holdoff!r}; sessions={sessions!r}"
            )

        with (
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
            server([(429, {}, {}), (429, {}, {}), (200, {}, ANSWER)]) as (
                first,
                first_received,
            ),
            server([(200, {}, ANSWER)], host="localhost") as (second, second_received),
        ):
            worker = threading.Thread(
                target=lambda: results.append(send(first, sleep)), daemon=True
            )
            worker.start()
            try:
                self.assertTrue(
                    entered.wait(timeout=10),
                    f"entered.wait(10) backstop expired; {diagnostics()}",
                )
                other = send(second, lambda _: None)
                self.assertTrue(
                    other.get("ok"),
                    f"second host result failed; {other!r}; {diagnostics()}",
                )
            finally:
                finished.set()
                worker.join(timeout=15)
                self.assertFalse(
                    worker.is_alive(),
                    f"worker.join(15) backstop expired; {diagnostics()}",
                )
        state = diagnostics()
        self.assertEqual(
            completed_during_holdoff,
            [True, True],
            f"finished.wait(10) backstop expired; {state}",
        )
        self.assertEqual(waits, [1, 2])
        self.assertTrue(
            results and isinstance(results[0], dict) and results[0].get("ok"),
            f"first host result failed; {state}",
        )

    def test_session_append_does_not_wait_for_busy_holdoff(self):
        in_flight, holding, persisted = (
            threading.Event(),
            threading.Event(),
            threading.Event(),
        )
        observed = []
        expired_backstops = []
        read_errors = []
        busy_replies = 0

        def respond(body):
            nonlocal busy_replies
            if body["state"] == "finished":
                in_flight.set()
                if not holding.wait(timeout=10):
                    expired_backstops.append("holding.wait(10)")
                    return 500, {}, {}
                return 200, {}, ANSWER
            if not in_flight.wait(timeout=10):
                expired_backstops.append("in_flight.wait(10)")
                return 500, {}, {}
            busy_replies += 1
            return (429, {}, {}) if busy_replies == 1 else (200, {}, ANSWER)

        def sleep(_):
            holding.set()
            if not persisted.wait(timeout=10):
                expired_backstops.append("persisted.wait(10)")
                observed.append(False)
            else:
                observed.append(True)

        def completed(index, value):
            if index == 0 and value["ok"]:
                try:
                    rows = stored_sessions(self.directory.name)
                except AssertionError as error:
                    read_errors.append(str(error))
                    return
                if any(row["request"]["state"] == "finished" for row in rows):
                    persisted.set()

        with (
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
            server([None] * 3, respond) as (url, received),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                workers=2,
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                sleep=sleep,
                general_log=self.api.logger("decidr")["value"],
            ) as run_10:
                got = run_10.send_batch(
                    [
                        json.dumps({**REQUEST, "state": state})
                        for state in ("finished", "busy")
                    ],
                    on_result=completed,
                )
        sessions = session_diagnostics(self.directory.name)
        diagnostics = (
            f"got={got!r}; received={received!r}; observed={observed!r}; "
            f"expired_backstops={expired_backstops!r}; read_errors={read_errors!r}; sessions={sessions!r}"
        )
        self.assertTrue(got.get("ok"), diagnostics)
        self.assertFalse(
            expired_backstops,
            f"event wait backstop(s) expired: {expired_backstops!r}; {diagnostics}",
        )
        items = got.get("value")
        self.assertIsInstance(items, list, diagnostics)
        self.assertTrue(
            all(
                isinstance(item, dict) and item.get("result", {}).get("ok")
                for item in items
            ),
            diagnostics,
        )
        self.assertEqual(
            observed, [True], f"persistence backstop expired; {diagnostics}"
        )

    def test_batch_indices_and_finish_callbacks(self):
        first_started = threading.Event()
        release_first = threading.Event()
        callbacks = []
        expired_backstops = []

        def respond(body):
            if body["state"] == "0":
                first_started.set()
                if not release_first.wait(timeout=10):
                    expired_backstops.append("release_first.wait(10)")
                    return 500, {}, {"error": "first result was never released"}
            elif not first_started.wait(timeout=10):
                expired_backstops.append("first_started.wait(10)")
                return 500, {}, {"error": "workers did not overlap"}
            return 200, {}, {**ANSWER, "marker": body["state"]}

        def completed(index, result):
            callbacks.append((index, result))
            if index == 1:
                release_first.set()

        with (
            server([None, None], respond) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                workers=2,
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=self.api.logger("decidr")["value"],
            ) as run_11:
                got = run_11.send_batch(
                    [json.dumps({**REQUEST, "state": str(i)}) for i in range(2)],
                    on_result=completed,
                )
        sessions = session_diagnostics(self.directory.name)
        diagnostics = (
            f"got={got!r}; received={received!r}; callbacks={callbacks!r}; "
            f"expired_backstops={expired_backstops!r}; sessions={sessions!r}"
        )
        self.assertTrue(got.get("ok"), diagnostics)
        items = got.get("value")
        self.assertIsInstance(items, list, diagnostics)
        self.assertTrue(
            all(
                isinstance(item, dict) and item.get("result", {}).get("ok")
                for item in items
            ),
            diagnostics,
        )
        self.assertFalse(
            expired_backstops,
            f"batch event backstop(s) expired: {expired_backstops!r}; {diagnostics}",
        )
        self.assertEqual([item["index"] for item in got["value"]], [0, 1])
        self.assertEqual(
            [item["result"]["value"]["marker"] for item in got["value"]], ["0", "1"]
        )
        self.assertEqual([index for index, _ in callbacks], [1, 0])
        self.assertEqual(
            [result["value"]["marker"] for _, result in callbacks], ["1", "0"]
        )
        rows = stored_sessions(self.directory.name)
        self.assertEqual(len(rows), 2)
        for row in rows:
            self.assertEqual(row["project"], "contract")
            self.assertEqual(row["agent_role"], "contract")
            self.assertIn(row["request"]["state"], ["0", "1"])
            self.assertEqual(len(row["session_id"]), 26)
            self.assertIn("q", row["question_digests"])

    def test_cancel_stops_new_requests_and_keeps_finished(self):
        def completed(index, value):
            run.cancel()

        with (
            server([(200, {}, ANSWER)]) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                workers=1,
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=self.api.logger("decidr")["value"],
            ) as run:
                got = run.send_batch([json.dumps(REQUEST)] * 3, on_result=completed)
        self.assertTrue(got["ok"], got)
        self.assertEqual(len(received), 1)
        self.assertEqual([item["index"] for item in got["value"]], [0, 1, 2])
        self.assertTrue(got["value"][0]["result"]["ok"])
        for item in got["value"][1:]:
            self.assertEqual(self.error(item["result"])["id"], "decision.cancelled")
        rows = stored_sessions(Path.cwd())
        self.assertEqual(len(rows), 1)
        self.assertTrue(rows[0]["ok"])
        self.assertEqual(rows[0]["result"]["answers"], ANSWER["answers"])
        self.assertEqual(sum(row["ok"] for row in rows), 1)

    def test_keyboard_interrupt_in_callback_cancels_unfinished_results(self):
        def completed(index, result):
            if index == 0:
                raise KeyboardInterrupt

        with (
            server([(200, {}, ANSWER)]) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                workers=1,
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=self.api.logger("decidr")["value"],
            ) as run_12:
                got = run_12.send_batch([REQUEST] * 3, on_result=completed)
        self.assertTrue(got["ok"], got)
        self.assertEqual(len(received), 1)
        self.assertTrue(got["value"][0]["result"]["ok"])
        self.assertEqual(
            [self.error(item["result"])["id"] for item in got["value"][1:]],
            ["decision.cancelled"] * 2,
        )

    def test_pending_python_interrupt_cancels_inflight_send(self):
        if not INTERRUPT_CHILD:
            env = dict(os.environ, SC_INTERRUPT_CHILD="1")
            command = [
                sys.executable,
                "-m",
                "unittest",
                "discover",
                "-s",
                str(Path(__file__).parent),
                "-p",
                "test_contract.py",
                "-k",
                "test_pending_python_interrupt_cancels_inflight_send",
            ]
            try:
                run = subprocess.run(
                    command, env=env, text=True, capture_output=True, timeout=30
                )
            except subprocess.TimeoutExpired as error:
                self.fail(
                    f"interrupt child timed out; stdout={error.stdout!r}; stderr={error.stderr!r}"
                )
            self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
            return
        previous_handler = signal.signal(signal.SIGINT, signal.default_int_handler)
        self.addCleanup(signal.signal, signal.SIGINT, previous_handler)
        release = threading.Event()
        expired = threading.Event()

        def respond(body):
            _thread.interrupt_main()
            if not release.wait(timeout=20):
                expired.set()
                release.set()
                return (
                    500,
                    {},
                    {"error": "send_batch did not return while reply was withheld"},
                )
            return 200, {}, ANSWER

        with (
            server([None], respond) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                workers=1,
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=self.api.logger("decidr")["value"],
            ) as run_13:
                try:
                    got = run_13.send_batch([REQUEST] * 3)
                finally:
                    release.set()
        self.assertFalse(
            expired.is_set(),
            f"respond release.wait(20) backstop expired; received={received!r}, got={got!r}",
        )
        self.assertTrue(got["ok"], got)
        self.assertEqual(len(received), 1)
        self.assertEqual(
            [self.error(item["result"])["id"] for item in got["value"]],
            ["decision.cancelled"] * 3,
        )
        rows = stored_sessions(Path.cwd())
        self.assertEqual(rows, [])

    def test_repository_identity_uses_origin_and_real_host(self):
        logger = self.api.logger("decidr")["value"]

        def send(url):
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=logger,
                cache=False,
            ) as run_14:
                got = run_14.send(REQUEST)
            self.assertTrue(got["ok"], got)

        with (
            patch.dict(
                os.environ,
                {"FAKE_PROVIDER_KEY": "contract-secret", "HOSTNAME": "not-the-host"},
            ),
            server([(200, {}, ANSWER)] * 5) as (url, _),
        ):
            configure_fake_provider(self.directory.name, url)
            send(url)
            subprocess.run(["git", "init", "--quiet"], check=True, timeout=20)
            subprocess.run(
                [
                    "git",
                    "remote",
                    "add",
                    "origin",
                    "https://github.com/example/project.git",
                ],
                check=True,
                timeout=20,
            )
            send(url)
            for origin in (
                "git@github.com:example/project.git",
                "https://example.com:8443/o/r.git",
                "ssh://git@example.com:2222/o/r.git",
            ):
                subprocess.run(
                    ["git", "remote", "set-url", "origin", origin],
                    check=True,
                    timeout=20,
                )
                send(url)
        rows = stored_sessions(Path.cwd())
        host = subprocess.run(
            ["hostname"], check=True, text=True, capture_output=True, timeout=20
        ).stdout.strip()
        self.assertEqual(
            sorted(row["repo"] for row in rows),
            sorted(
                [
                    f"local/{host}/{Path.cwd().name}",
                    "github.com/example/project",
                    "github.com/example/project",
                    "example.com/o/r",
                    "example.com/o/r",
                ]
            ),
        )

    def test_network_errors_are_returned_and_attempts_bounded(self):
        waits = []
        with (
            server([(None, {}, None)] * 5) as (url, received),
            patch.dict(os.environ, {"FAKE_PROVIDER_KEY": "contract-secret"}),
        ):
            configure_fake_provider(self.directory.name, url)
            with self.api.Run(
                tool="decidr",
                model="fake-model",
                project="contract",
                agent_role="contract",
                config_dir=self.directory.name,
                general_log=self.api.logger("decidr")["value"],
                sleep=waits.append,
            ) as run_15:
                got = run_15.send(json.dumps(REQUEST))
        error = self.error(got)
        self.assertEqual(error["id"], "http.network")
        self.assertEqual(error["attempts"], 5)
        self.assertEqual(len(waits), 4)
        self.assertEqual(len(received), 5)


class Cli(Isolated):
    def test_decidr_version_and_help_succeed(self):
        self.check_version_and_help("decidr")

    def test_sitr_version_and_help_succeed(self):
        self.check_version_and_help("sitr")

    def check_version_and_help(self, name):
        binary = Path(__file__).resolve().parents[2] / "target/debug" / name
        for flag in ("--version", "--help"):
            got = subprocess.run(
                [str(binary), flag],
                env={
                    "PATH": os.defpath,
                    "GIT_CEILING_DIRECTORIES": str(
                        Path(self.directory.name).parent.resolve()
                    ),
                    name.upper() + "_LOG_ROOT": self.directory.name,
                },
                cwd=self.directory.name,
                text=True,
                capture_output=True,
                timeout=20,
            )
            self.assertEqual(got.returncode, 0, got.stderr + got.stdout)
            self.assertIn(name, got.stdout)
            if flag == "--version":
                manifest = tomllib.loads(
                    (Path(__file__).resolve().parents[2] / "Cargo.toml").read_text()
                )
                self.assertEqual(
                    got.stdout.strip(),
                    name + " " + manifest["workspace"]["package"]["version"],
                )

    def test_cli_size_and_worker_refusals_keep_typed_ids(self):
        binary = Path(__file__).resolve().parents[2] / "target/debug/decidr"
        Path(self.directory.name, "decidr.json").write_text(
            json.dumps({"project": "contract", "project": "contract"})
        )
        cases = [
            (["--batch", "--workers", str(workers)], "{}", "decidr.invalid_workers")
            for workers in (-1, 0)
        ]
        for flags, text, expected in cases:
            got = subprocess.run(
                [
                    str(binary),
                    "--config-dir",
                    self.directory.name,
                    "send",
                    "--model",
                    "loop-model",
                    "--agent-role",
                    "contract",
                    *flags,
                ],
                input=text,
                env={
                    "PATH": os.defpath,
                    "GIT_CEILING_DIRECTORIES": str(
                        Path(self.directory.name).parent.resolve()
                    ),
                    "DECIDR_LOG_ROOT": self.directory.name,
                    "SC_AGENT_HOME": self.directory.name,
                },
                cwd=self.directory.name,
                text=True,
                capture_output=True,
                timeout=20,
            )
            self.assertNotEqual(got.returncode, 0)
            self.assertEqual(json.loads(got.stdout)["error"]["id"], expected)

    def test_sitr_query(self):
        binary = Path(__file__).resolve().parents[2] / "target/debug/sitr"
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "input.rs"
            source.write_text("fn f() { match 1 { 1 => (), _ => () } }")
            env = {
                "PATH": os.defpath,
                "GIT_CEILING_DIRECTORIES": str(
                    Path(self.directory.name).parent.resolve()
                ),
                "SITR_LOG_ROOT": folder,
                "SC_AGENT_HOME": folder,
            }
            got = subprocess.run(
                [str(binary), "query", "match-arms", str(source)],
                env=env,
                cwd=folder,
                text=True,
                capture_output=True,
                timeout=20,
            )
            self.assertEqual(got.returncode, 0, got.stderr)
            self.assertEqual(
                [item["text"] for item in json.loads(got.stdout)["value"]],
                [["1"], ["_"]],
            )
            self.assertTrue((Path(folder) / "logs/sitr.log.jsonl").is_file())
            self.assertFalse(
                (Path(folder) / SESSION_DATABASE).exists()
            )  # sitr writes no session store (ADR-SAG-0023)

    def test_doctor_lists_present_and_missing_local_and_global_layers(self):
        binary = Path(__file__).resolve().parents[2] / "target/debug/decidr"
        root = Path(self.directory.name).resolve()
        local, global_config = root / ".sc/sc-agent", root / "global"
        local.mkdir(parents=True)
        global_config.mkdir()
        initialized = subprocess.run(
            ["git", "init", "--quiet", str(root)],
            env=dict(os.environ),
            text=True,
            capture_output=True,
            timeout=20,
        )
        self.assertEqual(initialized.returncode, 0, initialized.stderr)
        (local / "sc-agent.json").write_text('{"project":"local"}')
        (global_config / "decidr.json").write_text('{"workers":3}')
        got = subprocess.run(
            [str(binary), "--config-dir", str(global_config), "doctor"],
            cwd=root,
            env=dict(os.environ),
            text=True,
            capture_output=True,
            timeout=20,
        )
        self.assertEqual(got.returncode, 0, got.stderr + got.stdout)
        value = json.loads(got.stdout)["value"]
        self.assertEqual(
            value["files"],
            [
                {"path": str(path), "exists": exists}
                for path, exists in [
                    (local / "decidr.local.json", False),
                    (local / "decidr.json", False),
                    (local / "sc-agent.json", True),
                    (global_config / "decidr.local.json", False),
                    (global_config / "decidr.json", True),
                    (global_config / "sc-agent.json", False),
                ]
            ],
        )
        project = next(row for row in value["settings"] if row["path"] == "project")
        self.assertEqual(project["source"], str(local / "sc-agent.json"))

    def doctor(self, root, environment=None):
        return subprocess.run(
            [
                str(Path(__file__).resolve().parents[2] / "target/debug/decidr"),
                "--config-dir",
                str(root / "global"),
                "doctor",
            ],
            cwd=root,
            env={
                **dict(os.environ),
                "DECIDR_LOG_ROOT": str(root / "log-root"),
                "GIT_CEILING_DIRECTORIES": str(root.parent),
                **(environment or {}),
            },
            text=True,
            capture_output=True,
            timeout=20,
        )

    def test_failed_doctor_writes_no_general_log(self):
        root = Path(self.directory.name).resolve()
        (root / "global").mkdir()
        (root / "global/decidr.json").write_text("malformed JSON")
        got = self.doctor(root)
        self.assertNotEqual(got.returncode, 0)
        self.assertEqual(json.loads(got.stdout)["error"]["id"], "config.invalid")
        self.assertEqual(list((root / "log-root").rglob("*")), [])

    def test_doctor_local_worker_precedence_and_source(self):
        root = Path(self.directory.name).resolve()
        subprocess.run(
            ["git", "init", "--quiet", str(root)],
            check=True,
            env=dict(os.environ),
            timeout=20,
        )
        (root / ".sc/sc-agent").mkdir(parents=True)
        (root / "global").mkdir()
        (root / "global/decidr.json").write_text('{"workers":4}')
        local = root / ".sc/sc-agent/decidr.json"
        local.write_text('{"workers":2}')
        got = self.doctor(root)
        self.assertEqual(got.returncode, 0, got.stdout + got.stderr)
        workers = next(
            row
            for row in json.loads(got.stdout)["value"]["settings"]
            if row["path"] == "workers"
        )
        self.assertEqual((workers["value"], workers["source"]), ("2", str(local)))
        binary = Path(__file__).resolve().parents[2] / "target/debug/decidr"
        overridden = subprocess.run(
            [
                str(binary),
                "--config-dir",
                str(root / "global"),
                "--project",
                "test",
                "send",
                "--batch",
                "--model",
                "loop-model",
                "--agent-role",
                "test",
                "--workers",
                "0",
            ],
            input="{}",
            cwd=root,
            env={**dict(os.environ), "DECIDR_WORKERS": "3"},
            text=True,
            capture_output=True,
            timeout=20,
        )
        self.assertEqual(
            json.loads(overridden.stdout)["error"]["id"], "decidr.invalid_workers"
        )

    def test_sc_agent_home_relocates_config_without_changing_log_root(self):
        root = Path(self.directory.name).resolve()
        user = root / "user"
        user.mkdir()
        override = user / "decidr.local.json"
        override.write_text('{"project":"relocated","workers":6}')
        binary = Path(__file__).resolve().parents[2] / "target/debug/decidr"
        environment = {
            "PATH": os.defpath,
            "SC_AGENT_HOME": str(user),
            "DECIDR_LOG_ROOT": str(root / "logs"),
            "GIT_CEILING_DIRECTORIES": str(root.parent),
        }
        got = subprocess.run(
            [str(binary), "doctor"],
            cwd=root,
            env=environment,
            capture_output=True,
            text=True,
            timeout=20,
        )
        self.assertEqual(got.returncode, 0, got.stdout + got.stderr)
        value = json.loads(got.stdout)["value"]
        rows = {row["path"]: row for row in value["settings"]}
        self.assertEqual(
            (rows["project"]["value"], rows["project"]["source"]),
            ("relocated", str(override)),
        )
        self.assertEqual(rows["workers"]["value"], "6")
        self.assertEqual(value["log_root"], str(root / "logs"))
        self.assertEqual(len(value["files"]), 3)
        self.assertEqual(list((root / "logs").rglob("*")), [])

    def test_doctor_environment_sources(self):
        root = Path(self.directory.name).resolve()
        (root / "global").mkdir()
        (root / "global/decidr.json").write_text("{}")
        got = self.doctor(root, {"SC_PROJECT": "phase-d", "DECIDR_WORKERS": "3"})
        self.assertEqual(got.returncode, 0, got.stdout)
        rows = {row["path"]: row for row in json.loads(got.stdout)["value"]["settings"]}
        for path, value, source in [
            ("project", "phase-d", "SC_PROJECT"),
            ("workers", "3", "DECIDR_WORKERS"),
        ]:
            self.assertEqual(
                (rows[path]["value"], rows[path]["source"]), (value, source)
            )

    def test_other_cli_settings_are_ignored_and_decidr_project_is_read(self):
        root = Path(self.directory.name).resolve()
        (root / "global").mkdir()
        (root / "global/sitr.json").write_text("invalid JSON must not be read")
        got = self.doctor(root, {"SITR_WORKERS": "0", "DECIDR_PROJECT": "wrong"})
        self.assertEqual(got.returncode, 0, got.stdout)
        rows = {row["path"]: row for row in json.loads(got.stdout)["value"]["settings"]}
        self.assertEqual(
            (rows["project"]["value"], rows["project"]["source"]),
            ("wrong", "DECIDR_PROJECT"),
        )
        self.assertEqual(
            (rows["workers"]["value"], rows["workers"]["source"]), ("8", "default")
        )

    def test_outside_git_ignores_planted_local_file(self):
        root = Path(self.directory.name).resolve()
        (root / ".sc/sc-agent").mkdir(parents=True)
        (root / ".sc/sc-agent/decidr.json").write_text("must not be read")
        got = self.doctor(root)
        self.assertEqual(got.returncode, 0, got.stdout)
        self.assertEqual(len(json.loads(got.stdout)["value"]["files"]), 3)

    def test_local_load_errors_name_full_path_and_key(self):
        root = Path(self.directory.name).resolve()
        subprocess.run(
            ["git", "init", "--quiet", str(root)],
            check=True,
            env=dict(os.environ),
            timeout=20,
        )
        (root / ".sc/sc-agent").mkdir(parents=True)
        file = root / ".sc/sc-agent/decidr.json"
        for text in ("bad-json", '{"workers":0}'):
            file.write_text(text)
            got = self.doctor(root)
            self.assertNotEqual(got.returncode, 0)
            message = json.loads(got.stdout)["error"]["message"]
            self.assertIn(str(file), message)
            if "workers" in text:
                self.assertIn("workers", message)

    def test_default_and_empty_override_resolve_home_without_writes(self):
        root = Path(self.directory.name).resolve()
        home_variable = "USERPROFILE" if os.name == "nt" else "HOME"
        home = root / "home"
        expected = home / ".sc-agent"
        for override in (None, ""):
            environment = {**os.environ, home_variable: str(home)}
            environment.pop("DECIDR_LOG_ROOT", None)
            if override is not None:
                environment["DECIDR_LOG_ROOT"] = override
            binary = Path(__file__).resolve().parents[2] / "target/debug/decidr"
            got = subprocess.run(
                [str(binary), "--config-dir", str(root), "doctor"],
                cwd=root,
                env=environment,
                text=True,
                capture_output=True,
                timeout=20,
            )
            self.assertEqual(got.returncode, 0, got.stdout + got.stderr)
            actual = Path(json.loads(got.stdout)["value"]["log_root"])
            self.assertEqual(actual, expected)
            self.assertFalse(home.exists())

    def test_sitr_returns_large_matches_without_logging_source(self):
        root = Path(self.directory.name)
        file = root / "large.rs"
        pattern = '"' + "x" * (1024 * 1024) + '"'
        file.write_text(f'fn f() {{ match "" {{ {pattern} => () }} }}')
        binary = Path(__file__).resolve().parents[2] / "target/debug/sitr"
        got = subprocess.run(
            [str(binary), "query", "match-arms", str(file)],
            cwd=root,
            env={**os.environ, "SITR_LOG_ROOT": str(root)},
            text=True,
            capture_output=True,
            timeout=20,
        )
        self.assertEqual(got.returncode, 0, got.stderr)
        self.assertEqual(json.loads(got.stdout)["value"][0]["text"], [pattern])
        log = (root / "logs/sitr.log.jsonl").read_text()
        rows = [json.loads(line) for line in log.splitlines()]
        self.assertEqual(
            [row["fields"] for row in rows if row["action"] == "sitr.result"], [{}]
        )
        self.assertNotIn(pattern, log)

    def test_send_and_doctor(self):
        binary = Path(__file__).resolve().parents[2] / "target/debug/decidr"
        with (
            tempfile.TemporaryDirectory() as folder,
            server([(200, {}, ANSWER)]) as (url, received),
        ):
            port = int(url.split(":")[2].split("/")[0])
            config = Path(folder) / "decidr.json"
            config.write_text(
                json.dumps(
                    {
                        "project": "contract",
                        "workers": 2,
                        "providers": {
                            "loop": {
                                "base_url": url,
                                "wire": "systemone",
                                "timeout_secs": 30,
                            }
                        },
                        "models": [
                            {
                                "short": "loop-model",
                                "provider": "loop",
                                "id": "loop-model",
                                "released": "2026-01-01",
                            }
                        ],
                    }
                )
            )
            env = {
                "PATH": os.defpath,
                "DECIDR_LOG_ROOT": folder,
                "SC_AGENT_HOME": folder,
                "GIT_CEILING_DIRECTORIES": str(Path(folder).parent.resolve()),
            }
            doctor = subprocess.run(
                [str(binary), "--config-dir", folder, "doctor"],
                env=env,
                cwd=folder,
                text=True,
                capture_output=True,
                timeout=20,
            )
            self.assertEqual(doctor.returncode, 0, doctor.stderr)
            self.assertFalse((Path(folder) / "logs").exists())
            project = next(
                row
                for row in json.loads(doctor.stdout)["value"]["settings"]
                if row["path"] == "project"
            )
            self.assertEqual(project["source"], str(config))
            self.assertEqual(json.loads(doctor.stdout)["value"]["log_root"], folder)
            self.assertEqual(
                json.loads(doctor.stdout)["value"]["files"],
                [
                    {"path": str(Path(folder) / "decidr.local.json"), "exists": False},
                    {"path": str(config), "exists": True},
                    {"path": str(Path(folder) / "sc-agent.json"), "exists": False},
                ],
            )
            sent = subprocess.run(
                [
                    str(binary),
                    "--config-dir",
                    folder,
                    "send",
                    "--model",
                    "loop-model",
                    "--agent-role",
                    "contract",
                ],
                input=json.dumps(REQUEST),
                env=env,
                cwd=folder,
                text=True,
                capture_output=True,
                timeout=20,
            )
            self.assertEqual(sent.returncode, 0, sent.stderr + sent.stdout)
            self.assertTrue(json.loads(sent.stdout)["ok"])
            self.assertEqual(received[0][0], "/v1/systemone")
            self.assertTrue((Path(folder) / "logs/decidr.log.jsonl").is_file())
            self.assertTrue((Path(folder) / SESSION_DATABASE).is_file())
            self.assertEqual(len(stored_sessions(folder)), 1)

    def test_send_requires_agent_role(self):
        binary = Path(__file__).resolve().parents[2] / "target/debug/decidr"
        with tempfile.TemporaryDirectory() as folder:
            got = subprocess.run(
                [str(binary), "--config-dir", folder, "send", "--model", "loop-model"],
                input=json.dumps(REQUEST),
                env={
                    "PATH": os.defpath,
                    "GIT_CEILING_DIRECTORIES": str(
                        Path(self.directory.name).parent.resolve()
                    ),
                    "DECIDR_LOG_ROOT": folder,
                    "SC_AGENT_HOME": folder,
                },
                cwd=folder,
                text=True,
                capture_output=True,
                timeout=20,
            )
            self.assertNotEqual(got.returncode, 0)
            error = json.loads(got.stdout)["error"]
            self.assertEqual(error["id"], "decidr.usage")
            self.assertIn("--agent-role", error["message"])

    @unittest.skipUnless(os.name == "posix", "POSIX signal delivery")
    def test_sigint_and_sigterm_cancel_without_error_session_rows(self):
        binary = Path(__file__).resolve().parents[2] / "target/debug/decidr"
        for interrupt in (signal.SIGINT, signal.SIGTERM):
            with (
                self.subTest(signal=interrupt),
                tempfile.TemporaryDirectory() as folder,
            ):
                release, expired = threading.Event(), threading.Event()
                process_ready = threading.Event()
                process = None
                expired_backstops = []

                def respond(body):
                    if not process_ready.wait(timeout=10):
                        expired_backstops.append("process_ready.wait(10)")
                        return None
                    if process is None:
                        raise RuntimeError("decidr failed to start")
                    process.send_signal(interrupt)
                    if not release.wait(
                        timeout=40
                    ):  # Outlasts communicate, the drain and the process wait.
                        expired.set()
                    return None

                handled, server_errors = threading.Event(), []
                with server([None], respond, handled=handled, errors=server_errors) as (
                    url,
                    received,
                ):
                    port = int(url.split(":")[2].split("/")[0])
                    Path(folder, "decidr.json").write_text(
                        json.dumps(
                            {
                                "project": "contract",
                                "providers": {
                                    "loop": {
                                        "base_url": url,
                                        "wire": "systemone",
                                        "timeout_secs": 30,
                                    }
                                },
                                "models": [
                                    {
                                        "short": "loop-model",
                                        "provider": "loop",
                                        "id": "loop-model",
                                        "released": "2026-01-01",
                                    }
                                ],
                            }
                        )
                    )
                    env = {
                        "PATH": os.defpath,
                        "DECIDR_LOG_ROOT": folder,
                        "SC_AGENT_HOME": folder,
                        "GIT_CEILING_DIRECTORIES": str(Path(folder).parent.resolve()),
                    }
                    try:
                        process = subprocess.Popen(
                            [
                                str(binary),
                                "--config-dir",
                                folder,
                                "send",
                                "--model",
                                "loop-model",
                                "--agent-role",
                                "contract",
                                "--batch",
                                "--workers",
                                "1",
                            ],
                            stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE,
                            text=True,
                            cwd=folder,
                            env=env,
                        )
                    finally:
                        process_ready.set()
                    stdout = stderr = ""
                    try:
                        try:
                            stdout, stderr = process.communicate(
                                "\n".join([json.dumps(REQUEST)] * 3), timeout=20
                            )
                        except subprocess.TimeoutExpired as deadline:
                            process.kill()
                            try:
                                stdout, stderr = process.communicate(timeout=5)
                            except subprocess.TimeoutExpired as drain_deadline:
                                stdout = drain_deadline.output or deadline.output or ""
                                stderr = drain_deadline.stderr or deadline.stderr or ""
                            self.fail(
                                f"{interrupt.name} cancellation deadline expired; "
                                f"received={received!r}; stdout={stdout!r}; stderr={stderr!r}"
                            )
                    finally:
                        try:
                            if process.poll() is None:
                                process.kill()
                                try:
                                    process.wait(timeout=5)
                                except subprocess.TimeoutExpired as deadline:
                                    sessions = session_diagnostics(folder)
                                    self.fail(
                                        f"{interrupt.name} process.wait(timeout=5) backstop expired; "
                                        f"sessions={sessions!r}; received={received!r}; "
                                        f"stdout={deadline.output or stdout!r}; "
                                        f"stderr={deadline.stderr or stderr!r}"
                                    )
                        finally:
                            try:
                                for pipe in (
                                    process.stdin,
                                    process.stdout,
                                    process.stderr,
                                ):
                                    if pipe is not None:
                                        pipe.close()
                            finally:
                                release.set()
                self.assertTrue(
                    handled.wait(timeout=20),
                    f"{interrupt.name} handled.wait(20) backstop expired; "
                    f"received={received!r}; stdout={stdout!r}; stderr={stderr!r}",
                )
                sessions = session_diagnostics(folder)
                self.assertFalse(
                    expired_backstops,
                    f"{interrupt.name} event backstop(s) expired: {expired_backstops!r}; "
                    f"sessions={sessions!r}; received={received!r}",
                )
                self.assertFalse(
                    expired.is_set(),
                    f"{interrupt.name} respond release.wait(40) backstop expired; "
                    f"sessions={sessions!r}; "
                    f"received={received!r}; stdout={stdout!r}; stderr={stderr!r}",
                )
                self.assertEqual(server_errors, [])
                self.assertNotEqual(process.returncode, 0, stdout + stderr)
                results = json.loads(stdout)
                self.assertTrue(results["ok"], results)
                self.assertEqual(len(results["value"]), 3)
                self.assertEqual([row["index"] for row in results["value"]], [0, 1, 2])
                self.assertTrue(
                    all(
                        row["result"]["error"]["id"] == "decision.cancelled"
                        for row in results["value"]
                    )
                )
                self.assertEqual(len(received), 1)
                rows = stored_sessions(folder)
                self.assertEqual(rows, [])

    def test_models_and_sitr_queries(self):
        root = Path(__file__).resolve().parents[2]
        for binary, args in (
            ("decidr", ["models"]),
            ("sitr", ["languages"]),
            ("sitr", ["queries", "--language", "rust"]),
        ):
            with (
                self.subTest(binary=binary, args=args),
                tempfile.TemporaryDirectory() as folder,
            ):
                env = {
                    "PATH": os.defpath,
                    "SC_AGENT_HOME": folder,
                    "GIT_CEILING_DIRECTORIES": str(
                        Path(self.directory.name).parent.resolve()
                    ),
                    f"{binary.upper()}_LOG_ROOT": folder,
                }
                got = subprocess.run(
                    [str(root / "target/debug" / binary), *args],
                    env=env,
                    cwd=folder,
                    text=True,
                    capture_output=True,
                    timeout=20,
                )
                self.assertEqual(got.returncode, 0, got.stderr)
                self.assertTrue(json.loads(got.stdout)["ok"])


CATEGORY_CODES = {
    "busy": "DECIDR.OVERLOADED",
    "quota": "DECIDR.RATE_LIMITED",
    "auth": "AUTH.CREDENTIALS",
    "network": "DECIDR.NETWORK",
    "response_invalid": "DECIDR.RESPONSE_INVALID",
    "validation": "DECIDR.VALIDATION",
    "cancelled": "CANCELED",
    "config": "DECIDR.CONFIG",
    "log": "DECIDR.LOG",
    "other": "DECIDR.ERROR",
}


class ConsumerApi(Isolated):
    """The Rust-owned answer, validation, digest and category functions the consumer template calls."""

    @classmethod
    def setUpClass(cls):
        cls.api = importlib.import_module("sc_agent.decidr")
        cls.sitr = importlib.import_module("sc_agent.sitr")

    def test_each_answer_kind_is_typed(self):
        api = self.api
        got = api.typed_answer({"type": "noul", "noul": 0.25})
        self.assertTrue(got["ok"], got)
        self.assertIsInstance(got["value"], api.NoulAnswer)
        self.assertEqual(got["value"].noul, 0.25)
        choice = api.typed_answer(ANSWER["answers"]["q"])["value"]
        self.assertIsInstance(choice, api.ChoiceAnswer)
        self.assertEqual(
            (choice.choice, choice.confidence, choice.probabilities),
            ("yes", 0.73123456789, {"yes": 0.73123456789, "no": 0.26876543211}),
        )
        score = api.typed_answer(
            {
                "type": "score",
                "score": 0.5,
                "confidence": 0.8,
                "legend": {"0": "low", "1": "high"},
                "probabilities": {"0": 0.3, "1": 0.7},
            }
        )["value"]
        self.assertIsInstance(score, api.ScoreAnswer)
        self.assertEqual(
            (score.score, score.confidence, score.legend, score.probabilities),
            (0.5, 0.8, {"0": "low", "1": "high"}, {"0": 0.3, "1": 0.7}),
        )
        box = api.typed_answer(
            {
                "type": "box",
                "box": {"top": 0.1, "bottom": 0.9, "left": 0.2, "right": 0.8},
                "confidence": 0.5,
            }
        )["value"]
        self.assertIsInstance(box, api.BoxAnswer)
        self.assertIsInstance(box.box, api.Bounds)
        self.assertEqual(
            (box.box.top, box.box.bottom, box.box.left, box.box.right, box.confidence),
            (0.1, 0.9, 0.2, 0.8, 0.5),
        )
        self.assertEqual(
            box,
            api.typed_answer(
                {
                    "type": "box",
                    "box": {"top": 0.1, "bottom": 0.9, "left": 0.2, "right": 0.8},
                    "confidence": 0.5,
                }
            )["value"],
        )
        self.assertNotEqual(box, choice)
        with self.assertRaises(AttributeError):
            choice.choice = "no"

    def test_typed_answers_match_by_class(self):
        api = self.api
        seen = []
        for answer in (
            {"type": "noul", "noul": 0.25},
            ANSWER["answers"]["q"],
            {
                "type": "score",
                "score": 0.5,
                "confidence": 0.8,
                "legend": {},
                "probabilities": {},
            },
            {"type": "box", "box": None, "confidence": None},
        ):
            match api.typed_answer(answer)["value"]:
                case api.NoulAnswer(noul):
                    seen.append(("noul", noul))
                case api.ChoiceAnswer(choice, confidence, probabilities):
                    seen.append(("choice", choice, confidence, len(probabilities)))
                case api.ScoreAnswer(score, confidence, legend, probabilities):
                    seen.append(("score", score, confidence))
                case api.BoxAnswer(box, confidence):
                    seen.append(("box", box, confidence))
        self.assertEqual(
            seen,
            [
                ("noul", 0.25),
                ("choice", "yes", 0.73123456789, 2),
                ("score", 0.5, 0.8),
                ("box", None, None),
            ],
        )
        self.assertEqual(
            repr(api.typed_answer({"type": "noul", "noul": 0.25})["value"]),
            "NoulAnswer(noul=0.25)",
        )

    def test_a_box_answer_with_null_box_is_typed(self):
        got = self.api.typed_answer({"type": "box", "box": None, "confidence": None})
        self.assertTrue(got["ok"], got)
        self.assertIsInstance(got["value"], self.api.BoxAnswer)
        self.assertIsNone(got["value"].box)
        self.assertIsNone(got["value"].confidence)

    def test_a_missing_or_unknown_type_is_a_returned_schema_mismatch(self):
        for bad in ({"noul": 0.5}, {"type": "nope"}, {"type": "choice"}):
            with self.subTest(bad=bad):
                got = self.api.typed_answer(bad)
                self.assertFalse(got["ok"])
                self.assertEqual(got["error"]["id"], "decision.schema_mismatch")

    def test_categories_are_the_rust_table(self):
        got = self.api.categories()
        self.assertTrue(got["ok"], got)
        infos = got["value"]
        self.assertEqual(len(infos), 10)
        self.assertTrue(all(isinstance(info, self.api.CategoryInfo) for info in infos))
        self.assertEqual([info.name for info in infos], list(CATEGORY_CODES))
        self.assertEqual({info.name: info.code for info in infos}, CATEGORY_CODES)
        self.assertEqual(
            {info.name for info in infos if info.retryable}, {"busy", "network"}
        )

    def test_bad_input_types_raise_type_error(self):
        api = self.api
        for bad in (None, "text", [1, 2], 7, object()):
            with self.subTest(bad=repr(bad)), self.assertRaisesRegex(TypeError, "dict"):
                api.typed_answer(bad)
        with self.assertRaisesRegex(TypeError, "str"):
            api.categories(tool=3)
