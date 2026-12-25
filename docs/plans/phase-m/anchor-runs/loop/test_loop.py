#!/usr/bin/env python3
"""Offline tests for scoreboard.py and variant.py with hand-built fixtures. Run: python3 test_loop.py"""

import contextlib
import io
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import scoreboard  # noqa: E402
import variant  # noqa: E402


def write(path, obj):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as fh:
        if isinstance(obj, list):
            fh.write("".join(json.dumps(o) + "\n" for o in obj))
        else:
            json.dump(obj, fh)


def rec(
    item, rel, comp, conf, anchor="ANC-T", cand="baseline", repeat=1, kind="directive"
):
    a = lambda c, p: {"choice": c, "confidence": p}  # noqa: E731
    return {
        "item_id": item,
        "anchor_id": anchor,
        "candidate_id": cand,
        "repeat": repeat,
        "kind": kind,
        "answers": {
            "relevant": a(*rel),
            "addressed": a(*comp),
            "contradicted": a(*conf),
        },
    }


def run_main(fn, argv):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        rc = fn(argv)
    return rc, buf.getvalue()


class ScoreboardTest(unittest.TestCase):
    def test_table_totals_and_line(self):
        with tempfile.TemporaryDirectory() as d:
            r = os.path.join(d, "r2")
            write(
                f"{r}/results/ANC-001.json",
                {
                    "anchor": "ANC-001",
                    "state": "accepted",
                    "class": None,
                    "owner_question": None,
                    "cases_right": "12 of 12",
                    "lowest_deciding_conf": 0.71,
                    "rounds": 1,
                    "jev_calls": 48,
                },
            )
            write(
                f"{r}/results/ANC-002.json",
                {
                    "anchor": "ANC-002",
                    "state": "in progress",
                    "class": None,
                    "owner_question": None,
                    "cases_right": [9, 12],
                    "lowest_deciding_conf": 0.4,
                    "rounds": 2,
                    "jev_calls": 96,
                },
            )
            write(
                f"{r}/results/ANC-003.json",
                {
                    "anchor": "ANC-003",
                    "state": "returned",
                    "class": "needs owner",
                    "owner_question": "Does X cover Y?",
                    "cases_right": {"right": 5, "total": 10},
                    "lowest_deciding_conf": None,
                    "rounds": 2,
                    "jev_calls": 80,
                },
            )
            write(
                f"{r}/timing.json",
                {"start": "2026-11-28T20:00:00Z", "end": "2026-11-28T20:07:30Z"},
            )
            rc, out = run_main(scoreboard.main, ["2", "--loop-dir", d])
            with open(os.path.join(d, "scoreboard.md")) as fh:
                md = fh.read()
        self.assertEqual(rc, 0)
        self.assertEqual(
            out.strip(),
            "round 2: accepted 1, in progress 1, returned 1, cases 26 of 34, 8 minutes",
        )
        self.assertIn("| ANC-002 | in round 2 | 9 of 12 | 0.40 | 2 | 96 |", md)
        self.assertIn(
            "| ANC-003 | returned needs owner (Does X cover Y?) | 5 of 10 | - | 2 | 80 |",
            md,
        )
        self.assertIn("wall clock 7.5 minutes", md)

    def test_date_u_format_and_negative_interval(self):
        t = {
            "start": "Sat Nov 28 20:00:00 UTC 2026",
            "end": "Sat Nov 28 20:30:00 UTC 2026",
        }
        self.assertEqual(scoreboard.minutes(t), 30.0)
        with self.assertRaises(ValueError):
            scoreboard.minutes({"start": t["end"], "end": t["start"]})


class VariantTest(unittest.TestCase):
    def fixture(self, d):
        a = os.path.join(d, "r1", "ANC-T")
        write(
            f"{a}/oracle.frozen.json",
            {
                "anchor_id": "ANC-T",
                "cases": [
                    {"case_id": "pass", "expected_verdict": "satisfied"},
                    {"case_id": "off", "expected_verdict": "not_applicable"},
                    {"case_id": "weak", "expected_verdict": "satisfied"},
                ],
            },
        )
        recs = []
        for rp in (1, 2):
            recs += [
                rec("pass", ("yes", 0.5), ("yes", 0.9), ("no", 0.9), repeat=rp),
                rec("off", ("no", 0.65), ("no", 0.9), ("no", 0.9), repeat=rp),
                rec("weak", ("yes", 0.9), ("yes", 0.65), ("no", 0.9), repeat=rp),
                *(
                    rec(
                        c,
                        ("no", 0.99),
                        ("no", 0.99),
                        ("no", 0.99),
                        cand="other",
                        repeat=rp,
                    )
                    for c in ("pass", "off", "weak")
                ),
            ]
        write(f"{a}/results.jsonl", recs)
        gate = [rec("m-1", ("no", 0.65), ("no", 0.9), ("no", 0.9), anchor="ANC-G")]
        write(f"{d}/g1.jsonl", gate)
        write(f"{d}/g2.jsonl", gate)
        return ["1", "--loop-dir", d, "--gate", f"{d}/g1.jsonl", f"{d}/g2.jsonl"]

    def test_current_rule_from_score_py(self):
        with tempfile.TemporaryDirectory() as d:
            rc, out = run_main(variant.main, self.fixture(d))
        lines = out.splitlines()
        self.assertEqual(
            lines[0], "current: cases 3 of 3; gate cells 1: candidate_not_applicable 1"
        )
        self.assertEqual(lines[0][9:], lines[1][9:])  # no flags = identical rule
        self.assertEqual(len(lines), 2)

    def test_flags_change_cells(self):
        with tempfile.TemporaryDirectory() as d:
            argv = self.fixture(d) + [
                "--relevance-threshold",
                "0.7",
                "--bundled-threshold",
                "0.7",
            ]
            _, out = run_main(variant.main, argv)
        self.assertIn("variant: cases 1 of 3; gate cells 1: not_addressed 1", out)
        self.assertIn(
            "test ANC-T off: not_applicable -> not_addressed (expected not_applicable)",
            out,
        )
        self.assertIn(
            "test ANC-T weak: satisfied -> underspecified (expected satisfied)", out
        )
        self.assertIn("gate m-1 ANC-G: candidate_not_applicable -> not_addressed", out)

    def test_relevance_yes_deciding(self):
        with tempfile.TemporaryDirectory() as d:
            _, out = run_main(
                variant.main, self.fixture(d) + ["--relevance-yes-deciding"]
            )
        self.assertIn(
            "test ANC-T pass: satisfied -> underspecified (expected satisfied)", out
        )

    def test_rule_file(self):
        with tempfile.TemporaryDirectory() as d:
            argv = self.fixture(d)
            p = os.path.join(d, "rule.py")
            with open(p, "w") as fh:
                fh.write("def rule(records):\n    return 'satisfied'\n")
            _, out = run_main(variant.main, argv + ["--rule-file", p])
        self.assertIn("variant: cases 2 of 3; gate cells 1: satisfied 1", out)

    def test_selected_candidate_from_result_json(self):
        with tempfile.TemporaryDirectory() as d:
            argv = self.fixture(d)
            write(
                f"{d}/r1/ANC-T/result.json",
                {
                    "data": {
                        "candidate_rankings": [{"bundle_id": "other", "selected": True}]
                    }
                },
            )
            cases = variant.load_test_sets(os.path.join(d, "r1"))
        self.assertEqual(
            {r["candidate_id"] for *_, recs in cases for r in recs}, {"other"}
        )
        self.assertEqual(len(cases), 3)


if __name__ == "__main__":
    unittest.main()
