use super::{load, QUESTIONS};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

fn valid_text(value: &Value) -> bool {
    match value {
        Value::String(text) => !text.chars().any(|c| {
            (c.is_control() && c != '\n')
                || matches!(c, '\u{fffd}' | '\u{feff}' | '\u{200b}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        }),
        Value::Array(items) => items.iter().all(valid_text),
        Value::Object(map) => map.values().all(valid_text),
        _ => true,
    }
}

#[test]
fn metadata_and_unanswered_wire_hide_every_solution() {
    let mut titles = HashSet::new();
    let mut prompts = HashSet::new();
    let mut answers = HashSet::new();
    for (item, raw) in load().unwrap().into_iter().zip(QUESTIONS) {
        let full: Value = serde_json::from_str(raw).unwrap();
        let face = serde_json::to_value(&item.question).unwrap();
        let id = &item.question.id;
        assert!(valid_text(&full), "{id}");
        assert!(titles.insert(item.question.title.clone()), "{id}");
        assert!(prompts.insert(item.question.prompt.clone()), "{id}");
        assert!(answers.insert(item.explanation.reference_ja), "{id}");
        assert_eq!(item.source.author, "EvaMate");
        assert!(item.source.permission.contains("原创"));
        let refs = full["references"].as_array().unwrap();
        assert!(
            !refs.is_empty()
                && refs
                    .iter()
                    .all(|v| v.as_str().is_some_and(|s| !s.trim().is_empty())),
            "{id}"
        );
        // 题目对外字段用白名单，避免把新加的答案、解析或参考依据带进未作答快照。
        assert!(
            face.as_object().unwrap().keys().all(|field| matches!(
                field.as_str(),
                "id" | "title"
                    | "category"
                    | "difficulty"
                    | "termIds"
                    | "prompt"
                    | "rows"
                    | "sql"
                    | "options"
                    | "hintZh"
                    | "knowledge"
                    | "source"
            )),
            "{id}"
        );
        for option in face["options"].as_array().unwrap() {
            assert_eq!(option.as_object().unwrap().len(), 2, "{id}");
            assert!(
                option["id"].is_string() && option["text"].is_string(),
                "{id}"
            );
        }
        let text = face.to_string();
        assert!(
            !["正解は", "正确答案", "correctOption", "✅", "✔"]
                .iter()
                .any(|marker| text.contains(marker)),
            "{id}"
        );
    }
    assert!(!valid_text(&serde_json::json!({"title":["a\u{fffd}b"]})));
}

#[test]
fn all_kana_are_reviewed_and_referenced_in_readable_japanese() {
    let terms: Vec<Value> =
        serde_json::from_str(include_str!("../../../../assets/japanese/terms.json")).unwrap();
    let mut dictionary = HashMap::new();
    let mut headwords = HashSet::new();
    for term in &terms {
        assert!(valid_text(term));
        for key in [
            "id",
            "ja",
            "kana",
            "en",
            "zh",
            "definitionJa",
            "exampleJa",
            "exampleZh",
        ] {
            assert!(
                !term[key].as_str().unwrap().trim().is_empty(),
                "{key} {term}"
            );
        }
        let id = term["id"].as_str().unwrap();
        let ja = term["ja"].as_str().unwrap();
        let kana = term["kana"].as_str().unwrap();
        assert!(
            kana.chars().all(|c| matches!(c, 'ぁ'..='ん' | 'ー')),
            "{id}"
        );
        assert!(headwords.insert(ja), "{id}");
        assert!(dictionary.insert(id, ja).is_none(), "{id}");
    }
    assert!(dictionary.len() >= 100);
    let mut seen = HashSet::new();
    for item in load().unwrap() {
        let (q, e) = (item.question, item.explanation);
        let readable = [
            &q.title,
            &q.prompt,
            &e.explanation_ja,
            &e.review_prompt_ja,
            &e.reference_ja,
        ];
        // 每题至少一个词可在题干上点开，所有关联词都实际出现在日文正文，不要求给代码注音。
        assert!(
            q.term_ids
                .iter()
                .any(|id| q.prompt.contains(dictionary[id.as_str()])),
            "{}",
            q.id
        );
        for id in q.term_ids {
            assert!(
                readable.iter().any(|s| s.contains(dictionary[id.as_str()])),
                "{}: {id}",
                q.id
            );
            seen.insert(id);
        }
    }
    assert_eq!(seen.len(), dictionary.len());
}

#[test]
fn original_history_can_still_resolve_every_option_by_id() {
    let legacy = [
        ("sql.stock.boundary", "gte gt eq lte", "gt"),
        (
            "sql.null.predicate",
            "equal empty is-null not-null",
            "is-null",
        ),
        (
            "sql.join.paid-count",
            "paid-only all-orders count-star count-id",
            "count-id",
        ),
        ("sql.having.net-quantity", "a c ac none", "a"),
        ("db.savepoint.stock", "all first last none", "first"),
        (
            "http.conditional.not-modified",
            "ok no-content not-modified precondition",
            "not-modified",
        ),
        ("network.tcp.framing", "buffer one-call eight udp", "buffer"),
        (
            "cache.aside.stale-write",
            "fresh old inverted stale",
            "stale",
        ),
        (
            "algorithm.binary.lower-bound",
            "log log-plus-one linear-bound linear",
            "log-plus-one",
        ),
        (
            "test.boundary.mutants",
            "one-hundred valid invalid outer",
            "one-hundred",
        ),
    ];
    for (item, (id, options, key)) in load().unwrap().iter().zip(legacy) {
        assert_eq!(item.question.id, id);
        assert_eq!(item.revision, 1);
        assert_eq!(item.correct_option_ids, [key]);
        assert!(
            item.question
                .options
                .iter()
                .map(|o| o.id.as_str())
                .eq(options.split_ascii_whitespace()),
            "{id}"
        );
    }
}
