//! Layer 5: one Run sends decision requests, singly or in a parallel batch.
//!
//! Everything a Run needs arrives in `RuntimeParts`; this crate names no
//! configuration, HTTP, SQLite or wire-format crate.
mod constants;

use constants::{LOG_ERROR, LOG_RESULT};
use sc_agent_schema::{
    CacheKey, MessageRow, NewResponseRow, RequestDigest, RunEndRow, RunEntryRow, RunId, RunRow,
    SessionId, SuccessfulQuery,
};
use sc_agent_types::{
    Decision, Decoded, Error, PrepareContext, ResendState, RunIdentity, RuntimeParts, contextual,
    digest, error, request_digest, resend, result, schema, slug,
};
use sc_observability::v2::Logger;
use serde_json::{Value, json};
use std::{
    cell::Cell,
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering},
        mpsc::channel,
    },
};

/// One run: a ULID, one selected model, one session log and one worker pool.
pub struct Run {
    parts: RuntimeParts<dyn Decision>,
    logger: Arc<Logger>,
    run_id: RunId,
    next_entry: AtomicI64,
    failed: AtomicBool,
    ended: AtomicBool,
}

/// What `answer` found: a stored result to serve, or a fresh validated answer.
enum Answered {
    Cached(Box<(SessionId, Value)>),
    Fresh(Decoded<Value>),
}

type Digests = Option<BTreeMap<String, String>>;

fn valid_identity(identity: &RunIdentity) -> Result<(), Error> {
    slug(&identity.project)?;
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

fn tag(mut failure: Error, session: &str, sends: u32, cancelled: bool) -> Error {
    let Error::Failure {
        session_id,
        attempts,
        ..
    } = &mut failure;
    *session_id = Some(session.to_owned());
    if sends > 0 || cancelled {
        *attempts = Some(sends);
    }
    failure
}

fn finish(mut value: Value, sends: u32, session: &str, digests: &Digests) -> Value {
    if let Some(fields) = value.as_object_mut() {
        fields.insert("attempts".into(), json!(sends));
        fields.insert("session_id".into(), json!(session));
        fields.insert("question_digests".into(), json!(digests));
    }
    value
}

impl Run {
    /// Mints the run's ULID and writes its run row.
    pub fn new(parts: RuntimeParts<dyn Decision>, logger: Arc<Logger>) -> Result<Self, Error> {
        if parts.workers == 0 {
            return Err(error("decidr.invalid_workers", "workers must be positive"));
        }
        let run_id = RunId(ulid::Ulid::new().to_string());
        let row = RunRow {
            run_id: run_id.clone(),
            tool: parts.identity.tool.clone(),
            mode: parts.identity.mode.clone(),
        };
        parts.session.record_run(&row, &parts.cancel)?;
        Ok(Self {
            parts,
            logger,
            run_id,
            next_entry: AtomicI64::new(0),
            failed: AtomicBool::new(false),
            ended: AtomicBool::new(false),
        })
    }

    pub fn run_id(&self) -> &RunId {
        &self.run_id
    }

    /// Flushes the Logger and writes the run end when every submitted request succeeded.
    pub fn close(&self) -> Result<(), Error> {
        let flushed = self.logger.flush().map_err(|e| error("log.flush", e));
        let ended = if self.failed.load(Ordering::SeqCst) || self.ended.swap(true, Ordering::SeqCst)
        {
            Ok(())
        } else {
            let end = RunEndRow {
                run_id: self.run_id.clone(),
            };
            self.parts.session.record_run_end(&end, &self.parts.cancel)
        };
        match (flushed, ended) {
            (Err(original), Err(later)) => Err(contextual(original, later, None)),
            (Err(original), _) => Err(original),
            (_, ended) => ended,
        }
    }

    pub fn send(&self, request: &Value) -> Result<Value, Error> {
        let seq = self.next_entry.fetch_add(1, Ordering::SeqCst);
        self.send_at(request, seq)
    }

    pub fn send_batch(
        &self,
        requests: &[Value],
        on_result: &(dyn Fn(usize, &Value) + Sync),
    ) -> Result<Value, Error> {
        let count =
            i64::try_from(requests.len()).map_err(|e| error("decision.request_parse", e))?;
        let base = self.next_entry.fetch_add(count, Ordering::SeqCst);
        let next = AtomicUsize::new(0);
        let (sender, receiver) = channel();
        Ok(std::thread::scope(|scope| {
            for _ in 0..self.parts.workers.min(requests.len()) {
                let sender = sender.clone();
                let next = &next;
                scope.spawn(move || {
                    loop {
                        let index = next.fetch_add(1, Ordering::SeqCst);
                        let Some(request) = requests.get(index) else {
                            break;
                        };
                        let seq = base.saturating_add(i64::try_from(index).unwrap_or(i64::MAX));
                        let value = result(self.send_at(request, seq));
                        on_result(index, &value);
                        let _ = sender.send((index, value));
                    }
                });
            }
            drop(sender);
            let mut results = receiver.into_iter().collect::<Vec<_>>();
            results.sort_by_key(|(index, _)| *index);
            json!(
                results
                    .into_iter()
                    .map(|(index, value)| json!({"index":index,"result":value}))
                    .collect::<Vec<_>>()
            )
        }))
    }

    /// One request; `seq` is its entry_seq in submission order.
    fn send_at(&self, request: &Value, seq: i64) -> Result<Value, Error> {
        let cancel = &*self.parts.cancel;
        let session_id = ulid::Ulid::new().to_string();
        let sends = Cell::new(0);
        let digests: Digests =
            request
                .get("questions")
                .and_then(Value::as_object)
                .map(|questions| {
                    questions
                        .keys()
                        .filter_map(|id| digest(request, id).ok().map(|hash| (id.clone(), hash)))
                        .collect()
                });
        let found = self
            .answer(request, &sends)
            .and_then(|found| cancel.check().map(|()| found));
        let mut outcome = match found {
            Err(failure) => Err(failure),
            Ok((sha, Answered::Cached(stored))) => {
                let (stored_id, stored_value) = *stored;
                let entry = RunEntryRow {
                    run_id: self.run_id.clone(),
                    entry_seq: seq,
                    request_sha256: sha,
                    session_id: stored_id.clone(),
                    cached: true,
                };
                self.parts
                    .session
                    .record_cached_entry(&entry, cancel)
                    .map(|()| finish(stored_value, 0, &stored_id.0, &digests))
            }
            Ok((sha, Answered::Fresh(decoded))) => {
                let value = finish(decoded.value.clone(), sends.get(), &session_id, &digests);
                let stored = Decoded { value, ..decoded };
                self.record(request, &sha, &session_id, seq, &stored)
                    .map(|()| stored.value)
            }
        };
        if let Err(failure) = outcome {
            self.failed.store(true, Ordering::SeqCst);
            outcome = Err(tag(
                failure,
                &session_id,
                sends.get(),
                cancel.is_cancelled(),
            ));
        }
        let logged = match &outcome {
            Ok(value) => sc_agent_log::log(&self.logger, LOG_RESULT, json!({"response":value})),
            Err(failure) => sc_agent_log::log(&self.logger, LOG_ERROR, json!(failure)),
        };
        for failure in [
            logged,
            self.logger.flush().map_err(|e| error("log.flush", e)),
        ]
        .into_iter()
        .filter_map(Result::err)
        {
            self.failed.store(true, Ordering::SeqCst);
            outcome = Err(match outcome {
                Err(original) => contextual(original, failure, Some(&session_id)),
                Ok(_) => contextual(failure, "decision result was not logged", Some(&session_id)),
            });
        }
        outcome
    }

    /// Refuse an invalid identity, serve a cache hit, or send and validate.
    fn answer(
        &self,
        request: &Value,
        sends: &Cell<u32>,
    ) -> Result<(RequestDigest, Answered), Error> {
        let parts = &self.parts;
        parts.cancel.check()?;
        valid_identity(&parts.identity)?;
        let sha = request_digest(request)?;
        if parts.cache {
            let key = CacheKey {
                request_sha256: &sha,
                model_requested: &parts.selected.model,
            };
            if let Some(hit) = parts.session.lookup_cached(key, &parts.cancel)? {
                let stored = (hit.row.session_id, hit.row.result_json);
                return Ok((sha, Answered::Cached(Box::new(stored))));
            }
        }
        let context = PrepareContext {
            model: parts.selected.model.clone(),
            system: parts.selected.system.clone(),
        };
        let prepared = parts.shape.prepare(request, &context)?;
        let mut state = ResendState {
            cancel: &parts.cancel,
            attempts: 0,
            holdoffs: &parts.holdoffs,
            provider: &parts.selected.provider,
            timeout: parts.selected.timeout,
        };
        let sent = resend(
            &prepared,
            &parts.selected.target,
            &parts.selected.policy,
            &mut state,
            &parts.effects,
        );
        sends.set(state.attempts);
        let decoded = parts.shape.decode(&sent?)?;
        schema(request, &decoded.value)?;
        Ok((sha, Answered::Fresh(decoded)))
    }

    /// The session row of one successful send.
    fn record(
        &self,
        request: &Value,
        sha: &RequestDigest,
        session_id: &str,
        seq: i64,
        decoded: &Decoded<Value>,
    ) -> Result<(), Error> {
        let parts = &self.parts;
        let identity = &parts.identity;
        let message = MessageRow {
            request_sha256: sha.clone(),
            request_json: request.clone(),
        };
        let response = NewResponseRow {
            session_id: SessionId(session_id.to_owned()),
            request_sha256: sha.clone(),
            model_requested: parts.selected.model.clone(),
            model_answered: decoded.model_answered.clone(),
            provider: parts.selected.provider.clone(),
            repo: identity.repo.clone(),
            project: identity.project.clone(),
            agent_role: identity.agent_role.clone(),
            tool: identity.tool.clone(),
            tool_version: identity.tool_version.clone(),
            usage_json: decoded.usage.clone(),
            result_json: decoded.value.clone(),
        };
        let entry = RunEntryRow {
            run_id: self.run_id.clone(),
            entry_seq: seq,
            request_sha256: sha.clone(),
            session_id: SessionId(session_id.to_owned()),
            cached: false,
        };
        parts.session.record_success(
            SuccessfulQuery {
                request: &message,
                response: &response,
                entry: &entry,
            },
            &parts.cancel,
        )
    }
}

#[cfg(test)]
mod tests;
