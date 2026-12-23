use super::*;
use crate::engine::log::{Isolation, ReadRequest, StreamRules};

/// UC: UC-LOG-027
#[tokio::test]
async fn a_stream_call_that_cannot_be_read_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let streams = Streams::new(
        dir.path(),
        "n".into(),
        StreamRules::default(),
        Arc::new(crate::core::clock::SystemClock),
    );
    let error = serve_call(&streams, serde_json::json!({ "op": "nothing" }))
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::ValidationInvalidBody);
}

/// UC: UC-LOG-027
#[test]
fn a_long_polling_read_waits_longer_than_a_plain_call() {
    let read = StreamCall::Read(ReadRequest {
        topic: "t".into(),
        topic_id: "id".into(),
        partition: 0,
        position: crate::engine::log::Position::Earliest,
        max_records: 10,
        max_bytes: 1024,
        wait_ms: 2_000,
        isolation: Isolation::Committed,
        raw: false,
    });
    assert_eq!(wait_of(&read), Duration::from_secs(2));
    let info = StreamCall::Info {
        topic: "t".into(),
        topic_id: "id".into(),
        partition: 0,
    };
    assert_eq!(wait_of(&info), Duration::ZERO);
}
