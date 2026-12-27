use super::tests::{assert_only, question};
use std::{collections::VecDeque, net::Ipv4Addr};

#[test]
fn conditional_get_uses_the_actual_validator_in_the_request() {
    let item = question("http.conditional.not-modified");
    let mut lines = item.question.sql.lines();
    let method = lines.next().unwrap().split_whitespace().next().unwrap();
    let tag = lines
        .find_map(|l| l.strip_prefix("If-None-Match: "))
        .unwrap();
    let current = item.question.prompt.split('"').nth(1).unwrap();
    // RFC 9110 §13.1.2。题设只含一个实体标签，无通配符。
    let status = if tag.trim_start_matches("W/").trim_matches('"') != current {
        200
    } else if matches!(method, "GET" | "HEAD") {
        304
    } else {
        412
    };
    assert_only(&item, |s| s.starts_with(&format!("{status} ")));
}

#[test]
fn shared_storage_and_validation_before_every_reuse_are_both_required() {
    let item = question("http.cache.validation");
    // RFC 9111 §5.2.2，比较题中单条响应指令的效果。
    assert_only(&item, |s| {
        let (shared_storage, revalidate) = match s.strip_prefix("Cache-Control: ").unwrap() {
            "no-store" | "private" => (false, false),
            "no-cache" => (true, true),
            "max-age=600" => (true, false),
            unknown => panic!("未知指令 {unknown}"),
        };
        shared_storage && revalidate
    });
}

#[test]
fn the_redirect_must_request_retrieval_without_reposting() {
    let item = question("http.redirect.post");
    assert!(item.question.sql.starts_with("Location: "));
    // RFC 9110 §15.4，201 的 Location 只标识新资源。
    assert_only(&item, |s| {
        let follow_up = match s.split_whitespace().next().unwrap() {
            "201" => None,
            "303" => Some("GET"),
            "307" | "308" => Some("POST"),
            unknown => panic!("未知状态码 {unknown}"),
        };
        follow_up == Some("GET")
    });
}

#[test]
fn authoritative_change_does_not_restart_the_cached_countdown() {
    let item = question("network.dns.remaining-ttl");
    let records: Vec<_> = item
        .question
        .sql
        .lines()
        .map(|line| {
            let mut parts = line.split_whitespace();
            let at = parts
                .next()
                .unwrap()
                .split(':')
                .map(|t| t.parse::<u32>().unwrap())
                .fold(0, |t, s| 60 * t + s);
            let address = parts.next().unwrap().parse::<Ipv4Addr>().unwrap();
            let ttl = parts.last().unwrap().parse::<u32>().unwrap();
            (at, address, ttl)
        })
        .collect();
    let (at, old, ttl) = records[0];
    let (changed, new, new_ttl) = records[1];
    let remaining = |now| (at + ttl).saturating_sub(now);
    assert_ne!(old, new);
    assert_eq!((remaining(changed), new_ttl), (420, 60));
    let left = remaining(12 * 3600 + 7 * 60 + 30);
    assert_eq!(left, 150);
    assert_only(&item, |s| s == format!("旧アドレス、{left} 秒"));
}

#[test]
fn longest_prefix_respects_both_edges_of_the_narrow_route() {
    let item = question("network.ipv4.longest-prefix");
    let routes: Vec<_> = item
        .question
        .sql
        .lines()
        .map(|line| {
            let (prefix, label) = line.split_once('→').unwrap();
            let (addr, len) = prefix.trim().split_once('/').unwrap();
            let len = len.parse::<u32>().unwrap();
            let mask = u32::MAX.checked_shl(32 - len).unwrap_or(0);
            (
                len,
                u32::from(addr.parse::<Ipv4Addr>().unwrap()),
                mask,
                label.trim(),
            )
        })
        .collect();
    let lookup = |last| {
        let addr = u32::from(Ipv4Addr::new(192, 0, 2, last));
        routes
            .iter()
            .filter(|&&(_, net, mask, _)| addr & mask == net)
            .max_by_key(|r| r.0)
            .unwrap()
            .3
    };
    for (ip, via) in [(159, "C"), (160, "D"), (190, "D"), (191, "D"), (192, "B")] {
        assert_eq!(lookup(ip), via);
    }
    assert_only(&item, |s| s == format!("中継先 {}", lookup(190)));
}

#[test]
fn setup_time_is_separate_from_transmission() {
    let item = question("network.transfer.goodput");
    let bits = 450_u64 * 1_000_000 * 8;
    let rate = 80_000_000 * 75 / 100;
    assert_eq!(bits % rate, 0);
    assert_only(&item, |s| s == format!("{} 秒", bits / rate + 3));
}

#[test]
fn interleaved_read_modify_write_loses_one_delta() {
    let item = question("os.shared.lost-update");
    let before = 8;
    let mut state = before;
    let a = state;
    let b = state;
    state = b + 3;
    assert_eq!(state, 11);
    state = a + 2;
    let serial = |first, second| before + first + second;
    assert_eq!(serial(2, 3), serial(3, 2));
    assert_only(&item, |s| s == format!("{state}、{}", serial(2, 3)));
}

#[test]
fn lru_reorders_resident_pages_even_on_hits() {
    let item = question("os.paging.lru");
    let misses = |lru: bool| {
        let mut frames = VecDeque::new();
        let mut count = 0;
        for page in item.question.sql.split_whitespace().skip(1) {
            if let Some(pos) = frames.iter().position(|&n| n == page) {
                if !lru {
                    continue;
                }
                frames.remove(pos);
            } else {
                count += 1;
                if frames.len() == 3 {
                    frames.pop_front();
                }
            }
            frames.push_back(page);
        }
        count
    };
    assert_eq!((misses(true), misses(false)), (6, 5));
    assert_only(&item, |s| s == format!("{} 回", misses(true)));
}

#[test]
fn flags_change_only_the_two_masked_positions() {
    let item = question("computer.bits.flags");
    let parts: Vec<_> = item
        .question
        .sql
        .lines()
        .map(|line| u8::from_str_radix(line.split_whitespace().last().unwrap(), 16).unwrap())
        .collect();
    let adjust = |bits| (bits | parts[1]) & parts[2];
    for bits in 0..=u8::MAX {
        assert_eq!(adjust(bits) & 0x12, 0x10);
        assert_eq!(adjust(bits) & !0x12, bits & !0x12);
    }
    assert_only(&item, |s| s == format!("{:02X}", adjust(parts[0])));
}

#[test]
fn signed_overflow_keeps_low_byte_only() {
    let item = question("computer.signed.wrap");
    let wide = -96_i16 - 48;
    let (value, overflow) = (-96_i8).overflowing_add(-48);
    assert_eq!(wide, -144);
    assert!(overflow);
    assert_eq!(value.to_le_bytes()[0], wide.to_le_bytes()[0]);
    assert_eq!(value, 0x70);
    assert_only(&item, |s| s == format!("{value}、あり"));
}

#[test]
fn short_job_releases_cpu_before_end_of_quantum() {
    let item = question("os.round-robin.wait");
    let mut queue = VecDeque::from([('A', 5, 0), ('B', 3, 0), ('C', 1, 0)]);
    let (mut elapsed, mut waited) = (0, 0);
    let mut completed = None;
    while let Some((task, remain, enqueued)) = queue.pop_front() {
        if task == 'B' {
            waited += elapsed - enqueued;
        }
        let run = remain.min(2);
        elapsed += run;
        if run < remain {
            queue.push_back((task, remain - run, elapsed));
        } else if task == 'B' {
            completed = Some(elapsed);
        }
    }
    assert_eq!(elapsed, 9);
    assert_eq!(completed, Some(waited + 3));
    assert_only(&item, |s| s == format!("{}、{waited}", completed.unwrap()));
}

#[test]
fn image_stride_is_rounded_up_per_scanline() {
    let item = question("computer.memory.stride");
    let bytes = 641_u32 * 3;
    let stride = bytes.next_multiple_of(4);
    assert_eq!(stride - bytes, 1);
    assert_eq!(stride % 4, 0);
    assert_only(&item, |s| {
        let value = s.strip_suffix(" バイト").unwrap().replace(',', "");
        value.parse::<u32>().unwrap() == stride * 480
    });
}

#[test]
fn probability_of_a_working_gateway_and_at_least_one_worker() {
    let item = question("architecture.availability.serial");
    let mut available = 0;
    // 单位为百万分之一。枚举独立设备状态，避免浮点近似掩盖误差。
    for state in 0..8 {
        let up = |i| state & (1 << i) != 0;
        let probability = [98, 90, 90]
            .into_iter()
            .enumerate()
            .map(|(i, p)| if up(i) { p } else { 100 - p })
            .product::<i32>();
        if up(0) && (up(1) || up(2)) {
            available += probability;
        }
    }
    assert_eq!(available, 970_200);
    assert_only(&item, |s| {
        s == format!("{:.2} %", available as f64 / 10_000.0)
    });
}

#[test]
fn every_read_set_intersects_every_three_node_write_set() {
    let item = question("architecture.replica.intersection");
    let sets = |n| (0_u32..32).filter(move |s| s.count_ones() == n);
    let minimum = (1..=5)
        .find(|&n| sets(n).all(|read| sets(3).all(|write| read & write != 0)))
        .unwrap();
    assert_eq!(minimum, 3);
    assert_only(&item, |s| s == format!("{minimum} 台"));
}
