Sealed planning question set for ANC-033: digest c13d52ed7bcb2d999e6e6af642b4b8fbf04ca4b4090919a960c540214884d0e2, tournament docs/plans/phase-m/anchor-runs/loop/r1/ANC-033/t-r1 (plan-anchor/question-tournament/2.0.0, anchor_tuning_contract.py result valid; fresh history phase-m/ANC-033/planning/loop-r1, see SUPERSEDES.md). Accepted at 0.6 by anchor-runs/qual/score.py: 9/9 cases, both repeats, lowest deciding confidence 0.97.

Replaces 6f69c6a6: on the frozen oracle the previous addressed question answered yes (0.97) on resuming an LLM session (boundary case); this set names the starting session as a decision session. Relevance is the canonical scope question (qual.txt).

```json
{
  "questions": {
    "addressed": {
      "criteria": {
        "no": "The item resumes some other kind of session, does not say which kind, or states a different outcome for a decision session.",
        "unclear": "The item hints at the outcome but it cannot be told whether the resumed session is a decision session.",
        "yes": "The item resumes a session it names as a decision session and states that it continues as an LLM session."
      },
      "instructions": "Does `item.text` state that resuming, with `--resume`, a session that is a decision session continues that session as an LLM session? The resumed session must be a decision session; an item about resuming an LLM session, or about resuming without saying which kind of session, does not count. Judge presence of this outcome only; do not judge conflict.",
      "type": "choice"
    },
    "contradicted": {
      "criteria": {
        "no": "The item states the required outcome, or is silent about the named case.",
        "unclear": "The item's outcome for the named case is ambiguous.",
        "yes": "For the case the anchor names, the item states a different outcome, or refuses the case."
      },
      "instructions": "Does `item.text` state an outcome for the case named in `anchor.statement` that differs from the outcome the statement requires, including refusing or blocking that case? Silence, or covering only other cases, is not a contradiction. Judge conflict only.",
      "type": "choice"
    },
    "relevant": {
      "criteria": {
        "no": "The item plans no work the scope names.",
        "unclear": "The item text does not let one tell.",
        "yes": "The item plans work the scope names."
      },
      "instructions": "The anchor's scope is: adds or changes --resume or session resumption. Does `item.text` plan that work?",
      "type": "choice"
    }
  }
}
```

Tuning history (canonical JSON, sha256 c3bb5b25ec57c09637cb7ad28fcff26a9ddf035f5e876109107d63bdbb810b29):

```json
{"events":[{"authority":{"anchor_id":"ANC-033","anchor_record_sha256":"67fc6ce4b4cfa6de400023965eb6174e613d0f7782ef7b70fbb2b6de58cd4e91","anchor_version":2,"intent_id":"phase-m/intent","intent_sha256":"19a876a475e862c752e41eb4c7cf7e95674901344da76fa2bd1ce61635a85067","intent_version":1},"candidate":{"candidate_id":"b-a1","question_sha256":"c13d52ed7bcb2d999e6e6af642b4b8fbf04ca4b4090919a960c540214884d0e2"},"decision":{"question_set_sha256":"c13d52ed7bcb2d999e6e6af642b4b8fbf04ca4b4090919a960c540214884d0e2","reason_code":"TOURNAMENT.SEALED","status":"sealed"},"event":"question_set_sealed","event_index":1,"evidence":{"canonical_request_sha256":["1c884d8c558afa13ec202b4b715fde4a7e73ab129d0da91e003521bf63c00272","1c884d8c558afa13ec202b4b715fde4a7e73ab129d0da91e003521bf63c00272","133732c9fe3fda3b0b4e8d196b9f5d453b8ff184a90a5fe0b59356894632df94","133732c9fe3fda3b0b4e8d196b9f5d453b8ff184a90a5fe0b59356894632df94","2029b1729907e2931e7f9d76b46f44fb497ce208be1bdf099813f887135f3983","2029b1729907e2931e7f9d76b46f44fb497ce208be1bdf099813f887135f3983","41d4e2a0cea9b57b712300584bc34781c9b48ab18e00da301b91b1b56f6415a1","41d4e2a0cea9b57b712300584bc34781c9b48ab18e00da301b91b1b56f6415a1","687883e6a23630683ef9b4d0f92b3a3722522de716d5037f9491bb88d24b3c1d","687883e6a23630683ef9b4d0f92b3a3722522de716d5037f9491bb88d24b3c1d","92a3c04936436a9372d793a1b6e24fd10e1e6ff45f55f8e0ab20f4dc3b6c9210","92a3c04936436a9372d793a1b6e24fd10e1e6ff45f55f8e0ab20f4dc3b6c9210","6726eddc14c1868f7aa7078d8ff83dc2d50ff7913d1d3cb200ad56b919a55a1c","6726eddc14c1868f7aa7078d8ff83dc2d50ff7913d1d3cb200ad56b919a55a1c","69761fee645558ab35379f2b845fd9d3f01600b352dd0bcca2bc24d8c6083916","69761fee645558ab35379f2b845fd9d3f01600b352dd0bcca2bc24d8c6083916","b68eb5080983a29d891507de077d4d4dad870ec1e01fcb57f02dc8cc97a98edd","b68eb5080983a29d891507de077d4d4dad870ec1e01fcb57f02dc8cc97a98edd"],"raw_response_sha256":["ccbb9f95382cf4d6d081bbc83b4244d206dfddf4f5a7ae0df42f33a5ca6d8151","3846d399e20d6df64d69be30ff3d34939fb794d2fdd0753c5c2a7d223bdc3a6e","37fa6c52926393e399ef80c5bd85f97c5555a19ae106f080e4af4c9da65764d4","a98a510ed2ccbb6734b1f2ea3652ffae72bd12588e57e342ff1fb044d9daba0a","5417adbe96c8a3d54d58c32faf308f352436ee54dffd2226b6bdcd6d36e6f325","5417adbe96c8a3d54d58c32faf308f352436ee54dffd2226b6bdcd6d36e6f325","15a4d965ed69306b981af6819c009ab125c6412f01b1ac595ad9d0ce97580f38","9ad14afa1345b33b0ada9543ff6ad33d1b895fb93731b305424f7ee56394044a","fa3daf060596b72b3cfd082518cdc2529826465069a8d014868ffc1e2aec7a58","b6bf52e87678e25929ff83072b031ceca49603ab26715b11ff882cc28bad86bf","414227f0d5849f109fb53fbcf5d1515c3d3a2adf2b3bf30cb7ce1a2e1e1b560b","414227f0d5849f109fb53fbcf5d1515c3d3a2adf2b3bf30cb7ce1a2e1e1b560b","ee5c32c786c8e04d3524aa0a8131d5115759a0e9fa97bc788fada8d0e7341640","ee5c32c786c8e04d3524aa0a8131d5115759a0e9fa97bc788fada8d0e7341640","303a1bd367e61c49c913cd116435749d6a88462c9f4311f08c73834e599aff31","6481da7caa8ac2d68bc14323c5dcf53779a68bda76dead380385c4398f955ec3","f24edc0a1a86656695a9ff27f196e5909980a21903d8565b7aefe6157a8b97f5","f24edc0a1a86656695a9ff27f196e5909980a21903d8565b7aefe6157a8b97f5"],"run_ids":["ba45b4f38cffd101","7485eaa14b2568a0","4588eee5b756d65a","aeb668ad63bdae32","fff243998e21d6ec","edc3ae7fcdf23dbd","c65743c1de3e7fac","ff91b7b637e18f7b","ba93282aef6c58a1","9d08b0f6b5ad2db0","0acf6a478b7182a1","3e4ed031d27dda5a","59db9c57c67f6dba","09b3c4df54ec72f4","acf7704bc9f6add8","55f70f3d99fdbe8c","fbc7609913cbf222","d732c982b05a2441"]},"oracle":{"case_count":9,"case_ids":["fixture-pass","fixture-fail","compliant","silent","topical","irrelevant","boundary","exception","conflict"],"repeat_count":2,"sha256":"fa755d0ea2568a775cb71cc118f35ab5204209a316665dc669f0974560169592"},"previous_event_sha256":null,"protocol_version":"plan-anchor/question-tournament/2.0.0","score":{"confidence":{"cells_at_or_above_threshold":46,"mean":0.9017,"median":1.0,"minimum":0.2,"p10":0.508,"threshold":0.8,"total_cells":54},"exact_role_cells":54,"exact_semantic_verdicts":18,"regressions":0,"stable_cases":9,"total_cases":9,"total_role_cells":54,"total_semantic_verdicts":18},"supersedes":null}],"history_id":"phase-m/ANC-033/planning/loop-r1","schema":"plan-anchor/tuning-history/2"}
```
