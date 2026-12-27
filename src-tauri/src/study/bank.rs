use super::{Item, StudyError};
use std::collections::HashSet;

macro_rules! question {
    ($id:literal) => {
        include_str!(concat!("../../../assets/question_banks/", $id, ".json"))
    };
}

pub(super) const BANK: &str = question!("sql-stock");
const QUESTIONS: [&str; 50] = [
    BANK,
    question!("sql-null"),
    question!("sql-left-join"),
    question!("sql-having"),
    question!("transaction-rollback"),
    question!("http-conditional"),
    question!("tcp-stream"),
    question!("cache-race"),
    question!("binary-search"),
    question!("boundary-tests"),
    question!("sql-null-exclusion"),
    question!("sql-foreign-key"),
    question!("sql-window-order"),
    question!("sql-union-distinct"),
    question!("db-normalization"),
    question!("http-see-other"),
    question!("dns-time-to-live"),
    question!("ipv4-route"),
    question!("network-throughput"),
    question!("http-cache-control"),
    question!("graph-bfs"),
    question!("postfix-stack"),
    question!("merge-stability"),
    question!("ring-buffer"),
    question!("prefix-sum"),
    question!("shortest-route"),
    question!("os-lost-update"),
    question!("os-page-lru"),
    question!("bits-mask"),
    question!("twos-complement"),
    question!("round-robin"),
    question!("image-stride"),
    question!("test-short-circuit"),
    question!("exception-cleanup"),
    question!("clock-injection"),
    question!("decision-table"),
    question!("regression-scope"),
    question!("access-batch"),
    question!("approval-separation"),
    question!("log-correlation"),
    question!("access-recheck"),
    question!("recovery-drill"),
    question!("input-enum"),
    question!("event-redelivery"),
    question!("availability-chain"),
    question!("replica-quorum"),
    question!("plan-critical-path"),
    question!("evm-variance"),
    question!("incident-matrix"),
    question!("change-trace"),
];

const CATEGORIES: [&str; 8] = [
    "数据库与 SQL",
    "网络与 HTTP",
    "算法与数据结构",
    "操作系统与计算机基础",
    "软件工程与测试",
    "信息安全基础",
    "系统架构与分布式基础",
    "项目管理与 IT 实务",
];

pub(super) fn load() -> Result<Vec<Item>, StudyError> {
    parse_bank(&QUESTIONS)
}

fn parse_bank(input: &[&str]) -> Result<Vec<Item>, StudyError> {
    if input.is_empty() {
        return Err(StudyError::InvalidQuestion);
    }
    let items = input
        .iter()
        .map(|text| Item::parse(text))
        .collect::<Result<Vec<_>, _>>()?;
    let mut ids = HashSet::new();
    let mut numbers = HashSet::new();
    if items
        .iter()
        .any(|item| !ids.insert(&item.question.id) || !numbers.insert(&item.source.number))
    {
        return Err(StudyError::InvalidQuestion);
    }
    Ok(items)
}

impl Item {
    pub(super) fn parse(json: &str) -> Result<Self, StudyError> {
        let mut item: Item = serde_json::from_str(json).map_err(|_| StudyError::InvalidQuestion)?;
        let q = &mut item.question;
        let e = &item.explanation;
        let source = &item.source;
        let mut option_ids = HashSet::new();
        let mut option_texts = HashSet::new();
        let mut rows = HashSet::new();
        let mut terms = HashSet::new();
        let mut term_ids = HashSet::new();
        let required = [
            &q.id,
            &q.title,
            &q.prompt,
            &q.hint_zh,
            &item.exam_code,
            &item.exam_version,
            &item.section,
            &source.author,
            &source.number,
            &source.permission,
            &e.explanation_ja,
            &e.explanation_zh,
            &e.misconception_zh,
            &e.review_prompt_ja,
            &e.reference_ja,
            &e.reference_zh,
        ];
        if required.iter().any(|text| text.trim().is_empty())
            || !CATEGORIES.contains(&q.category.as_str())
            || !(1..=3).contains(&q.difficulty)
            || q.term_ids.is_empty()
            || q.term_ids
                .iter()
                .any(|id| id.trim().is_empty() || !term_ids.insert(id))
            || item.revision == 0
            || item.question_type != "single_choice"
            || item
                .knowledge_points
                .iter()
                .any(|point| point.trim().is_empty())
            || source.kind != "original"
            || source.adapted
            || source.year == 0
            || q.options.len() != 4
            || q.options.iter().any(|o| {
                o.id.trim().is_empty()
                    || o.text.trim().is_empty()
                    || !option_ids.insert(&o.id)
                    || !option_texts.insert(o.text.trim())
            })
            || !option_ids.contains(&item.correct_option_ids[0])
            || q.rows
                .iter()
                .any(|row| row.id.trim().is_empty() || !rows.insert(&row.id))
            || e.terms.is_empty()
            || e.terms.iter().any(|t| {
                t.ja.trim().is_empty()
                    || t.sql.trim().is_empty()
                    || t.zh.trim().is_empty()
                    || !terms.insert(&t.ja)
            })
        {
            return Err(StudyError::InvalidQuestion);
        }
        q.knowledge = item
            .knowledge_points
            .first()
            .ok_or(StudyError::InvalidQuestion)?
            .clone();
        q.source = format!("{} 原创 · {}", source.author, source.number);
        Ok(item)
    }
}

#[cfg(test)]
mod algorithms;
#[cfg(test)]
mod decisions;
#[cfg(test)]
mod integrity;
#[cfg(test)]
mod management;
#[cfg(test)]
mod queries;
#[cfg(test)]
mod systems;
#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use serde_json::{json, Value};

    pub(super) fn question(id: &str) -> Item {
        load()
            .unwrap()
            .into_iter()
            .find(|item| item.question.id == id)
            .unwrap()
    }

    pub(super) fn assert_only(item: &Item, expected: impl Fn(&str) -> bool) {
        let valid = item
            .question
            .options
            .iter()
            .filter(|o| expected(&o.text))
            .map(|o| o.id.clone())
            .collect::<Vec<_>>();
        assert_eq!(valid, item.correct_option_ids);
    }

    #[test]
    fn sqlite_distinguishes_null_from_empty_text_and_unknown() {
        let item = question("sql.null.predicate");
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE loans(id INTEGER PRIMARY KEY, returned_at TEXT);
             INSERT INTO loans VALUES (1, NULL), (2, '2026-05-21'), (3, NULL);",
        )
        .unwrap();
        assert_only(&item, |predicate| {
            let sql = item.question.sql.replace("/* ? */", predicate);
            let ids = conn
                .prepare(&sql)
                .unwrap()
                .query_map([], |r| r.get::<_, i32>(0))
                .unwrap()
                .collect::<rusqlite::Result<HashSet<_>>>()
                .unwrap();
            ids == HashSet::from([1, 3])
        });
    }

    #[test]
    fn left_join_counts_non_nulls_and_retains_both_unmatched_customers() {
        let item = question("sql.join.paid-count");
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE customers(id INTEGER PRIMARY KEY);
             CREATE TABLE orders(id INTEGER PRIMARY KEY, customer_id INTEGER, paid INTEGER);
             INSERT INTO customers VALUES (1), (2), (3);
             INSERT INTO orders VALUES (10, 1, 1), (11, 1, 1), (12, 2, 0);",
        )
        .unwrap();
        let counts = |sql: &str| {
            conn.prepare(sql)
                .unwrap()
                .query_map([], |row| row.get::<_, i32>(1))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap()
        };
        let actual = counts(&item.question.sql);
        assert_eq!(actual, vec![2, 0, 0]);
        assert_eq!(
            counts(&item.question.sql.replace("COUNT(o.id)", "COUNT(*)")),
            vec![2, 1, 1]
        );
        assert_eq!(
            counts(&item.question.sql.replace("AND o.paid", "WHERE o.paid")),
            vec![2]
        );
        let key = actual
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("、");
        assert_only(&item, |text| text == key);
    }

    #[test]
    fn having_sums_returns_and_includes_the_exact_threshold() {
        let item = question("sql.having.net-quantity");
        let conn = Connection::open_in_memory().unwrap();
        let mut query = conn.prepare(&item.question.sql).unwrap();
        let shops = query
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(shops, ["A"]);
        assert_only(&item, |text| text == format!("{} のみ", shops[0]));
    }

    #[test]
    fn sqlite_rollback_to_savepoint_keeps_the_first_update() {
        let item = question("db.savepoint.stock");
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE stock(qty INTEGER); INSERT INTO stock VALUES(7);")
            .unwrap();
        conn.execute_batch(&item.question.sql).unwrap();
        assert!(conn.is_autocommit());
        let qty: i32 = conn
            .query_row("SELECT qty FROM stock", [], |row| row.get(0))
            .unwrap();
        assert_eq!(qty, 5);
        assert_only(&item, |text| text == qty.to_string());
    }

    #[test]
    fn binary_search_bound_is_attained_with_an_extra_comparison() {
        let item = question("algorithm.binary.lower-bound");
        for k in 1..=12 {
            let n = 1 << k;
            let values = (1..=n).collect::<Vec<_>>();
            let comparisons = (0..=n + 1).map(|x| {
                let (mut lo, mut hi, mut count) = (0, n, 0);
                while lo < hi {
                    let m = (lo + hi) / 2;
                    count += 1;
                    if values[m] < x {
                        lo = m + 1;
                    } else {
                        hi = m;
                    }
                }
                assert_eq!(lo, x.saturating_sub(1).min(n));
                count
            });
            assert_eq!(comparisons.max(), Some(k + 1));
        }
        assert_only(&item, |text| text == "k + 1 回、Θ(log n)");
    }

    #[test]
    fn tcp_framing_handles_every_partition_of_the_two_commands() {
        let item = question("network.tcp.framing");
        let commands = item
            .question
            .sql
            .lines()
            .map(|line| {
                line.strip_prefix("send(\"")
                    .unwrap()
                    .strip_suffix("\")")
                    .unwrap()
                    .as_bytes()
            })
            .collect::<Vec<_>>();
        assert_eq!(commands, [b"PING", b"PONG"]);
        let stream = commands.concat();
        // 七个字节间隙都可成为 recv 边界，枚举全部 128 种拆分和合并。
        for cuts in 0..128 {
            let mut buffer = Vec::new();
            let mut frames = Vec::new();
            let mut start = 0;
            for end in 1..=stream.len() {
                if end == stream.len() || cuts & (1 << (end - 1)) != 0 {
                    buffer.extend_from_slice(&stream[start..end]);
                    while buffer.len() >= 4 {
                        frames.push(buffer.drain(..4).collect::<Vec<_>>());
                    }
                    start = end;
                }
            }
            assert_eq!(frames, commands);
            assert!(buffer.is_empty());
        }
        assert_only(&item, |text| {
            text == "受信したデータを蓄え、4バイトずつ取り出す"
        });
    }

    #[test]
    fn only_one_test_pair_kills_both_mutants() {
        let item = question("test.boundary.mutants");
        let spec = |n: &i32| (1..=99).contains(n);
        assert_only(&item, |text| {
            let tests = text
                .split(" と ")
                .map(|s| s.parse::<i32>().unwrap())
                .collect::<Vec<_>>();
            tests.iter().any(|n| spec(n) != (2..=99).contains(n))
                && tests.iter().any(|n| spec(n) != (1..=100).contains(n))
        });
    }

    #[test]
    fn cache_repopulation_after_invalidation_returns_old_price() {
        let item = question("cache.aside.stale-write");
        let mut db = 800;
        let mut cache = None;
        let read = cache.unwrap_or(db);
        db = 900;
        cache.take();
        cache = Some(read);
        let result = cache.unwrap_or(db);
        assert_eq!((db, result), (900, 800));
        assert_only(&item, |text| {
            text == format!("DB は {db} 円、参照結果は {result} 円")
        });
    }

    #[test]
    fn bank_preserves_original_ten_and_contains_fifty_complete_items() {
        let bank = load().unwrap();
        assert_eq!(bank.len(), 50);
        let mut answers = [0; 4];
        let mut categories = [0; 8];
        for (index, item) in bank.into_iter().enumerate() {
            let q = &item.question;
            assert!(q.source.starts_with("EvaMate 原创 · "));
            assert!(!q.knowledge.is_empty());
            if index < 10 {
                assert_eq!(
                    item.explanation.review_prompt_ja,
                    "コードレビューでどう説明しますか。"
                );
                assert_eq!(item.exam_code, "EVAMATE");
            } else {
                assert_eq!(item.exam_code, "FE");
                assert_eq!(item.exam_version, "2026");
                assert_eq!(item.section, "A");
            }
            categories[CATEGORIES
                .iter()
                .position(|&name| name == q.category)
                .unwrap()] += 1;
            assert_eq!(q.options.len(), 4);
            let matching = q
                .options
                .iter()
                .position(|o| o.id == item.correct_option_ids[0])
                .unwrap();
            answers[matching] += 1;
            assert!(
                q.sql.lines().all(|line| line
                    .chars()
                    .map(|c| if c.is_ascii() { 1 } else { 2 })
                    .sum::<usize>()
                    <= 45),
                "{}",
                q.id
            );
        }
        assert!(answers.iter().all(|&count| (10..=15).contains(&count)));
        assert_eq!(categories, [10, 7, 7, 6, 6, 6, 4, 4]);
    }

    #[test]
    fn rejects_duplicate_questions_incomplete_metadata_and_ambiguous_choices() {
        assert!(parse_bank(&[]).is_err());
        assert!(parse_bank(&[BANK, BANK]).is_err());
        let mut other: Value = serde_json::from_str(BANK).unwrap();
        other["id"] = json!("another");
        assert!(parse_bank(&[BANK, &other.to_string()]).is_err());
        for (pointer, invalid) in [
            ("/title", json!("  ")),
            ("/section", json!("")),
            ("/knowledgePoints", json!([])),
            ("/terms/0/ja", json!("")),
            ("/revision", json!(0)),
            ("/source/adapted", json!(true)),
            ("/options/2/text", json!("103、104")),
            ("/rows/1/id", json!("101")),
            ("/referenceJa", json!("")),
            ("/referenceZh", json!("  ")),
            ("/termIds", json!([])),
            ("/termIds", json!(["abc", "abc"])),
            ("/difficulty", json!(4)),
            ("/category", json!("未知分类")),
            ("/misconceptionZh", json!("")),
            ("/correctOptionIds", json!([])),
        ] {
            let mut item: Value = serde_json::from_str(BANK).unwrap();
            *item.pointer_mut(pointer).unwrap() = invalid;
            assert!(Item::parse(&item.to_string()).is_err(), "{pointer}");
        }
        let mut item: Value = serde_json::from_str(BANK).unwrap();
        item["options"].as_array_mut().unwrap().pop();
        assert!(Item::parse(&item.to_string()).is_err());
    }
}
