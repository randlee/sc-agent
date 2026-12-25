#!/usr/bin/env python3
"""Rule-variant benchmark for the anchor verdict rule (loop.txt, TESTING A RULE CHANGE).

Exists to qualify the plan-anchor change; delete from this repo when that change lands in plan-anchor,
where it becomes that repo's test.

Benchmark = every anchor's frozen test set (loop/r<N>/<ANCHOR>/results.jsonl + oracle.frozen.json)
plus the 12 x 33 gate cells (qual/r1/results.jsonl, qual/r2/results.jsonl). Re-scores the recorded
Jev answers offline under the current rule (qual/score.py, imported, not copied) and under a variant,
prints both totals lines side by side and every cell whose verdict changes.

Test-set case right = scored verdict equals the oracle's expected_verdict ("candidate_not_applicable"
counts as "not_applicable": agent agreement is assumed). Gate cells have no oracle: their line counts
verdicts. Only recorded answers are re-scored; re-running Jev (e.g. on a variant of the canonical
question text) is out of scope for v1.
"""

from __future__ import annotations

import argparse
import glob
import importlib.util
import json
import os
import sys
from collections import Counter

HERE = os.path.dirname(os.path.abspath(__file__))
QUAL = os.path.join(os.path.dirname(HERE), "qual")
sys.path.insert(0, QUAL)
import score  # noqa: E402  (qual/score.py: the current rule)


def current_rule(records: list) -> str:
    return score.score_cell(records)["verdict"]


def flag_rule(
    relevance_threshold=None, relevance_yes_deciding=False, bundled_threshold=None
):
    """Variant built from score.py's pieces; unset flags keep the current rule's behaviour."""
    rt = score.THRESHOLD if relevance_threshold is None else relevance_threshold
    bt = score.THRESHOLD if bundled_threshold is None else bundled_threshold

    def rule(records: list) -> str:
        base = score.score_cell(
            records, bt
        )  # compliance/conflict tree at the bundled threshold
        if not any(r.get("answers") for r in records):
            return base["verdict"]
        rels = [
            score.choice_of(
                r["answers"],
                {**score.DEFAULT_ROLES, **(r.get("roles") or {})}["relevance"],
            )
            for r in records
        ]
        if len(records) >= 2 and all(c == "no" and p >= rt for c, p in rels):
            return "candidate_not_applicable"
        if relevance_yes_deciding and not all(c == "yes" and p >= rt for c, p in rels):
            return "underspecified"
        return base["full"]

    return rule


def load_rule_file(path: str):
    spec = importlib.util.spec_from_file_location("variant_rule", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod.rule  # rule(records: list[dict]) -> verdict str; may use `import score`


def norm(v: str) -> str:
    return "not_applicable" if v == "candidate_not_applicable" else v


def pick_candidate(folder: str, records: list) -> str:
    rp = os.path.join(folder, "result.json")
    if os.path.exists(rp):
        with open(rp, encoding="utf-8") as fh:
            data = json.load(fh).get("data") or {}
        for c in data.get("candidate_rankings") or []:
            if c.get("selected"):
                return c["bundle_id"]
    ids = sorted({r.get("candidate_id", "baseline") for r in records})
    return "baseline" if "baseline" in ids or len(ids) != 1 else ids[0]


def load_test_sets(round_dir: str) -> list:
    """[(anchor_folder, case_id, expected_verdict, records)] for every case in every frozen oracle."""
    cases = []
    for oracle_path in sorted(
        glob.glob(os.path.join(round_dir, "*", "oracle.frozen.json"))
    ):
        folder = os.path.dirname(oracle_path)
        with open(oracle_path, encoding="utf-8") as fh:
            oracle = json.load(fh)
        with open(os.path.join(folder, "results.jsonl"), encoding="utf-8") as fh:
            records = [json.loads(l) for l in fh if l.strip()]
        cand = pick_candidate(folder, records)
        for case in oracle["cases"]:
            recs = sorted(
                (
                    r
                    for r in records
                    if r["item_id"] == case["case_id"]
                    and r.get("candidate_id", "baseline") == cand
                ),
                key=lambda r: r.get("repeat", 0),
            )
            if not recs:
                raise ValueError(
                    f"{folder}: no records for case {case['case_id']} candidate {cand}"
                )
            cases.append(
                (
                    os.path.basename(folder),
                    case["case_id"],
                    case["expected_verdict"],
                    recs,
                )
            )
    return cases


def run(rule, cases: list, gate_cells: dict) -> dict:
    tests = {(a, c): norm(rule(recs)) for a, c, _, recs in cases}
    right = sum(tests[(a, c)] == exp for a, c, exp, _ in cases)
    gate = {k: rule(v) for k, v in gate_cells.items()}
    return {"tests": tests, "right": right, "total": len(cases), "gate": gate}


def line(r: dict) -> str:
    g = Counter(r["gate"].values())
    return (
        f"cases {r['right']} of {r['total']}; gate cells {len(r['gate'])}: "
        + ", ".join(f"{k} {v}" for k, v in sorted(g.items()))
    )


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(
        description=__doc__.splitlines()[0],
        epilog=(
            "Out of scope for v1: re-running Jev (for example on a variant of the canonical question text); "
            "only recorded answers are re-scored, offline."
        ),
    )
    ap.add_argument(
        "round", type=int, help="round N: test sets under loop/r<N>/<ANCHOR>/"
    )
    ap.add_argument("--loop-dir", default=HERE)
    ap.add_argument(
        "--gate",
        nargs="*",
        default=[
            os.path.join(QUAL, "r1", "results.jsonl"),
            os.path.join(QUAL, "r2", "results.jsonl"),
        ],
        help="gate repeat files (default: qual/r1 and qual/r2 results.jsonl)",
    )
    ap.add_argument(
        "--relevance-threshold",
        type=float,
        help="confidence a relevance 'no' (or 'yes' with "
        "--relevance-yes-deciding) needs on every repeat to decide (current 0.6)",
    )
    ap.add_argument(
        "--relevance-yes-deciding",
        action="store_true",
        help="a cell that is not stopped needs "
        "relevance 'yes' at the relevance threshold on every repeat, otherwise underspecified",
    )
    ap.add_argument(
        "--bundled-threshold",
        type=float,
        help="threshold for the compliance/conflict answers (current 0.6)",
    )
    ap.add_argument(
        "--rule-file",
        help="Python file defining rule(records) -> verdict; overrides the flags",
    )
    a = ap.parse_args(argv)
    rule = (
        load_rule_file(a.rule_file)
        if a.rule_file
        else flag_rule(
            a.relevance_threshold, a.relevance_yes_deciding, a.bundled_threshold
        )
    )
    cases = load_test_sets(os.path.join(a.loop_dir, f"r{a.round}"))
    gate_cells = score.load(a.gate) if a.gate else {}
    cur, var = run(current_rule, cases, gate_cells), run(rule, cases, gate_cells)
    print(f"current: {line(cur)}")
    print(f"variant: {line(var)}")
    exp = {(a_, c): e for a_, c, e, _ in cases}
    for k in sorted(cur["tests"]):
        if cur["tests"][k] != var["tests"][k]:
            print(
                f"test {k[0]} {k[1]}: {cur['tests'][k]} -> {var['tests'][k]} (expected {exp[k]})"
            )
    for k in sorted(cur["gate"]):
        if cur["gate"][k] != var["gate"][k]:
            print(f"gate {k[0]} {k[1]}: {cur['gate'][k]} -> {var['gate'][k]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
