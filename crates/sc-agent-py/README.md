# sc-agent Python wheel

Install `sc-agent` and import `sc_agent`. The wheel provides decision requests through `sc_agent.decidr`, syntax queries through `sc_agent.sitr`, and a shared native logger.

The Python API is documented below. For shipped user guides, run:

```sh
python -m sc_agent help
```

The command prints the installed `sc_agent/docs/README.md` path. The guides cover decision models, local servers, configuration, and timeouts.

## Decision requests

Create one `Run` for a command and use it as a context manager:

```python
from sc_agent.decidr import Run

with Run(tool="my-tool", model="haiku", project="phase", agent_role="my-tool",
         timeout_secs=30, workers=2) as run:
    result = run.send({"questions": {"q": {"type": "noul"}}})
```

`Run` requires `tool` and `agent_role`; `model` defaults to `jev`. Its `send` and `send_batch` methods take no per-call timeout or worker override. Each operation returns an `{ok: true, value: ...}` or `{ok: false, error: ...}` envelope. Run context exit closes a logger it owns and leaves an injected logger usable.

## Logging

`sc_agent.decidr.logger(name)` creates a logger handle. Pass it as `general_log` to a `Run` when the application owns logger setup. Results from logging calls are envelopes and should be checked.

## Syntax queries

`sc_agent.sitr` exposes `languages()`, `queries(language)`, `query(language, source, query)`, and `run(language, name, source)`. These functions return result envelopes and can share the decision API's logger.

See the [sc-agent user guide](https://github.com/randlee/sc-agent/tree/main/crates/sc-agent-py/python/sc_agent/docs).
