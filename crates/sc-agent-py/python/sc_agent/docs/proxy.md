# Proxy configuration

Provider sends use **no proxy** by default. `HTTP_PROXY`, `HTTPS_PROXY` and
`ALL_PROXY` are ignored unless you opt in (REQ-SAG-0621).

Set the top-level `proxy` key in the configuration file, or override it with
`<TOOL>_PROXY` (for example `DECIDR_PROXY`):

| Value | Effect |
|---|---|
| unset | No proxy. |
| `http://`, `https://`, `socks4://` or `socks5://` URL | Every non-loopback send goes through that proxy. |
| `env` | Follow `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY`. |

```json
{"proxy": "http://proxy.example:8080"}
```

Loopback providers (`localhost`, `127.0.0.0/8`, `::1`) never use a proxy, so
local decision models and LLMs keep working behind a proxy (REQ-SAG-0622).

A proxy URL with a user name or password, whether configured or taken from the
environment through `env`, is refused with `config.invalid`. API keys reach a
proxy only when you chose that proxy, and proxy credentials are never stored.
