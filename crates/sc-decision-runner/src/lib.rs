//! Layer 5: one Run sends decision requests, singly or in a parallel batch.
//!
//! Everything a Run needs arrives in `RuntimeParts`; this crate names no
//! configuration, HTTP, SQLite or wire-format crate.
mod constants;
mod validation;
pub use validation::{check_answers, decode_answer, schema};

use constants::LOG_RESULT;
use sc_agent_schema::{CacheKey, RequestDigest, RunEntryRow, RunId, SessionId};
use sc_agent_types::{
    Decision, Decoded, Error, Exchange, PrepareContext, QuestionDigest, RunEnd, RunIdentity,
    RuntimeParts, contextual, digest, error, request_digest, result,
};
use sc_observability::v2::Logger;
use serde_json::{Value, json};
use std::{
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
    ended: RunEnd,
}

/// What `answer` found: a stored result to serve, or a fresh validated answer.
enum Answered {
    Cached(Box<(SessionId, Value)>),
    Fresh(Decoded<Value>),
}

type Digests = Option<BTreeMap<String, QuestionDigest>>;

fn valid_identity(identity: &RunIdentity) -> Result<(), Error> {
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
        let run_id = parts.start_run()?;
        Ok(Self {
            parts,
            logger,
            run_id,
            next_entry: AtomicI64::new(0),
            failed: AtomicBool::new(false),
            ended: RunEnd::default(),
        })
    }

    pub fn run_id(&self) -> &RunId {
        &self.run_id
    }

    /// Flushes the Logger and writes the run end when every submitted request succeeded.
    pub fn close(&self) -> Result<(), Error> {
        let flushed = self.logger.flush().map_err(|e| error("log.flush", e));
        let ended = if self.failed.load(Ordering::SeqCst) {
            Ok(())
        } else {
            self.parts.end_run_once(&self.ended, &self.run_id)
        };
        match (flushed, ended) {
            (Err(original), Err(later)) => Err(contextual(original, later, None)),
            (Err(original), _) => Err(original),
            (_, ended) => ended,
        }
    }

    /// Close the run, preserving an operation error if closing also fails.
    ///
    /// # Errors
    /// Returns the operation or close error, combining both when necessary.
    pub fn finish(&self, outcome: Result<Value, Error>) -> Result<Value, Error> {
        match (outcome, self.close()) {
            (Ok(value), Ok(())) => Ok(value),
            (Ok(_), Err(closing)) | (Err(closing), Ok(())) => Err(closing),
            (Err(original), Err(later)) => Err(contextual(original, later, None)),
        }
    }

    pub fn send(&self, request: &Value) -> Result<Value, Error> {
        self.send_with(request, None)
    }

    /// `send`, where `cache` overrides the Run's cache setting for this call only.
    pub fn send_with(&self, request: &Value, cache: Option<bool>) -> Result<Value, Error> {
        let seq = self.next_entry.fetch_add(1, Ordering::SeqCst);
        let cache = cache.unwrap_or(self.parts.cache);
        self.send_at_with_digest(request, seq, cache, digest)
    }

    pub fn send_batch(
        &self,
        requests: &[Value],
        on_result: &(dyn Fn(usize, &Value) + Sync),
    ) -> Result<Value, Error> {
        self.send_batch_with(requests, on_result, None)
    }

    /// `send_batch`, where `cache` overrides the Run's cache setting for these requests only.
    pub fn send_batch_with(
        &self,
        requests: &[Value],
        on_result: &(dyn Fn(usize, &Value) + Sync),
        cache: Option<bool>,
    ) -> Result<Value, Error> {
        let cache = cache.unwrap_or(self.parts.cache);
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
                        // count above checked requests.len(); index is in that range.
                        let seq = base + index as i64;
                        let value = result(self.send_at_with_digest(request, seq, cache, digest));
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
    fn send_at_with_digest(
        &self,
        request: &Value,
        seq: i64,
        cache: bool,
        question_digest: impl Fn(&Value, &str) -> Result<QuestionDigest, Error>,
    ) -> Result<Value, Error> {
        let cancel = &*self.parts.cancel;
        let session_id = self.parts.new_session_id();
        let mut sends = 0;
        let digests = request
            .get("questions")
            .and_then(Value::as_object)
            .map(|questions| {
                questions
                    .keys()
                    .map(|id| {
                        question_digest(request, id)
                            .map(|hash| (id.clone(), hash))
                            .map_err(|failure| {
                                contextual(failure, format!("question {id:?}"), None)
                            })
                    })
                    .collect::<Result<BTreeMap<_, _>, _>>()
            })
            .transpose();
        let found = digests.and_then(|digests| {
            let (sha, answer, attempts) = self.answer(request, cache)?;
            sends = attempts;
            cancel.check()?;
            Ok((digests, (sha, answer)))
        });
        let mut outcome = match found {
            Err(failure) => Err(failure),
            Ok((digests, (sha, Answered::Cached(stored)))) => {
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
            Ok((digests, (sha, Answered::Fresh(decoded)))) => {
                let value = finish(decoded.value.clone(), sends, &session_id.0, &digests);
                let stored = Decoded { value, ..decoded };
                let call = Exchange {
                    run_id: &self.run_id,
                    entry_seq: seq,
                    session_id: &session_id,
                    request,
                    sha: &sha,
                    decoded: &stored,
                };
                self.parts.record_call(&call).map(|()| stored.value)
            }
        };
        if let Err(failure) = outcome {
            sends = failure.attempts().unwrap_or(sends);
            self.failed.store(true, Ordering::SeqCst);
            outcome = Err(tag(failure, &session_id.0, sends, cancel.is_cancelled()));
        }
        let logged = match &outcome {
            Ok(value) => sc_agent_log::log(&self.logger, LOG_RESULT, json!({"response":value})),
            Err(failure) => sc_agent_log::log_failure(&self.logger, failure),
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
                Err(original) => contextual(original, failure, Some(&session_id.0)),
                Ok(_) => contextual(
                    failure,
                    "decision result was not logged",
                    Some(&session_id.0),
                ),
            });
        }
        outcome
    }

    /// Refuse an invalid identity, serve a cache hit, or send and validate.
    fn answer(
        &self,
        request: &Value,
        cache: bool,
    ) -> Result<(RequestDigest, Answered, u32), Error> {
        let parts = &self.parts;
        parts.cancel.check()?;
        valid_identity(&parts.identity)?;
        let resolved = parts.resolved()?;
        let context = PrepareContext {
            model: resolved.selected.model.clone(),
            system: resolved.selected.system.clone(),
        };
        let prepared = resolved.shape.prepare(request, &context)?;
        let sha = request_digest(&prepared.body)?;
        if cache {
            let key = CacheKey {
                request_sha256: &sha,
                model_requested: &resolved.selected.model,
                provider: resolved.selected.provider.as_str(),
            };
            if let Some(hit) = parts.session.lookup_cached(key, &parts.cancel)? {
                let stored = (hit.row.session_id, hit.row.result_json);
                return Ok((sha, Answered::Cached(Box::new(stored)), 0));
            }
        }
        let sent = parts.send(&prepared)?;
        let attempts = sent.attempts;
        let decoded = resolved
            .shape
            .decode(&sent.reply)
            .and_then(|decoded| schema(request, &decoded.value).map(|()| decoded))
            .map_err(|mut failure| {
                let Error::Failure {
                    attempts: recorded, ..
                } = &mut failure;
                *recorded = Some(attempts);
                failure
            })?;
        Ok((sha, Answered::Fresh(decoded), attempts))
    }
}

#[cfg(test)]
mod tests;
