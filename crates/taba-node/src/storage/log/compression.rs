//! Compressed record batches (D349): a client may send a RecordBatch v2 whose records are compressed (gzip, snappy,
//! lz4 or zstd in the low bits of `attributes`, as Kafka writes them); the node stores it **without compression**, so
//! the format on disk, the reads by offset, the compaction and the backup do not change (D291). [`decompress`] turns
//! the batch into the same header with the records written out: the attributes lose the codec, and the length and
//! the CRC are new. Offsets, timestamps, the producer and the sequence stay.
//!
//! It reads bytes a client sent before anything else looks at them: the CRC is checked first, the output is bounded
//! (`max_size`, against a small batch that inflates to gigabytes), it has a fuzz target
//! (`fuzz/fuzz_targets/stream_batch.rs`, D228) and never panics on any input.

use std::io::Read;

use super::batch::{
    self, ATTRIBUTES_AT, BatchError, COMPRESSION_MASK, CONTROL, CRC_AT, HEADER_LEN, LENGTH_PREFIX,
    TRANSACTIONAL,
};

/// The codecs of the `attributes` of a batch.
pub const GZIP: i16 = 1;
pub const SNAPPY: i16 = 2;
pub const LZ4: i16 = 3;
pub const ZSTD: i16 = 4;

/// The header of the snappy framing of the Java client (xerial): magic, version and compatible version, then blocks
/// of a big-endian length and a raw snappy block.
const XERIAL_MAGIC: [u8; 8] = [0x82, b'S', b'N', b'A', b'P', b'P', b'Y', 0];
const XERIAL_HEADER: usize = 16;

/// The batch at `buf` (exactly one batch) without compression, or `None` when it is not compressed or is not a batch
/// this step should touch (wrong length, a transactional or control batch, which [`batch::validate`] refuses with its
/// own reason). A codec Taba does not know is [`BatchError::Compressed`]; records that do not decompress are
/// [`BatchError::BadCompression`]; a batch that would be larger than `max_size` once written out is
/// [`BatchError::TooLarge`].
pub fn decompress(buf: &[u8], max_size: usize) -> Result<Option<Vec<u8>>, BatchError> {
    let header = batch::parse_header(buf)?;
    if header.size != buf.len() {
        return Ok(None);
    }
    let codec = header.attributes & COMPRESSION_MASK;
    if codec == 0 || header.attributes & (TRANSACTIONAL | CONTROL) != 0 {
        return Ok(None);
    }
    batch::check_crc(buf, &header)?;
    let limit = max_size.saturating_sub(HEADER_LEN);
    let compressed = &buf[HEADER_LEN..];
    let records = match codec {
        GZIP => read_bounded(flate2::read::MultiGzDecoder::new(compressed), limit)?,
        SNAPPY => snappy(compressed, limit)?,
        LZ4 => read_bounded(lz4_flex::frame::FrameDecoder::new(compressed), limit)?,
        ZSTD => {
            let mut source = compressed;
            let decoder = ruzstd::decoding::StreamingDecoder::new(&mut source)
                .map_err(|_| BatchError::BadCompression("not a zstd frame"))?;
            read_bounded(decoder, limit)?
        }
        other => return Err(BatchError::Compressed(other)),
    };
    let mut out = Vec::with_capacity(HEADER_LEN + records.len());
    out.extend_from_slice(&buf[..HEADER_LEN]);
    out.extend_from_slice(&records);
    let length = i32::try_from(out.len() - LENGTH_PREFIX).map_err(|_| BatchError::TooLarge)?;
    out[8..12].copy_from_slice(&length.to_be_bytes());
    let attributes = header.attributes & !COMPRESSION_MASK;
    out[ATTRIBUTES_AT..ATTRIBUTES_AT + 2].copy_from_slice(&attributes.to_be_bytes());
    let crc = batch::crc32c(&out[ATTRIBUTES_AT..]);
    out[CRC_AT..CRC_AT + 4].copy_from_slice(&crc.to_be_bytes());
    Ok(Some(out))
}

/// Everything the reader gives, refused above `limit` bytes.
fn read_bounded(reader: impl Read, limit: usize) -> Result<Vec<u8>, BatchError> {
    let mut out = Vec::new();
    let cap = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    reader
        .take(cap)
        .read_to_end(&mut out)
        .map_err(|_| BatchError::BadCompression("the records do not decompress"))?;
    if out.len() > limit {
        return Err(BatchError::TooLarge);
    }
    Ok(out)
}

/// Snappy as Kafka clients write it: the xerial framing of the Java client, or one raw block (librdkafka and others).
fn snappy(data: &[u8], limit: usize) -> Result<Vec<u8>, BatchError> {
    let bad = || BatchError::BadCompression("the snappy records do not decompress");
    let mut decoder = snap::raw::Decoder::new();
    let mut block = |raw: &[u8], out: &mut Vec<u8>| -> Result<(), BatchError> {
        let len = snap::raw::decompress_len(raw).map_err(|_| bad())?;
        if out.len().saturating_add(len) > limit {
            return Err(BatchError::TooLarge);
        }
        let at = out.len();
        out.resize(at + len, 0);
        let written = decoder.decompress(raw, &mut out[at..]).map_err(|_| bad())?;
        out.truncate(at + written);
        Ok(())
    };
    let mut out = Vec::new();
    if data.len() >= XERIAL_HEADER && data[..8] == XERIAL_MAGIC {
        let mut rest = &data[XERIAL_HEADER..];
        while !rest.is_empty() {
            if rest.len() < 4 {
                return Err(bad());
            }
            let len = u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
            let raw = rest.get(4..4usize.saturating_add(len)).ok_or_else(bad)?;
            block(raw, &mut out)?;
            rest = &rest[4 + len..];
        }
    } else {
        block(data, &mut out)?;
    }
    Ok(out)
}
