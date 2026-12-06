use super::*;

/// UC: UC-BKP-005
#[test]
fn the_key_layout_follows_the_documented_one() {
    assert_eq!(topic("pedidos"), "topics/pedidos.json");
    assert_eq!(token("t-1"), "tokens/t-1.json");
    assert_eq!(node("n-1"), "nodes/n-1.json");
    assert_eq!(node_id_of("nodes/n-1.json"), Some("n-1"));
    assert_eq!(node_id_of("tokens/n-1.json"), None);
    let seg = segment("pedidos", "tid-1", "0198-aaaa", "node-9", 7);
    assert_eq!(seg, "messages/pedidos/tid-1/0198-aaaa_node-9_000007.seg");
    assert_eq!(first_id_of(&seg), Some("0198-aaaa"));
    assert_eq!(writer_of(&seg), Some("node-9"));
    assert_eq!(topic_of(&seg), Some(("pedidos", "tid-1")));
    let jrn = journal("pedidos", "tid-1", 42, "node-9", 8);
    assert_eq!(
        jrn,
        "journal/pedidos/tid-1/0000000000000042_node-9_000008.jrn"
    );
    assert_eq!(topic_of(&jrn), Some(("pedidos", "tid-1")));
}

/// UC: UC-BKP-005, UC-LOG-040
#[test]
fn a_stream_segment_name_says_what_it_covers() {
    let segment = StreamSegment {
        first: 100,
        last: 249,
        newest: 1_765_000_000_000,
        epoch: 3,
    };
    let key = stream_segment("events", "tid-1", 2, segment);
    assert_eq!(
        key,
        "streams/events/tid-1/2/00000000000000000100_249_1765000000000_3.seg"
    );
    assert_eq!(parse_stream_segment(&key), Some(segment));
    let offsets = stream_offsets("events", "tid-1", 2);
    assert_eq!(offsets, "streams/events/tid-1/2/offsets.json");
    assert_eq!(parse_stream_segment(&offsets), None);
    assert_eq!(parse_stream_segment("streams/e/t/0/5_4_1_1.seg"), None);
    assert!(key.starts_with(&partition_prefix("events", "tid-1", 2)));
    assert!(key.starts_with(&stream_prefix("events", "tid-1")));
}

/// UC: UC-BKP-005
#[test]
fn segments_of_a_recreated_topic_do_not_share_a_prefix_with_the_old_one() {
    assert_ne!(
        segments_prefix("orders", "old"),
        segments_prefix("orders", "new")
    );
    assert!(segments_prefix("orders", "old").starts_with(&topic_messages_prefix("orders")));
    assert!(journals_prefix("orders", "old").starts_with(&topic_journal_prefix("orders")));
}
