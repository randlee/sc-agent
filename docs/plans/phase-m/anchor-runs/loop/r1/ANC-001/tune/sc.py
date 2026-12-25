import json, sys, subprocess

T = sys.argv[1]
o = json.load(open(sys.argv[2]))
exp = {c["case_id"]: (c["expected_verdict"], c["expected_roles"]) for c in o["cases"]}
by = {}
for l in open(T + "/results.jsonl"):
    r = json.loads(l)
    by.setdefault(r["candidate_id"], []).append(r)
for b, rs in by.items():
    p = f"{T}/{b}.jsonl"
    open(p, "w").write("".join(json.dumps(r) + "\n" for r in rs))
    subprocess.run(
        [
            "python3",
            "docs/plans/phase-m/anchor-runs/qual/score.py",
            p,
            "--out",
            f"{T}/score-{b}.json",
        ],
        check=True,
        stdout=subprocess.DEVNULL,
    )
    s = json.load(open(f"{T}/score-{b}.json"))
    right = 0
    for c in s["cells"]:
        e = exp[c["item"]][0]
        v = c["verdict"]
        ok = (v == e) or (e == "not_applicable" and v == "candidate_not_applicable")
        right += ok
        ans = [
            {
                k: (x["choice"], x["confidence"])
                for k, x in r["answers"].items()
                if k in ("relevant", "addressed", "contradicted")
            }
            for r in rs
            if r["item_id"] == c["item"]
        ]
        print(b, c["item"], "exp", e, "got", v, "OK" if ok else "XX", ans)
    print(b, "cases", right, "/", len(s["cells"]))
