# Local models

`decidr` can send Jev requests to a local server. These example endpoints are loopback addresses on the machine running each server. Start the server first and check its health endpoint before sending a request; the model process can take 30–60 seconds to load weights after startup.

| Provider row | Base URL | Model id | Release date |
| --- | --- | --- | --- |
| `laya-local` | `http://127.0.0.1:11435/v1` | `laya:en` | `2026-09-23` |
| `decider-2b-local` | `http://127.0.0.1:18000/v1` | `decider-2b-v11` | `2026-09-24` |
| `decider-4b-local` | `http://127.0.0.1:18001/v1` | `decider-4b-v2.1` | `2026-09-24` |

Add the provider rows to the global `decidr.json` under `~/.sc-agent/` (or `SC_AGENT_HOME`). You can keep the model rows there or put them in `.sc/sc-agent/decidr.json` in a Git work tree. Provider URLs and credential-variable names are global settings.

```json
{
  "providers": {
    "laya_local": {
      "base_url": "http://127.0.0.1:11435/v1",
      "wire": "systemone",
      "timeout_secs": 60
    },
    "decider_2b_local": {
      "base_url": "http://127.0.0.1:18000/v1",
      "wire": "systemone",
      "timeout_secs": 60
    },
    "decider_4b_local": {
      "base_url": "http://127.0.0.1:18001/v1",
      "wire": "systemone",
      "timeout_secs": 60
    }
  },
  "models": [
    {"short": "laya-local", "provider": "laya_local", "id": "laya:en", "released": "2026-09-23"},
    {"short": "decider-2b-local", "provider": "decider_2b_local", "id": "decider-2b-v11", "released": "2026-09-24"},
    {"short": "decider-4b-local", "provider": "decider_4b_local", "id": "decider-4b-v2.1", "released": "2026-09-24"}
  ]
}
```

List the rows with `decidr models`, then select one by its short name, for example `decidr send --model decider-4b-local --agent-role demo --input request.json`. The request file must contain a Jev request. A provider row's `wire` is `systemone` because these servers accept the Jev SystemOne protocol. The provider name in a model row must match its provider-table key.

The built-in `laya` row remains available with its built-in endpoint. The `laya-local` example adds an explicit provider row so its address and timeout are visible in configuration.

For model-server smoke checks, request `GET /health` before a live send. The opt-in live test is deliberately excluded from CI; it requires all selected local services to be running on the test machine and checks that each response echoes the configured model id.
