use super::tests::{assert_only, question};
use std::collections::{HashMap, HashSet, VecDeque};

#[test]
fn bfs_marks_neighbors_when_enqueued() {
    let item = question("algorithm.bfs.frontier");
    let graph: HashMap<_, _> = item
        .question
        .sql
        .lines()
        .map(|line| line.split_once(" → ").unwrap())
        .collect();
    let mut queue = VecDeque::from(["S"]);
    let mut discovered = HashSet::from(["S"]);
    for expected in ["A、B", "B、C、D", "C、D、E"] {
        let v = queue.pop_front().unwrap();
        for next in graph[v].split(", ") {
            if discovered.insert(next) {
                queue.push_back(next);
            }
        }
        assert_eq!(queue.make_contiguous().join("、"), expected);
    }
    assert_eq!(discovered.len(), 6);
    let order = queue.make_contiguous().join("、");
    assert_only(&item, |s| s == order);
}

#[test]
fn postfix_respects_operand_order_and_fractional_division() {
    let item = question("algorithm.stack.postfix");
    let mut stack = Vec::<f64>::new();
    for token in item.question.sql.lines().next().unwrap().split_whitespace() {
        if let Ok(n) = token.parse() {
            stack.push(n);
            continue;
        }
        let (rhs, lhs) = (stack.pop().unwrap(), stack.pop().unwrap());
        stack.push(match token {
            "-" => lhs - rhs,
            "/" => lhs / rhs,
            "*" => lhs * rhs,
            _ => panic!("未知运算符 {token}"),
        });
    }
    assert_eq!(stack, [13.5]);
    assert_only(&item, |s| s.parse::<f64>().unwrap() == stack[0]);
}

#[test]
fn stable_merge_uses_left_before_right_for_all_ties() {
    let item = question("algorithm.merge.stability");
    let left = [('C', 2), ('B', 4), ('F', 4)];
    let right = [('A', 2), ('D', 4), ('E', 5)];
    let mut expected = [left, right].concat();
    expected.sort_by_key(|x| x.1);
    let merge = |mode: &str| {
        let (mut l, mut r) = (left.iter().peekable(), right.iter().peekable());
        let mut take_left = false;
        let mut out = Vec::new();
        while let (Some(a), Some(b)) = (l.peek(), r.peek()) {
            let from_left = if a.1 == b.1 {
                match mode {
                    "right" => false,
                    "id" => a.0 < b.0,
                    "alternate" => {
                        take_left = !take_left;
                        take_left
                    }
                    "left" => true,
                    _ => panic!("未知同分规则"),
                }
            } else {
                a.1 < b.1
            };
            out.push(*if from_left { l.next() } else { r.next() }.unwrap());
        }
        out.extend(l.chain(r));
        out
    };
    let valid: Vec<_> = item
        .question
        .options
        .iter()
        .filter(|o| merge(&o.id) == expected)
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(valid, item.correct_option_ids);
    assert_eq!(expected.iter().map(|x| x.0).collect::<String>(), "CABFDE");
}

#[test]
fn circular_queue_keeps_the_last_item_when_head_wraps() {
    let item = question("algorithm.ring.wrap");
    let mut slots = ['C', '_', '_', 'A', 'B'];
    let (mut head, mut size) = (3, 3);
    for _ in 0..2 {
        slots[head] = '_';
        head = (head + 1) % slots.len();
        size -= 1;
    }
    for value in ['Y', 'X'] {
        let write = (head + size) % slots.len();
        assert_eq!(slots[write], '_');
        slots[write] = value;
        size += 1;
    }
    assert_eq!(&slots[..size], ['C', 'Y', 'X']);
    let x = slots.iter().position(|&c| c == 'X').unwrap();
    assert_only(&item, |s| s.parse::<usize>().unwrap() == x);
}

#[test]
fn prefix_differences_equal_all_half_open_slice_sums() {
    let item = question("algorithm.prefix.half-open");
    let raw = item
        .question
        .sql
        .lines()
        .next()
        .unwrap()
        .strip_prefix("a = [")
        .unwrap()
        .strip_suffix(']')
        .unwrap();
    let values: Vec<_> = raw.split(", ").map(|s| s.parse::<i32>().unwrap()).collect();
    let mut sums = vec![0];
    for value in &values {
        sums.push(sums.last().unwrap() + value);
    }
    let mut checked = 0;
    for i in 0..=values.len() {
        for j in i..=values.len() {
            assert_eq!(sums[j] - sums[i], values[i..j].iter().sum::<i32>());
            checked += 1;
        }
    }
    assert_eq!(checked, 28);
    assert_only(&item, |s| {
        s == format!("s[5] − s[2] = {}", sums[5] - sums[2])
    });
}

#[test]
fn weighted_path_costs_and_unique_minimum_match_the_graph() {
    let item = question("algorithm.path.weighted");
    let mut costs = HashMap::new();
    let values: Vec<_> = item.question.sql.split_whitespace().collect();
    let (edges, trailing) = values.as_chunks::<5>();
    assert!(trailing.is_empty());
    for edge in edges {
        costs.insert((edge[0], edge[2]), edge[4].parse::<u32>().unwrap());
    }
    assert_eq!(costs.len(), 6);
    let mut stack = vec![(vec!["S"], 0)];
    let mut routes = Vec::new();
    while let Some((path, cost)) = stack.pop() {
        let current = path.last().unwrap();
        if *current == "T" {
            routes.push((cost, path.join(" → ")));
            continue;
        }
        for (&(src, dst), &duration) in &costs {
            if src == *current && !path.contains(&dst) {
                let mut next = path.clone();
                next.push(dst);
                stack.push((next, cost + duration));
            }
        }
    }
    routes.sort();
    assert_eq!(routes.len(), 4);
    assert!(routes[0].0 < routes[1].0);
    let labels: Vec<_> = routes
        .iter()
        .map(|(cost, path)| format!("{path}、{cost} 分"))
        .collect();
    for option in &item.question.options {
        assert!(labels.contains(&option.text));
    }
    assert_only(&item, |text| text == labels[0]);
}
