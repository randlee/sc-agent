"""Run rendered consumer modules against the just-installed sc-decidr wheel."""

import importlib.resources
import importlib.util
import json
import os
import queue
from pathlib import Path
import sys
import tempfile
import threading
import types
import subprocess
import ast
import unittest
from contextlib import nullcontext, chdir
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from unittest.mock import MagicMock, patch

import sc_agent
from sc_agent import decidr

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts"))
from check_consumer_template import render_consumers


REQUEST = {
    "state": "ok",
    "questions": {
        "q": {"type": "noul", "instructions": "score", "criteria": ["score"]}
    },
}
ANSWER = {"model": "loopback", "answers": {"q": {"type": "noul", "noul": 0.75}}}
SESSION_DATABASE = "sessions.sqlite3"  # in SC_AGENT_HOME, one per computer
SESSION_SQL = (
    "SELECT r.session_id, r.repo, r.project, r.agent_role, r.result_json, m.request_json "
    "FROM responses r JOIN messages m ON m.request_sha256 = r.request_sha256 ORDER BY r.insert_seq"
)


def stored_sessions(root):
    """Stored session rows (one per successful reply, oldest first), read only through decidr.reader."""
    if not (Path(root) / SESSION_DATABASE).is_file():
        raise AssertionError(f"no session database at {Path(root) / SESSION_DATABASE}")
    opened = decidr.reader(str(root))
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
        rows.append(
            {
                "session_id": session_id,
                "repo": repo,
                "project": project,
                "agent_role": agent_role,
                "ok": reader.session(session_id)["ok"],
                "result": json.loads(result_json),
                "request": json.loads(request_json),
            }
        )
    return rows


class Runner:
    def __init__(self, expected_count):
        self.expected_count = expected_count
        self.received = []
        self.lock = threading.Lock()
        self.active_handlers = 0
        self.handlers_done = threading.Event()
        self.handlers_done.set()

        def handler_finished():
            with self.lock:
                self.active_handlers -= 1
                if self.active_handlers == 0:
                    self.handlers_done.set()

        class Handler(BaseHTTPRequestHandler):
            timeout = 5

            def log_message(self, *_args):
                pass

            def do_POST(handler):
                body = json.loads(
                    handler.rfile.read(int(handler.headers["Content-Length"]))
                )
                with self.lock:
                    ordinal = len(self.received)
                    self.received.append((handler.path, body))
                if ordinal >= self.expected_count:
                    status, result = 500, {"error": "unexpected surplus request"}
                elif body.get("state") == "unauthorized":
                    status, result = 401, {"error": "controlled auth refusal"}
                else:
                    status, result = 200, ANSWER
                encoded = json.dumps(result).encode()
                handler.send_response(status)
                handler.send_header("Content-Length", str(len(encoded)))
                handler.end_headers()
                handler.wfile.write(encoded)

        class ObservedServer(ThreadingHTTPServer):
            daemon_threads = True

            def process_request(server, request, client_address):
                with self.lock:
                    self.active_handlers += 1
                    self.handlers_done.clear()
                try:
                    super().process_request(request, client_address)
                except BaseException:
                    handler_finished()
                    raise

            def process_request_thread(server, request, client_address):
                try:
                    super().process_request_thread(request, client_address)
                finally:
                    handler_finished()

        self.server = ObservedServer(("127.0.0.1", 0), Handler)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    @property
    def address(self):
        return self.server.server_address

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *_args):
        failures = []

        def shutdown():
            try:
                self.server.shutdown()
            except BaseException as failure:
                failures.append(f"shutdown failed: {failure!r}")

        shutdown_thread = threading.Thread(target=shutdown, daemon=True)
        shutdown_thread.start()
        shutdown_thread.join(timeout=15)
        if shutdown_thread.is_alive():
            failures.append("shutdown backstop expired")
        if not self.handlers_done.wait(timeout=15):
            failures.append("handler drain backstop expired")
        self.server.server_close()
        self.thread.join(timeout=15)
        if self.thread.is_alive():
            failures.append("serve-thread join backstop expired")
        if failures:
            raise AssertionError(
                f"{'; '.join(failures)}; received={self.received!r}; "
                f"active_handlers={self.active_handlers}; "
                f"shutdown_thread_alive={shutdown_thread.is_alive()}; "
                f"serve_thread_alive={self.thread.is_alive()}"
            )


def rendered(path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load rendered consumer {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def allow_local_runner(client_name, repository_root):
    module_name = client_name.replace("-", "_") + "_settings"
    settings = types.ModuleType(module_name)
    settings.find_repo_root = lambda path: types.SimpleNamespace(
        ok=True, value=Path(path)
    )
    settings.remote_judge_consent = lambda _path: types.SimpleNamespace(
        ok=True, value=True
    )
    return patch.dict(sys.modules, {module_name: settings})


class UnexpectedSitrAccess:
    def __getattr__(self, name):
        raise AssertionError(f"sitr=false called sc_agent.sitr.{name}")


class RenderedWheelLoopback(unittest.TestCase):
    def setUp(self):
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        environment = patch.dict(os.environ, {"SC_AGENT_HOME": home.name})
        environment.start()
        self.addCleanup(environment.stop)

    @classmethod
    def setUpClass(cls):
        package = importlib.resources.files("sc_agent")
        for name in (
            "__init__.pyi",
            "_native.pyi",
            "py.typed",
            "templates/consumer.py.j2",
        ):
            if not (package / name).is_file():
                raise AssertionError(f"built wheel is missing sc_agent/{name}")

    def config(self, root, address):
        host, port = address
        config = {
            "project": "phase-i-loopback",
            "providers": {
                "fake": {
                    "base_url": f"http://{host}:{port}/v1",
                    "wire": "systemone",
                    "key": "FAKE_PROVIDER_KEY",
                    "timeout_secs": 5,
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
        (root / "sc-agent.json").write_text(json.dumps(config))

    def load_clients(self, root):
        output = root / "rendered"
        output.mkdir(exist_ok=True)
        return [rendered(path) for path in render_consumers(output)]

    def call_options(self, client, root, logger):
        return {
            "model": "loopback",
            "project": "phase-i-loopback",
            "repository_root": str(root),
            "config_dir": str(root),
            "general_log": logger,
            "timeout_secs": 5,
        }

    def open_run(self, client, options, **more):
        opened = client.open_run("loopback", **options, **more)
        self.assertTrue(opened["ok"], opened)
        return opened["value"]

    def close_run(self, client, run):
        closed = client.close_run(run)
        self.assertTrue(closed["ok"], closed)

    def test_client_default_and_injected_logger_owns_every_call(self):
        with tempfile.TemporaryDirectory() as temporary:
            for injected in (False, True):
                clients = self.load_clients(Path(temporary))
                for client in clients:
                    with (
                        self.subTest(client=client.CLIENT_NAME, injected=injected),
                        tempfile.TemporaryDirectory() as work,
                    ):
                        root = Path(work)
                        env = {
                            "PATH": os.environ["PATH"],
                            "GIT_CONFIG_GLOBAL": os.devnull,
                            "GIT_CONFIG_NOSYSTEM": "1",
                            "FAKE_PROVIDER_KEY": "loopback-secret",
                            "SC_AGENT_HOME": work,
                            "DECIDR_LOG_ROOT": str(root / "wrong-root"),
                            "SITR_LOG_ROOT": str(root / "wrong-root"),
                            "GIT_CEILING_DIRECTORIES": str(root.parent.resolve()),
                            "PLAN_ANCHOR_LOG_ROOT": work,
                            "JUDGE_JEV_LOG_ROOT": work,
                            "CONSUMER_TEST_LOG_ROOT": work,
                        }
                        subprocess.run(
                            ["git", "init", "--quiet", str(root)],
                            check=True,
                            timeout=20,
                            env=env,
                        )
                        subprocess.run(
                            [
                                "git",
                                "-C",
                                str(root),
                                "remote",
                                "add",
                                "origin",
                                "https://example.invalid/test/client.git",
                            ],
                            check=True,
                            timeout=20,
                            env=env,
                        )
                        with (
                            Runner(1) as runner,
                            allow_local_runner(client.CLIENT_NAME, root),
                            patch.dict(os.environ, env, clear=True),
                            patch.object(
                                decidr, "logger", wraps=decidr.logger
                            ) as create,
                            chdir(root),
                        ):
                            self.config(root, runner.address)
                            handle = (
                                decidr.logger("consumer-test")["value"]
                                if injected
                                else None
                            )
                            run = self.open_run(
                                client, self.call_options(client, root, handle)
                            )
                            result = client.call_result(run, REQUEST)
                            self.assertTrue(result["ok"], result)
                            self.close_run(client, run)
                            if client.CLIENT_NAME == "judge-jev":
                                self.assertTrue(
                                    client.extract(
                                        "python",
                                        "def f(): pass",
                                        "(function_definition) @f",
                                        general_log=handle,
                                    )["ok"]
                                )
                                failed = client.extract(
                                    "missing-language", "", "", general_log=handle
                                )
                                self.assertFalse(failed["ok"])
                            self.assertEqual(create.call_count, 1)
                            self.assertEqual(
                                create.call_args.args,
                                ("consumer-test" if injected else client.CLIENT_NAME,),
                            )
                            owned = handle if injected else client._logger_handle
                            self.assertTrue(sc_agent.flush(owned)["ok"])
                        name = "consumer-test" if injected else client.CLIENT_NAME
                        files = list((root / "logs").glob("*.jsonl"))
                        self.assertEqual(
                            [file.name for file in files], [name + ".log.jsonl"]
                        )
                        events = [
                            json.loads(line)
                            for line in files[0].read_text().splitlines()
                        ]
                        self.assertTrue(
                            any(
                                event["action"] == "decision.result" for event in events
                            ),
                            events,
                        )
                        if client.CLIENT_NAME == "judge-jev":
                            self.assertTrue(
                                any(
                                    event["action"] == "sitr.query" for event in events
                                ),
                                events,
                            )
                            self.assertEqual(
                                sum(
                                    event["fields"].get("id") == failed["error"]["id"]
                                    and "missing-language"
                                    in event["fields"].get("message", "")
                                    for event in events
                                ),
                                1,
                            )
                        # The old path sessions/<repo>/<role>/<project>/sessions.jsonl carried: stored under this
                        # repo, agent role and project. They are fields of the row; the store is one database.
                        self.assertTrue((root / SESSION_DATABASE).is_file())
                        self.assertFalse((root / "wrong-root").exists())
                        rows = stored_sessions(root)
                        self.assertEqual(len(rows), 1)
                        self.assertEqual(rows[0]["repo"], "example.invalid/test/client")
                        self.assertEqual(rows[0]["agent_role"], client.CLIENT_NAME)
                        self.assertEqual(rows[0]["project"], "phase-i-loopback")

    def test_rendered_modules_only_reference_the_permitted_api(self):
        public = set(decidr.__all__)
        with tempfile.TemporaryDirectory() as folder:
            for path in render_consumers(Path(folder)):
                tree = ast.parse(path.read_text())
                imported = {}
                for node in ast.walk(tree):
                    if isinstance(node, ast.ImportFrom):
                        imported.setdefault(node.module, set()).update(
                            alias.name for alias in node.names
                        )
                    elif isinstance(node, ast.Import):
                        for alias in node.names:
                            self.assertNotIn("sc_agent", alias.name)
                self.assertEqual(
                    imported.pop("sc_agent"),
                    {"decidr", "judging", "sitr"}
                    if path.stem == "judge_jev_client"
                    else {"decidr", "judging"},
                )
                self.assertLessEqual(imported.pop("sc_agent.decidr"), public)
                self.assertFalse(
                    [name for name in imported if str(name).startswith("sc_agent")]
                )
                refs = {
                    node.attr
                    for node in ast.walk(tree)
                    if isinstance(node, ast.Attribute)
                    and isinstance(node.value, ast.Name)
                    and node.value.id == "decidr"
                }
                self.assertTrue(refs)
                self.assertLessEqual(refs, public)

    def test_logger_rejects_a_non_string_name(self):
        with self.assertRaisesRegex(TypeError, r"None.*not an instance of 'str'"):
            decidr.logger(None, tool="decidr")

    def test_logger_creation_error_is_returned_and_logged(self):
        with tempfile.TemporaryDirectory() as folder:
            for client in self.load_clients(Path(folder)):
                client._logger_handle = None
                log = Path(folder) / client.CLIENT_NAME
                env_name = client.CLIENT_NAME.upper().replace("-", "_") + "_LOG_ROOT"
                original = decidr.logger
                with (
                    patch.dict(os.environ, {env_name: str(log)}),
                    patch.object(
                        decidr,
                        "logger",
                        side_effect=lambda _name, *, tool: original(
                            "bad logger name", tool=tool
                        ),
                    ),
                ):
                    result = client._logger(None)
                self.assertFalse(result["ok"])
                self.assertEqual(result["error"]["id"], "log.invalid_slug")
                self.assertIsNone(client._logger_handle)
                written = log / "logs" / f"{client.CLIENT_NAME}.log.jsonl"
                self.assertEqual(
                    [
                        json.loads(line)["fields"]["id"]
                        for line in written.read_text().splitlines()
                    ],
                    ["log.invalid_slug"],
                )

    def test_logger_initialization_is_serialized(self):
        with tempfile.TemporaryDirectory() as folder:
            for client in self.load_clients(Path(folder)):
                release = threading.Event()
                events = queue.Queue()
                mutex = threading.Lock()
                calls, results, errors = [], [], []

                class Guard:
                    def __enter__(self):
                        if calls:
                            events.put("attempted")
                        if not mutex.acquire(timeout=15):
                            raise AssertionError(
                                f"logger lock backstop expired for {client.CLIENT_NAME}; "
                                f"calls={calls!r}; errors={errors!r}"
                            )

                    def __exit__(self, *_):
                        mutex.release()

                def create(name, *, tool):
                    calls.append((name, tool))
                    if len(calls) > 1:
                        events.put("unexpected factory")
                        release.set()
                        raise AssertionError("logger factory ran twice")
                    events.put("entered")
                    if not release.wait(timeout=15):
                        raise AssertionError(
                            f"logger release backstop expired for {client.CLIENT_NAME}; "
                            f"calls={calls!r}; errors={errors!r}"
                        )
                    return {"ok": True, "value": object()}

                def invoke():
                    try:
                        results.append(client._logger(None))
                    except BaseException as exc:
                        errors.append(exc)
                    finally:
                        events.put("done")

                client._logger_lock = Guard()
                threads = [threading.Thread(target=invoke) for _ in range(2)]

                def next_event(expected):
                    try:
                        return events.get(timeout=15)
                    except queue.Empty:
                        self.fail(
                            f"logger event backstop expired waiting for {expected!r} "
                            f"for {client.CLIENT_NAME}; calls={calls!r}; errors={errors!r}"
                        )

                factory = patch.object(decidr, "logger", side_effect=create)
                factory.start()
                try:
                    threads[0].start()
                    self.assertEqual(next_event("entered"), "entered")
                    threads[1].start()
                    self.assertEqual(next_event("attempted"), "attempted")
                finally:
                    release.set()
                    for thread in threads:
                        if thread.ident is not None:
                            thread.join(timeout=15)
                    factory.stop()
                    self.assertFalse(
                        [thread.name for thread in threads if thread.is_alive()],
                        f"logger join backstop expired for {client.CLIENT_NAME}; "
                        f"calls={calls!r}; errors={errors!r}",
                    )
                self.assertFalse(errors, errors)
                self.assertEqual(calls, [(client.CLIENT_NAME, client.CLIENT_NAME)])
                self.assertEqual(len(results), 2)
                self.assertIs(results[0]["value"], results[1]["value"])

    def test_rendered_clients_run_against_the_installed_wheel(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            clients = self.load_clients(root)
            for client in clients:
                with (
                    self.subTest(client=client.CLIENT_NAME),
                    tempfile.TemporaryDirectory() as work,
                ):
                    root = Path(work)
                    sitr_guard = (
                        patch.object(sc_agent, "sitr", UnexpectedSitrAccess())
                        if client.CLIENT_NAME == "plan-anchor"
                        else nullcontext()
                    )
                    with (
                        Runner(2) as runner,
                        allow_local_runner(client.CLIENT_NAME, root),
                        patch.dict(
                            os.environ,
                            {
                                "FAKE_PROVIDER_KEY": "loopback-secret",
                                "SC_AGENT_HOME": str(root),
                                "DECIDR_LOG_ROOT": str(root),
                                "CONSUMER_TEST_LOG_ROOT": str(root),
                                "PLAN_ANCHOR_LOG_ROOT": str(root),
                                "JUDGE_JEV_LOG_ROOT": str(root),
                                "PATH": os.environ["PATH"],
                                "GIT_CONFIG_GLOBAL": os.devnull,
                                "GIT_CONFIG_NOSYSTEM": "1",
                                "GIT_CEILING_DIRECTORIES": str(root.parent.resolve()),
                            },
                            clear=True,
                        ),
                        sitr_guard,
                        chdir(root),
                    ):
                        self.config(root, runner.address)
                        logger = sc_agent.logger("consumer-test")
                        self.assertTrue(logger["ok"], logger)
                        options = self.call_options(client, root, logger["value"])
                        run = self.open_run(client, options)
                        success = client.call_result(run, REQUEST)
                        self.assertTrue(success["ok"], success)
                        self.assertEqual(success["value"]["q"].noul, 0.75)
                        failure = client.call_result(
                            run,
                            {**REQUEST, "state": "unauthorized"},
                            category_codes={"auth": "TEST.AUTH"},
                        )
                        self.close_run(client, run)
                        self.assertFalse(failure["ok"])
                        self.assertEqual(failure["error"].code, "TEST.AUTH")
                        self.assertEqual(
                            runner.received,
                            [
                                ("/v1/systemone", {**REQUEST, "model": "laya:en"}),
                                (
                                    "/v1/systemone",
                                    {
                                        **REQUEST,
                                        "state": "unauthorized",
                                        "model": "laya:en",
                                    },
                                ),
                            ],
                            "loopback runner received unexpected requests",
                        )
                        self.assertEqual(
                            callable(getattr(client, "extract", None)),
                            client.CLIENT_NAME == "judge-jev",
                        )
                        self.assertEqual(
                            hasattr(client, "sitr"), client.CLIENT_NAME == "judge-jev"
                        )
                        self.assertTrue(sc_agent.flush(logger["value"])["ok"])

                    rows = stored_sessions(root)
                    self.assertEqual(len(rows), 1)
                    self.assertTrue(rows[0]["ok"])
                    for row in rows:
                        self.assertEqual(
                            (row["project"], row["agent_role"]),
                            ("phase-i-loopback", client.CLIENT_NAME),
                        )
                    self.assertEqual({row["request"]["state"] for row in rows}, {"ok"})
                    log = (root / "logs" / "consumer-test.log.jsonl").read_text()
                    self.assertIn("decision.result", log)
                    self.assertIn("http.auth", log)

    def test_sitr_extract_reaches_offline_request_prompt(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            client = self.load_clients(root)[1]
            self.assertTrue(callable(getattr(client, "extract", None)))
            source_path = (
                Path(__file__).resolve().parent / "fixtures" / "sitr_source.py"
            )
            source = source_path.read_text()
            with (
                Runner(1) as runner,
                allow_local_runner(client.CLIENT_NAME, root),
                patch.dict(
                    os.environ,
                    {
                        "FAKE_PROVIDER_KEY": "loopback-secret",
                        "SC_AGENT_HOME": str(root),
                        "DECIDR_LOG_ROOT": str(root),
                        "CONSUMER_TEST_LOG_ROOT": str(root),
                        "PLAN_ANCHOR_LOG_ROOT": str(root),
                        "JUDGE_JEV_LOG_ROOT": str(root),
                        "PATH": os.environ["PATH"],
                        "GIT_CONFIG_GLOBAL": os.devnull,
                        "GIT_CONFIG_NOSYSTEM": "1",
                        "GIT_CEILING_DIRECTORIES": str(root.parent.resolve()),
                    },
                    clear=True,
                ),
                chdir(root),
            ):
                self.config(root, runner.address)
                logger = sc_agent.logger("consumer-test")
                self.assertTrue(logger["ok"], logger)
                extracted = client.extract(
                    "python",
                    source,
                    "(function_definition name: (identifier) @name)",
                    general_log=logger["value"],
                )
                self.assertTrue(extracted["ok"], extracted)
                names = [capture["text"] for capture in extracted["value"]]
                self.assertEqual(set(names), {"validate_claim", "summarize_claim"})
                prompt = "Extracted functions: " + ", ".join(names)
                request = {
                    "state": "offline-dry-run",
                    "questions": {
                        "q": {
                            "type": "noul",
                            "instructions": prompt,
                            "criteria": ["score"],
                        },
                    },
                }
                # The local runner is the dry-run decision endpoint; no remote provider is contacted.
                run = self.open_run(
                    client, self.call_options(client, root, logger["value"])
                )
                result = client.call_result(run, request)
                self.assertTrue(result["ok"], result)
                self.close_run(client, run)
                self.assertEqual(
                    runner.received,
                    [("/v1/systemone", {**request, "model": "laya:en"})],
                    "extracted sitr text did not reach the offline prompt",
                )
                received_prompt = runner.received[0][1]["questions"]["q"][
                    "instructions"
                ]
                for name in names:
                    self.assertIn(
                        name,
                        received_prompt,
                        f"extracted name {name!r} is missing from the sent prompt",
                    )
                self.assertTrue(sc_agent.flush(logger["value"])["ok"])

    def test_keyboard_interrupt_cancels_only_the_current_run(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            client = self.load_clients(root)[0]
            with (
                Runner(2) as runner,
                allow_local_runner(client.CLIENT_NAME, root),
                patch.dict(
                    os.environ,
                    {
                        "FAKE_PROVIDER_KEY": "loopback-secret",
                        "SC_AGENT_HOME": str(root),
                        "DECIDR_LOG_ROOT": str(root),
                        "CONSUMER_TEST_LOG_ROOT": str(root),
                        "PLAN_ANCHOR_LOG_ROOT": str(root),
                        "JUDGE_JEV_LOG_ROOT": str(root),
                        "PATH": os.environ["PATH"],
                        "GIT_CONFIG_GLOBAL": os.devnull,
                        "GIT_CONFIG_NOSYSTEM": "1",
                        "GIT_CEILING_DIRECTORIES": str(root.parent.resolve()),
                    },
                    clear=True,
                ),
                chdir(root),
            ):
                self.config(root, runner.address)
                logger = sc_agent.logger("consumer-test")
                self.assertTrue(logger["ok"], logger)

                def interrupt_after_first_result(_result):
                    raise KeyboardInterrupt

                options = self.call_options(client, root, logger["value"])
                run = self.open_run(client, options, workers=1)
                batch = client.call_batch_results(
                    run, [REQUEST] * 3, on_result=interrupt_after_first_result
                )
                self.assertEqual(
                    runner.received,
                    [("/v1/systemone", {**REQUEST, "model": "laya:en"})],
                    "cancelled batch sent a surplus loopback request",
                )
                self.assertTrue(batch["ok"], batch)
                self.assertEqual(len(batch["value"]), 3)
                self.assertTrue(batch["value"][0]["ok"], batch["value"][0])
                self.assertEqual(
                    [item["error"].code for item in batch["value"][1:]],
                    ["CANCELED", "CANCELED"],
                )

                refused = client.call_result(run, REQUEST)
                self.assertFalse(refused["ok"], refused)
                self.assertEqual(refused["error"].code, "CANCELED")
                self.close_run(client, run)
                later_request = {**REQUEST, "state": "later-run"}
                run = self.open_run(client, options)
                later = client.call_result(run, later_request)
                self.assertTrue(later["ok"], later)
                self.close_run(client, run)
                self.assertEqual(len(runner.received), 2)
                self.assertEqual(
                    runner.received[1],
                    ("/v1/systemone", {**later_request, "model": "laya:en"}),
                )
                self.assertTrue(sc_agent.flush(logger["value"])["ok"])

    def test_wheel_keyboard_interrupt_reaches_each_consumer_cancel_handler(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            client = self.load_clients(root)[0]
            with (
                Runner(0) as runner,
                allow_local_runner(client.CLIENT_NAME, root),
                patch.dict(
                    os.environ,
                    {
                        "FAKE_PROVIDER_KEY": "loopback-secret",
                        "SC_AGENT_HOME": str(root),
                        "DECIDR_LOG_ROOT": str(root),
                        "CONSUMER_TEST_LOG_ROOT": str(root),
                        "PLAN_ANCHOR_LOG_ROOT": str(root),
                        "JUDGE_JEV_LOG_ROOT": str(root),
                        "PATH": os.environ["PATH"],
                        "GIT_CONFIG_GLOBAL": os.devnull,
                        "GIT_CONFIG_NOSYSTEM": "1",
                        "GIT_CEILING_DIRECTORIES": str(root.parent.resolve()),
                    },
                    clear=True,
                ),
                chdir(root),
            ):
                self.config(root, runner.address)
                logger = sc_agent.logger("consumer-test")
                self.assertTrue(logger["ok"], logger)
                options = self.call_options(client, root, logger["value"])

                for method, native_call in (
                    (client.call_result, "send"),
                    (client.call_batch_results, "send_batch"),
                ):
                    with self.subTest(native_call=native_call):
                        real = self.open_run(client, options)
                        interrupted = MagicMock()
                        interrupted.run_id = real.run_id
                        interrupted.cancel.side_effect = real.cancel
                        getattr(
                            interrupted, native_call
                        ).side_effect = KeyboardInterrupt
                        result = method(
                            interrupted,
                            REQUEST if native_call == "send" else [REQUEST],
                        )
                        self.assertFalse(result["ok"], result)
                        self.assertEqual(result["error"].code, "CANCELED")
                        interrupted.cancel.assert_called_once()

                        probe = real.send(REQUEST)
                        self.assertFalse(probe["ok"], probe)
                        self.assertEqual(probe["error"]["id"], "decision.cancelled")
                        self.close_run(client, real)

                self.assertEqual(
                    runner.received,
                    [],
                    "KeyboardInterrupt handlers sent unexpected requests",
                )
                self.assertTrue(sc_agent.flush(logger["value"])["ok"])


if __name__ == "__main__":
    unittest.main()
