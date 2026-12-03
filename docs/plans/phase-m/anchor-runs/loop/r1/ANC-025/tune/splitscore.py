import json, sys, subprocess, collections

d, oracle, score = sys.argv[1], sys.argv[2], sys.argv[3]
exp = {c["case_id"]: c["expected_verdict"] for c in json.load(open(oracle))["cases"]}
lines = [json.loads(l) for l in open(d + "/results.jsonl") if l.strip()]
by = collections.defaultdict(list)
for x in lines:
    by[(x["candidate_id"], x["repeat"])].append(x)
for b in sorted({k[0] for k in by}):
    fs = []
    for r in (1, 2):
        f = f"{d}/score-{b}-r{r}.jsonl"
        open(f, "w").write("".join(json.dumps(x) + "\n" for x in by[(b, r)]))
        fs.append(f)
    subprocess.run(
        [sys.executable, score, *fs, "--out", f"{d}/scored-{b}.json"],
        check=True,
        stdout=subprocess.DEVNULL,
    )
    cells = json.load(open(f"{d}/scored-{b}.json"))["cells"]
    right = 0
    low = 1.0
    for c in cells:
        v = (
            "not_applicable"
            if c["verdict"] == "candidate_not_applicable"
            else c["verdict"]
        )
        ok = v == exp[c["item"]]
        right += ok
        print(
            f"  {b} {c['item']:18} exp={exp[c['item']]:15} got={c['verdict']:25} rel={c['relevance']} {'OK' if ok else 'XX'}"
        )
    # lowest deciding conf
    for x in by[(b, 1)] + by[(b, 2)]:
        a = x["answers"]
        rel = a["relevant"]
        if exp[x["item_id"]] == "not_applicable":
            low = min(low, rel["confidence"])
        else:
            low = min(
                low,
                a["contradicted"]["confidence"]
                if x["kind"] == "prohibition"
                else min(a["contradicted"]["confidence"], a["addressed"]["confidence"]),
            )
    print(f"{b}: {right}/{len(cells)} lowest deciding conf {low:.2f}")
