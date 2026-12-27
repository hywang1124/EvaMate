use super::tests::{assert_only, question};
use std::collections::{HashMap, HashSet};

#[test]
fn the_critical_path_switches_after_one_day_of_float() {
    let item = question("project.path.float");
    let completion = |delay| {
        let mut finish = HashMap::new();
        for line in item.question.sql.lines().skip(1) {
            let mut columns = line.split_whitespace();
            let job = columns.next().unwrap();
            let duration = columns.next().unwrap().parse::<i32>().unwrap();
            let start = columns
                .filter(|&field| field != "と" && field != "なし")
                .map(|previous| finish[previous])
                .max()
                .unwrap_or(0);
            finish.insert(job, start + duration + if job == "B" { delay } else { 0 });
        }
        finish["F"]
    };
    assert_eq!([0, 1, 2].map(completion), [11, 11, 12]);
    assert_only(&item, |s| {
        s == format!("{} 日、{} 日", completion(0), completion(2))
    });
}

#[test]
fn both_variances_start_with_earned_value() {
    let item = question("project.evm.variance");
    let numbers: HashMap<_, _> = item
        .question
        .sql
        .lines()
        .map(|line| {
            let (id, value) = line.split_once(" = ").unwrap();
            (
                id,
                value
                    .strip_suffix(" 万円")
                    .unwrap()
                    .trim()
                    .parse::<i32>()
                    .unwrap(),
            )
        })
        .collect();
    let (sv, cv) = (numbers["EV"] - numbers["PV"], numbers["EV"] - numbers["AC"]);
    assert_eq!((sv, cv), (-30, -10));
    let label = format!("SV は {sv} 万円、CV は {cv} 万円").replace('-', "−");
    assert_only(&item, |s| s == label);
}

#[test]
fn incident_observations_depend_on_the_version_pair() {
    let item = question("practice.incident.scope");
    let mut results = HashMap::new();
    for line in item.question.sql.lines().skip(1) {
        let mut row = line.split_whitespace();
        results.insert(
            (row.next().unwrap(), row.next().unwrap()),
            row.next().unwrap(),
        );
    }
    assert_eq!(results.len(), 4);
    assert_eq!(results[&("新版", "旧版")], "全て失敗");
    assert_eq!(results.values().filter(|&&v| v == "全て成功").count(), 3);
    assert_only(&item, |s| {
        s == "今回の条件で失敗したのは新版の画面と旧版の出力サービスの組合せだけである"
    });
}

#[test]
fn reverse_dependencies_include_indirect_callers_on_separate_lines() {
    let item = question("practice.change.traceability");
    let mut callers: HashMap<_, Vec<_>> = HashMap::new();
    for line in item.question.sql.lines() {
        let mut names = line.split(" → ");
        let mut prev = names.next().unwrap();
        for target in names {
            callers.entry(target).or_default().push(prev);
            prev = target;
        }
    }
    let mut nodes = vec!["部品 Z"];
    let mut reached = HashSet::new();
    while let Some(node) = nodes.pop() {
        if reached.insert(node) {
            if let Some(next) = callers.get(node) {
                nodes.extend(next);
            }
        }
    }
    let mut affected: Vec<_> = reached
        .iter()
        .filter_map(|s| s.strip_prefix("機能 "))
        .collect();
    affected.sort();
    assert_eq!(affected, ["A", "C", "D"]);
    assert_only(&item, |s| s == affected.join("、"));
}
