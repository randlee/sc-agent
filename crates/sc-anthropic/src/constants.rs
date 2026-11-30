pub const MESSAGES_PATH: &str = "/messages";
pub const MODELS_PATH: &str = "/models";
pub const REPLY_TEXT: &str = "/content";
// Messages model output limit: https://platform.claude.com/docs/en/models/overview
pub const MAX_TOKENS: u32 = 128_000;
pub const CONTENT_TYPE: (&str, &str) = ("Content-Type", "application/json");
pub const VERSION_HEADER: (&str, &str) = ("anthropic-version", "2023-06-01");
pub const AUTH_HEADER: &str = "x-api-key";
pub const AUTH_PREFIX: &str = "";
