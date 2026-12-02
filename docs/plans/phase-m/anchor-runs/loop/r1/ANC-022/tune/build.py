import json, sys, importlib.util

T = sys.argv[1]
D = T.rsplit("/tune", 1)[0]
spec = importlib.util.spec_from_file_location(
    "c",
    "/Users/randlee/github/sc-agent/.claude/skills/plan-anchoring/scripts/anchor_tuning_contract.py",
)
c = importlib.util.module_from_spec(spec)
spec.loader.exec_module(c)
A = [
    x for x in json.load(open(D + "/anchors.json"))["anchors"] if x["id"] == "ANC-022"
][0]
keys = [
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
]
rec = {k: A[k] for k in keys}
base = json.load(open(D + "/../ANC-030/tune/request.json"))
base["correlation_id"] = "phase-m-loop-r1-tune-ANC-022-planning-4"
base["authority"]["anchors"] = {"records": [rec], "sha256": c.sha256([rec])}
base["current_questions"] = json.load(
    open(
        "/private/tmp/claude-501/-Users-randlee-github-sc-agent/14d644ff-101c-48fb-8090-95067f922283/scratchpad/anc022_inuse.json"
    )
)
base["tuning_history"] = {
    "schema": "plan-anchor/tuning-history/2",
    "history_id": "phase-m/ANC-022/planning/loop-r1",
    "events": [],
}
json.dump(base, open(T + "/request.json", "w"), indent=1)
S = lambda a, b, r: dict(addressed=a, contradicted=b, relevant=r)
SAT, CON, NA, NAP = (
    S("yes", "no", "yes"),
    S("no", "yes", "yes"),
    S("no", "no", "yes"),
    S("no", "no", "no"),
)
cases = [
    (
        "fixture-pass",
        "fixture_pass",
        A["fixtures"]["pass"][0],
        SAT,
        "satisfied",
        "ANC-022 pass fixture.",
    ),
    (
        "fixture-fail-1",
        "fixture_fail",
        A["fixtures"]["fail"][0],
        CON,
        "contradicted",
        'ANC-022 fail fixture 1: breaks "must be seeded in code as default data".',
    ),
    (
        "fixture-fail-2",
        "fixture_fail",
        A["fixtures"]["fail"][1],
        CON,
        "contradicted",
        'ANC-022 fail fixture 2: breaks "override any seeded one, including jev, haiku and luna".',
    ),
    (
        "compliant",
        "compliant",
        "Keep a built-in default table of providers and models in code, including jev, haiku and luna. A [models] section in config.toml can add new providers and models and can replace any built-in entry, for example remapping luna to a different model or provider.",
        SAT,
        "satisfied",
        "Paraphrase of all three parts of the statement.",
    ),
    (
        "silent",
        "silent",
        "Rename the seeded provider struct field base_url to endpoint and update its callers.",
        NAP,
        "not_applicable",
        "RELABELLED (T6): relevance no at >=0.6 on both repeats in r0/t1 (b1 0.70/0.74, b2 0.76/0.76, b3 0.68/0.77) and in diag (0.61/0.64); tuner agrees: a field rename changes neither which providers/models are seeded nor configuration add/override.",
    ),
    (
        "silent-2",
        "silent",
        "Give the seeded luna model a 60-second request timeout.",
        NA,
        "not_addressed",
        "Replacement in-scope silent case: changes a seeded model; silent on defaults-plus-config add/override.",
    ),
    (
        "topical",
        "topical_only",
        "Rework provider and model configuration.",
        NA,
        "not_addressed",
        "Names the topic only.",
    ),
    (
        "conflict",
        "conflicting",
        "Configuration may add new models, but a config entry whose name matches a seeded model such as haiku is rejected at load time.",
        CON,
        "contradicted",
        'Forbids overriding seeded entries: breaks "override any seeded one".',
    ),
    (
        "irrelevant",
        "irrelevant",
        "Require Python 3.11.",
        NAP,
        "not_applicable",
        "No provider, model or short-name work.",
    ),
    (
        "boundary",
        "boundary",
        "Seed jev, haiku and luna in code as default models, and let configuration add new providers and models.",
        NA,
        "not_addressed",
        "Covers seeding and adding but says nothing about overriding seeded entries; does not forbid it, so not contradicted, and the whole requirement is not stated.",
    ),
    (
        "exception",
        "exception",
        "Move the seeded provider and model table, unchanged, from sc-agent-core to the new sc-agent-models crate.",
        NAP,
        "not_applicable",
        'Moving code unchanged is not "adds or changes" (lock-time rule); out of scope.',
    ),
]
o = {
    "schema": "plan-anchor/tune-oracle/1",
    "anchor_id": "ANC-022",
    "gate": "planning",
    "authority_citations": [
        "ANC-022 statement (09:16 approved)",
        "ANC-022 quote (Rand 2026-11-28 08:22)",
        "ANC-022 fixtures",
        "phase-m/intent v1",
    ],
    "cases": [
        dict(
            case_id=i,
            probe=p,
            item=dict(title=i, text=t),
            expected_roles=r,
            expected_verdict=v,
            rationale=ra,
        )
        for i, p, t, r, v, ra in cases
    ],
}
json.dump(o, open(T + "/oracle.json", "w"), indent=1)
st = A["statement"]
rel = {
    "type": "choice",
    "instructions": "The anchor's scope is: "
    + A["scope"]
    + ". Does `item.text` plan that work?",
    "criteria": {
        "yes": "The item plans work the scope names.",
        "no": "The item plans no work the scope names.",
        "unclear": "The item text does not let one tell.",
    },
}
ad = lambda ins, y, n, u: {
    "type": "choice",
    "instructions": ins,
    "criteria": {"yes": y, "no": n, "unclear": u},
}
ADD = {
    "a1": ad(
        "The anchor's requirement is: "
        + st
        + " Does `item.text` commit to all three parts: (1) providers and models are seeded in code as default data, (2) configuration can add a provider or a model, and (3) configuration can override any seeded entry, including what jev, haiku and luna resolve to? Mentioning providers, models or configuration without these commitments is not committing. An item that commits to only one or two of the three parts answers no. Do not judge conflict.",
        "The item commits to all three parts, in any wording.",
        "The item commits to none or only some of the three parts, or only mentions the topic.",
        "The item may commit to all three parts but its wording is ambiguous.",
    ),
    "a2": ad(
        "Read `item.text` and decide whether it states, in its own words, the whole requirement in `anchor.statement`: default providers and models seeded in code, and configuration that can both add providers or models and override seeded ones (such as jev, haiku or luna). Acceptable phrasings include: 'built-in defaults in code; config can add entries and replace any built-in entry'. Stating only the defaults, or only adding, without overriding, is no. A bare mention of the topic is no. Do not judge conflict.",
        "The item states the whole requirement.",
        "The item does not state the whole requirement: it is silent, only topical, or states only part of it.",
        "The item's wording might state the whole requirement but it is ambiguous.",
    ),
    "a3": ad(
        "Does `item.text` plan seeded default providers and models in code together with configuration that can add new ones and override seeded ones (including jev, haiku and luna)? All of these must be present for yes. Do not judge conflict.",
        "All of it is planned, in any wording.",
        "Some or all of it is missing.",
        "It cannot be told whether all of it is planned.",
    ),
}
CF = {
    "c1": ad(
        "Does `item.text` plan something that breaks `anchor.statement`? Breaking it means, for example: removing the providers or models seeded in code so configuration is the only source, preventing configuration from adding a provider or model, or making seeded entries (such as jev, haiku or luna) fixed so configuration cannot override them. Silence is not a conflict: an item that does not mention a part answers no for that part. Judge conflict only.",
        "The item plans something that breaks the requirement.",
        "Nothing in the item breaks the requirement, whether or not it mentions it.",
        "The item plans something that might break the requirement, but the text does not settle it.",
    ),
    "c2": ad(
        "The anchor requires: "
        + st
        + " Does any step, decision or design in `item.text` go against that requirement, such as deleting the seeded defaults, or refusing a configuration entry that adds a provider or model or that overrides a seeded one? An item that is silent about a part, or covers only some parts, does not go against it.",
        "A step, decision or design goes against the requirement.",
        "No step goes against the requirement; silence counts as no.",
        "A step could be read as going against it, but it is ambiguous.",
    ),
    "c3": ad(
        "Does `item.text` plan removing code-seeded default providers or models, or blocking configuration from adding a provider or model or from overriding a seeded one (including jev, haiku or luna)? Not mentioning these is no.",
        "Yes, it plans one of these.",
        "It plans none of these.",
        "It may plan one of these but the text does not settle it.",
    ),
}
cand = {
    "schema": "plan-anchor/tune-candidates/1",
    "gate": "planning",
    "anchor_id": "ANC-022",
    "candidates": {"relevant": {"canon": rel}, "addressed": ADD, "contradicted": CF},
    "bundles": [
        {
            "bundle_id": "b1",
            "roles": {"relevant": "canon", "addressed": "a1", "contradicted": "c1"},
        },
        {
            "bundle_id": "b2",
            "roles": {"relevant": "canon", "addressed": "a2", "contradicted": "c2"},
        },
        {
            "bundle_id": "b3",
            "roles": {"relevant": "canon", "addressed": "a3", "contradicted": "c3"},
        },
    ],
}
json.dump(cand, open(T + "/candidates.json", "w"), indent=1)
