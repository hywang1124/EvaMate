use super::tests::{assert_only, question};
use rusqlite::Connection;

fn ints(conn: &Connection, sql: &str) -> Vec<i64> {
    conn.prepare(sql)
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn null_in_exclusion_list_and_not_exists_are_not_equivalent() {
    let item = question("sql.not-in.null");
    let conn = Connection::open_in_memory().unwrap();
    let sql = &item.question.sql;
    let actual = ints(&conn, sql);
    assert!(actual.is_empty());
    assert_only(&item, |text| text == format!("{} 件", actual.len()));
    let exists = sql.replace(
        "id NOT IN (SELECT id FROM stops)",
        "NOT EXISTS (SELECT 1 FROM stops WHERE stops.id = members.id)",
    );
    assert_eq!(ints(&conn, &exists), [1, 3]);
    assert_eq!(ints(&conn, &sql.replace(",(NULL)", "")), [1, 3]);
}

#[test]
fn cascade_removes_only_rows_referencing_the_deleted_department() {
    let item = question("db.foreign-key.cascade");
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE depts(id INTEGER PRIMARY KEY); INSERT INTO depts VALUES (8),(9);").unwrap();
    conn.execute_batch(&item.question.sql).unwrap();
    let members = ints(&conn, "SELECT id FROM members ORDER BY id");
    assert_eq!(members, [12, 13]);
    assert_eq!(
        ints(&conn, "SELECT id FROM members WHERE dept IS NULL"),
        [13]
    );
    assert!(ints(&conn, "PRAGMA foreign_key_check").is_empty());
    assert_only(&item, |text| {
        text == format!("{}、{}", members[0], members[1])
    });
}

#[test]
fn changing_the_tie_breaker_changes_only_the_tied_group() {
    let item = question("sql.window.tie-break");
    let conn = Connection::open_in_memory().unwrap();
    let sql = &item.question.sql;
    let newest = ints(&conn, sql);
    assert_eq!(newest, [2, 3]);
    assert_eq!(ints(&conn, &sql.replace("id ASC", "id DESC")), [4, 3]);
    assert_only(&item, |s| s == format!("{}、{}", newest[0], newest[1]));
}

#[test]
fn union_removes_duplicates_within_and_between_inputs() {
    let item = question("sql.union.projection");
    let conn = Connection::open_in_memory().unwrap();
    let sql = &item.question.sql;
    let distinct = ints(&conn, sql)[0];
    let all = ints(&conn, &sql.replace("UNION", "UNION ALL"))[0];
    assert_eq!((distinct, all), (3, 5));
    assert_only(&item, |text| text == format!("{distinct} 件、{all} 件"));
}

#[test]
fn decomposition_preserves_order_quantities_and_a_single_name_change() {
    let item = question("db.normalization.order-line");
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE original(ord INTEGER, product INTEGER, name TEXT, qty INTEGER, PRIMARY KEY(ord,product));
         INSERT INTO original VALUES (1,7,'鉛筆',5),(1,8,'ノート',2),(2,7,'鉛筆',9);
         CREATE TABLE products(product INTEGER PRIMARY KEY,name TEXT);
         INSERT INTO products SELECT DISTINCT product,name FROM original;
         CREATE TABLE lines AS SELECT ord,product,qty FROM original;
         CREATE VIEW restored AS SELECT ord,product,name,qty FROM lines JOIN products USING(product);"
    ).unwrap();
    for (left, right) in [("original", "restored"), ("restored", "original")] {
        let diff = format!("SELECT * FROM {left} EXCEPT SELECT * FROM {right}");
        assert!(ints(&conn, &diff).is_empty());
    }
    assert_eq!(
        conn.execute("UPDATE products SET name='鉛筆セット' WHERE product=7", [])
            .unwrap(),
        1
    );
    assert_eq!(
        ints(
            &conn,
            "SELECT qty FROM restored WHERE name='鉛筆セット' ORDER BY ord"
        ),
        [5, 9]
    );
    assert_only(&item, |text| {
        text == "商品（商品番号, 商品名）と明細（受注番号, 商品番号, 数量）"
    });
}

#[test]
fn event_marker_and_balance_commit_together_on_retry() {
    let item = question("architecture.event.dedup");
    let mut conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE seen(id INTEGER PRIMARY KEY);
        CREATE TABLE account(points INTEGER); INSERT INTO account VALUES(0);",
    )
    .unwrap();
    let credit = |db: &mut Connection, id: i32, complete: bool| {
        let tx = db.transaction().unwrap();
        if tx
            .execute("INSERT INTO seen VALUES(?) ON CONFLICT DO NOTHING", [id])
            .unwrap()
            == 1
        {
            tx.execute("UPDATE account SET points=points+10", [])
                .unwrap();
        }
        if complete {
            tx.commit().unwrap();
        }
    };
    credit(&mut conn, 1, false);
    assert!(ints(&conn, "SELECT id FROM seen").is_empty());
    assert_eq!(ints(&conn, "SELECT points FROM account"), [0]);
    for id in [1, 1, 2, 2] {
        credit(&mut conn, id, true);
    }
    assert_eq!(ints(&conn, "SELECT points FROM account"), [20]);
    assert_eq!(ints(&conn, "SELECT id FROM seen ORDER BY id"), [1, 2]);
    assert_only(&item, |text| {
        text == "未登録の ID の登録と加算をまとめて確定し、登録済みなら加算しない"
    });
}
