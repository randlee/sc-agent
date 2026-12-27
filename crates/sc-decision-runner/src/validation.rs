use sc_agent_schema::Answer;
use sc_agent_types::{Error, answer_schema, contextual, error};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Validate every answer against its question and the decision probability rules.
///
/// # Errors
/// Returns a typed error if the request questions or reply answers are invalid.
pub fn schema(request: &Value, response: &Value) -> Result<(), Error> {
    let questions = request
        .get("questions")
        .and_then(Value::as_object)
        .ok_or_else(|| error("decision.request_parse", "questions must be an object"))?;
    let answers = response
        .get("answers")
        .and_then(Value::as_object)
        .ok_or_else(|| error("decision.schema_mismatch", "answers must be an object"))?;
    if questions.len() != answers.len() {
        return Err(error(
            "decision.schema_mismatch",
            "answer ids do not match question ids",
        ));
    }
    for (id, question) in questions {
        let answer = answers
            .get(id)
            .ok_or_else(|| error("decision.schema_mismatch", format!("missing answer {id}")))?;
        let typed =
            decode_answer(answer).map_err(|e| contextual(e, format!("answer {id}"), None))?;
        check_probability_rules(id, &typed)?;
        check_answer_shape(id, question, &typed)?;
        if matches!(typed, Answer::Box { .. }) {
            for field in ["box", "confidence"] {
                if answer.get(field).is_none() {
                    return Err(error(
                        "decision.schema_mismatch",
                        format!("{id}.{field}: required field is missing"),
                    ));
                }
            }
        }
    }
    Ok(())
}
/// Check hand-written answers (a fixture) by the same rules as a provider reply, and type them.
///
/// An answer with no `type` takes its question's; a question with no `type` is a choice.
///
/// # Errors
/// Returns a typed error if the questions or the answers are invalid.
pub fn check_answers(
    questions: &Value,
    answers: &Value,
) -> Result<BTreeMap<String, Answer>, Error> {
    let (mut questions, mut answers) = (questions.clone(), answers.clone());
    if let Some(questions) = questions.as_object_mut() {
        for (id, question) in questions {
            let Some(question) = question.as_object_mut() else {
                continue;
            };
            let kind = question.entry("type").or_insert_with(|| "choice".into());
            if let Some(answer) = answers.get_mut(id).and_then(Value::as_object_mut) {
                answer.entry("type").or_insert_with(|| kind.clone());
            }
        }
    }
    let response = json!({"answers": answers});
    schema(&json!({"questions": questions}), &response)?;
    response
        .get("answers")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(id, answer)| Ok((id.clone(), decode_answer(answer)?)))
        .collect()
}
fn check_answer_shape(id: &str, question: &Value, answer: &Answer) -> Result<(), Error> {
    let mismatch = |detail: &str| Err(error("decision.schema_mismatch", format!("{id}{detail}")));
    let kind = question.get("type").and_then(Value::as_str).unwrap_or("");
    let names = answer_schema(question)
        .pointer("/properties/probabilities/required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    match (kind, answer) {
        (
            "choice",
            Answer::Choice {
                choice,
                probabilities,
                ..
            },
        ) => {
            if !names.iter().any(|name| name == choice) {
                return mismatch(".choice: value is outside requested choices");
            }
            if names.len() != probabilities.len()
                || names.iter().any(|name| !probabilities.contains_key(name))
            {
                return mismatch(".probabilities: names must match the requested criteria");
            }
        }
        (
            "score",
            Answer::Score {
                probabilities,
                legend,
                ..
            },
        ) => {
            if names.len() != probabilities.len()
                || names.len() != legend.len()
                || names
                    .iter()
                    .any(|name| !probabilities.contains_key(name) || !legend.contains_key(name))
            {
                return mismatch(
                    ": probability and legend names must match the requested criteria",
                );
            }
        }
        ("noul", Answer::Noul { .. }) | ("box", Answer::Box { .. }) => {}
        _ => return mismatch(".type: value does not match the requested question type"),
    }
    Ok(())
}

/// Decode one answer value into the typed answer (tagged by `type`).
pub fn decode_answer(value: &Value) -> Result<Answer, Error> {
    serde_json::from_value(value.clone())
        .map_err(|e| error("decision.schema_mismatch", format!("invalid answer: {e}")))
}
// T3: probability rules, the same as the consumer fixture validator.
fn probability_ok(value: f64) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}
fn probabilities_ok(values: &BTreeMap<String, f64>) -> bool {
    values.values().all(|value| probability_ok(*value))
}
fn check_probability_rules(id: &str, answer: &Answer) -> Result<(), Error> {
    let bad = |what: &str| Err(error("decision.schema_mismatch", format!("{id}: {what}")));
    match answer {
        Answer::Noul { noul } if !probability_ok(*noul) => bad("noul must be within 0 to 1"),
        Answer::Choice {
            confidence,
            probabilities,
            ..
        } => {
            if !probability_ok(*confidence) {
                return bad("confidence must be within 0 to 1");
            }
            if !probabilities_ok(probabilities) {
                return bad("each probability must be within 0 to 1");
            }
            let sum: f64 = probabilities.values().sum();
            if (sum - 1.0).abs() > 0.01 * probabilities.len().max(1) as f64 {
                return bad("probabilities must sum to 1");
            }
            Ok(())
        }
        Answer::Score {
            confidence,
            probabilities,
            ..
        } => {
            if !probability_ok(*confidence) {
                return bad("confidence must be within 0 to 1");
            }
            if !probabilities_ok(probabilities) {
                return bad("each probability must be within 0 to 1");
            }
            Ok(())
        }
        Answer::Box {
            confidence: Some(confidence),
            ..
        } if !probability_ok(*confidence) => bad("confidence must be within 0 to 1"),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_schema_mismatch<T>(result: Result<T, Error>) {
        assert!(matches!(
            result,
            Err(Error::Failure {
                id: "decision.schema_mismatch",
                ..
            })
        ));
    }

    #[test]
    fn schema_accepts_matching_and_rejects_bad_answers() {
        let request = json!({"questions":{"q":{"type":"choice","criteria":{"a":"x","b":"y"}}}});
        let good = json!({"answers":{"q":{"type":"choice","choice":"a","confidence":0.9,"probabilities":{"a":0.9,"b":0.1}}}});
        assert!(schema(&request, &good).is_ok());
        let bad = json!({"answers":{"q":{"type":"choice","choice":"z","confidence":0.9,"probabilities":{"a":0.9,"b":0.1}}}});
        assert_schema_mismatch(schema(&request, &bad));
    }

    #[test]
    fn answer_schema_names_are_the_names_accepted_for_each_question_type() {
        let cases = [
            (
                json!({"type":"choice","criteria":{"a":"x","b":"y"}}),
                json!({"type":"choice","choice":"a","confidence":0.9,"probabilities":{"a":0.9,"b":0.1}}),
                vec!["a", "b"],
            ),
            (
                json!({"type":"score","criteria":["low","high"]}),
                json!({"type":"score","score":1,"confidence":0.5,"legend":{"0":"low","1":"high"},"probabilities":{"0":0.5,"1":0.5}}),
                vec!["0", "1"],
            ),
            (
                json!({"type":"noul"}),
                json!({"type":"noul","noul":0.5}),
                vec![],
            ),
            (
                json!({"type":"box"}),
                json!({"type":"box","box":{"top":1,"bottom":2,"left":3,"right":4},"confidence":null}),
                vec![],
            ),
        ];
        for (question, answer, expected) in cases {
            let names = answer_schema(&question)
                .pointer("/properties/probabilities/required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>();
            assert_eq!(names, expected);
            assert!(rule_check(question, answer).is_ok());
        }
    }

    #[test]
    fn answer_schema_refusals_preserve_the_full_message() {
        let cases = [
            (
                json!({"type":"choice","criteria":{"a":"x","b":"y"}}),
                json!({"type":"choice","choice":"a","confidence":1.0,"probabilities":{"a":1.0}}),
                "q.probabilities: names must match the requested criteria",
            ),
            (
                json!({"type":"choice","criteria":{"a":"x","b":"y"}}),
                json!({"type":"choice","choice":"a","confidence":0.5,"probabilities":{"a":0.5,"b":0.5,"c":0.0}}),
                "q.probabilities: names must match the requested criteria",
            ),
            (
                json!({"type":"score","criteria":["low","high"]}),
                json!({"type":"score","score":1,"confidence":0.5,"legend":{"0":"low","1":"high"},"probabilities":{"0":1.0}}),
                "q: probability and legend names must match the requested criteria",
            ),
            (
                json!({"type":"score","criteria":["low","high"]}),
                json!({"type":"score","score":1,"confidence":0.5,"legend":{"0":"low"},"probabilities":{"0":0.5,"1":0.5}}),
                "q: probability and legend names must match the requested criteria",
            ),
            (
                json!({"type":"choice"}),
                json!({"type":"choice","choice":"a","confidence":1.0,"probabilities":{"a":1.0}}),
                "q.choice: value is outside requested choices",
            ),
            (
                json!({"type":"score"}),
                json!({"type":"score","score":1,"confidence":0.5,"legend":{"0":"only"},"probabilities":{"0":1.0}}),
                "q: probability and legend names must match the requested criteria",
            ),
        ];
        for (question, answer, expected) in cases {
            let result = rule_check(question.clone(), answer);
            assert!(
                matches!(result, Err(Error::Failure { message, .. }) if message == expected),
                "unexpected result for question {question}"
            );
        }
    }

    #[test]
    fn answer_shape_preserves_required_nullable_fields_and_rejects_unknown_fields() {
        let box_question = json!({"type":"box"});
        for invalid in [
            json!({"type":"box","confidence":null}),
            json!({"type":"box","box":null}),
            json!({"type":"box","box":null,"confidence":null,"extra":1}),
            json!({"type":"box","box":{"top":1,"bottom":2,"left":3,"right":4,"extra":1},"confidence":null}),
            json!({"type":"noul","noul":0.5}),
        ] {
            assert_schema_mismatch(rule_check(box_question.clone(), invalid));
        }
    }

    #[test]
    fn decode_answer_reads_each_kind() {
        let choice = decode_answer(
            &json!({"type":"choice","choice":"a","confidence":0.5,"probabilities":{"a":1.0}}),
        );
        assert!(matches!(choice, Ok(Answer::Choice { .. })));
        let score = decode_answer(
            &json!({"type":"score","score":3,"confidence":0.5,"legend":{"0":"x"},"probabilities":{"0":1.0}}),
        );
        assert!(matches!(score, Ok(Answer::Score { .. })));
        let noul = decode_answer(&json!({"type":"noul","noul":0.25}));
        assert!(matches!(noul, Ok(Answer::Noul { .. })));
        let bounds = decode_answer(
            &json!({"type":"box","box":{"top":1,"bottom":2,"left":3,"right":4},"confidence":null}),
        );
        assert!(matches!(
            bounds,
            Ok(Answer::Box {
                r#box: Some(_),
                confidence: None
            })
        ));
    }

    #[test]
    fn decode_answer_allows_a_null_box_and_rejects_bad_tags() {
        let null_box = decode_answer(&json!({"type":"box","box":null,"confidence":null}));
        assert!(matches!(null_box, Ok(Answer::Box { r#box: None, .. })));
        assert!(matches!(
            decode_answer(&json!({"type":"box","box":null})),
            Ok(Answer::Box {
                r#box: None,
                confidence: None
            })
        ));
        for bad in [
            json!({"noul":0.5}),
            json!({"type":"mystery","noul":0.5}),
            json!(3),
        ] {
            assert_schema_mismatch(decode_answer(&bad));
        }
    }

    #[test]
    fn check_answers_defaults_the_missing_types_and_keeps_the_reply_rules() {
        let questions = json!({"c":{"criteria":{"a":"x","b":"y"}},"n":{"type":"noul"}});
        let answers = json!({
            "c":{"choice":"a","confidence":0.9,"probabilities":{"a":0.9,"b":0.1}},
            "n":{"noul":0.5},
        });
        let typed = check_answers(&questions, &answers);
        assert!(matches!(
            typed.as_ref().map(|typed| (&typed["c"], &typed["n"])),
            Ok((Answer::Choice { .. }, Answer::Noul { .. }))
        ));
        for bad in [
            json!({"n":{"noul":0.5}}),
            json!({"c":answers["c"],"n":{"type":"box","box":null,"confidence":null}}),
            json!({"c":answers["c"],"n":{"noul":1.5}}),
            json!({"c":answers["c"],"n":3}),
            json!([]),
        ] {
            assert_schema_mismatch(check_answers(&questions, &bad));
        }
    }

    fn rule_check(question: Value, answer: Value) -> Result<(), Error> {
        schema(
            &json!({"questions":{"q":question}}),
            &json!({"answers":{"q":answer}}),
        )
    }
    fn choice_question() -> Value {
        json!({"type":"choice","criteria":{"a":"x","b":"y"}})
    }
    fn choice(confidence: f64, a: f64, b: f64) -> Value {
        json!({"type":"choice","choice":"a","confidence":confidence,"probabilities":{"a":a,"b":b}})
    }

    #[test]
    fn probability_rules_choice_boundaries() {
        assert!(rule_check(choice_question(), choice(0.0, 1.0, 0.0)).is_ok());
        assert!(rule_check(choice_question(), choice(1.0, 0.0, 1.0)).is_ok());
        assert!(rule_check(choice_question(), choice(0.5, 0.6, 0.41)).is_ok());
        assert!(rule_check(choice_question(), choice(-0.01, 0.5, 0.5)).is_err());
        assert!(rule_check(choice_question(), choice(1.01, 0.5, 0.5)).is_err());
        assert!(rule_check(choice_question(), choice(0.5, 1.5, -0.5)).is_err());
        assert!(rule_check(choice_question(), choice(0.5, 0.6, 0.45)).is_err());
        assert!(rule_check(choice_question(), choice(0.5, 0.4, 0.4)).is_err());
    }

    #[test]
    fn probability_rules_score_noul_and_box() {
        let question = json!({"type":"score","criteria":["x","y"]});
        let score = |confidence: f64, p0: f64| json!({"type":"score","score":2,"confidence":confidence,"legend":{"0":"l","1":"m"},"probabilities":{"0":p0,"1":0.5}});
        assert!(rule_check(question.clone(), score(0.0, 0.0)).is_ok());
        assert!(rule_check(question.clone(), score(1.0, 1.0)).is_ok());
        assert!(rule_check(question.clone(), score(1.01, 0.5)).is_err());
        assert!(rule_check(question.clone(), score(0.5, -0.01)).is_err());
        assert!(rule_check(question, score(0.5, 1.01)).is_err());
        let noul = json!({"type":"noul"});
        assert!(rule_check(noul.clone(), json!({"type":"noul","noul":0.0})).is_ok());
        assert!(rule_check(noul.clone(), json!({"type":"noul","noul":1.0})).is_ok());
        assert!(rule_check(noul.clone(), json!({"type":"noul","noul":1.01})).is_err());
        assert!(rule_check(noul, json!({"type":"noul","noul":-0.01})).is_err());
        let bounds = json!({"type":"box"});
        let sides = json!({"top":1,"bottom":2,"left":3,"right":4});
        for confidence in [json!(0.0), json!(1.0), json!(null)] {
            assert!(
                rule_check(
                    bounds.clone(),
                    json!({"type":"box","box":sides,"confidence":confidence})
                )
                .is_ok()
            );
        }
        assert!(
            rule_check(
                bounds.clone(),
                json!({"type":"box","box":null,"confidence":null})
            )
            .is_ok()
        );
        assert!(rule_check(bounds, json!({"type":"box","box":sides,"confidence":1.01})).is_err());
    }
}
