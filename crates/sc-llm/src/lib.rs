//! Layer 5 LLM runtime: JSON in, JSON out, non-streaming, one session row per successful call.
mod constants;

use constants::{
    ASSISTANT, ENCODE_ID, ERROR_ACTION, FLUSH_ID, LOG_EVENT_ID, LOG_TARGET, LOG_WRITE_ID,
    RESUME_UNAVAILABLE_ID, SCHEMA_ID, SESSION_UNKNOWN_ID, USER,
};
use sc_agent_schema::{
    CORE_OWNER, CORE_SCHEMA_VERSION, LlmRequest, MessageRow, NewResponseRow, RunEndRow,
    RunEntryRow, RunId, RunRow, SESSION_BY_ID_SQL, SchemaVersionRow, SessionId, SuccessfulQuery,
};
use sc_agent_types::{
    Error, Llm, PrepareContext, ReadQuery, ResendState, RuntimeParts, SessionLogReader, contextual,
    error, request_digest, resend, session_record,
};
use sc_observability::{Level, ProcessIdentity, Timestamp, v2::Logger};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicI64, Ordering},
};

pub struct LlmRun {
    parts: RuntimeParts<dyn Llm>,
    logger: Arc<Logger>,
    reader: Option<Arc<dyn SessionLogReader>>,
    run_id: RunId,
    entries: AtomicI64,
}

impl LlmRun {
    pub fn new(
        parts: RuntimeParts<dyn Llm>,
        logger: Arc<Logger>,
        reader: Option<Arc<dyn SessionLogReader>>,
    ) -> Result<Self, Error> {
        let run_id = RunId(ulid::Ulid::new().to_string());
        parts.session.record_run(
            &RunRow {
                run_id: run_id.clone(),
                tool: parts.identity.tool.clone(),
                mode: parts.identity.mode.clone(),
            },
            &parts.cancel,
        )?;
        Ok(Self {
            parts,
            logger,
            reader,
            run_id,
            entries: AtomicI64::new(0),
        })
    }

    pub fn call(&self, req: &LlmRequest) -> Result<Value, Error> {
        self.logged(self.exchange(req))
    }

    pub fn resume(&self, session: &SessionId, message: &str) -> Result<Value, Error> {
        self.logged(
            self.continuation(session, message)
                .and_then(|req| self.exchange(&req)),
        )
    }

    pub fn close(&self) -> Result<(), Error> {
        self.logger.flush().map_err(|e| error(FLUSH_ID, e))?;
        self.parts.session.record_run_end(
            &RunEndRow {
                run_id: self.run_id.clone(),
            },
            &self.parts.cancel,
        )
    }

    pub fn run_id(&self) -> &RunId {
        &self.run_id
    }

    fn exchange(&self, req: &LlmRequest) -> Result<Value, Error> {
        let parts = &self.parts;
        parts.cancel.check()?;
        let context = PrepareContext {
            model: parts.selected.model.clone(),
            system: req.system.clone().or_else(|| parts.selected.system.clone()),
        };
        let request = parts.shape.prepare(req, &context)?;
        let mut state = ResendState {
            cancel: &parts.cancel,
            attempts: 0,
            holdoffs: &parts.holdoffs,
            provider: &parts.selected.provider,
            timeout: parts.selected.timeout,
        };
        let reply = resend(
            &request,
            &parts.selected.target,
            &parts.selected.policy,
            &mut state,
            &parts.effects,
        )?;
        let decoded = parts.shape.decode(&reply)?;
        self.record(req, decoded.model_answered, decoded.usage, &decoded.value)?;
        Ok(decoded.value)
    }

    fn record(
        &self,
        req: &LlmRequest,
        model_answered: Option<String>,
        usage_json: Option<Value>,
        value: &Value,
    ) -> Result<(), Error> {
        let request_json = serde_json::to_value(req).map_err(|e| error(ENCODE_ID, e))?;
        let sha = request_digest(&request_json)?;
        let session_id = SessionId(ulid::Ulid::new().to_string());
        let entry_seq = self
            .entries
            .fetch_add(1, Ordering::SeqCst)
            .saturating_add(1);
        let identity = &self.parts.identity;
        let request = MessageRow {
            request_sha256: sha.clone(),
            request_json,
        };
        let response = NewResponseRow {
            session_id: session_id.clone(),
            request_sha256: sha.clone(),
            model_requested: self.parts.selected.model.clone(),
            model_answered,
            provider: self.parts.selected.provider.clone(),
            repo: identity.repo.clone(),
            project: identity.project.clone(),
            agent_role: identity.agent_role.clone(),
            tool: identity.tool.clone(),
            tool_version: identity.tool_version.clone(),
            usage_json,
            result_json: value.clone(),
        };
        let entry = RunEntryRow {
            run_id: self.run_id.clone(),
            entry_seq,
            request_sha256: sha,
            session_id,
            cached: false,
        };
        self.parts.session.record_success(
            SuccessfulQuery {
                request: &request,
                response: &response,
                entry: &entry,
            },
            &self.parts.cancel,
        )
    }

    fn continuation(&self, session: &SessionId, message: &str) -> Result<LlmRequest, Error> {
        let reader = self.reader.as_ref().ok_or_else(|| {
            error(
                RESUME_UNAVAILABLE_ID,
                "resume needs a session log reader and none was supplied",
            )
        })?;
        let rows = reader.query(
            &ReadQuery {
                sql: SESSION_BY_ID_SQL.into(),
                params: vec![json!(session.0)],
                versions: vec![SchemaVersionRow {
                    owner: CORE_OWNER.into(),
                    schema_version: CORE_SCHEMA_VERSION.into(),
                }],
            },
            &self.parts.cancel,
        )?;
        let record = session_record(&rows)?
            .ok_or_else(|| error(SESSION_UNKNOWN_ID, format!("no session {}", session.0)))?;
        let stored: LlmRequest =
            serde_json::from_value(record.message.request_json).map_err(|e| error(SCHEMA_ID, e))?;
        let answer = record.response.row.result_json;
        let content = match &answer {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let mut messages = stored
            .messages
            .as_array()
            .cloned()
            .ok_or_else(|| error(SCHEMA_ID, "stored request messages is not an array"))?;
        messages.push(json!({"role": ASSISTANT, "content": content}));
        messages.push(json!({"role": USER, "content": message}));
        Ok(LlmRequest {
            messages: Value::Array(messages),
            ..stored
        })
    }

    fn logged(&self, outcome: Result<Value, Error>) -> Result<Value, Error> {
        match outcome {
            Ok(value) => Ok(value),
            Err(failure) => match self.log_error(&failure) {
                Ok(()) => Err(failure),
                Err(logging) => Err(contextual(failure, logging, None)),
            },
        }
    }

    fn log_error(&self, failure: &Error) -> Result<(), Error> {
        let Error::Failure {
            id,
            message,
            action,
            category,
            ..
        } = failure;
        let event = serde_json::from_value(json!({
            "version": "v1",
            "timestamp": Timestamp::now_utc(),
            "level": Level::Error,
            "service": self.logger.service_name(),
            "target": LOG_TARGET,
            "action": ERROR_ACTION,
            "identity": ProcessIdentity::default(),
            "fields": {"error": {"id": id, "message": message, "action": action, "category": category}},
        }))
        .map_err(|e| error(LOG_EVENT_ID, e))?;
        self.logger.log(event).map_err(|e| error(LOG_WRITE_ID, e))
    }
}

#[cfg(test)]
mod tests;
