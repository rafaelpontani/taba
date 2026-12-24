//! The record batch of a stream: Kafka's RecordBatch v2, byte for byte (D291).
//!
//! ```text
//! baseOffset int64 | batchLength int32 | partitionLeaderEpoch int32 | magic int8 (2) | crc uint32 (CRC-32C)
//! attributes int16 | lastOffsetDelta int32 | baseTimestamp int64 | maxTimestamp int64 | producerId int64
//! producerEpoch int16 | baseSequence int32 | recordCount int32 | records...
//! ```
//!
//! The CRC covers everything from `attributes` to the end, so the primary writes the base offset and the leader epoch
//! into the header without computing it again. A record is `length varint | attributes int8 | timestampDelta varlong |
//! offsetDelta varint | key | value | headers`, every length a zigzag varint and `-1` for null.
//!
//! The decoder reads bytes a client sent before anything else looks at them: it has a fuzz target
//! (`fuzz/fuzz_targets/stream_batch.rs`, D228) and never panics on any input.

use std::fmt;

/// Bytes of the batch header, before the first record.
pub const HEADER_LEN: usize = 61;
/// Bytes needed to know the batch's total length (`baseOffset` and `batchLength`).
pub const LENGTH_PREFIX: usize = 12;
/// The only format accepted.
pub const MAGIC: i8 = 2;
/// Producer id of a batch without an idempotent producer.
pub const NO_PRODUCER_ID: i64 = -1;

const LEADER_EPOCH_AT: usize = 12;
const MAGIC_AT: usize = 16;
pub(crate) const CRC_AT: usize = 17;
pub(crate) const ATTRIBUTES_AT: usize = 21;
const LAST_OFFSET_DELTA_AT: usize = 23;
const BASE_TIMESTAMP_AT: usize = 27;
const MAX_TIMESTAMP_AT: usize = 35;
const PRODUCER_ID_AT: usize = 43;
const PRODUCER_EPOCH_AT: usize = 51;
const BASE_SEQUENCE_AT: usize = 53;
const RECORD_COUNT_AT: usize = 57;

pub(crate) const COMPRESSION_MASK: i16 = 0x07;
pub(crate) const TRANSACTIONAL: i16 = 0x10;
pub(crate) const CONTROL: i16 = 0x20;

/// Why a batch was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchError {
    /// Fewer bytes than the header or than `batchLength` says.
    Truncated,
    /// `batchLength` below the header or above the limit.
    BadLength(i64),
    BadMagic(i8),
    BadCrc {
        expected: u32,
        actual: u32,
    },
    /// A compressed batch (D307): the codec in the attributes.
    Compressed(i16),
    /// A batch of a transaction, where there is none.
    Transactional,
    /// A control batch: only the node writes them.
    Control,
    /// The records do not match the header (count, deltas, lengths).
    BadRecords(&'static str),
    /// The records of a compressed batch do not decompress with its codec (D349).
    BadCompression(&'static str),
    /// A compressed batch larger than the limit once its records are written out (D349).
    TooLarge,
}

impl fmt::Display for BatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "the batch is truncated"),
            Self::BadLength(n) => write!(f, "invalid batch length {n}"),
            Self::BadMagic(m) => write!(
                f,
                "unsupported batch format (magic {m}); only RecordBatch v2"
            ),
            Self::BadCrc { expected, actual } => {
                write!(
                    f,
                    "batch CRC mismatch (header {expected:#010x}, computed {actual:#010x})"
                )
            }
            Self::Compressed(codec) => {
                write!(f, "compressed batches are not supported (codec {codec})")
            }
            Self::Transactional => write!(f, "a transactional batch needs its transaction"),
            Self::Control => write!(f, "a control batch is written only by the node"),
            Self::BadRecords(why) => write!(f, "invalid records: {why}"),
            Self::BadCompression(why) => write!(f, "invalid compressed records: {why}"),
            Self::TooLarge => write!(f, "the batch is larger than the limit once decompressed"),
        }
    }
}

impl std::error::Error for BatchError {}

/// The header fields of a batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchHeader {
    pub base_offset: i64,
    /// Total bytes of the batch, header included.
    pub size: usize,
    pub leader_epoch: i32,
    pub attributes: i16,
    pub last_offset_delta: i32,
    pub base_timestamp: i64,
    pub max_timestamp: i64,
    pub producer_id: i64,
    pub producer_epoch: i16,
    pub base_sequence: i32,
    pub record_count: i32,
}

impl BatchHeader {
    /// Offset of the batch's last record.
    pub fn last_offset(&self) -> i64 {
        self.base_offset + i64::from(self.last_offset_delta)
    }

    /// The timestamp of a record of this batch. The producer chose both parts, so a sum that does not fit stays at
    /// the limit.
    pub fn record_timestamp(&self, delta: i64) -> i64 {
        self.base_timestamp.saturating_add(delta)
    }

    pub fn is_transactional(&self) -> bool {
        self.attributes & TRANSACTIONAL != 0
    }

    /// The marker of the end of a transaction.
    pub fn is_control(&self) -> bool {
        self.attributes & CONTROL != 0
    }

    /// Records in the batch, as the offsets count them.
    pub fn offset_count(&self) -> u64 {
        u64::try_from(self.last_offset_delta).unwrap_or(0) + 1
    }
}

fn i16_at(b: &[u8], at: usize) -> i16 {
    i16::from_be_bytes([b[at], b[at + 1]])
}

fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn i64_at(b: &[u8], at: usize) -> i64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[at..at + 8]);
    i64::from_be_bytes(a)
}

/// The total length of the batch that starts at `buf`, from its first 12 bytes; `None` with fewer bytes.
pub fn batch_size(buf: &[u8]) -> Option<Result<usize, BatchError>> {
    if buf.len() < LENGTH_PREFIX {
        return None;
    }
    let length = i64::from(i32_at(buf, 8));
    if length < (HEADER_LEN - LENGTH_PREFIX) as i64 {
        return Some(Err(BatchError::BadLength(length)));
    }
    Some(Ok(LENGTH_PREFIX + length as usize))
}

/// Reads the header of the batch at the start of `buf` without checking the CRC or the records: the read path, over
/// bytes the node itself wrote and checked.
pub fn parse_header(buf: &[u8]) -> Result<BatchHeader, BatchError> {
    if buf.len() < HEADER_LEN {
        return Err(BatchError::Truncated);
    }
    let size = batch_size(buf).ok_or(BatchError::Truncated)??;
    let magic = buf[MAGIC_AT] as i8;
    if magic != MAGIC {
        return Err(BatchError::BadMagic(magic));
    }
    Ok(BatchHeader {
        base_offset: i64_at(buf, 0),
        size,
        leader_epoch: i32_at(buf, LEADER_EPOCH_AT),
        attributes: i16_at(buf, ATTRIBUTES_AT),
        last_offset_delta: i32_at(buf, LAST_OFFSET_DELTA_AT),
        base_timestamp: i64_at(buf, BASE_TIMESTAMP_AT),
        max_timestamp: i64_at(buf, MAX_TIMESTAMP_AT),
        producer_id: i64_at(buf, PRODUCER_ID_AT),
        producer_epoch: i16_at(buf, PRODUCER_EPOCH_AT),
        base_sequence: i32_at(buf, BASE_SEQUENCE_AT),
        record_count: i32_at(buf, RECORD_COUNT_AT),
    })
}

/// CRC-32C (Castagnoli), the checksum of RecordBatch v2; uses the CPU instruction where there is one.
pub fn crc32c(data: &[u8]) -> u32 {
    crc_fast::checksum(crc_fast::CrcAlgorithm::Crc32Iscsi, data) as u32
}

/// Checks the CRC of the batch at the start of `buf` (exactly one batch's bytes or more).
pub fn check_crc(buf: &[u8], header: &BatchHeader) -> Result<(), BatchError> {
    if buf.len() < header.size {
        return Err(BatchError::Truncated);
    }
    let expected = i32_at(buf, CRC_AT) as u32;
    let actual = crc32c(&buf[ATTRIBUTES_AT..header.size]);
    if expected != actual {
        return Err(BatchError::BadCrc { expected, actual });
    }
    Ok(())
}

/// Full check of one batch that a client sent: exactly `buf`, magic, CRC, no compression, not a control batch, and
/// every record well formed with the deltas `0..n`. `max_size` bounds `batchLength`.
pub fn validate(buf: &[u8], max_size: usize) -> Result<BatchHeader, BatchError> {
    let header = parse_header(buf)?;
    if header.size > max_size {
        return Err(BatchError::BadLength(header.size as i64));
    }
    if header.size != buf.len() {
        return Err(if header.size > buf.len() {
            BatchError::Truncated
        } else {
            BatchError::BadRecords("bytes after the batch")
        });
    }
    validate_stored(buf, &header)?;
    if header.attributes & COMPRESSION_MASK != 0 {
        return Err(BatchError::Compressed(header.attributes & COMPRESSION_MASK));
    }
    if header.is_control() {
        return Err(BatchError::Control);
    }
    if header.is_transactional() && header.producer_id < 0 {
        return Err(BatchError::Transactional);
    }
    let count = usize::try_from(header.record_count)
        .map_err(|_| BatchError::BadRecords("negative record count"))?;
    if count == 0 {
        return Err(BatchError::BadRecords("a batch without records"));
    }
    if i64::from(header.last_offset_delta) != count as i64 - 1 {
        return Err(BatchError::BadRecords(
            "lastOffsetDelta does not match the record count",
        ));
    }
    let mut seen = 0usize;
    for record in Records::new(&buf[HEADER_LEN..]) {
        let record = record?;
        if record.offset_delta != seen as i32 {
            return Err(BatchError::BadRecords("offset deltas are not 0, 1, 2..."));
        }
        seen += 1;
        if seen > count {
            break;
        }
    }
    if seen != count {
        return Err(BatchError::BadRecords(
            "the record count does not match the records",
        ));
    }
    Ok(header)
}

/// The check of a batch read back from disk or received from a primary: magic and CRC only.
pub fn validate_stored(buf: &[u8], header: &BatchHeader) -> Result<(), BatchError> {
    check_crc(buf, header)
}

/// The batch with only the records `keep` accepts (compaction, doc 53): the header stays (base offset, leader epoch,
/// `lastOffsetDelta`, timestamps, producer), so the offsets do not move; the record count, the length and the CRC are
/// new. A batch left without any record stays as a bare header, so the log keeps no hole. `None` when every record is
/// kept.
pub fn retain(
    batch: &[u8],
    header: &BatchHeader,
    mut keep: impl FnMut(&Record<'_>) -> bool,
) -> Result<Option<(Vec<u8>, u32)>, BatchError> {
    let mut rest = batch
        .get(HEADER_LEN..header.size)
        .ok_or(BatchError::Truncated)?;
    let mut out = batch[..HEADER_LEN].to_vec();
    let (mut kept, mut removed) = (0i32, 0u32);
    while !rest.is_empty() {
        let before = rest;
        let record = decode_record(&mut rest)?;
        if keep(&record) {
            out.extend_from_slice(&before[..before.len() - rest.len()]);
            kept += 1;
        } else {
            removed += 1;
        }
    }
    if removed == 0 {
        return Ok(None);
    }
    close(&mut out, kept, header.attributes);
    Ok(Some((out, removed)))
}

/// Writes the length, the record count, the attributes and the CRC of a batch whose records changed.
fn close(out: &mut [u8], records: i32, attributes: i16) {
    let length = (out.len() - LENGTH_PREFIX) as i32;
    out[8..12].copy_from_slice(&length.to_be_bytes());
    out[ATTRIBUTES_AT..LAST_OFFSET_DELTA_AT].copy_from_slice(&attributes.to_be_bytes());
    out[RECORD_COUNT_AT..HEADER_LEN].copy_from_slice(&records.to_be_bytes());
    let crc = crc32c(&out[ATTRIBUTES_AT..]);
    out[CRC_AT..ATTRIBUTES_AT].copy_from_slice(&crc.to_be_bytes());
}

/// The batch as if its transaction had never been one: with `keep`, a plain batch of the same records; without, a bare
/// header, so the offsets do not move and the log keeps no hole.
pub fn settled(batch: &[u8], header: &BatchHeader, keep: bool) -> Vec<u8> {
    let (size, records) = if keep {
        (header.size, header.record_count)
    } else {
        (HEADER_LEN, 0)
    };
    let mut out = batch[..size].to_vec();
    close(
        &mut out,
        records,
        header.attributes & !(TRANSACTIONAL | CONTROL),
    );
    out
}

/// Whole batches whose transactions all ended, for a reader that knows nothing about them: without the markers and the
/// batches `aborted` says, and the others as plain ones.
pub fn settle(
    bytes: Vec<u8>,
    aborted: impl Fn(&BatchHeader) -> bool,
) -> Result<Vec<u8>, BatchError> {
    let touched = |h: &BatchHeader| h.is_transactional() || h.is_control();
    let mut any = false;
    for item in Batches::new(&bytes) {
        any |= touched(&item?.0);
    }
    if !any {
        return Ok(bytes);
    }
    let mut out = Vec::with_capacity(bytes.len());
    for item in Batches::new(&bytes) {
        let (header, batch) = item?;
        if touched(&header) {
            let keep = !header.is_control() && !aborted(&header);
            out.extend_from_slice(&settled(batch, &header, keep));
        } else {
            out.extend_from_slice(batch);
        }
    }
    Ok(out)
}

/// The marker of the end of a transaction, as Kafka writes it: a control batch with one record, whose key is the version
/// and the type and whose value is the version and the epoch of the coordinator.
pub fn marker(producer_id: i64, epoch: i16, commit: bool, timestamp: i64) -> Vec<u8> {
    let mut key = [0u8; 4];
    key[2..].copy_from_slice(&i16::from(commit).to_be_bytes());
    let record = NewRecord {
        timestamp,
        key: Some(&key),
        value: Some(&[0u8; 6]),
        headers: Vec::new(),
    };
    let producer = Producer {
        id: producer_id,
        epoch,
        base_sequence: -1,
    };
    let mut out = encode(&[record], Some(producer));
    close(&mut out, 1, TRANSACTIONAL | CONTROL);
    out
}

/// Whether the marker is of a commit; `None` when it is not a marker this version knows.
pub fn marker_commits(batch: &[u8]) -> Option<bool> {
    let record = Records::of_batch(batch).next()?.ok()?;
    match record.key? {
        [_, _, 0, 0, ..] => Some(false),
        [_, _, 0, 1, ..] => Some(true),
        _ => None,
    }
}

/// Marks a batch that was just encoded as part of a transaction.
pub fn make_transactional(batch: &mut [u8]) {
    let records = i32_at(batch, RECORD_COUNT_AT);
    let attributes = i16_at(batch, ATTRIBUTES_AT) | TRANSACTIONAL;
    close(batch, records, attributes);
}

/// Writes the base offset into the header (outside the CRC).
pub fn set_base_offset(buf: &mut [u8], offset: i64) {
    buf[0..8].copy_from_slice(&offset.to_be_bytes());
}

/// Writes the leader epoch into the header (outside the CRC).
pub fn set_leader_epoch(buf: &mut [u8], epoch: i32) {
    buf[LEADER_EPOCH_AT..LEADER_EPOCH_AT + 4].copy_from_slice(&epoch.to_be_bytes());
}

/// One header of a record. The value may be null.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header<'a> {
    pub key: &'a [u8],
    pub value: Option<&'a [u8]>,
}

/// One record, borrowed from the batch's bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record<'a> {
    pub offset_delta: i32,
    pub timestamp_delta: i64,
    pub key: Option<&'a [u8]>,
    pub value: Option<&'a [u8]>,
    pub headers: Vec<Header<'a>>,
}

/// Iterates the records of a batch (the bytes after the header). Stops at the first malformed record with an error.
pub struct Records<'a> {
    rest: &'a [u8],
    failed: bool,
}

impl<'a> Records<'a> {
    pub fn new(records: &'a [u8]) -> Self {
        Self {
            rest: records,
            failed: false,
        }
    }

    /// The records of a whole batch (header included).
    pub fn of_batch(batch: &'a [u8]) -> Self {
        Self::new(batch.get(HEADER_LEN..).unwrap_or_default())
    }
}

impl<'a> Iterator for Records<'a> {
    type Item = Result<Record<'a>, BatchError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed || self.rest.is_empty() {
            return None;
        }
        let result = decode_record(&mut self.rest);
        if result.is_err() {
            self.failed = true;
        }
        Some(result)
    }
}

fn decode_record<'a>(rest: &mut &'a [u8]) -> Result<Record<'a>, BatchError> {
    let length = read_varint(rest)?;
    let length =
        usize::try_from(length).map_err(|_| BatchError::BadRecords("negative record length"))?;
    if length > rest.len() {
        return Err(BatchError::BadRecords("record longer than the batch"));
    }
    let (mut body, after) = rest.split_at(length);
    *rest = after;
    let _attributes = take(&mut body, 1)?;
    let timestamp_delta = read_varlong(&mut body)?;
    let offset_delta = read_varint(&mut body)?;
    let key = read_bytes(&mut body)?;
    let value = read_bytes(&mut body)?;
    let count = read_varint(&mut body)?;
    let count =
        usize::try_from(count).map_err(|_| BatchError::BadRecords("negative header count"))?;
    if count > body.len() {
        return Err(BatchError::BadRecords("more headers than bytes"));
    }
    let mut headers = Vec::with_capacity(count);
    for _ in 0..count {
        let key =
            read_bytes(&mut body)?.ok_or(BatchError::BadRecords("a header with a null key"))?;
        let value = read_bytes(&mut body)?;
        headers.push(Header { key, value });
    }
    if !body.is_empty() {
        return Err(BatchError::BadRecords("bytes left inside a record"));
    }
    Ok(Record {
        offset_delta,
        timestamp_delta,
        key,
        value,
        headers,
    })
}

fn take<'a>(rest: &mut &'a [u8], n: usize) -> Result<&'a [u8], BatchError> {
    if rest.len() < n {
        return Err(BatchError::BadRecords("record truncated"));
    }
    let (head, tail) = rest.split_at(n);
    *rest = tail;
    Ok(head)
}

fn read_bytes<'a>(rest: &mut &'a [u8]) -> Result<Option<&'a [u8]>, BatchError> {
    let length = read_varint(rest)?;
    if length < 0 {
        return if length == -1 {
            Ok(None)
        } else {
            Err(BatchError::BadRecords("negative length"))
        };
    }
    take(rest, length as usize).map(Some)
}

fn read_unsigned(rest: &mut &[u8], max_bytes: usize) -> Result<u64, BatchError> {
    let mut value = 0u64;
    for i in 0..max_bytes {
        let byte = *rest
            .first()
            .ok_or(BatchError::BadRecords("varint truncated"))?;
        *rest = &rest[1..];
        value |= u64::from(byte & 0x7f) << (7 * i);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(BatchError::BadRecords("varint too long"))
}

fn read_varint(rest: &mut &[u8]) -> Result<i32, BatchError> {
    let raw = read_unsigned(rest, 5)?;
    let raw = u32::try_from(raw).map_err(|_| BatchError::BadRecords("varint out of range"))?;
    Ok(((raw >> 1) as i32) ^ -((raw & 1) as i32))
}

fn read_varlong(rest: &mut &[u8]) -> Result<i64, BatchError> {
    let raw = read_unsigned(rest, 10)?;
    Ok(((raw >> 1) as i64) ^ -((raw & 1) as i64))
}

fn write_unsigned(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn write_varint(out: &mut Vec<u8>, value: i32) {
    write_unsigned(out, u64::from(((value << 1) ^ (value >> 31)) as u32));
}

fn write_varlong(out: &mut Vec<u8>, value: i64) {
    write_unsigned(out, ((value << 1) ^ (value >> 63)) as u64);
}

fn write_bytes(out: &mut Vec<u8>, bytes: Option<&[u8]>) {
    match bytes {
        None => write_varint(out, -1),
        Some(b) => {
            write_varint(out, b.len() as i32);
            out.extend_from_slice(b);
        }
    }
}

/// A record to encode.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewRecord<'a> {
    pub timestamp: i64,
    pub key: Option<&'a [u8]>,
    pub value: Option<&'a [u8]>,
    pub headers: Vec<(&'a [u8], Option<&'a [u8]>)>,
}

/// The idempotent producer of a batch (D298): id, epoch and the sequence of the batch's first record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Producer {
    pub id: i64,
    pub epoch: i16,
    pub base_sequence: i32,
}

/// Encodes a RecordBatch v2 with base offset 0 and leader epoch -1 (the primary fills both in). The JSON publish path
/// and the tests build their batches here; the connectors build the same bytes.
pub fn encode(records: &[NewRecord<'_>], producer: Option<Producer>) -> Vec<u8> {
    let base_timestamp = records.iter().map(|r| r.timestamp).min().unwrap_or(0);
    let max_timestamp = records.iter().map(|r| r.timestamp).max().unwrap_or(0);
    let mut out = Vec::with_capacity(
        HEADER_LEN
            + records
                .iter()
                .map(|r| r.value.map_or(0, <[u8]>::len) + 32)
                .sum::<usize>(),
    );
    out.resize(HEADER_LEN, 0);
    let mut record = Vec::new();
    for (delta, r) in records.iter().enumerate() {
        record.clear();
        record.push(0);
        write_varlong(&mut record, r.timestamp - base_timestamp);
        write_varint(&mut record, delta as i32);
        write_bytes(&mut record, r.key);
        write_bytes(&mut record, r.value);
        write_varint(&mut record, r.headers.len() as i32);
        for (key, value) in &r.headers {
            write_bytes(&mut record, Some(key));
            write_bytes(&mut record, *value);
        }
        write_varint(&mut out, record.len() as i32);
        out.extend_from_slice(&record);
    }
    let producer = producer.unwrap_or(Producer {
        id: NO_PRODUCER_ID,
        epoch: -1,
        base_sequence: -1,
    });
    let length = (out.len() - LENGTH_PREFIX) as i32;
    out[8..12].copy_from_slice(&length.to_be_bytes());
    out[LEADER_EPOCH_AT..MAGIC_AT].copy_from_slice(&(-1i32).to_be_bytes());
    out[MAGIC_AT] = MAGIC as u8;
    out[ATTRIBUTES_AT..LAST_OFFSET_DELTA_AT].copy_from_slice(&0i16.to_be_bytes());
    out[LAST_OFFSET_DELTA_AT..BASE_TIMESTAMP_AT]
        .copy_from_slice(&(records.len().saturating_sub(1) as i32).to_be_bytes());
    out[BASE_TIMESTAMP_AT..MAX_TIMESTAMP_AT].copy_from_slice(&base_timestamp.to_be_bytes());
    out[MAX_TIMESTAMP_AT..PRODUCER_ID_AT].copy_from_slice(&max_timestamp.to_be_bytes());
    out[PRODUCER_ID_AT..PRODUCER_EPOCH_AT].copy_from_slice(&producer.id.to_be_bytes());
    out[PRODUCER_EPOCH_AT..BASE_SEQUENCE_AT].copy_from_slice(&producer.epoch.to_be_bytes());
    out[BASE_SEQUENCE_AT..RECORD_COUNT_AT].copy_from_slice(&producer.base_sequence.to_be_bytes());
    out[RECORD_COUNT_AT..HEADER_LEN].copy_from_slice(&(records.len() as i32).to_be_bytes());
    let crc = crc32c(&out[ATTRIBUTES_AT..]);
    out[CRC_AT..ATTRIBUTES_AT].copy_from_slice(&crc.to_be_bytes());
    out
}

/// Walks the whole batches at the start of `buf` (as the log stores them, one after another) and returns each header
/// with its bytes. Stops at the first incomplete batch; a malformed length ends it with an error.
pub struct Batches<'a> {
    rest: &'a [u8],
}

impl<'a> Batches<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { rest: buf }
    }

    /// Bytes not yet walked (an incomplete batch at the end stays here).
    pub fn remaining(&self) -> &'a [u8] {
        self.rest
    }
}

impl<'a> Iterator for Batches<'a> {
    type Item = Result<(BatchHeader, &'a [u8]), BatchError>;

    fn next(&mut self) -> Option<Self::Item> {
        let size = match batch_size(self.rest)? {
            Ok(size) => size,
            Err(e) => {
                self.rest = &[];
                return Some(Err(e));
            }
        };
        if self.rest.len() < size || self.rest.len() < HEADER_LEN {
            return None;
        }
        let (batch, rest) = self.rest.split_at(size);
        match parse_header(batch) {
            Ok(header) => {
                self.rest = rest;
                Some(Ok((header, batch)))
            }
            Err(e) => {
                self.rest = &[];
                Some(Err(e))
            }
        }
    }
}
