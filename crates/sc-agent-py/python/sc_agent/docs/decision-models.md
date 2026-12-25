# Decision models

A decision model answers a structured Jev request. Use the `decidr` command to list available rows and send a request. A model row names a provider, the model identifier sent to that provider, and its release date.

```sh
decidr models
```

Select a row by its `short` name with `decidr send --model <short>`. Provider credentials are named by the provider's `key` field and read from the environment or repository `.env`; put the variable name in configuration, never the secret value.

Configuration may be shared in `sc-agent.json` or tool-specific in `decidr.json`. Global files live under `~/.sc-agent` (or `SC_AGENT_HOME`); repository files live under `.sc/sc-agent/`. `--config-dir` selects a configuration directory. See [Models and timeouts](models-and-timeouts.md) for the provider and model row format.

The `decidr` CLI is for decision models. The separate [LLM guide](llms.md) describes text-generation support.
