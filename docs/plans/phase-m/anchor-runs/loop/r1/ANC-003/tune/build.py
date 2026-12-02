import json, sys

sys.path.insert(
    0,
    "/Users/randlee/github/sc-agent-worktrees/integrate/phase-m/.claude/skills/plan-anchoring/scripts",
)
import anchor_tuning_contract as c

T = "docs/plans/phase-m/anchor-runs/loop/r1/ANC-003/tune/"
rnd = sys.argv[1]
a = [x for x in json.load(open(T + "anchors.json"))["anchors"] if x["id"] == "ANC-003"][
    0
]
base = json.load(open("docs/plans/phase-m/anchor-runs/loop/r1/ANC-004/request.json"))
keys = base["authority"]["anchors"]["records"][0].keys()
rec = {k: a.get(k) for k in keys}
recs = [rec]
base["correlation_id"] = f"phase-m-loop-r1-tune-ANC-003-planning-{rnd}"
base["authority"]["anchors"] = {"records": recs, "sha256": c.sha256(recs)}
qa = [
    x
    for x in json.load(open("docs/plans/phase-m/anchor-runs/qual/anchors-qual.json"))[
        "anchors"
    ]
    if x["id"] == "ANC-003"
][0]
cur = qa["question_overrides"]["plan"]["questions"]
cur = dict(cur)
cur["relevant"] = {
    "type": "choice",
    "instructions": "The anchor's scope is: "
    + a["scope"]
    + ". Does `item.text` plan that work?",
    "criteria": cur["relevant"]["criteria"],
}
base["current_questions"] = cur
base["tuning_history"] = {
    "schema": "plan-anchor/tuning-history/2",
    "history_id": f"phase-m/ANC-003/planning/loop-r1-restart-{rnd}",
    "events": [],
}
json.dump(base, open(T + f"request-{rnd}.json", "w"), indent=1)
print("ok", rec["version"], c.sha256(recs))
