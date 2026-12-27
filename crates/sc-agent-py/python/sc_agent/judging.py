"""Shared verdict rules and result storage for decision clients."""

from __future__ import annotations

import json
from collections.abc import Mapping, Sequence
from functools import wraps
from typing import Any

from . import _native, decidr

Envelope = dict[str, Any]


def answer_choice(answer: Any) -> tuple[str, float]:
    if hasattr(answer, "noul"):
        p = answer.noul
        return ("yes" if p >= 0.5 else "no", abs(p - 0.5) * 2)
    return answer.choice, answer.confidence


def role_answers(
    answers: Mapping[str, Any], roles: Mapping[str, str | None] | None
) -> dict[str, tuple[str, float]]:
    return {
        role: answer_choice(answers[qid])
        for role, qid in (roles or {}).items()
        if qid and qid in answers
    }


def decide(
    answers: Mapping[str, Any],
    roles: Mapping[str, str | None],
    threshold: float,
    kind: str = "directive",
) -> tuple[str, float]:
    got = role_answers(answers, roles)
    rel, rel_c = got.get("relevance", (None, 0.0))
    comp, comp_c = got.get("compliance", (None, 0.0))
    conf, conf_c = got.get("conflict", (None, 0.0))
    evid, evid_c = got.get("evidence", (None, 0.0))
    # The compliance question answers no for items that simply refrain.
    if kind == "prohibition":
        minimum = min(rel_c, conf_c)
        if rel == "no" and rel_c >= threshold:
            return "not_applicable", minimum
        if conf == "yes" and conf_c >= threshold:
            return "contradicted", minimum
        if rel == "unclear" or rel_c < threshold or conf != "no" or conf_c < threshold:
            return "underspecified", minimum
        if roles.get("evidence") and evid == "no" and evid_c >= threshold:
            return "asserted_only", minimum
        return "satisfied", minimum
    minimum = min(rel_c, comp_c, conf_c)
    if rel == "no" and rel_c >= threshold:
        return "not_applicable", minimum
    if conf == "yes" and conf_c >= threshold:
        return "contradicted", minimum
    if rel == "unclear" or rel_c < threshold or comp == "unclear" or comp_c < threshold:
        return "underspecified", minimum
    if comp == "no":
        return "not_addressed", minimum
    if comp == "yes" and conf == "no" and conf_c >= threshold:
        if roles.get("evidence") and evid == "no" and evid_c >= threshold:
            return "asserted_only", minimum
        return "satisfied", minimum
    return "underspecified", minimum


def build_state(anchor: Mapping[str, Any], item: Mapping[str, Any]) -> dict[str, Any]:
    return {
        "anchor": {
            "id": anchor["id"],
            "statement": anchor["statement"],
            "scope": anchor.get("scope") or "",
        },
        "item": {
            "id": item["id"],
            "title": item.get("title") or "",
            "text": item["text"],
        },
    }


def _failure(identifier: str, message: str, action: str, category: str) -> Envelope:
    return {
        "ok": False,
        "error": {
            "id": identifier,
            "message": message,
            "action": action,
            "category": category,
        },
    }


def _guard(function: Any) -> Any:
    @wraps(function)
    def guarded(*args: Any, **kwargs: Any) -> Envelope:
        try:
            return function(*args, **kwargs)
        except Exception as error:
            return _failure(
                "sc_agent.invalid_option",
                str(error),
                "Correct the named Python argument and retry.",
                "validation",
            )

    return guarded


def _copy_old(database: decidr.Database, tool: str, prefix: str) -> Envelope:
    found = database.query(
        "SELECT schema_version FROM schema_versions WHERE owner = ?", [tool]
    )
    if not found["ok"] or not found["value"]:
        return found
    pairs = (
        (f"{prefix}runs", "result_runs", ("run_id",)),
        (f"{prefix}results", "results", ("run_id", "seq")),
        (f"{prefix}result_sessions", "result_sessions", ("run_id", "seq", "ordinal")),
    )
    checks = [
        f"EXISTS (SELECT 1 FROM {old} o WHERE NOT EXISTS (SELECT 1 FROM {new} n WHERE "
        + " AND ".join(f"n.{key} = o.{key}" for key in keys)
        + "))"
        for old, new, keys in pairs
    ]
    missing = database.query("SELECT " + " OR ".join(checks))
    if not missing["ok"] or not missing["value"][0][0]:
        return missing
    statements = []
    for old, new, keys in pairs:
        columns = database.query(
            "SELECT name FROM pragma_table_info(?) ORDER BY cid", [old]
        )
        if not columns["ok"]:
            return columns
        names = ", ".join(row[0] for row in columns["value"])
        match = " AND ".join(f"n.{key} = o.{key}" for key in keys)
        statements.append(
            (
                f"INSERT INTO {new} ({names}) SELECT {names} FROM {old} o WHERE NOT EXISTS "
                f"(SELECT 1 FROM {new} n WHERE {match}) ORDER BY o.rowid",
                [],
            )
        )
    return database.execute_batch(statements)


@_guard
def open_results(
    *, tool: str, general_log: Any = None, old_prefix: str | None = None
) -> Envelope:
    opened = decidr.database(general_log=general_log, tool=tool)
    if not opened["ok"]:
        return opened
    database = opened["value"]
    registered = database.register_schema(
        _native.RESULTS_OWNER,
        _native.RESULTS_SCHEMA_VERSION,
        list(_native.RESULTS_CREATE_SQL),
    )
    if not registered["ok"]:
        return registered
    if old_prefix is not None:
        copied = _copy_old(database, tool, old_prefix)
        if not copied["ok"]:
            return copied
    return {"ok": True, "value": database}


def _result_statements(
    run_id: str, seq: int, row: Mapping[str, Any]
) -> list[tuple[str, list[Any]]]:
    values = dict(
        row,
        run_id=run_id,
        seq=seq,
        detail_json=json.dumps(row.get("detail") or {}, ensure_ascii=False),
    )
    for field in ("path", "error"):
        values[field + "_json"] = (
            None
            if row.get(field) is None
            else json.dumps(row[field], ensure_ascii=False)
        )
    statements = [
        (
            _native.INSERT_RESULT_SQL,
            [values.get(name) for name in _native.RESULT_COLUMNS],
        )
    ]
    sessions: Sequence[tuple[str, str]] = row.get("sessions") or []
    statements.extend(
        (_native.INSERT_RESULT_SESSION_SQL, [run_id, seq, ordinal, session_id, role])
        for ordinal, (session_id, role) in enumerate(sessions)
    )
    return statements


@_guard
def insert_result(
    database: decidr.Database, run_id: str, seq: int, row: Mapping[str, Any]
) -> Envelope:
    return database.execute_batch(_result_statements(run_id, seq, row))


@_guard
def insert_run(
    database: decidr.Database,
    run_id: str,
    identity: Mapping[str, str],
    status: str,
    summary: Mapping[str, Any],
    results: Sequence[Mapping[str, Any]] = (),
) -> Envelope:
    statements = [
        statement
        for seq, row in enumerate(results)
        for statement in _result_statements(run_id, seq, row)
    ]
    statements.append(
        (
            _native.INSERT_RESULT_RUN_SQL,
            [
                run_id,
                identity["repo"],
                identity["project"],
                status,
                json.dumps(summary, ensure_ascii=False),
            ],
        )
    )
    return database.execute_batch(statements)


@_guard
def read_runs(
    database: decidr.Database,
    tool: str,
    *,
    run_id: str | None = None,
    mode: str | None = None,
    repos: Sequence[str] = (),
    projects: Sequence[str] = (),
) -> Envelope:
    clauses, params = ["r.tool = ?"], [tool]
    for column, values in (
        ("r.run_id", () if run_id is None else (run_id,)),
        ("r.mode", () if mode is None else (mode,)),
        ("x.repo", repos),
        ("x.project", projects),
    ):
        if values:
            clauses.append(f"{column} IN ({', '.join('?' for _ in values)})")
            params.extend(values)
    where = " WHERE " + " AND ".join(clauses)
    joined = " JOIN runs r ON r.run_id = v.run_id LEFT JOIN result_runs x ON x.run_id = r.run_id"
    runs = database.query(
        "SELECT r.run_id, r.mode, x.repo, x.project, x.status, x.summary_json FROM runs r "
        "LEFT JOIN result_runs x ON x.run_id = r.run_id"
        + where
        + " ORDER BY x.insert_seq IS NULL, x.insert_seq, r.rowid",
        params,
    )
    if not runs["ok"]:
        return runs
    rows = database.query(
        "SELECT "
        + ", ".join("v." + name for name in _native.RESULT_COLUMNS)
        + " FROM results v"
        + joined
        + where
        + " ORDER BY v.run_id, v.seq",
        params,
    )
    if not rows["ok"]:
        return rows
    sessions = database.query(
        "SELECT v.run_id, v.seq, v.session_id, v.role FROM result_sessions v"
        + joined
        + where
        + " ORDER BY v.run_id, v.seq, v.ordinal",
        params,
    )
    if not sessions["ok"]:
        return sessions
    used: dict[tuple[str, int], list[dict[str, str]]] = {}
    for rid, seq, session_id, role in sessions["value"]:
        used.setdefault((rid, seq), []).append({"session_id": session_id, "role": role})
    by_run: dict[str, list[dict[str, Any]]] = {}
    result = []
    rid = ""
    try:
        for values in rows["value"]:
            row = dict(zip(_native.RESULT_COLUMNS, values))
            rid = row["run_id"]
            for field in ("path", "error", "detail"):
                text = row.pop(field + "_json")
                row[field] = None if text is None else json.loads(text)
            row["sessions"] = used.get((rid, row["seq"]), [])
            by_run.setdefault(rid, []).append(row)
        for rid, command, repo, project, status, summary in runs["value"]:
            parsed = None if summary is None else json.loads(summary)
            result.append(
                {
                    "run_id": rid,
                    "mode": command,
                    "repo": repo,
                    "project": project,
                    "status": status,
                    "summary": parsed,
                    "results": by_run.get(rid, []),
                }
            )
    except (ValueError, TypeError) as error:
        return _failure(
            "log.sqlite_value",
            f"run {rid}: {error}",
            "Check the stored SQLite value and its expected type.",
            "log",
        )
    return {"ok": True, "value": result}
