#!/usr/bin/env python3
"""Fail when any crate's sc-lint production-line total exceeds its limit or has no limit."""

import json
from pathlib import Path
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]


def report(totals, limits):
    """Return one row per crate and whether every crate is within a configured limit."""
    rows, ok = [], True
    for row in totals:
        name, count = row["crate"], row["prod"]
        limit = limits.get(name)
        if limit is None:
            rows.append(
                f"FAIL {name}: {count} production lines; no limit set in sc-lint.toml"
            )
            ok = False
        elif count > limit:
            rows.append(f"FAIL {name}: {count} production lines exceeds {limit}")
            ok = False
        else:
            rows.append(f"OK {name}: {count}/{limit} production lines")
    return rows, ok


def main():
    config = tomllib.loads((ROOT / "sc-lint.toml").read_text())
    limits = config["tool"]["sc-agent"]["crate-size-limits"]
    try:
        result = subprocess.run(
            [
                sys.executable,
                str(ROOT / ".sc-lint" / "bootstrap.py"),
                "exec",
                "--config",
                str(ROOT / "sc-lint.toml"),
                "--",
                "sc-lint",
                "--root",
                str(ROOT),
                "lint",
                "line-counts",
                "--json",
            ],
            stdout=subprocess.PIPE,
            text=True,
            check=False,
        )
    except OSError as error:
        print(f"sc-lint line-counts unavailable: {error}", file=sys.stderr)
        return 1
    if result.returncode:
        print(result.stdout, file=sys.stderr, end="")
        return result.returncode
    payload = json.loads(result.stdout)
    if not payload.get("ok"):
        print(json.dumps(payload), file=sys.stderr)
        return 1
    rows, ok = report(payload["data"]["crate_totals"], limits)
    for line in rows:
        print(line)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
