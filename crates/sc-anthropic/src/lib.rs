//! Anthropic-compatible Messages wire format: translation only.
mod constants;

use constants::{
    AUTH_HEADER, AUTH_PREFIX, CONTENT_TYPE, MAX_TOKENS, MESSAGES_PATH, MODELS_PATH, REPLY_TEXT,
    VERSION_HEADER,
};
use sc_agent_schema::{DecisionRequest, DecisionResult, LlmRequest};
use sc_agent_types::{
    AuthTemplate, Decision, Decoded, Error, Llm, Method, PrepareContext, Reply, Request,
    decision_llm_request, decoded_text,
};
use serde_json::{Value, json};

struct Messages;

/// The decision shape for this wire format.
#[must_use]
pub fn decision() -> Box<dyn Decision> {
    Box::new(Messages)
}

/// The LLM shape for this wire format.
#[must_use]
pub fn llm() -> Box<dyn Llm> {
    Box::new(Messages)
}

/// The model-list request for this wire format.
#[must_use]
pub fn models_request() -> Request {
    Request {
        method: Method::Get,
        path: MODELS_PATH.into(),
        headers: vec![(VERSION_HEADER.0.into(), VERSION_HEADER.1.into())],
        body: Value::Null,
        auth: Some(auth()),
    }
}

fn auth() -> AuthTemplate {
    AuthTemplate {
        header_name: AUTH_HEADER.into(),
        value_prefix: AUTH_PREFIX.into(),
    }
}

fn messages(req: &LlmRequest, ctx: &PrepareContext) -> Request {
    let format = req
        .schema
        .as_ref()
        .map(|schema| json!({"format":{"type":"json_schema","schema":schema}}));
    let mut body = json!({"model":ctx.model,"max_tokens":MAX_TOKENS,"messages":req.messages,"system":req.system,"output_config":format});
    if let Some(fields) = body.as_object_mut() {
        fields.retain(|_, field| !field.is_null());
    }
    Request {
        method: Method::Post,
        path: MESSAGES_PATH.into(),
        headers: vec![
            (CONTENT_TYPE.0.into(), CONTENT_TYPE.1.into()),
            (VERSION_HEADER.0.into(), VERSION_HEADER.1.into()),
        ],
        body,
        auth: Some(auth()),
    }
}

impl Llm for Messages {
    fn prepare(&self, req: &LlmRequest, ctx: &PrepareContext) -> Result<Request, Error> {
        Ok(messages(req, ctx))
    }
    fn decode(&self, reply: &Reply) -> Result<Decoded<Value>, Error> {
        decoded_text(reply, REPLY_TEXT)
    }
}

impl Decision for Messages {
    fn prepare(&self, req: &DecisionRequest, ctx: &PrepareContext) -> Result<Request, Error> {
        Ok(messages(&decision_llm_request(req, ctx), ctx))
    }
    fn decode(&self, reply: &Reply) -> Result<Decoded<DecisionResult>, Error> {
        decoded_text(reply, REPLY_TEXT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_agent_types::{DEFAULT_SYSTEM_PROMPT, answer_schema};

    fn ctx(system: Option<&str>) -> PrepareContext {
        PrepareContext {
            model: "claude-x".into(),
            system: system.map(str::to_owned),
        }
    }
    fn reply(status: u16, body: Value) -> Reply {
        Reply {
            status,
            headers: Vec::new(),
            body: body.to_string(),
        }
    }
    fn wrapped(content: &str) -> Reply {
        reply(
            200,
            json!({"content":[{"type":"text","text":content}],"model":"claude-y","usage":{"output_tokens":5}}),
        )
    }
    fn code(e: &Error) -> &'static str {
        let Error::Failure { id, .. } = e;
        id
    }

    #[test]
    fn llm_request_is_exact() {
        let req = LlmRequest {
            system: Some("sys".into()),
            messages: json!([{"role":"user","content":"hi"}]),
            schema: Some(json!({"type":"object"})),
        };
        let out = Llm::prepare(&Messages, &req, &ctx(None)).unwrap();
        assert_eq!(out.method, Method::Post);
        assert_eq!(out.path, "/messages");
        assert_eq!(
            out.headers,
            vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                ("anthropic-version".to_string(), "2023-06-01".to_string())
            ]
        );
        let auth = out.auth.unwrap();
        assert_eq!(
            (auth.header_name.as_str(), auth.value_prefix.as_str()),
            ("x-api-key", "")
        );
        assert_eq!(
            out.body,
            json!({"model":"claude-x","max_tokens":128000,"messages":[{"role":"user","content":"hi"}],"system":"sys",
                "output_config":{"format":{"type":"json_schema","schema":{"type":"object"}}}})
        );
    }

    #[test]
    fn llm_request_without_system_or_schema_omits_them() {
        let req = LlmRequest {
            system: None,
            messages: json!([{"role":"user","content":"hi"}]),
            schema: None,
        };
        let out = Llm::prepare(&Messages, &req, &ctx(None)).unwrap();
        assert_eq!(
            out.body,
            json!({"model":"claude-x","max_tokens":128000,"messages":[{"role":"user","content":"hi"}]})
        );
    }

    #[test]
    fn decision_request_uses_context_system_else_default() {
        let req = json!({"questions":{"q1":{"type":"choice","criteria":{"a":"x","b":"y"}}}});
        let custom = Decision::prepare(&Messages, &req, &ctx(Some("be brief"))).unwrap();
        assert_eq!(custom.body["system"], json!("be brief"));
        let default = Decision::prepare(&Messages, &req, &ctx(None)).unwrap();
        assert_eq!(default.body["system"], json!(DEFAULT_SYSTEM_PROMPT));
        assert_eq!(
            default.body["messages"][0],
            json!({"role":"user","content":req.to_string()})
        );
        let schema = &default.body["output_config"]["format"]["schema"];
        assert_eq!(schema["required"], json!(["answers"]));
        assert_eq!(schema["properties"]["answers"]["required"], json!(["q1"]));
        assert_eq!(
            schema["properties"]["answers"]["properties"]["q1"],
            answer_schema(&req["questions"]["q1"])
        );
    }

    #[test]
    fn decode_returns_value_model_and_usage() {
        let out = Llm::decode(&Messages, &wrapped("{\"a\":1}")).unwrap();
        assert_eq!(out.value, json!({"a":1}));
        assert_eq!(out.model_answered.as_deref(), Some("claude-y"));
        assert_eq!(out.usage, Some(json!({"output_tokens":5})));
        let answers = json!({"answers":{}});
        let out = Decision::decode(&Messages, &wrapped(&answers.to_string())).unwrap();
        assert_eq!(out.value, answers);
        assert_eq!(out.model_answered.as_deref(), Some("claude-y"));
    }

    #[test]
    fn decode_without_model_or_usage_gives_none() {
        let bare = reply(200, json!({"content":[{"type":"text","text":"{\"a\":1}"}]}));
        let out = Llm::decode(&Messages, &bare).unwrap();
        assert_eq!(
            (out.value, out.model_answered, out.usage),
            (json!({"a":1}), None, None)
        );
    }

    #[test]
    fn decode_rejects_bad_replies_with_typed_errors() {
        let e = Llm::decode(&Messages, &wrapped("not json")).unwrap_err();
        assert_eq!(code(&e), "decision.response_parse");
        let e = Llm::decode(&Messages, &reply(200, json!({"content":[]}))).unwrap_err();
        assert_eq!(code(&e), "decision.response_parse");
        let e = Decision::decode(&Messages, &wrapped("not json")).unwrap_err();
        assert_eq!(code(&e), "decision.response_parse");
    }

    #[test]
    fn models_request_is_get_models() {
        let req = models_request();
        assert_eq!((req.method, req.path.as_str()), (Method::Get, "/models"));
        assert_eq!(
            req.headers,
            vec![("anthropic-version".to_string(), "2023-06-01".to_string())]
        );
    }

    #[test]
    fn every_request_path_is_origin_relative() {
        let llm = LlmRequest {
            system: None,
            messages: json!([{"role":"user","content":"hi"}]),
            schema: None,
        };
        let decision = json!({"questions":{}});
        let paths = [
            Llm::prepare(&Messages, &llm, &ctx(None)).unwrap().path,
            Decision::prepare(&Messages, &decision, &ctx(None))
                .unwrap()
                .path,
            models_request().path,
        ];
        for path in paths {
            assert!(path.starts_with('/') && !path.starts_with("//"), "{path}");
        }
    }
}
