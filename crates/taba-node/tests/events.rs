//! The tests' event collector (`tests/common/events.rs`) and the contract of the event names: a test
//! waits for an event that the node really emits and that doc 13 lists.
//!
//! The events of these tests are emitted by the test itself under the reserved `taba.test.` prefix,
//! and each test uses its own `node` values, because every test of the binary shares the collector.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::events::{Cursor, events};
use taba_node::telemetry::EVENT_TARGET;

fn emit(name: &str, node: &str, step: u32) {
    tracing::debug!(target: EVENT_TARGET, { "event.name" = name, node, step }, "test event");
}

#[tokio::test]
async fn an_event_before_the_cursor_does_not_count_and_one_after_it_is_never_missed() {
    let log = events();
    emit("taba.test.step", "cursor", 1);
    let mark = log.cursor();
    // Emitted before the wait starts: the cursor, not the wait, decides what counts.
    emit("taba.test.step", "cursor", 2);
    let found = log
        .wait_after(mark, "taba.test.step", &[("node", "cursor")])
        .await;
    assert_eq!(found.field("step"), "2");
    assert_eq!(found.level, tracing::Level::DEBUG);
    assert_eq!(found.target, EVENT_TARGET);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_wait_wakes_when_another_thread_emits_the_event() {
    let log = events();
    let mark = log.cursor();
    let emitter = std::thread::spawn(|| {
        // Something else first, so the wait goes to sleep and must be woken by the event.
        emit("taba.test.other", "thread", 1);
        emit("taba.test.step", "thread", 7);
    });
    let found = log
        .wait_after(mark, "taba.test.step", &[("node", "thread")])
        .await;
    assert_eq!(found.field("step"), "7");
    emitter.join().unwrap();
}

#[tokio::test]
async fn a_wait_only_takes_the_event_of_the_node_and_fields_it_names() {
    let log = events();
    let mark = log.cursor();
    emit("taba.test.step", "filter-b", 1);
    emit("taba.test.other", "filter-a", 2);
    emit("taba.test.step", "filter-a", 3);
    let found = log
        .wait_after(mark, "taba.test.step", &[("node", "filter-a")])
        .await;
    assert_eq!(found.field("step"), "3");
    let found = log
        .wait_after(
            mark,
            "taba.test.step",
            &[("node", "filter-a"), ("step", "3")],
        )
        .await;
    assert_eq!(found.field("node"), "filter-a");
    let mine: Vec<String> = log
        .after(mark)
        .iter()
        .filter(|e| e.field("node").starts_with("filter-"))
        .map(|e| format!("{}:{}", e.name(), e.field("step")))
        .collect();
    assert_eq!(
        mine,
        ["taba.test.step:1", "taba.test.other:2", "taba.test.step:3"]
    );
}

#[tokio::test]
async fn only_records_with_an_event_name_or_the_event_target_are_kept() {
    let log = events();
    let mark = log.cursor();
    // An ordinary log line: not an event, never kept, whatever its level.
    tracing::error!(node = "kept", "an ordinary line");
    // A doc 13 event keeps its own target and level.
    tracing::info!(event.name = "taba.test.step", node = "kept", step = 1);
    emit("taba.test.step", "kept", 2);
    let mine: Vec<(tracing::Level, String)> = log
        .after(mark)
        .into_iter()
        .filter(|e| e.field("node") == "kept")
        .map(|e| (e.level, e.field("step").to_owned()))
        .collect();
    assert_eq!(
        mine,
        [
            (tracing::Level::INFO, "1".to_owned()),
            (tracing::Level::DEBUG, "2".to_owned())
        ]
    );
}

#[tokio::test]
async fn a_wait_that_ends_at_the_deadline_says_what_it_waited_for_and_what_the_node_did() {
    let log = events();
    let mark: Cursor = log.cursor();
    emit("taba.test.other", "failure", 1);
    emit("taba.test.other", "someone-else", 2);
    let waiting = tokio::spawn(async move {
        log.wait_within(
            mark,
            "taba.test.step",
            &[("node", "failure")],
            // The deadline under test: the only time-based wait, because it proves the failure.
            Duration::from_millis(200),
        )
        .await
    });
    let panic = waiting.await.unwrap_err().into_panic();
    let message = panic.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(
        message.contains("for the event taba.test.step node=failure"),
        "{message}"
    );
    assert!(
        message.contains("the latest events of node failure"),
        "{message}"
    );
    assert!(message.contains("taba.test.other"), "{message}");
    assert!(!message.contains("someone-else"), "{message}");
}

// ---- The contract of the names ----

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// A source of the node (not a test): the files that emit the events.
fn is_node_source(path: &Path) -> bool {
    let text = path.to_string_lossy().replace('\\', "/");
    !text.ends_with("/tests.rs") && !text.contains("/tests/")
}

/// The names waited for in the tests: the first `"taba.…"` literal after each `wait_after(` or
/// `wait_within(`.
fn waited_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for call in ["wait_after(", "wait_within("] {
        for (at, _) in text.match_indices(call) {
            let rest = &text[at + call.len()..];
            let end = rest.find(';').unwrap_or(rest.len());
            if let Some(start) = rest[..end].find("\"taba.") {
                let literal = &rest[start + 1..end];
                if let Some(close) = literal.find('"') {
                    names.push(literal[..close].to_owned());
                }
            }
        }
    }
    names
}

#[test]
fn every_event_a_test_waits_for_is_emitted_by_the_node_and_listed_in_doc_13() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&crate_dir.join("src"), &mut files);
    rust_files(&crate_dir.join("tests"), &mut files);
    let emitted: String = files
        .iter()
        .filter(|p| is_node_source(p))
        .map(|p| fs::read_to_string(p).unwrap())
        .collect();
    let docs: Vec<(PathBuf, String)> = [
        "doc/en-US/13-observability.md",
        "doc/pt-BR/13-observabilidade.md",
    ]
    .iter()
    .map(|p| {
        let path = root().join(p);
        let text = fs::read_to_string(&path).unwrap();
        (path, text)
    })
    .collect();

    let mut problems = Vec::new();
    for file in files.iter().filter(|p| !is_node_source(p)) {
        let text = fs::read_to_string(file).unwrap();
        for name in waited_names(&text) {
            if name.starts_with("taba.test.") {
                continue;
            }
            let shown = file.strip_prefix(crate_dir).unwrap_or(file).display();
            // `event.name = "…"`, or `"event.name" = "…"` (the spelling `tracing` needs with a `target:`).
            if !emitted.contains(&format!("event.name = \"{name}\""))
                && !emitted.contains(&format!("\"event.name\" = \"{name}\""))
            {
                problems.push(format!("{shown}: {name} is not emitted by the node"));
            }
            for (doc, text) in &docs {
                if !text.contains(&format!("`{name}`")) {
                    problems.push(format!("{shown}: {name} is missing from {}", doc.display()));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_names_waited_for_are_read_from_the_calls() {
    let text = r#"
        log.wait_after(mark, "taba.volatile.deleted", &[("node", &id)]).await;
        log.wait_within(
            mark,
            "taba.message.lost",
            &[],
            Duration::from_secs(1),
        ).await;
        log.wait_after(mark, name, &[]).await; let x = "taba.not.this";
    "#;
    assert_eq!(
        waited_names(text),
        ["taba.volatile.deleted", "taba.message.lost"]
    );
}
