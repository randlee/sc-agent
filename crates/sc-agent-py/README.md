# sc-decidr Python wheel

Install `sc-decidr` and import `sc_agent`. The wheel provides decision requests through `sc_agent.decidr`, syntax queries through `sc_agent.sitr`, and a shared native logger.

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

`run.identity` returns `{"repo": ..., "project": ...}` as the value, the two names the Run records with each response. Use them for your own rows: the project may come from configuration, and on a cache hit the stored response row names the repository that first asked. It reads no key, sends nothing and also works after the Run has ended.

`Run(repository_root=...)` takes the repository it records, and reads that repository's `.sc` configuration and `.env`, from that directory instead of the working directory. A path that is not a readable directory is returned as `config.repo`.

`Run` requires `tool` and `agent_role`; `model` defaults to `jev`. Its `send` and `send_batch` methods take no per-call timeout or worker override. Each operation returns an `{ok: true, value: ...}` or `{ok: false, error: ...}` envelope. Run context exit closes a logger it owns and leaves an injected logger usable.

## Logging

`sc_agent.decidr.logger(name)` creates a logger handle. Pass it as `general_log` to a `Run` when the application owns logger setup. Results from logging calls are envelopes and should be checked.

## Syntax queries

`sc_agent.sitr` supports C, C#, Go, Python and Rust and exposes `languages()`, `queries(language)`, `query(language, source, query)`, and `run(language, name, source)`. `queries(language)` returns entries with `language`, `name`, `description` and `query`. These functions return result envelopes and can share the decision API's logger.

## Building blocks

Each product binding exposes one `register(parent, name)` function: the wheel
calls `decidr::register` (in this crate) and the standalone `sitr::python::register`.

## Consumer template

The shared client template is `sc_agent/templates/consumer.py.j2`. Render it from the installed wheel with sc-compose:

```bash
template_root="$(python3 -c 'import importlib.resources; print(importlib.resources.files("sc_agent") / "templates")')"
sc-compose render --root "$template_root" --file consumer.py.j2 --strict \
  --var client_name='"my-tool"' --var sitr=true --var tool_version='"1.0.0"' \
  --var sc_decidr_version="\"$(python3 -c 'import importlib.metadata; print(importlib.metadata.version("sc-decidr"))')\"" \
  --output decidr_client.py
```

`client_name` sets the logger and session role and the default consent-settings module prefix. Optional `script_runner` (default `python3`) selects the command shown for running the consumer’s installed scripts. `tool_version` is the consumer's version, recorded on every Run and result line. `sitr` includes the optional `extract` helper. The named `consent` block is the extension point for a consumer-specific remote-send policy; decision transport, returned errors and batch processing stay shared. Model selectors pass unchanged to the wheel. The generated module imports the wheel. A command opens one Run with `open_run`, makes its calls on it and closes it with `close_run`; batch result lines follow `templates/jev-batch-result.schema.json`.

The wheel ships the public package stub at `sc_agent/__init__.pyi`, the native-extension stub at `sc_agent/_native.pyi`, and `py.typed`. Because `sc_agent` is a package, its public package stub is `__init__.pyi`; a sibling `sc_agent.pyi` would describe a module instead of the package. CI renders both current consumer configurations and checks them with strict Pyright before their own suites verify adoption.

See the [sc-agent user guide](https://github.com/randlee/sc-agent/tree/main/crates/sc-agent-py/python/sc_agent/docs).
