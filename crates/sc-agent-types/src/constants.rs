use crate::Category;

/// The id of a failure caused by a poisoned lock.
pub const LOCK_POISONED: &str = "internal.lock_poisoned";

pub(super) const ERROR_ACTION: &str = "Fix the named input or provider response.";
pub(super) const ERROR_IDS: &[(&str, Category, &str)] = &[
    (
        "agent.no_llm_api",
        Category::Validation,
        "Choose a provider that supports the LLM API.",
    ),
    (
        "agent.not_last_turn",
        Category::Validation,
        "Resume the latest reply or use fork to branch from this reply.",
    ),
    (
        "config.dotenv",
        Category::Config,
        "Correct the named .env file and retry.",
    ),
    (
        "config.home",
        Category::Config,
        "Set a home directory or an explicit configuration directory.",
    ),
    (
        "config.identity",
        Category::Config,
        "Provide the missing run identity field.",
    ),
    (
        "config.invalid",
        Category::Config,
        "Correct the named configuration setting and retry.",
    ),
    (
        "config.key_endpoint",
        Category::Config,
        "Use a loopback base URL or remove the override for the keyed provider.",
    ),
    (
        "config.key_variable_shared",
        Category::Config,
        "Assign each provider a different credential variable.",
    ),
    (
        "config.logger",
        Category::Config,
        "Correct the logger name or configuration and retry.",
    ),
    (
        "config.missing_project",
        Category::Config,
        "Set the project through a flag, environment, or configuration file.",
    ),
    (
        "config.missing_setting",
        Category::Config,
        "Set the named required setting in one of the listed layers.",
    ),
    (
        "config.provider_exists",
        Category::Config,
        "Choose a new provider name instead of an existing one.",
    ),
    (
        "config.provider_missing",
        Category::Config,
        "Add a provider row for the named provider.",
    ),
    (
        "config.repo",
        Category::Config,
        "Correct the repository location or origin and retry.",
    ),
    (
        "decidr.input_read",
        Category::Validation,
        "Provide readable input on standard input.",
    ),
    (
        "decidr.invalid_provider_timeout",
        Category::Validation,
        "Set the provider timeout to a valid nonnegative duration.",
    ),
    (
        "decidr.invalid_request_timeout",
        Category::Validation,
        "Set the request timeout to a valid nonnegative duration.",
    ),
    (
        "decidr.invalid_workers",
        Category::Validation,
        "Set workers to a positive integer.",
    ),
    (
        "decidr.signal",
        Category::Validation,
        "Check signal handling and retry the command.",
    ),
    (
        "decidr.usage",
        Category::Validation,
        "Correct the command arguments and consult decidr help.",
    ),
    (
        "decision.api_status",
        Category::Other,
        "Inspect the provider status and response before retrying.",
    ),
    (
        "decision.cancelled",
        Category::Cancelled,
        "Start a new run if the request is still needed.",
    ),
    (
        "decision.encode",
        Category::Validation,
        "Provide a request that can be encoded as JSON.",
    ),
    (
        "decision.request_parse",
        Category::Validation,
        "Correct the request JSON and its question fields.",
    ),
    (
        "decision.response_parse",
        Category::ResponseInvalid,
        "Inspect the provider response and retry with a compatible provider.",
    ),
    (
        "decision.schema_mismatch",
        Category::ResponseInvalid,
        "Check that the provider answers match the request schema.",
    ),
    (
        "http.auth",
        Category::Auth,
        "Check the provider API key and account access.",
    ),
    (
        "http.key_on_plain_http",
        Category::Validation,
        "Use HTTPS or a loopback endpoint for requests carrying a key.",
    ),
    (
        "http.network",
        Category::Network,
        "Check the provider endpoint and network connection, then retry.",
    ),
    (
        "http.provider_busy",
        Category::Busy,
        "Wait for the provider to become available and retry.",
    ),
    (
        "http.quota_exhausted",
        Category::Quota,
        "Restore provider quota or credits before retrying.",
    ),
    (
        LOCK_POISONED,
        Category::Other,
        "A thread panicked while holding a lock; restart the run.",
    ),
    (
        "llm.request_invalid",
        Category::Validation,
        "Correct the LLM request and its required fields.",
    ),
    (
        "llm.resume_unavailable",
        Category::Validation,
        "Resume a stored reply that can be continued.",
    ),
    (
        "llm.session_unknown",
        Category::Validation,
        "Use the session ID of an existing stored reply.",
    ),
    (
        "log.flush",
        Category::Log,
        "Restore access to the log destination and retry the flush.",
    ),
    (
        "log.invalid_event",
        Category::Log,
        "Correct the log event fields and retry.",
    ),
    (
        "log.invalid_slug",
        Category::Log,
        "Use lowercase letters, digits, hyphens, underscores, or dots in the named slug.",
    ),
    (
        "log.shutdown",
        Category::Log,
        "Restore access to the log destination and retry shutdown.",
    ),
    (
        "log.sqlite",
        Category::Log,
        "Correct the SQLite operation using the reported detail.",
    ),
    (
        "log.sqlite_lock",
        Category::Log,
        "Wait for the session database lock to clear and retry.",
    ),
    (
        "log.sqlite_open",
        Category::Log,
        "Check the session database path and directory permissions.",
    ),
    (
        "log.sqlite_read",
        Category::Log,
        "Check the session database and the read query.",
    ),
    (
        "log.sqlite_schema",
        Category::Log,
        "Upgrade or repair the session database schema.",
    ),
    (
        "log.sqlite_value",
        Category::Log,
        "Check the stored SQLite value and its expected type.",
    ),
    (
        "log.sqlite_write",
        Category::Log,
        "Check the session database permissions and available disk space.",
    ),
    (
        "log.write",
        Category::Log,
        "Restore access to the log destination and retry the write.",
    ),
    (
        "run.close",
        Category::Log,
        "Restore access to the session database and the log. Replies received before this failure are stored.",
    ),
    (
        "sc_agent.callback",
        Category::Validation,
        "Correct the Python callback or its return value.",
    ),
    (
        "sc_agent.invalid_option",
        Category::Validation,
        "Correct the named Python argument and retry.",
    ),
    (
        "sc_agent.not_found",
        Category::Validation,
        "Use an identifier that exists in the session store.",
    ),
    (
        "sc_agent.read_decode",
        Category::Validation,
        "Check the stored row and requested column types.",
    ),
    (
        "sc_agent.run_ended",
        Category::Validation,
        "Open a new Run for further calls.",
    ),
    (
        "sc_agent.result_load",
        Category::Validation,
        "Check that Python can decode the returned JSON result.",
    ),
    (
        "secrets.key_malformed",
        Category::Auth,
        "Correct the provider API key format in its credential source.",
    ),
    (
        "secrets.key_missing",
        Category::Auth,
        "Set the key in the environment, repository .env, or platform keyring.",
    ),
    (
        "secrets.keyring_read",
        Category::Auth,
        "Restore platform keyring access, or set the key in the environment or repository .env.",
    ),
    (
        "secrets.keyring_timeout",
        Category::Auth,
        "Approve keychain access, or set the environment variable or .env key.",
    ),
    (
        "treesitter.capture",
        Category::Validation,
        "Check the query captures and source text encoding.",
    ),
    (
        "treesitter.file_read",
        Category::Validation,
        "Provide a readable source file path.",
    ),
    (
        "treesitter.parse",
        Category::Validation,
        "Check the language and source text before parsing again.",
    ),
    (
        "treesitter.query_compile",
        Category::Validation,
        "Correct the tree-sitter query for the selected language.",
    ),
    (
        "treesitter.unknown_language",
        Category::Validation,
        "Choose a language listed by sitr languages.",
    ),
    (
        "treesitter.unknown_query",
        Category::Validation,
        "Choose a query listed by sitr queries for the language.",
    ),
    (
        "treesitter.usage",
        Category::Validation,
        "Correct the sitr arguments and consult its help.",
    ),
    (
        "types.unknown_provider",
        Category::Validation,
        "Choose a configured provider name.",
    ),
    (
        "types.unknown_short_name",
        Category::Validation,
        "Choose a model name or ID from the model table.",
    ),
];
