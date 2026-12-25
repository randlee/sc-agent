from typing import Any

class Logger: ...

def languages(
    *, general_log: Logger | None = None, tool: str = "sitr"
) -> dict[str, Any]: ...
def queries(
    language: str, *, general_log: Logger | None = None, tool: str = "sitr"
) -> dict[str, Any]: ...
def query(
    language: str,
    source: str,
    query: str,
    *,
    general_log: Logger | None = None,
    tool: str = "sitr",
) -> dict[str, Any]: ...
def run(
    language: str,
    name: str,
    source: str,
    *,
    general_log: Logger | None = None,
    tool: str = "sitr",
) -> dict[str, Any]: ...
