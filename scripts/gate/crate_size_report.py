#!/usr/bin/env python3
"""Report sc-lint production-line totals against provisional per-crate limits."""
import json
from pathlib import Path
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]


def report(totals, limits):
    """Return warning and unconfigured rows; budget overruns are not failures."""
    rows = []
    for row in totals:
        name, count = row["crate"], row["prod"]
        limit = limits.get(name)
        if limit is None:
            rows.append(f"INFO {name}: {count} production lines; no limit selected")
        elif count > limit:
            rows.append(f"WARNING {name}: {count} production lines exceeds {limit}; address after wave or phase")
        else:
            rows.append(f"OK {name}: {count}/{limit} production lines")
    return rows


def main():
    config = tomllib.loads((ROOT / "sc-lint.toml").read_text())
    limits = config["tool"]["sc-agent"]["crate-size-limits"]
    try:
        result = subprocess.run(
            [sys.executable, str(ROOT / ".sc-lint" / "bootstrap.py"), "exec", "--config", str(ROOT / "sc-lint.toml"),
             "--", "sc-lint", "--root", str(ROOT), "lint", "line-counts", "--json"],
            stdout=subprocess.PIPE, text=True, check=False,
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
    totals = {row["crate"]: dict(row) for row in payload["data"]["crate_totals"]}
    for file in payload["data"]["files"]:
        parts = Path(file["path"]).parts
        if len(parts) == 4 and parts[0] == "crates" and parts[2:] == ("src", "constants.rs"):
            totals[file["crate"]]["prod"] -= file["prod"]
    for line in report(totals.values(), limits):
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
