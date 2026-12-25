import json, sys, subprocess

T = sys.argv[1]
run = sys.argv[2]
o = {
    c["case_id"]: c["expected_verdict"]
    for c in json.load(open(T + "/oracle.json"))["cases"]
}
L = [json.loads(l) for l in open(f"{T}/{run}/results.jsonl")]
print("calls", len(L), "failed", sum(not l["ok"] for l in L))
for b in sorted({l["candidate_id"] for l in L}):
    p = f"{T}/{run}/bundle-{b}.jsonl"
    open(p, "w").writelines(json.dumps(l) + "\n" for l in L if l["candidate_id"] == b)
    subprocess.run(
        [
            sys.executable,
            "/Users/randlee/github/sc-agent-worktrees/integrate/phase-m/docs/plans/phase-m/anchor-runs/qual/score.py",
            p,
            "--out",
            f"{T}/{run}/score-{b}.json",
        ],
        check=True,
        capture_output=True,
    )
    cells = json.load(open(f"{T}/{run}/score-{b}.json"))["cells"]
    right = 0
    lo = 1.0
    bad = []
    for c in cells:
        v = c["verdict"]
        exp = o[c["item"]]
        ok = (v == exp) or (exp == "not_applicable" and v == "candidate_not_applicable")
        right += ok
        if not ok:
            bad.append((c["item"], exp, v, c.get("full_per_repeat"), c["relevance"]))
    for l in L:
        if l["candidate_id"] != b:
            continue
        e = o[l["item_id"]]
        a = l["answers"]
        keys = (
            ["relevant"]
            if e == "not_applicable"
            else (
                ["addressed", "contradicted"]
                if e != "contradicted"
                else ["contradicted"]
            )
        )
        for k in keys:
            lo = min(lo, a[k]["confidence"])
    print(b, f"{right}/{len(cells)}", "lowest_deciding", lo, bad)
