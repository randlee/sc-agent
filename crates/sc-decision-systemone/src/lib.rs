//! TypeSafe systemone (Jev) wire format: translation only.
mod constants;

use constants::{AUTH_HEADER, AUTH_PREFIX, CONTENT_TYPE, DECISION_PATH, MODEL_FIELD, MODELS_PATH};
use sc_agent_schema::{DecisionRequest, DecisionResult};
use sc_agent_types::{
    AuthTemplate, Decision, Decoded, Error, Method, PrepareContext, Reply, Request, json_body,
};
use serde_json::{Value, json};

struct SystemOne;

/// The decision shape for this wire format.
#[must_use]
pub fn decision() -> Box<dyn Decision> {
    Box::new(SystemOne)
}

/// The model-list request for this wire format.
#[must_use]
pub fn models_request() -> Request {
    Request {
        method: Method::Get,
        path: MODELS_PATH.into(),
        headers: Vec::new(),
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

impl Decision for SystemOne {
    fn prepare(&self, req: &DecisionRequest, ctx: &PrepareContext) -> Result<Request, Error> {
        let mut body = req.clone();
        if let Some(fields) = body.as_object_mut() {
            fields.insert(MODEL_FIELD.into(), json!(ctx.model));
        }
        Ok(Request {
            method: Method::Post,
            path: DECISION_PATH.into(),
            headers: vec![(CONTENT_TYPE.0.into(), CONTENT_TYPE.1.into())],
            body,
            auth: Some(auth()),
        })
    }
    fn decode(&self, reply: &Reply) -> Result<Decoded<DecisionResult>, Error> {
        let value = json_body(reply)?;
        Ok(Decoded {
            model_answered: value
                .get("model")
                .and_then(Value::as_str)
                .map(str::to_owned),
            usage: value.get("usage").cloned(),
            value,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> PrepareContext {
        PrepareContext {
            model: "jev-1".into(),
            system: Some("ignored".into()),
        }
    }
    fn reply(status: u16, body: &Value) -> Reply {
        Reply {
            status,
            headers: Vec::new(),
            body: body.to_string(),
        }
    }
    fn code(e: &Error) -> &'static str {
        let Error::Failure { id, .. } = e;
        id
    }

    #[test]
    fn request_is_exact() {
        let req = json!({"questions":{"q1":{"type":"choice","criteria":{"a":"x"}}}});
        let out = Decision::prepare(&SystemOne, &req, &ctx()).unwrap();
        assert_eq!(out.method, Method::Post);
        assert_eq!(out.path, "/systemone");
        assert_eq!(
            out.headers,
            vec![("Content-Type".to_string(), "application/json".to_string())]
        );
        let auth = out.auth.unwrap();
        assert_eq!(
            (auth.header_name.as_str(), auth.value_prefix.as_str()),
            ("Authorization", "Bearer ")
        );
        assert_eq!(
            out.body,
            json!({"questions":{"q1":{"type":"choice","criteria":{"a":"x"}}},"model":"jev-1"})
        );
    }

    #[test]
    fn decode_returns_value_model_and_usage() {
        let body = json!({"answers":{"q1":{"type":"noul","noul":0.2}},"model":"jev-1","usage":{"tokens":7}});
        let out = Decision::decode(&SystemOne, &reply(200, &body)).unwrap();
        assert_eq!(out.value, body);
        assert_eq!(out.model_answered.as_deref(), Some("jev-1"));
        assert_eq!(out.usage, Some(json!({"tokens":7})));
        let bare = json!({"answers":{}});
        let out = Decision::decode(&SystemOne, &reply(200, &bare)).unwrap();
        assert_eq!(
            (out.value, out.model_answered, out.usage),
            (bare, None, None)
        );
        let not_json = Reply {
            status: 200,
            headers: Vec::new(),
            body: "x".into(),
        };
        let e = Decision::decode(&SystemOne, &not_json).unwrap_err();
        assert_eq!(code(&e), "decision.response_parse");
    }

    #[test]
    fn models_request_is_get_models() {
        let req = models_request();
        assert_eq!((req.method, req.path.as_str()), (Method::Get, "/models"));
    }

    #[test]
    fn every_request_path_is_origin_relative() {
        let req = json!({"questions":{}});
        let paths = [
            Decision::prepare(&SystemOne, &req, &ctx()).unwrap().path,
            models_request().path,
        ];
        for path in paths {
            assert!(path.starts_with('/') && !path.starts_with("//"), "{path}");
        }
    }
}
