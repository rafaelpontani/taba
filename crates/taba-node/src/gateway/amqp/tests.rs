use super::*;
use crate::gateway::backend::Failure;

fn failure(status: u16) -> Failure {
    Failure {
        status,
        code: "x".into(),
        message: "m".into(),
        retry_after: None,
    }
}

/// UC: UC-GTW-037
#[test]
fn a_failure_of_the_client_api_becomes_the_reply_code_rabbitmq_would_send() {
    let cases = [
        (401, code::ACCESS_REFUSED, false),
        (403, code::ACCESS_REFUSED, false),
        (404, code::NOT_FOUND, false),
        (400, code::PRECONDITION_FAILED, false),
        (409, code::PRECONDITION_FAILED, false),
        (429, code::RESOURCE_ERROR, false),
        (503, code::RESOURCE_ERROR, false),
        (500, code::INTERNAL_ERROR, true),
    ];
    for (status, expected, connection) in cases {
        let e = AmqpError::from(failure(status));
        assert_eq!((e.code, e.connection), (expected, connection), "{status}");
    }
}
