pub const MESSAGES_PATH: &str = "/messages";
pub const MODELS_PATH: &str = "/models";
pub const REPLY_TEXT: &str = "/content";
// Messages model output limit: https://platform.claude.com/docs/en/models/overview
pub const MAX_TOKENS: u32 = 128_000;
pub const VERSION_HEADER: (&str, &str) = ("anthropic-version", "2023-06-01");
pub const API_KEY_HEADER: &str = "x-api-key";
