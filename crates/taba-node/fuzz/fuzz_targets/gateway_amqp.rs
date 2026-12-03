//! The bytes an AMQP 0-9-1 client sends before (and after) it is authenticated: frames, methods with their field
//! tables, content headers and the SASL response of `connection.start-ok`.
#![no_main]

use libfuzzer_sys::fuzz_target;
use taba_node::gateway::amqp::codec::{ContentHeader, Frame, Method};
use taba_node::gateway::amqp::connection::password;

fuzz_target!(|data: &[u8]| {
    let mut rest = data;
    while let Ok(Some((frame, used))) = Frame::parse(rest, 131_072) {
        let _ = Method::decode(&frame.payload);
        let _ = ContentHeader::decode(&frame.payload);
        rest = &rest[used..];
    }
    let _ = Method::decode(data);
    let _ = ContentHeader::decode(data);
    let _ = password("PLAIN", data);
    let _ = password("AMQPLAIN", data);
});
