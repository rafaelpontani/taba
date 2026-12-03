use serde_json::json;

use super::*;

/// UC: UC-GTW-032
#[test]
fn the_identity_reads_permissions_and_prefixes_like_the_client_api() {
    let limited = Identity::from_me(&json!({
        "id": "t1", "permissions": ["consume"], "topicPrefixes": ["team-a."]
    }));
    assert!(limited.may_consume("team-a.orders"));
    assert!(!limited.may_consume("team-b.orders"));
    assert!(!limited.allows("publish"));
    let root = Identity::from_me(&json!({
        "id": null, "permissions": ["publish", "consume", "create", "manage", "admin"], "topicPrefixes": []
    }));
    assert!(root.may_consume("anything"));
    assert_eq!(root.id, None);
}
