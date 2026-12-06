//! The bytes a Kafka client sends before (and after) it is authenticated: the frames and request headers, the
//! primitive fields every request is read with, the subscription of a `JoinGroup`, the SASL messages and the record
//! batches a `ListOffsets` scans.
#![no_main]

use libfuzzer_sys::fuzz_target;
use taba_node::gateway::kafka::apis::{fetch, meta, flexible};
use taba_node::gateway::kafka::codec::{Reader, RequestHeader, frame_size};
use taba_node::gateway::kafka::groups::subscription_topics;

fuzz_target!(|data: &[u8]| {
    let _ = frame_size(data, 1 << 20);
    let mut r = Reader::new(data);
    let _ = RequestHeader::read(&mut r, flexible);
    for compact in [false, true] {
        let mut r = Reader::new(data);
        let _ = r.array(compact, |r| {
            let _ = r.nullable_string(compact)?;
            let _ = r.nullable_bytes(compact)?;
            r.tags_if(compact)?;
            r.i64()
        });
    }
    let _ = subscription_topics(data);
    let _ = meta::plain_password(data);
    let _ = meta::sasl_handshake(data);
    let _ = meta::sasl_authenticate(1, data, |_| None);
    let _ = fetch::first_offset_at(data, 0);
});
