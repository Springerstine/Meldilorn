// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Read a fixed question file and score each question with the candle path.

use std::path::Path;

use serde::Serialize;

use crate::candle_run::{check_local_dir, infer_question, CONFIDENCE_MEASURE};
use crate::revision::{PIN_FULL, WEIGHT_SHA256};
use crate::sequence::{render_options, QKind, Question};

#[derive(Debug, Clone)]
pub struct QuestionItem {
    pub id: String,
    pub state: String,
    pub questions: Vec<(String, Question)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScoredAnswer {
    pub item_id: String,
    pub question_id: String,
    pub kind: String,
    pub keys: Vec<String>,
    pub option_texts: Vec<String>,
    pub probabilities: Vec<f32>,
    pub noul: Option<f32>,
    pub choice_index: Option<usize>,
    pub confidence_measure: &'static str,
    pub confidence: f32,
    pub act_probability: f32,
    pub input_tokens: usize,
    pub elapsed_ms: u128,
    pub vm_hwm_kib: Option<u64>,
}

pub fn load_question_file(text: &str) -> Result<Vec<QuestionItem>, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|err| format!("question file: {err}"))?;
    let revision = value
        .get("revision")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if revision != PIN_FULL {
        return Err(format!("question file revision is not {PIN_FULL}"));
    }
    let weight = value
        .get("weight_sha256")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if weight != WEIGHT_SHA256 {
        return Err(format!(
            "question file weight sha256 is not {WEIGHT_SHA256}"
        ));
    }
    let items = value
        .get("items")
        .and_then(serde_json::Value::as_array)
        .ok_or("question file has no items")?;
    if items.is_empty() {
        return Err("question file has no items".to_string());
    }
    let mut out = Vec::with_capacity(items.len());
    let mut seen = Vec::new();
    for item in items {
        let id = item
            .get("id")
            .and_then(serde_json::Value::as_str)
            .ok_or("question item has no id")?
            .to_string();
        if id.is_empty() || seen.iter().any(|seen_id| seen_id == &id) {
            return Err(format!("question item id {id}"));
        }
        seen.push(id.clone());
        let state = item
            .get("state")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("item {id} has no state"))?
            .to_string();
        let questions = item
            .get("questions")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| format!("item {id} has no questions"))?;
        if questions.is_empty() {
            return Err(format!("item {id} has no questions"));
        }
        let mut parsed = Vec::with_capacity(questions.len());
        for (qid, body) in questions {
            parsed.push((qid.clone(), parse_question(qid, body)?));
        }
        out.push(QuestionItem {
            id,
            state,
            questions: parsed,
        });
    }
    Ok(out)
}

pub fn score_question_file(dir: &Path, text: &str) -> Result<Vec<ScoredAnswer>, String> {
    let items = load_question_file(text)?;
    check_local_dir(dir)?;
    let mut scored = Vec::new();
    for item in items {
        for (qid, question) in item.questions {
            let answer = infer_question(dir, &item.state, &question)?;
            let keys = answer_keys(&question);
            let option_texts = render_options(&question);
            let choice_index = if question.kind == QKind::Choice {
                first_max_index(&answer.probabilities)
            } else {
                None
            };
            let noul = if question.kind == QKind::Noul {
                answer.noul
            } else {
                None
            };
            scored.push(ScoredAnswer {
                item_id: item.id.clone(),
                question_id: qid,
                kind: question.kind.as_str().to_string(),
                keys,
                option_texts,
                probabilities: answer.probabilities,
                noul,
                choice_index,
                confidence_measure: CONFIDENCE_MEASURE,
                confidence: answer.confidence,
                act_probability: answer.act_probability,
                input_tokens: answer.input_tokens,
                elapsed_ms: answer.elapsed_ms,
                vm_hwm_kib: answer.vm_hwm_kib,
            });
        }
    }
    Ok(scored)
}

fn answer_keys(question: &Question) -> Vec<String> {
    match question.kind {
        QKind::Choice => question
            .choice_labels
            .iter()
            .map(|(key, _)| key.clone())
            .collect(),
        QKind::Score => (0..question.score_levels.len())
            .map(|index| index.to_string())
            .collect(),
        QKind::Noul => vec!["false".to_string(), "true".to_string()],
    }
}

fn first_max_index(values: &[f32]) -> Option<usize> {
    let mut best_index = None;
    let mut best = f32::NEG_INFINITY;
    for (index, value) in values.iter().enumerate() {
        if *value > best {
            best = *value;
            best_index = Some(index);
        }
    }
    best_index
}

fn parse_question(id: &str, value: &serde_json::Value) -> Result<Question, String> {
    let kind = value
        .get("type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let instructions = value
        .get("instructions")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("question {id} has no instructions"))?
        .to_string();
    match kind {
        "choice" => {
            let criteria = value
                .get("criteria")
                .and_then(serde_json::Value::as_object)
                .ok_or_else(|| format!("question {id} choice criteria"))?;
            if criteria.is_empty() {
                return Err(format!("question {id} choice criteria"));
            }
            let mut labels = Vec::with_capacity(criteria.len());
            for (key, text) in criteria {
                let description = match text {
                    serde_json::Value::Null => None,
                    serde_json::Value::String(text) if text.is_empty() => None,
                    serde_json::Value::String(text) => Some(text.clone()),
                    _ => return Err(format!("question {id} choice text")),
                };
                labels.push((key.clone(), description));
            }
            Ok(Question {
                kind: QKind::Choice,
                instructions,
                choice_labels: labels,
                score_levels: Vec::new(),
                noul_false: None,
                noul_true: None,
            })
        }
        "score" => {
            let criteria = value
                .get("criteria")
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| format!("question {id} score criteria"))?;
            if criteria.is_empty() {
                return Err(format!("question {id} score criteria"));
            }
            let mut levels = Vec::with_capacity(criteria.len());
            for level in criteria {
                let text = level
                    .as_str()
                    .ok_or_else(|| format!("question {id} score text"))?;
                levels.push(text.to_string());
            }
            Ok(Question {
                kind: QKind::Score,
                instructions,
                choice_labels: Vec::new(),
                score_levels: levels,
                noul_false: None,
                noul_true: None,
            })
        }
        "noul" => {
            let mut noul_false = None;
            let mut noul_true = None;
            if let Some(criteria) = value.get("criteria") {
                if !criteria.is_null() {
                    let object = criteria
                        .as_object()
                        .ok_or_else(|| format!("question {id} noul criteria"))?;
                    for (key, text) in object {
                        let folded = key.to_ascii_lowercase();
                        if folded != "false" && folded != "true" {
                            return Err(format!("question {id} noul criteria key {key}"));
                        }
                        let text = text
                            .as_str()
                            .ok_or_else(|| format!("question {id} noul text"))?
                            .to_string();
                        if folded == "false" {
                            noul_false = Some(text);
                        } else {
                            noul_true = Some(text);
                        }
                    }
                }
            }
            Ok(Question {
                kind: QKind::Noul,
                instructions,
                choice_labels: Vec::new(),
                score_levels: Vec::new(),
                noul_false,
                noul_true,
            })
        }
        _ => Err(format!("question {id} type {kind}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequence::render_options;

    const SAMPLE: &str = r#"{
        "revision": "ad9acb9735027bc4eabc1dfb2a15d58bfec0c772",
        "weight_sha256": "891102d372688fc2a094dac56a384bc537b87c63f21f9f3dac0be2b7cbc8d86c",
        "items": [{
            "id": "sample",
            "state": "hello",
            "questions": {
                "team": {
                    "type": "choice",
                    "instructions": "Which team?",
                    "criteria": {"a": "one", "b": "two", "c": "three"}
                }
            }
        }]
    }"#;

    #[test]
    fn rejects_other_revision_in_the_question_file() {
        let text = SAMPLE.replace(PIN_FULL, "deadbeef");
        let err = load_question_file(&text).unwrap_err();
        assert!(err.contains(PIN_FULL));
    }

    #[test]
    fn rejects_unknown_question_type() {
        let text = SAMPLE.replace("choice", "free-text");
        let err = load_question_file(&text).unwrap_err();
        assert!(err.contains("type"));
    }

    #[test]
    fn three_choice_labels_stay_three_options() {
        let items = load_question_file(SAMPLE).unwrap();
        let question = &items[0].questions[0].1;
        assert_eq!(render_options(question).len(), 3);
        assert_eq!(
            answer_keys(question),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
    }

    #[test]
    fn locked_question_file_parses() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../s1b-laya-parity/questions.json");
        let text = std::fs::read_to_string(&path).unwrap();
        let items = load_question_file(&text).unwrap();
        let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, vec!["s1-demo", "readme-quickstart", "login-error"]);
        assert_eq!(items[0].state, "I was charged twice. Please refund me.");
        let department = items[1]
            .questions
            .iter()
            .find(|(name, _)| name == "department")
            .unwrap();
        let labels: Vec<&str> = department
            .1
            .choice_labels
            .iter()
            .map(|(key, _)| key.as_str())
            .collect();
        assert_eq!(labels, vec!["billing", "technical", "other"]);
        assert_eq!(
            items[0].questions[0].1.instructions,
            "Is this request about billing?"
        );
    }
}
