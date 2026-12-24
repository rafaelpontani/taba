//! Tests of the list of transactions (doc 55).

use super::summary::{Origin, Stage, Summary, sort};

fn one(id: &str, stage: Stage, since_ms: u64) -> Summary {
    Summary {
        id: id.into(),
        origin: Origin::Native,
        stage,
        since_ms,
        expires_ms: None,
        topics: Vec::new(),
        settled: None,
        published: None,
        reason: None,
    }
}

/// UC: UC-TRX-025
#[test]
fn what_is_in_progress_is_never_cut_by_what_ended() {
    let mut found = vec![
        one("old", Stage::Committed, 1),
        one("new", Stage::Aborted, 9),
        one("young", Stage::Open, 8),
        one("stuck", Stage::Committing, 2),
    ];
    sort(&mut found, 3);
    let ids: Vec<&str> = found.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["stuck", "young", "new"]);
}
