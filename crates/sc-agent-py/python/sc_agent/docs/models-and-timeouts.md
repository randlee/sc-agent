# Models and timeouts

Configuration adds providers by name and models as an array of rows. A provider supplies its base URL, wire format, optional key-variable name, and default send timeout. Each model row refers to one provider and may override that provider's timeout.

```json
{
  "providers": {
    "example_local": {
      "base_url": "http://127.0.0.1:9000/v1",
      "wire": "systemone",
      "timeout_secs": 40
    }
  },
  "models": [
    {"short": "example", "provider": "example_local", "id": "example-v1", "released": "2026-09-24", "timeout_secs": 25}
  ]
}
```

The model's `timeout_secs` is used when set; otherwise the provider row's `timeout_secs` applies. There is no top-level `timeout_secs` configuration setting. To adjust a provider row from the environment, use its nested setting name, for example:

```sh
export DECIDR_PROVIDERS__EXAMPLE_LOCAL__TIMEOUT_SECS=55
```

For one command, `decidr send --timeout-secs 15 ...` overrides the configured timeout for that Run. The Python API accepts the same per-Run override as `Run(timeout_secs=15)`. A Run override is used for every send through that Run and does not change configuration; individual sends have no timeout override.

Model rows use `short`, `provider`, `id`, and a `released` date in `YYYY-MM-DD` form. See [Local models](local-llm.md) for a complete local provider/model example.
