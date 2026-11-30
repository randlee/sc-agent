//! Layer 5 LLM runtime: JSON in, JSON out, non-streaming, one run entry per successful call.
mod constants;

use constants::{
    ASSISTANT, ENCODE_ID, FLUSH_ID, REQUEST_INVALID_ID, RESUME_UNAVAILABLE_ID, SESSION_UNKNOWN_ID,
    USER,
};
use sc_agent_schema::{
    CORE_OWNER, CORE_SCHEMA_VERSION, CacheKey, LlmRequest, RequestDigest, RunEntryRow, RunId,
    SESSION_BY_ID_SQL, SchemaVersionRow, SessionId,
};
use sc_agent_types::{
    Decoded, Error, Exchange, LOCK_POISONED, Llm, PrepareContext, ReadQuery, RunIdentity,
    RuntimeParts, SessionLogReader, contextual, error, request_digest, session_record, slug,
};
use sc_observability::v2::Logger;
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicI64, Ordering},
};

pub struct LlmRun {
    parts: RuntimeParts<dyn Llm>,
    logger: Arc<Logger>,
    reader: Option<Arc<dyn SessionLogReader>>,
    run_id: RunId,
    entries: AtomicI64,
    failed: AtomicBool,
    ended: Mutex<bool>,
}

fn valid_identity(identity: &RunIdentity) -> Result<(), Error> {
    slug(&identity.agent_role)?;
    for (name, value) in [
        ("repo", &identity.repo),
        ("tool", &identity.tool),
        ("tool_version", &identity.tool_version),
    ] {
        if value.is_empty() {
            return Err(error("config.identity", format!("{name} is required")));
        }
    }
    Ok(())
}

impl LlmRun {
    pub fn new(
        parts: RuntimeParts<dyn Llm>,
        logger: Arc<Logger>,
        reader: Option<Arc<dyn SessionLogReader>>,
    ) -> Result<Self, Error> {
        let run_id = parts.start_run()?;
        Ok(Self {
            parts,
            logger,
            reader,
            run_id,
            entries: AtomicI64::new(0),
            failed: AtomicBool::new(false),
            ended: Mutex::new(false),
        })
    }

    pub fn call(&self, req: &LlmRequest) -> Result<Value, Error> {
        let entry_seq = self.entries.fetch_add(1, Ordering::SeqCst);
        self.logged(self.exchange(req, entry_seq))
    }

    pub fn resume(&self, session: &SessionId, message: &str) -> Result<Value, Error> {
        let entry_seq = self.entries.fetch_add(1, Ordering::SeqCst);
        self.logged(
            self.continuation(session, message)
                .and_then(|req| self.exchange(&req, entry_seq)),
        )
    }

    /// Flushes the logger and writes the run end when every submitted call succeeded.
    pub fn close(&self) -> Result<(), Error> {
        let flushed = self.logger.flush().map_err(|e| error(FLUSH_ID, e));
        let ended = if self.failed.load(Ordering::SeqCst) {
            Ok(())
        } else {
            self.ended
                .lock()
                .map_err(|e| error(LOCK_POISONED, e))
                .and_then(|mut ended| {
                    if !*ended {
                        self.parts.end_run(&self.run_id)?;
                        *ended = true;
                    }
                    Ok(())
                })
        };
        match (flushed, ended) {
            (Err(original), Err(later)) => Err(contextual(original, later, None)),
            (Err(original), _) => Err(original),
            (_, ended) => ended,
        }
    }

    pub fn run_id(&self) -> &RunId {
        &self.run_id
    }

    fn exchange(&self, req: &LlmRequest, entry_seq: i64) -> Result<Value, Error> {
        let parts = &self.parts;
        parts.cancel.check()?;
        valid_identity(&parts.identity)?;
        let resolved = parts.resolved()?;
        slug(&resolved.project)?;
        let request_json = serde_json::to_value(req).map_err(|e| error(ENCODE_ID, e))?;
        let sha = request_digest(&request_json)?;
        if parts.cache {
            let key = CacheKey {
                request_sha256: &sha,
                model_requested: &resolved.selected.model,
            };
            if let Some(hit) = parts.session.lookup_cached(key, &parts.cancel)? {
                parts.cancel.check()?;
                let entry = RunEntryRow {
                    run_id: self.run_id.clone(),
                    entry_seq,
                    request_sha256: sha,
                    session_id: hit.row.session_id,
                    cached: true,
                };
                parts.session.record_cached_entry(&entry, &parts.cancel)?;
                return Ok(hit.row.result_json);
            }
        }
        let context = PrepareContext {
            model: resolved.selected.model.clone(),
            system: req
                .system
                .clone()
                .or_else(|| resolved.selected.system.clone()),
        };
        let request = resolved.shape.prepare(req, &context)?;
        let sent = parts.send(&request)?;
        let decoded = resolved.shape.decode(&sent.reply)?;
        self.record(&request_json, &sha, &decoded, entry_seq)?;
        Ok(decoded.value)
    }

    fn record(
        &self,
        request: &Value,
        sha: &RequestDigest,
        decoded: &Decoded<Value>,
        entry_seq: i64,
    ) -> Result<(), Error> {
        let session_id = self.parts.new_session_id();
        self.parts.record_call(&Exchange {
            run_id: &self.run_id,
            entry_seq,
            session_id: &session_id,
            request,
            sha,
            decoded,
        })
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
        let session_id = &record.response.row.session_id.0;
        let stored: LlmRequest =
            serde_json::from_value(record.message.request_json).map_err(|e| {
                error(
                    REQUEST_INVALID_ID,
                    format!("stored request for session {session_id}: {e}"),
                )
            })?;
        let answer = record.response.row.result_json;
        let content = match &answer {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let mut messages = stored.messages.as_array().cloned().ok_or_else(|| {
            error(
                REQUEST_INVALID_ID,
                format!("stored request for session {session_id}: messages is not an array"),
            )
        })?;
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
            Err(failure) => {
                self.failed.store(true, Ordering::SeqCst);
                match sc_agent_log::log_failure(&self.logger, &failure) {
                    Ok(()) => Err(failure),
                    Err(logging) => Err(contextual(failure, logging, None)),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
