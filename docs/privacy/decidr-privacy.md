# decidr privacy policy

Product: version 0.6.4 and later versions of the `decidr` command-line application and the `sc-decidr` Python interface, until a newer version of this policy replaces it. Operator and privacy contact: Rand Lee, [github@randlee.com](mailto:github@randlee.com). Effective date: December 31, 2026.

## What the product sends

When you submit a decision request, decidr reads the JSON you provide through a file or standard input. It selects a configured model and provider, then sends the request to that provider unless a matching cached answer is used. Depending on the provider’s protocol, the request can include your decision text and structured state, questions and instructions, the selected model identifier, a system prompt, and an output schema. Do not include personal, confidential, or secret information unless you intend the selected provider to receive it.

We do not offer or provide inference services. The service you select is the processor of the request, and your agreement with that service, including its terms and privacy practices, is your responsibility. The default provider endpoints and credential names are below; a configured provider or model can change the destination. A provider may route a request to a model operated by another company: the built-in OpenRouter, Together and Nous catalog includes model IDs naming OpenAI or Anthropic models. Review the selected service’s terms and privacy practices, including any onward processing, retention and use of your data; this policy does not assert that any particular contract or processing restriction is in place.

| Selected processor | Default endpoint or deployment | Default credential variable |
| --- | --- | --- |
| TypeSafe, including Jev | `https://api.typesafe.ai/v1` | `TYPESAFE_API_KEY` |
| Anthropic | `https://api.anthropic.com/v1` | `ANTHROPIC_API_KEY` |
| OpenAI | `https://api.openai.com/v1` | `OPENAI_API_KEY` |
| OpenRouter | `https://openrouter.ai/api/v1` | `OPENROUTER_API_KEY` |
| Together | `https://api.together.ai/v1` | `TOGETHER_API_KEY` |
| Nous | `https://inference-api.nousresearch.com/v1` | `NOUS_API_KEY` |
| Local model service | Built-in Laya: `http://localhost:11435/v1`; other local endpoints may be configured, including Decider | Built-in Laya has no key; configured services may specify one |

Local means the configured service processes the request; an endpoint you configure on another computer is not confined to your own device. Non-loopback requests can also pass through a proxy if you configure one; the proxy operator’s practices matter. Loopback providers bypass the configured proxy.

## Provider credentials

A provider’s configuration names a credential variable; it is not meant to hold the credential value. Decidr looks for the value in this order: the process environment, the repository-root `.env` file, then the operating-system keyring. The keyring entry uses the variable name and the current account name. Decidr uses the chosen key in the provider’s authentication header.

The session schema does not have an authentication-header or credential field. The HTTP layer replaces the attached key if a provider echoes it in a response body, response header, or transport error before the reply proceeds. This is not a promise that arbitrary secrets in your request are detected: the session record stores the submitted request itself, and a secret you put in request text can therefore be stored and sent. An `.env` file or keyring entry you create remains in that location until you remove it.

## Information stored on your device

Decidr opens a local SQLite session database for runs. For a successful new request, it records the submitted request JSON, the decoded result and available usage, requested and responding model, provider, repository identity, project, agent role, calling tool and version, session ID, run ID and its entry order. A run start can exist without a successful answer. Cache hits link the run to a previously stored result rather than writing another response row. The same database can also hold shared results written by tools using `sc-decidr`.

By default the database is `~/.sc-agent/sessions.sqlite3`, or `%USERPROFILE%\.sc-agent\sessions.sqlite3` on Windows. If `SC_AGENT_HOME` is set to a nonempty directory, the database is `sessions.sqlite3` in that directory. It is shared across repositories and compatible tools using that same home. SQLite uses write-ahead logging, so related `-wal` and `-shm` files may exist.

Decidr also writes a separate general diagnostic log, normally `~/.sc-agent/logs/decidr.log.jsonl` (on Windows, under `%USERPROFILE%\.sc-agent\logs`). Setting `DECIDR_LOG_ROOT` moves the root to that directory; `SC_AGENT_HOME` does not by itself move the general log. The log includes successful response values and error records, with event metadata such as timestamp and process identity. Errors or answers may contain sensitive text, so protect the log as well as the database. Python applications may supply their own general logger and may use a different tool name and log path.

## Retention, deletion, and controls

The session database has no automatic retention period or pruning command. Session logging is always on for the public decidr/sc-decidr decision path; there is no documented switch to turn that session storage off while continuing to use that path. Setting `{"cache": false}` or `DECIDR_CACHE=false` disables reuse of cached decisions, **not** session recording.

To remove local history, first stop decidr and other programs using the shared database, then delete `sessions.sqlite3` and any associated `sessions.sqlite3-wal` and `sessions.sqlite3-shm` files from the relevant sc-agent home. This deletes the shared session and tool-result history in that database, not just one provider or repository. Decidr can create a new database on later use. Separately delete the relevant general log files, any copies or backups you control, and any `.env` or keyring credentials you no longer want to keep. A local deletion does not delete information already sent to a provider or proxy; use the relevant provider’s or proxy operator’s process for that data.

The default decidr diagnostic logger rotates the active log after it exceeds 64 MiB and retains up to 10 rotated files. While the logger runs, maintenance removes rotated files whose last modification is more than seven days old. Maintenance runs periodically, so deletion is not guaranteed to occur at the instant a file reaches that age; files whose modification time cannot be read are skipped. The active log is not deleted merely because it is old. These limits apply to the diagnostic log, not to the session database. Decidr does not expose an environment override for this rotation and retention policy.

The diagnostic logger is configured to redact tokens matching the `Bearer ` pattern in its message and direct text fields. It does not automatically scrub arbitrary nested objects or the session database, and it is not a substitute for keeping secrets out of requests. Python applications that supply their own logger may use different settings.

## Earlier releases

Version 0.4.0 stored session records differently: under the decidr log root, in `sessions/<repository>/<agent-role>/<project>/sessions.jsonl`, instead of the current shared SQLite database. Its session records could include failed as well as successful outcomes. The default log root was the `.sc-agent` folder in the user's home directory, with `DECIDR_LOG_ROOT` able to select another root. Removing the current `sessions.sqlite3` database does not delete these older files. The rest of this policy describes version 0.6.4; it should not be assumed to describe every intervening release without a separate review.

## Questions and requests

Contact Rand Lee at [github@randlee.com](mailto:github@randlee.com) about this product’s privacy practices. For data already processed by a model provider, contact the applicable provider as well.
