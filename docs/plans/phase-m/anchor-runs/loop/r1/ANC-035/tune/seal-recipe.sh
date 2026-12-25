#!/bin/sh
# Run from $W (plan/phase-m). Applies ANC-034 then ANC-035 to the in-use anchors.json. A=anchors file.
set -e
S=/Users/randlee/github/sc-agent/.claude/skills/plan-anchoring/scripts/jev_judge.py
A=${A:-docs/plans/phase-m/anchors.json}
python3 $S add --anchors $A --source-type ANC --kind directive --status locked \
  --statement "An API key must be sent only to the provider it is configured for; a model moved to another provider must use that provider's key." \
  --quote "No key leakage allowed." --stated-by "Rand Lee" --stated-at 2026-11-28 \
  --context "phase-m planning session; Rand 2026-11-28 08:29, approved 09:16" \
  --summary "API key goes only to its own provider" \
  --scope "adds or changes which API key is sent with a request to a provider, how a provider's key is configured or looked up, or moves a model to another provider"
python3 $S update --anchors $A --id ANC-034 \
  --fixture-pass "A model moved from provider A to provider B is sent with provider B's configured API key, and provider A's key is never sent to provider B." \
  --fixture-fail "A model moved from provider A to provider B keeps sending provider A's API key."
python3 $S add --anchors $A --source-type ANC --kind directive --status locked \
  --statement "Code must name the local model families \`laya\` and \`decider\` and no specific local model; which models are available, their model strings, and any host or port other than a family's default must come from configuration." \
  --quote "laya/decider are not specific models, they are model families rust knows about." --stated-by "Rand Lee" --stated-at 2026-11-28 \
  --context "phase-m planning session; Rand 2026-11-28 08:45, approved 09:16" \
  --summary "code knows local families, config supplies models" \
  --scope "adds or changes code or seeded data that names a local model family (laya, decider) or a local model, or sets where a local model's model string, host or port comes from"
python3 $S update --anchors $A --id ANC-035 \
  --fixture-pass "Code names only the local model families laya and decider; the available local models, their model strings, and any non-default host or port are read from configuration." \
  --fixture-fail "Code hard-codes the local model decider-4b-v2.1 and its model string."
python3 $S validate --anchors $A
