//! The bytes of a stream batch (RecordBatch v2) that a client or a replica sends: the header, the CRC, every record
//! with its headers (D291) and the records of a compressed batch under each codec (D349). Nothing here may panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use taba_node::storage::log::batch::{self, Batches, Records};
use taba_node::storage::log::compression;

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
    let _ = compression::decompress(data, 1 << 20);
    // The same bytes with a length and a CRC that match, so the codecs themselves read what the fuzzer wrote.
    if data.len() >= batch::HEADER_LEN && data.len() < 1 << 20 {
        let mut fixed = data.to_vec();
        let length = (fixed.len() - batch::LENGTH_PREFIX) as i32;
        fixed[8..12].copy_from_slice(&length.to_be_bytes());
        fixed[16] = 2;
        let crc = batch::crc32c(&fixed[21..]);
        fixed[17..21].copy_from_slice(&crc.to_be_bytes());
        if let Ok(Some(plain)) = compression::decompress(&fixed, 1 << 20) {
            let _ = batch::validate(&plain, 1 << 20);
        }
    }
});
