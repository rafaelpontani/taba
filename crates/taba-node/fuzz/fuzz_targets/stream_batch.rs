//! The bytes of a stream batch (RecordBatch v2) that a client or a replica sends: the header, the CRC and every
//! record with its headers (D291). Nothing here may panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use taba_node::storage::log::batch::{self, Batches, Records};

fuzz_target!(|data: &[u8]| {
    let _ = batch::validate(data, 1 << 20);
    for item in Batches::new(data) {
        let Ok((header, bytes)) = item else { break };
        let _ = batch::validate_stored(bytes, &header);
        for record in Records::of_batch(bytes) {
            if record.is_err() {
                break;
            }
        }
    }
});
