import json, sys, copy

sys.path.insert(
    0, "/Users/randlee/github/sc-agent/.claude/skills/plan-anchoring/scripts"
)
import anchor_tuning_contract as c

D = "docs/plans/phase-m/anchor-runs/"
T = D + "loop/r1/ANC-001/tune/"
rnd = sys.argv[1]
a = [x for x in json.load(open(T + "anchors.json"))["anchors"] if x["id"] == "ANC-001"][
    0
]
base = json.load(open(D + "loop/r1/ANC-004/request.json"))
r0 = base["authority"]["anchors"]["records"][0]
rec = {k: a.get(k) for k in r0}
rec["status"] = a.get("status", "locked")
recs = [rec]
base["correlation_id"] = f"phase-m-loop-r1-tune-ANC-001-planning-{rnd}"
base["authority"]["anchors"] = {"records": recs, "sha256": c.sha256(recs)}
d = json.load(
    open(
        "/Users/randlee/github/sc-agent/.claude/skills/plan-anchoring/assets/questions/plan.json"
    )
)["questions"]
qa = [
    x
    for x in json.load(open(D + "qual/anchors-qual.json"))["anchors"]
    if x["id"] == "ANC-001"
][0]
canon = qa["question_overrides"]["plan"]["questions"]["relevant"]
base["current_questions"] = {
    "relevant": canon,
    "addressed": d["addressed"],
    "contradicted": d["contradicted"],
}
base["tuning_history"] = {
    "schema": "plan-anchor/tuning-history/2",
    "history_id": "phase-m/ANC-001/planning/loop-r1",
    "events": [],
}
json.dump(base, open(T + f"request-{rnd}.json", "w"), indent=1)


def q(ins, y, n, u):
    return {
        "type": "choice",
        "instructions": ins,
        "criteria": {"yes": y, "no": n, "unclear": u},
    }


fill = lambda x, s: q(
    f"(unused filler {s}) " + x["instructions"],
    *[x["criteria"][k] for k in ("yes", "no", "unclear")],
)
extra = json.load(open(T + f"cands-{rnd}.json")) if len(sys.argv) > 2 else {}
cands = {
    "relevant": {"canon": canon, "rf1": fill(canon, 1), "rf2": fill(canon, 2)},
    "addressed": {
        "adef": d["addressed"],
        "af1": fill(d["addressed"], 1),
        "af2": fill(d["addressed"], 2),
    },
    "contradicted": {
        "cdef": d["contradicted"],
        "cf1": fill(d["contradicted"], 1),
        "cf2": fill(d["contradicted"], 2),
    },
}
for role, m in extra.items():
    cands[role].update(m)
bundles = [
    {
        "bundle_id": "canon",
        "roles": {"relevant": "canon", "addressed": "adef", "contradicted": "cdef"},
    }
]
for b in sys.argv[2].split(",") if len(sys.argv) > 2 else []:
    ad, cd = b.split("+")
    bundles.append(
        {
            "bundle_id": b.replace("+", "_"),
            "roles": {"relevant": "canon", "addressed": ad, "contradicted": cd},
        }
    )
json.dump(
    {
        "schema": "plan-anchor/tune-candidates/1",
        "gate": "planning",
        "anchor_id": "ANC-001",
        "candidates": cands,
        "bundles": bundles,
    },
    open(T + f"candidates-{rnd}.json", "w"),
    indent=1,
)
print("ok", rec["version"], c.sha256(recs))
