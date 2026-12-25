# Decision-result cache

The decision-result cache is enabled by default. It avoids repeating a successful request when the prepared request and requested model match a prior result. Cache hits return the stored result without another provider call or response row. Failed results are not cache hits.

Disable caching in a shared or tool-specific configuration file:

```json
{"cache": false}
```

The setting can also be overridden for a tool through its environment variable, for example `DECIDR_CACHE=false`. A Python `Run` may supply its own `cache` value for that run.
