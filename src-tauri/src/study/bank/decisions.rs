use super::tests::{assert_only, question};
use chrono::{DateTime, TimeDelta};

#[test]
fn logs_disambiguate_simultaneous_requests_without_collecting_payloads() {
    let item = question("security.log.minimization");
    assert_only(&item, |s| {
        let fields = s.split('、').collect::<Vec<_>>();
        let links_services = fields.iter().any(|f| f.contains("申込みごとの一意の ID"));
        let safe = !fields.contains(&"入力本文");
        let diagnostics = fields.iter().any(|f| f.ends_with("時刻"))
            && fields.contains(&"サービス名")
            && fields.contains(&"エラーコード");
        links_services && safe && diagnostics
    });
}

#[test]
fn minimal_sets_cover_each_evaluated_bit_and_both_branches() {
    let item = question("test.coverage.short-circuit");
    let covers = |cases: u32| {
        let (mut left, mut right, mut branch) = ([false; 2], [false; 2], [false; 2]);
        for case in 0..4 {
            if cases & (1 << case) == 0 {
                continue;
            }
            let (a, b) = (case & 2 != 0, case & 1 != 0);
            left[a as usize] = true;
            if a {
                right[b as usize] = true;
            }
            branch[(a && b) as usize] = true;
        }
        left.into_iter()
            .chain(right)
            .chain(branch)
            .all(|observed| observed)
    };
    let minimal = (0..16)
        .filter(|&set| covers(set))
        .map(u32::count_ones)
        .min()
        .unwrap();
    assert_only(&item, |s| s == format!("{minimal} 件"));
}

#[test]
fn resource_leaks_only_after_a_successful_open_and_before_close() {
    let item = question("test.resource.release");
    let leaks = |failure: &str| {
        let mut acquired = false;
        for operation in ["open", "read", "close", "format"] {
            if operation == failure {
                break;
            }
            match operation {
                "open" => acquired = true,
                "close" => acquired = false,
                _ => {}
            }
        }
        acquired
    };
    assert!(!leaks("empty"));
    assert_only(&item, |s| {
        let failure = match s.strip_suffix(" で例外を発生させる") {
            Some(operation) => operation,
            None => {
                assert_eq!(s, "read で空の一覧を正常に返す");
                "empty"
            }
        };
        leaks(failure)
    });
}

#[test]
fn independent_clock_inputs_check_the_actual_expiry_edge() {
    let item = question("test.clock.dependency");
    // 以相同偏移的本地午夜作为截止时刻。每个时钟单独注入，系统时间无需改变。
    for cutoff in ["2027-01-01T00:00:00+09:00", "2024-02-29T00:00:00+09:00"] {
        let deadline = DateTime::parse_from_rfc3339(cutoff).unwrap();
        let active = |now: &dyn Fn() -> _| now() < deadline;
        for offset in [-1, 0, 1] {
            let clock = || deadline + TimeDelta::milliseconds(offset);
            assert_eq!(active(&clock), offset < 0);
        }
    }
    assert_only(&item, |s| {
        s == "判定処理に時刻の取得元を渡し、テストでは返す時刻を指定する"
    });
}

#[test]
fn decision_table_has_no_overlap_but_leaves_one_case_uncovered() {
    let item = question("test.rules.missing-case");
    let rows: Vec<Vec<_>> = item
        .question
        .sql
        .lines()
        .skip(1)
        .map(|l| l.split_whitespace().skip(1).take(3).collect())
        .collect();
    assert_eq!(rows.len(), 5);
    let mut gaps = Vec::new();
    for case in 0..8 {
        let values = [case & 4 != 0, case & 2 != 0, case & 1 != 0];
        let hits = rows
            .iter()
            .filter(|row| {
                row.iter().zip(values).all(|(&rule, value)| match rule {
                    "－" => true,
                    "はい" => value,
                    "いいえ" => !value,
                    _ => panic!("未知条件 {rule}"),
                })
            })
            .count();
        assert!(hits <= 1);
        if hits == 0 {
            gaps.push(values);
        }
    }
    assert_eq!(gaps, [[false, false, true]]);
    assert_only(&item, |s| s == "非会員・4,900 円・離島宛て");
}

#[test]
fn rounding_regression_on_untouched_refunds_is_visible_at_half() {
    let item = question("test.regression.callers");
    let inputs = [1049, 1050, 1051];
    let round = inputs.map(|v| (v + 50) / 100);
    let truncate = inputs.map(|v| v / 100);
    assert_eq!(round, [10, 11, 11]);
    assert_eq!(truncate, [10, 10, 10]);
    assert_only(&item, |s| {
        s == "返金画面でも、端数が 0.5 円の前後で仕様どおりの金額になるか調べる"
    });
}

#[test]
fn requested_batch_permissions_equal_the_required_set() {
    let item = question("security.batch.privileges");
    let required = ["V に SELECT", "S に INSERT"];
    assert_only(&item, |s| s.split('、').eq(required));
}

#[test]
fn delegated_registration_compares_real_actors_within_one_case() {
    let item = question("security.duty.approval");
    // 代理登记时，委托人和实际登记人不同。把四种策略分别带入例子。
    let cases = [
        ("S", "S", "S", false),
        ("S", "R", "R", false),
        ("S", "R", "S", true),
        ("S", "R", "A", true),
    ];
    let meets = |id: &str| {
        cases.iter().all(|&(owner, actor, approver, expected)| {
            let permitted = match id {
                // 三人都曾在其他案件登记，也都能在本案切换角色。
                "global" => false,
                "role" => true,
                "actor" => actor != approver,
                "owner" => owner != approver,
                _ => panic!("未知审批规则"),
            };
            permitted == expected
        })
    };
    let valid: Vec<_> = item
        .question
        .options
        .iter()
        .filter(|o| meets(&o.id))
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(valid, item.correct_option_ids);
}

#[test]
fn current_assignment_is_checked_again_for_a_write() {
    let item = question("security.access.tenant");
    let allowed = |user, owner| user == owner;
    let args: Vec<_> = item
        .question
        .sql
        .lines()
        .map(|s| s.split_whitespace().last().unwrap())
        .collect();
    assert!(allowed(args[2], args[0]));
    assert!(!allowed(args[2], args[1]));
    assert!(allowed(args[1], args[1]));
    assert_only(&item, |s| {
        s == "サーバーで更新対象の現在の担当者と保存要求者を照合し、A の保存を認めない"
    });
}

#[test]
fn recovering_data_and_restoring_service_have_separate_targets() {
    let item = question("security.backup.objectives");
    let times: Vec<i32> = item
        .question
        .sql
        .lines()
        .map(|line| {
            line.split_whitespace()
                .next()
                .unwrap()
                .split(':')
                .map(|t| t.parse::<i32>().unwrap())
                .fold(0, |t, n| 60 * t + n)
        })
        .collect();
    let achieved = |data, start, resumed| (start - data <= 15, resumed - start <= 45);
    assert_eq!(achieved(times[0], times[1], times[3]), (false, true));
    assert_eq!(achieved(0, 15, 60), (true, true));
    assert_eq!(achieved(0, 16, 62), (false, false));
    assert_only(&item, |s| s == "目標復旧時間だけを満たした");
}

#[test]
fn an_unknown_class_must_be_rejected_without_rewriting() {
    let item = question("security.validation.enum");
    let conforms = |id: &str| {
        (-1..=5).all(|v| {
            let valid = matches!(v, 1 | 2);
            let stored = match id {
                "allowed" => valid.then_some(v),
                "client" => Some(v),
                "replace" => Some(if valid { v } else { 1 }),
                "obsolete" => (v != 3).then_some(v),
                _ => panic!("未知校验策略"),
            };
            stored == valid.then_some(v)
        })
    };
    let valid: Vec<_> = item
        .question
        .options
        .iter()
        .filter(|o| conforms(&o.id))
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(valid, item.correct_option_ids);
}
