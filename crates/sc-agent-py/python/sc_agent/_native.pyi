"""Types of the native sc_agent._native module (registered by the product crates).

Every function returns a result value, never raises: {"ok": True, "value": ...} or
{"ok": False, "error": {"id", "message", "action", "category", ...}}.
Python binding error IDs use the sc_agent.* prefix.
The public Run and Logger classes are re-exported by sc_agent.decidr; Cancel, send, send_batch,
digest, flush, log and logger by sc_agent.
"""

from collections.abc import Callable, Iterable
from types import ModuleType
from typing import Any, Literal, Self

decidr: ModuleType
sitr: ModuleType

Envelope = dict[str, Any]
Request = str | dict[str, Any]

def logger(name: str, *, tool: str = "decidr") -> Envelope: ...
def log(
    logger: Logger | None, event: dict[str, Any], *, tool: str = "decidr"
) -> Envelope: ...
def flush(logger: Logger, *, tool: str = "decidr") -> Envelope: ...
def digest(
    request: dict[str, Any],
    question: str,
    *,
    general_log: Logger | None = None,
    tool: str = "decidr",
) -> Envelope: ...

class Logger: ...

class Cancel:
    def __init__(self) -> None: ...
    def cancel(self) -> Envelope: ...

def send(
    request: Request,
    *,
    tool: str = "decidr",
    model: str | None = None,
    project: str | None = None,
    agent_role: str | None = None,
    config_dir: str | None = None,
    repository_root: str | None = None,
    general_log: Logger | None = None,
    timeout_secs: float | None = None,
    workers: int | None = None,
    cancel: Cancel | None = None,
    base_url: str | None = None,
    sleep: Callable[[float], object] | None = None,
    keyring_lookup: Callable[[str], str] | None = None,
    tool_version: str | None = None,
    mode: str | None = None,
    cache: bool = False,
) -> Envelope: ...
def send_batch(
    requests: Iterable[Request],
    *,
    tool: str = "decidr",
    model: str | None = None,
    project: str | None = None,
    agent_role: str | None = None,
    config_dir: str | None = None,
    repository_root: str | None = None,
    general_log: Logger | None = None,
    timeout_secs: float | None = None,
    workers: int | None = None,
    on_result: Callable[[int, Envelope], object] | None = None,
    cancel: Cancel | None = None,
    base_url: str | None = None,
    sleep: Callable[[float], object] | None = None,
    keyring_lookup: Callable[[str], str] | None = None,
    tool_version: str | None = None,
    mode: str | None = None,
    cache: bool = False,
) -> Envelope: ...

class Run:
    def __init__(
        self,
        *,
        tool: str,
        agent_role: str,
        model: str | None = None,
        project: str | None = None,
        config_dir: str | None = None,
        repository_root: str | None = None,
        general_log: Logger | None = None,
        timeout_secs: float | None = None,
        workers: int | None = None,
        base_url: str | None = None,
        sleep: Callable[[float], object] | None = None,
        keyring_lookup: Callable[[str], str] | None = None,
        tool_version: str | None = None,
        mode: str | None = None,
        cache: bool | None = None,
        cancel: Cancel | None = None,
    ) -> None: ...
    def __enter__(self) -> Self: ...
    def __exit__(
        self, kind: object, value: object, traceback: object
    ) -> Literal[False]: ...
    def close(self) -> Envelope: ...
    @property
    def run_id(self) -> Envelope: ...
    @property
    def identity(self) -> Envelope: ...
    def sends_to(self, provider: str) -> Envelope: ...
    def cancel(self) -> Envelope: ...
    def send(self, request: Request, *, cache: bool | None = None) -> Envelope: ...
    def send_batch(
        self,
        requests: Iterable[Request],
        *,
        on_result: Callable[[int, Envelope], object] | None = None,
        cache: bool | None = None,
    ) -> Envelope: ...

TYPESAFE: str

RESULTS_OWNER: str
RESULTS_SCHEMA_VERSION: str
RESULT_COLUMNS: list[str]
RESULTS_CREATE_SQL: list[str]
INSERT_RESULT_RUN_SQL: str
INSERT_RESULT_SQL: str
INSERT_RESULT_SESSION_SQL: str

def database(
    root: str | None = None, *, general_log: Logger | None = None, tool: str = "decidr"
) -> Envelope: ...
def reader(
    root: str | None = None, *, general_log: Logger | None = None, tool: str = "decidr"
) -> Envelope: ...

class Database:
    def register_schema(
        self,
        owner: str,
        version: str,
        create: list[str],
        *,
        upgrades: list[tuple[str, str, list[str]]] = ...,
    ) -> Envelope: ...
    def execute(self, sql: str, params: list[Any] = ...) -> Envelope: ...
    def execute_batch(self, statements: list[tuple[str, list[Any]]]) -> Envelope: ...
    def query(self, sql: str, params: list[Any] = ...) -> Envelope: ...

class Reader:
    def query(
        self, sql: str, params: list[Any] = ..., versions: dict[str, str] = ...
    ) -> Envelope: ...
    def session(self, session_id: str) -> Envelope: ...
    def run(self, run_id: str) -> Envelope: ...

class MessageRow:
    @property
    def request_sha256(self) -> str: ...
    @property
    def request_json(self) -> Any: ...

class ResponseRow:
    @property
    def insert_seq(self) -> int: ...
    @property
    def session_id(self) -> str: ...
    @property
    def request_sha256(self) -> str: ...
    @property
    def model_requested(self) -> str: ...
    @property
    def model_answered(self) -> str | None: ...
    @property
    def provider(self) -> str: ...
    @property
    def repo(self) -> str: ...
    @property
    def project(self) -> str: ...
    @property
    def agent_role(self) -> str: ...
    @property
    def tool(self) -> str: ...
    @property
    def tool_version(self) -> str: ...
    @property
    def usage_json(self) -> Any | None: ...
    @property
    def result_json(self) -> Any: ...

class RunRow:
    @property
    def run_id(self) -> str: ...
    @property
    def tool(self) -> str: ...
    @property
    def mode(self) -> str: ...

class RunEntryRow:
    @property
    def run_id(self) -> str: ...
    @property
    def entry_seq(self) -> int: ...
    @property
    def request_sha256(self) -> str: ...
    @property
    def session_id(self) -> str: ...
    @property
    def cached(self) -> bool: ...

class SessionRecord:
    @property
    def message(self) -> MessageRow: ...
    @property
    def response(self) -> ResponseRow: ...

class RunEntryRecord:
    @property
    def entry(self) -> RunEntryRow: ...
    @property
    def session(self) -> SessionRecord: ...

class RunRecord:
    @property
    def run(self) -> RunRow: ...
    @property
    def ended(self) -> bool: ...
    @property
    def entries(self) -> list[RunEntryRecord]: ...

def provider_keys() -> Envelope: ...
def languages(*, general_log: Logger | None = None, tool: str = "sitr") -> Envelope: ...
def queries(
    language: str, *, general_log: Logger | None = None, tool: str = "sitr"
) -> Envelope: ...
def query(
    language: str,
    source: str,
    query: str,
    *,
    general_log: Logger | None = None,
    tool: str = "sitr",
) -> Envelope: ...
def run(
    language: str,
    name: str,
    source: str,
    *,
    general_log: Logger | None = None,
    tool: str = "sitr",
) -> Envelope: ...
def typed_answer(
    answer: dict[str, Any], *, general_log: Logger | None = None, tool: str = "decidr"
) -> Envelope: ...
def check_answers(
    questions: dict[str, Any],
    answers: dict[str, Any],
    *,
    general_log: Logger | None = None,
    tool: str = "decidr",
) -> Envelope: ...
def categories(
    *, general_log: Logger | None = None, tool: str = "decidr"
) -> Envelope: ...

class Bounds:
    __match_args__ = ("top", "bottom", "left", "right")
    @property
    def top(self) -> float: ...
    @property
    def bottom(self) -> float: ...
    @property
    def left(self) -> float: ...
    @property
    def right(self) -> float: ...

class NoulAnswer:
    __match_args__ = ("noul",)
    @property
    def noul(self) -> float: ...

class ChoiceAnswer:
    __match_args__ = ("choice", "confidence", "probabilities")
    @property
    def choice(self) -> str: ...
    @property
    def confidence(self) -> float: ...
    @property
    def probabilities(self) -> dict[str, float]: ...

class ScoreAnswer:
    __match_args__ = ("score", "confidence", "legend", "probabilities")
    @property
    def score(self) -> float: ...
    @property
    def confidence(self) -> float: ...
    @property
    def legend(self) -> dict[str, str]: ...
    @property
    def probabilities(self) -> dict[str, float]: ...

class BoxAnswer:
    __match_args__ = ("box", "confidence")
    @property
    def box(self) -> Bounds | None: ...
    @property
    def confidence(self) -> float | None: ...

class CategoryInfo:
    __match_args__ = ("name", "code", "retryable")
    @property
    def name(self) -> str: ...
    @property
    def code(self) -> str: ...
    @property
    def retryable(self) -> bool: ...
