import json, sys

sys.path.insert(
    0, "/Users/randlee/github/sc-agent/.claude/skills/plan-anchoring/scripts"
)
import anchor_tuning_contract as c

D = "docs/plans/phase-m/anchor-runs/loop/r1/ANC-025/tune/"
rnd = sys.argv[1]
A = json.load(open(D + "anchors.json"))
a = [x for x in A["anchors"] if x["id"] == "ANC-025"][0]
base = json.load(
    open("docs/plans/phase-m/anchor-runs/loop/r1/ANC-027/tune/request.json")
)
rec = {
    k: a[k]
    for k in (
        "context",
        "fixtures",
        "id",
        "kind",
        "quote",
        "scope",
        "stated_at",
        "stated_by",
        "statement",
        "status",
        "version",
    )
}
base["correlation_id"] = f"phase-m-loop-r1-tune-ANC-025-planning-{rnd}"
base["authority"]["anchors"] = {"records": [rec], "sha256": c.sha256([rec])}
q = json.load(open("docs/plans/phase-m/anchor-runs/qual/anchors-qual.json"))
qa = [x for x in q["anchors"] if x["id"] == "ANC-025"][0]["question_overrides"]["plan"][
    "questions"
]
base["current_questions"] = qa
base["tuning_history"] = {
    "schema": "plan-anchor/tuning-history/2",
    "history_id": "phase-m/ANC-025/planning/loop-r1-restart",
    "events": [],
}
json.dump(base, open(D + f"request-{rnd}.json", "w"), indent=1)
print("ok")
