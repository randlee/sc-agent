#!/usr/bin/env python3
"""Anchor-tuning loop scoreboard (loop.txt, THE SCOREBOARD).

Reads loop/r<N>/results/*.json (one per anchor:
  {"anchor","state","class","owner_question","cases_right","lowest_deciding_conf","rounds","jev_calls"},
  state one of accepted / in_progress / returned; cases_right "n of m" or [n, m] or {"right","total"})
and loop/r<N>/timing.json ({"start","end"}: ISO UTC strings, both from `date -u` on the same clock),
writes loop/scoreboard.md and prints
  "round n: accepted a, in progress b, returned c, cases x of y, m minutes".
Standard library only; no network; reads no clock (minutes come from timing.json only).
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import sys
from datetime import datetime

HERE = os.path.dirname(os.path.abspath(__file__))
STATES = ("accepted", "in_progress", "returned")


def parse_cases(v) -> tuple:
    if isinstance(v, dict):
        return int(v["right"]), int(v["total"])
    if isinstance(v, (list, tuple)):
        return int(v[0]), int(v[1])
    if isinstance(v, str):
        a, _, b = v.partition(" of ")
        return int(a), int(b)
    raise ValueError(f"cases_right not understood: {v!r}")


def parse_time(s: str) -> datetime:
    s = s.strip()
    if s.endswith("Z"):
        s = s[:-1] + "+00:00"
    try:
        return datetime.fromisoformat(s)
    except ValueError:
        return datetime.strptime(
            s, "%a %b %d %H:%M:%S UTC %Y"
        )  # plain `date -u` output


def minutes(timing: dict) -> float:
    start, end = parse_time(timing["start"]), parse_time(timing["end"])
    if (start.tzinfo is None) != (end.tzinfo is None):
        raise ValueError("start and end must both carry, or both omit, a UTC offset")
    m = (end - start).total_seconds() / 60.0
    if m < 0:
        raise ValueError(f"round end {timing['end']} is before start {timing['start']}")
    return m


def load_round(round_dir: str) -> tuple:
    rows = []
    for p in sorted(glob.glob(os.path.join(round_dir, "results", "*.json"))):
        with open(p, encoding="utf-8") as fh:
            r = json.load(fh)
        state = str(r["state"]).replace(" ", "_")
        if state not in STATES:
            raise ValueError(f"{p}: state {r['state']!r} not in {STATES}")
        r["state"] = state
        r["_cases"] = parse_cases(r["cases_right"])
        rows.append(r)
    with open(os.path.join(round_dir, "timing.json"), encoding="utf-8") as fh:
        timing = json.load(fh)
    return sorted(rows, key=lambda r: r["anchor"]), timing


def state_text(r: dict, n: int) -> str:
    if r["state"] == "accepted":
        return "accepted"
    if r["state"] == "in_progress":
        return f"in round {n}"
    text = f"returned {r.get('class') or '?'}"
    if r.get("owner_question"):
        text += f" ({r['owner_question']})"
    return text


def totals(rows: list, timing: dict) -> dict:
    return {s: sum(r["state"] == s for r in rows) for s in STATES} | {
        "right": sum(r["_cases"][0] for r in rows),
        "total": sum(r["_cases"][1] for r in rows),
        "minutes": minutes(timing),
    }


def summary_line(n: int, t: dict) -> str:
    return (
        f"round {n}: accepted {t['accepted']}, in progress {t['in_progress']}, returned {t['returned']}, "
        f"cases {t['right']} of {t['total']}, {t['minutes']:.0f} minutes"
    )


def render(n: int, rows: list, timing: dict) -> str:
    t = totals(rows, timing)
    out = [
        f"# Anchor-tuning scoreboard, round {n}",
        "",
        f"Round clock (date -u): start {timing['start']}, end {timing['end']}.",
        "",
        "| anchor | state | cases right at 0.6 | lowest deciding confidence | rounds used | Jev calls |",
        "|---|---|---|---|---|---|",
    ]
    for r in rows:
        low = r.get("lowest_deciding_conf")
        out.append(
            f"| {r['anchor']} | {state_text(r, n)} | {r['_cases'][0]} of {r['_cases'][1]} | "
            f"{'-' if low is None else f'{float(low):.2f}'} | {r.get('rounds', '-')} | {r.get('jev_calls', '-')} |"
        )
    out += [
        "",
        f"**Totals:** accepted {t['accepted']}, in progress {t['in_progress']}, returned {t['returned']}; "
        f"cases right at 0.6: {t['right']} of {t['total']}; wall clock {t['minutes']:.1f} minutes.",
        "",
    ]
    return "\n".join(out)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("round", type=int, help="round number N (reads loop/r<N>/)")
    ap.add_argument(
        "--loop-dir",
        default=HERE,
        help="loop directory (default: this script's directory)",
    )
    ap.add_argument("--out", help="scoreboard path (default: <loop-dir>/scoreboard.md)")
    a = ap.parse_args(argv)
    rows, timing = load_round(os.path.join(a.loop_dir, f"r{a.round}"))
    if not rows:
        print(f"no result files in r{a.round}/results/", file=sys.stderr)
        return 2
    with open(
        a.out or os.path.join(a.loop_dir, "scoreboard.md"), "w", encoding="utf-8"
    ) as fh:
        fh.write(render(a.round, rows, timing))
    print(summary_line(a.round, totals(rows, timing)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
