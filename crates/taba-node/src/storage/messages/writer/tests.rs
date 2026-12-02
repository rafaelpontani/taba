use std::time::Duration;

use super::super::*;

fn meta(id: &str) -> MessageMeta {
    MessageMeta {
        id: id.into(),
        content_type: "application/json".into(),
        group_id: None,
        deduplication_id: None,
        published_ms: 1_000,
        delivery_count: 0,
        invisible_until_ms: 0,
        receipt_token: None,
        dead_lettered_ms: None,
        dead_letter_reason: None,
        position: 0,
    }
}

fn store(dir: &Path) -> MessageStore {
    MessageStore::new(dir, DbSynchronous::Normal)
}

/// Reads straight from the database, without the queue: what was already written.
fn committed(store: &MessageStore, topic: &str, id: &str) -> bool {
    let disk = store.disk(topic, false).unwrap().unwrap();
    disk.read(|conn| {
        conn.query_row(
            "SELECT COUNT(*) FROM messages WHERE id = ?1",
            params![id],
            |row| row.get::<_, i64>(0),
        )
    })
    .unwrap()
        == 1
}

/// Inside a deferred scope the write only goes into the queue: the database does not have it yet, but whoever reads by
/// `id` (from any thread) already sees the row and the body, and whoever reads by range waits for the queue. After the
/// commit, it is in the database.
///
/// UC: UC-ARM-013
#[test]
fn a_queued_write_is_seen_by_every_read_before_its_commit() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store(tmp.path());
    store.put("orders", &meta("seed"), b"s").unwrap();
    let ((), written) = store.deferred(|| {
        store.put("orders", &meta("a1"), b"body").unwrap();
        let mut delivered = meta("seed");
        delivered.delivery_count = 1;
        store.update_delivery("orders", &delivered).unwrap();
        store.remove("orders", "seed").unwrap();
    });
    assert!(!committed(&store, "orders", "a1"), "still in the queue");
    std::thread::scope(|s| {
        s.spawn(|| {
            assert_eq!(store.get("orders", "a1").unwrap(), Some(meta("a1")));
            assert_eq!(store.body("orders", "a1").unwrap(), b"body");
            assert!(store.has_body("orders", "a1"));
            assert_eq!(store.get("orders", "seed").unwrap(), None);
            assert!(store.get_live("orders", "seed").unwrap().is_none());
        })
        .join()
        .unwrap();
    });
    // The read by range waits for the queue: the count is already the one of the commit.
    assert_eq!(store.count("orders").unwrap(), 1);
    written.wait().unwrap();
    assert!(committed(&store, "orders", "a1"));
    assert!(!committed(&store, "orders", "seed"));
}

/// Several threads writing to the same topic at the same time, each waiting for the round its write went into: each
/// one's writes arrive in order and none is lost.
///
/// UC: UC-ARM-013
#[test]
fn concurrent_writers_share_commits_and_lose_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store(tmp.path());
    store.put("orders", &meta("seed"), b"s").unwrap();
    let threads = 8;
    let each = 200;
    std::thread::scope(|s| {
        for t in 0..threads {
            let store = &store;
            s.spawn(move || {
                for i in 0..each {
                    let id = format!("t{t}-{i:04}");
                    store.put("orders", &meta(&id), id.as_bytes()).unwrap();
                    let mut delivered = meta(&id);
                    delivered.delivery_count = 1;
                    store.update_delivery("orders", &delivered).unwrap();
                    if i % 2 == 0 {
                        store.remove("orders", &id).unwrap();
                    }
                }
            });
        }
    });
    let reopened = MessageStore::new(tmp.path(), DbSynchronous::Normal);
    drop(store);
    assert_eq!(reopened.count("orders").unwrap(), 1 + threads * each / 2);
    for t in 0..threads {
        for i in (1..each).step_by(2) {
            let id = format!("t{t}-{i:04}");
            let got = reopened.get("orders", &id).unwrap().expect("kept");
            assert_eq!(got.delivery_count, 1, "{id}");
            assert_eq!(reopened.body("orders", &id).unwrap(), id.as_bytes());
        }
    }
}

/// A write refused by the database is an error only for whoever made it: the others of the same commit stay, and
/// whoever waited for a deferred batch with it gets the error.
///
/// UC: UC-ARM-013
#[test]
fn a_refused_write_fails_only_its_caller_and_the_rest_of_the_round_commits() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store(tmp.path());
    store.put("orders", &meta("seed"), b"s").unwrap();
    store
        .disk("orders", false)
        .unwrap()
        .unwrap()
        .conn()
        .execute_batch(
            "CREATE TRIGGER refuse BEFORE INSERT ON messages WHEN NEW.id = 'bad' \
             BEGIN SELECT RAISE(ABORT, 'refused'); END",
        )
        .unwrap();
    assert!(store.put("orders", &meta("bad"), b"x").is_err());
    let ((), written) = store.deferred(|| {
        for id in ["a1", "bad", "a2"] {
            store.put("orders", &meta(id), b"x").unwrap();
        }
    });
    assert!(written.wait().is_err(), "the batch had a refused write");
    assert!(committed(&store, "orders", "a1"));
    assert!(committed(&store, "orders", "a2"));
    assert!(!committed(&store, "orders", "bad"));
    // The queue goes on: the next write is written.
    store.put("orders", &meta("after"), b"y").unwrap();
    assert!(committed(&store, "orders", "after"));
}

/// The reads by `id` go through the read-only connections: they do not wait for the write connection, not even when it
/// is stuck in a long write.
///
/// UC: UC-ARM-013
#[test]
fn a_read_by_id_does_not_wait_for_the_writer() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store(tmp.path());
    store.put("orders", &meta("a1"), b"x").unwrap();
    let disk = store.disk("orders", false).unwrap().unwrap();
    // The write connection is stuck (a long write); the read goes through the read connections.
    let held = disk.conn();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| {
            let found = store.get("orders", "a1").unwrap().is_some()
                && store.body("orders", "a1").unwrap() == b"x";
            tx.send(found).unwrap();
        });
        let found = rx.recv_timeout(Duration::from_secs(10));
        drop(held);
        assert_eq!(found, Ok(true), "the read did not wait for the writer");
    });
}

/// A database from before has the full indexes `messages_group_dedup` and `messages_delete_at`: on opening, they become
/// partial (only the rows with `deduplication_id` and with `delete_at`), and the short rows of the FIFO ack still leave
/// through the sweep.
///
/// UC: UC-ARM-030
#[test]
fn the_indexes_of_fifo_columns_become_partial_when_an_old_database_opens() {
    let tmp = tempfile::tempdir().unwrap();
    {
        let store = store(tmp.path());
        store.put("orders", &meta("a1"), b"x").unwrap();
        let disk = store.disk("orders", false).unwrap().unwrap();
        disk.conn()
            .execute_batch(
                "DROP INDEX messages_group_dedup; DROP INDEX messages_delete_at;
                 CREATE INDEX messages_group_dedup ON messages (group_id, deduplication_id);
                 CREATE INDEX messages_delete_at ON messages (delete_at);",
            )
            .unwrap();
    }
    let store = store(tmp.path());
    let mut m = meta("a2");
    m.group_id = Some("g".into());
    m.deduplication_id = Some("k".into());
    store.tombstone("orders", &m, 5_000).unwrap();
    let disk = store.disk("orders", false).unwrap().unwrap();
    for name in ["messages_group_dedup", "messages_delete_at"] {
        let sql: String = disk
            .conn()
            .query_row(
                "SELECT sql FROM sqlite_master WHERE name = ?1",
                params![name],
                |row| row.get(0),
            )
            .unwrap();
        assert!(sql.contains("WHERE"), "{name}: {sql}");
    }
    assert_eq!(store.sweep_tombstones("orders", 6_000).unwrap(), 1);
    assert!(store.get("orders", "a2").unwrap().is_none());
    assert!(store.get("orders", "a1").unwrap().is_some());
}

fn ids(rows: Vec<ScanRow>) -> Vec<String> {
    rows.into_iter().map(|row| row.id).collect()
}

/// The pages and the `expiry` do not wait for the queue (D193): with the write connection stuck and writes in the
/// queue, the page already shows the new message, drops the removed one, filters by the new metadata and by the queue's
/// pairs (one written and one deleted), and paging in pieces goes through everything. After the commit, the same
/// answers.
///
/// UC: UC-ARM-013
#[test]
fn a_page_merges_the_queue_without_waiting_for_the_writer() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store(tmp.path());
    for id in ["m01", "m02", "m03", "m04", "m05"] {
        store.put("orders", &meta(id), b"x").unwrap();
    }
    store
        .expiry_apply("orders", &[(true, 900, "m05".into())])
        .unwrap();
    let ((), written) = store.deferred(|| {
        store.remove("orders", "m02").unwrap();
        let mut delivered = meta("m03");
        delivered.delivery_count = 1;
        store.update_delivery("orders", &delivered).unwrap();
        store.put("orders", &meta("m06"), b"y").unwrap();
        store
            .expiry_apply(
                "orders",
                &[(false, 900, "m05".into()), (true, 950, "m04".into())],
            )
            .unwrap();
    });
    let page = |query: PageQuery| ids(store.page("orders", &query).unwrap());
    let check = || {
        let all = PageQuery {
            limit: 64,
            ..PageQuery::default()
        };
        assert_eq!(page(all.clone()), ["m01", "m03", "m04", "m05", "m06"]);
        let delivered = PageQuery {
            delivered: true,
            ..all.clone()
        };
        assert_eq!(page(delivered), ["m03"]);
        let off_table = PageQuery {
            off_table: true,
            ..all.clone()
        };
        assert_eq!(page(off_table), ["m01", "m03", "m05", "m06"]);
        let mut walked = Vec::new();
        let mut after = None;
        loop {
            let rows = page(PageQuery {
                after: after.clone(),
                limit: 2,
                ..PageQuery::default()
            });
            let full = rows.len() == 2;
            after = rows.last().cloned();
            walked.extend(rows);
            if !full {
                break;
            }
        }
        assert_eq!(walked, ["m01", "m03", "m04", "m05", "m06"]);
        let newest = PageQuery {
            desc: true,
            limit: 2,
            ..PageQuery::default()
        };
        assert_eq!(page(newest), ["m06", "m05"]);
        assert_eq!(store.expiry_find("orders", "m04").unwrap(), Some(950));
        assert_eq!(store.expiry_find("orders", "m05").unwrap(), None);
        assert_eq!(
            store.expiry_earliest("orders", 10).unwrap(),
            [(950, "m04".to_owned())]
        );
    };
    let disk = store.disk("orders", false).unwrap().unwrap();
    let held = disk.conn();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| {
            check();
            tx.send(()).unwrap();
        });
        let done = rx.recv_timeout(Duration::from_secs(10));
        drop(held);
        assert_eq!(done, Ok(()), "the page did not wait for the writer");
    });
    assert!(!committed(&store, "orders", "m06"), "still in the queue");
    written.wait().unwrap();
    assert!(committed(&store, "orders", "m06"));
    check();
}

/// Every page of `query` in pieces of `query.limit`, from start to end.
fn walk(store: &MessageStore, query: &PageQuery) -> Vec<String> {
    let mut walked = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut page = query.clone();
        if query.desc {
            page.before = cursor.clone();
        } else {
            page.after = cursor.clone();
        }
        let rows = ids(store.page("orders", &page).unwrap());
        let full = rows.len() == query.limit;
        cursor = rows.last().cloned();
        walked.extend(rows);
        if !full {
            return walked;
        }
    }
}

/// With the queue larger than the page, the page copies from the queue only the start of the range and stops at the
/// edge of the copy (D194): the pages, in any size, direction and filter, give the same as after the commit.
///
/// UC: UC-ARM-013
#[test]
fn a_page_over_a_queue_larger_than_the_page_matches_the_committed_one() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store(tmp.path());
    // In the database, the even ones; in the queue, new odd ones and changes to the even ones.
    for i in (0..300).step_by(2) {
        store
            .put("orders", &meta(&format!("m{i:03}")), b"x")
            .unwrap();
    }
    let pairs: Vec<_> = (0..300)
        .step_by(6)
        .map(|i| (true, 900 + i as u64, format!("m{i:03}")))
        .collect();
    store.expiry_apply("orders", &pairs).unwrap();
    let ((), written) = store.deferred(|| {
        for i in 0..300 {
            let id = format!("m{i:03}");
            if i % 2 == 1 {
                store.put("orders", &meta(&id), b"y").unwrap();
            } else if i % 10 == 0 {
                store.remove("orders", &id).unwrap();
            } else if i % 4 == 0 {
                let mut delivered = meta(&id);
                delivered.delivery_count = 1;
                store.update_delivery("orders", &delivered).unwrap();
            }
            if i % 12 == 0 {
                store
                    .expiry_apply("orders", &[(false, 900 + i as u64, id.clone())])
                    .unwrap();
            } else if i % 7 == 0 {
                store
                    .expiry_apply("orders", &[(true, 2_000 + i as u64, id.clone())])
                    .unwrap();
            }
        }
    });
    let mut queries = Vec::new();
    for limit in [1, 2, 7, 64, 500] {
        for desc in [false, true] {
            for (delivered, off_table) in [(false, false), (true, false), (false, true)] {
                queries.push(PageQuery {
                    limit,
                    desc,
                    delivered,
                    off_table,
                    ..PageQuery::default()
                });
            }
        }
    }
    // A range closed at both ends, with the edge of the copy falling in the middle of it.
    queries.push(PageQuery {
        after: Some("m040".into()),
        before: Some("m250".into()),
        limit: 9,
        ..PageQuery::default()
    });
    let pages = || {
        queries
            .iter()
            .map(|query| walk(&store, query))
            .collect::<Vec<_>>()
    };
    let disk = store.disk("orders", false).unwrap().unwrap();
    let held = disk.conn();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(|| tx.send(pages()).unwrap());
        let queued = rx.recv_timeout(Duration::from_secs(30));
        drop(held);
        let queued = queued.expect("the pages did not wait for the writer");
        assert!(!committed(&store, "orders", "m001"), "still in the queue");
        written.wait().unwrap();
        assert!(committed(&store, "orders", "m001"));
        for ((query, queued), committed) in queries.iter().zip(queued).zip(pages()) {
            assert_eq!(queued, committed, "{query:?}");
        }
    });
}

/// The page statement, cached in the connection, runs with different ranges and limits without SQLite recompiling it: a
/// bare `LIMIT ?` made it recompile at every run (D194).
///
/// UC: UC-ARM-013
#[test]
fn the_page_statement_is_not_prepared_again_on_each_run() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store(tmp.path());
    for i in 0..20 {
        store
            .put("orders", &meta(&format!("m{i:03}")), b"x")
            .unwrap();
    }
    let disk = store.disk("orders", false).unwrap().unwrap();
    for desc in [false, true] {
        let query = PageQuery {
            desc,
            off_table: true,
            ..PageQuery::default()
        };
        let sql = page_sql(&query, true, false);
        let reprepared = disk
            .read(|conn| {
                let mut stmt = conn.prepare_cached(&sql)?;
                for (i, limit) in [1i64, 7, 64, 3].into_iter().enumerate() {
                    // From the start of the range to the end, in the direction of the page.
                    let (start, far) = if desc {
                        (format!("m{:03}", 19 - i), "m000")
                    } else {
                        (format!("m{i:03}"), "m019")
                    };
                    let rows = stmt
                        .query_map(params![start, far, limit], |row| row.get::<_, String>(0))?
                        .count();
                    assert!(rows > 0);
                }
                Ok(stmt.get_status(rusqlite::StatementStatus::RePrepare))
            })
            .unwrap();
        assert_eq!(reprepared, 0, "{sql}");
    }
}

/// A detached write ([`Written::detach`]) reaches the database with nobody waiting for it.
///
/// UC: UC-ARM-013
#[test]
fn a_detached_write_reaches_the_database_without_anyone_waiting() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store(tmp.path());
    let ((), written) = store.deferred(|| store.put("orders", &meta("a1"), b"x").unwrap());
    written.detach();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !committed(&store, "orders", "a1") {
        assert!(std::time::Instant::now() < deadline, "never written");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// After `release_files` (the node stopped), a late read does not reopen the database: the topic folder is free to be
/// moved (the previous life of a node started on the same disk), and a write is refused.
///
/// UC: UC-ARM-013
#[test]
fn a_released_store_does_not_open_a_database_again() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store(tmp.path());
    store.put("orders", &meta("a1"), b"x").unwrap();
    store.release_files();
    assert_eq!(store.get("orders", "a1").unwrap(), None);
    assert_eq!(store.count("orders").unwrap(), 0);
    assert!(store.put("orders", &meta("a2"), b"y").is_err());
    std::fs::rename(tmp.path().join("orders"), tmp.path().join("moved"))
        .expect("nothing holds the folder");
    let moved = MessageStore::new(tmp.path(), DbSynchronous::Normal);
    assert!(moved.get("moved", "a1").unwrap().is_some());
}
