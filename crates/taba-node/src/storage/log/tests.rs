use super::batch::{NewRecord, Producer};
use super::producers::{self, Aborted, ProducerCheck};
use super::*;

fn record(value: &str, timestamp: i64) -> NewRecord<'_> {
    NewRecord {
        timestamp,
        key: Some(b"k"),
        value: Some(value.as_bytes()),
        headers: vec![(b"h".as_slice(), Some(b"v".as_slice()))],
    }
}

fn batch_of(values: &[&str], timestamp: i64) -> Vec<u8> {
    let records: Vec<_> = values.iter().map(|v| record(v, timestamp)).collect();
    batch::encode(&records, None)
}

fn small_config() -> LogConfig {
    LogConfig {
        segment_max_bytes: 4096,
        segment_max_age_ms: 0,
        index_interval_bytes: 256,
        max_batch_bytes: 1 << 20,
    }
}

fn open(dir: &Path, config: LogConfig) -> PartitionLog {
    PartitionLog::open(dir, "topic-id", 0, config).unwrap()
}

fn values_of(read: &LogRead) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    for item in read.batches() {
        let (header, bytes) = item.unwrap();
        for r in batch::Records::of_batch(bytes) {
            let r = r.unwrap();
            out.push((
                header.base_offset as u64 + r.offset_delta as u64,
                String::from_utf8(r.value.unwrap().to_vec()).unwrap(),
            ));
        }
    }
    out
}

fn read_all(log: &PartitionLog, from: u64) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let mut offset = from;
    loop {
        let read = log.read(offset, 1 << 20, u64::MAX).unwrap();
        if read.bytes.is_empty() {
            return out;
        }
        out.extend(values_of(&read).into_iter().filter(|(o, _)| *o >= from));
        offset = read.next_offset;
    }
}

/// UC: UC-LOG-001
#[test]
fn an_encoded_batch_decodes_back_with_its_records_headers_and_producer() {
    let records = vec![
        NewRecord {
            timestamp: 1_000,
            key: None,
            value: Some(b"a"),
            headers: vec![],
        },
        NewRecord {
            timestamp: 1_005,
            key: Some(b"order-1"),
            value: None,
            headers: vec![
                (b"trace".as_slice(), Some(b"x".as_slice())),
                (b"empty".as_slice(), None),
            ],
        },
    ];
    let producer = Producer {
        id: 42,
        epoch: 3,
        base_sequence: 7,
    };
    let bytes = batch::encode(&records, Some(producer));
    let header = batch::validate(&bytes, 1 << 20).unwrap();
    assert_eq!(header.record_count, 2);
    assert_eq!(header.last_offset_delta, 1);
    assert_eq!(
        (header.base_timestamp, header.max_timestamp),
        (1_000, 1_005)
    );
    assert_eq!(
        (
            header.producer_id,
            header.producer_epoch,
            header.base_sequence
        ),
        (42, 3, 7)
    );
    let decoded: Vec<_> = batch::Records::of_batch(&bytes)
        .map(Result::unwrap)
        .collect();
    assert_eq!(decoded[0].value, Some(b"a".as_slice()));
    assert_eq!(decoded[0].key, None);
    assert_eq!(decoded[1].key, Some(b"order-1".as_slice()));
    assert_eq!(decoded[1].value, None);
    assert_eq!(decoded[1].timestamp_delta, 5);
    assert_eq!(decoded[1].headers[0].key, b"trace");
    assert_eq!(decoded[1].headers[1].value, None);
}

/// UC: UC-LOG-001
#[test]
fn the_bytes_match_a_record_batch_v2_written_by_kafka() {
    // One record, value "v", timestamp 0, no key, no headers: the layout of Kafka's DefaultRecordBatch.
    let bytes = batch::encode(
        &[NewRecord {
            timestamp: 0,
            key: None,
            value: Some(b"v"),
            headers: vec![],
        }],
        None,
    );
    // length 7 (zigzag 0x0e), attributes, timestampDelta 0, offsetDelta 0, key null (-1, zigzag 0x01), value of 1
    // byte (zigzag 0x02), "v", no headers.
    let expected_record = [0x0e, 0x00, 0x00, 0x00, 0x01, 0x02, b'v', 0x00];
    assert_eq!(&bytes[batch::HEADER_LEN..], expected_record.as_slice());
    assert_eq!(bytes.len(), batch::HEADER_LEN + expected_record.len());
    assert_eq!(&bytes[8..12], &((bytes.len() - 12) as i32).to_be_bytes());
    assert_eq!(bytes[16], 2, "magic");
    assert_eq!(&bytes[43..51], &(-1i64).to_be_bytes(), "no producer");
    let crc = u32::from_be_bytes([bytes[17], bytes[18], bytes[19], bytes[20]]);
    assert_eq!(crc, batch::crc32c(&bytes[21..]));
    // CRC-32C of "123456789" is 0xE3069283.
    assert_eq!(batch::crc32c(b"123456789"), 0xe306_9283);
}

/// UC: UC-LOG-002
#[test]
fn malformed_batches_are_refused_with_the_reason() {
    let good = batch_of(&["a", "b"], 1);
    let mut bad_crc = good.clone();
    let last = bad_crc.len() - 1;
    bad_crc[last] ^= 0xff;
    assert!(matches!(
        batch::validate(&bad_crc, 1 << 20),
        Err(BatchError::BadCrc { .. })
    ));

    let mut bad_magic = good.clone();
    bad_magic[16] = 1;
    assert_eq!(
        batch::validate(&bad_magic, 1 << 20),
        Err(BatchError::BadMagic(1))
    );

    assert_eq!(
        batch::validate(&good[..good.len() - 1], 1 << 20),
        Err(BatchError::Truncated)
    );
    assert_eq!(
        batch::validate(&good[..20], 1 << 20),
        Err(BatchError::Truncated)
    );

    let mut longer = good.clone();
    longer.push(0);
    assert!(matches!(
        batch::validate(&longer, 1 << 20),
        Err(BatchError::BadRecords(_))
    ));

    assert!(matches!(
        batch::validate(&good, 10),
        Err(BatchError::BadLength(_))
    ));
}

fn with_attributes(bytes: &[u8], attributes: i16) -> Vec<u8> {
    let mut out = bytes.to_vec();
    out[21..23].copy_from_slice(&attributes.to_be_bytes());
    let crc = batch::crc32c(&out[21..]);
    out[17..21].copy_from_slice(&crc.to_be_bytes());
    out
}

/// UC: UC-LOG-002
#[test]
fn compressed_and_transactional_batches_are_refused() {
    let good = batch_of(&["a"], 1);
    for codec in 1..=4 {
        assert_eq!(
            batch::validate(&with_attributes(&good, codec), 1 << 20),
            Err(BatchError::Compressed(codec))
        );
    }
    assert_eq!(
        batch::validate(&with_attributes(&good, 0x10), 1 << 20),
        Err(BatchError::Transactional)
    );
    assert_eq!(
        batch::validate(&with_attributes(&good, 0x20), 1 << 20),
        Err(BatchError::Control)
    );
}

/// UC: UC-LOG-002
#[test]
fn a_record_count_that_does_not_match_the_records_is_refused() {
    let mut bytes = batch_of(&["a", "b"], 1);
    bytes[57..61].copy_from_slice(&3i32.to_be_bytes());
    let crc = batch::crc32c(&bytes[21..]);
    bytes[17..21].copy_from_slice(&crc.to_be_bytes());
    assert!(matches!(
        batch::validate(&bytes, 1 << 20),
        Err(BatchError::BadRecords(_))
    ));
}

/// UC: UC-LOG-001, UC-LOG-003
#[test]
fn appended_batches_get_consecutive_offsets_and_the_epoch_without_a_new_crc() {
    let tmp = tempfile::tempdir().unwrap();
    let log = open(tmp.path(), LogConfig::default());
    let mut batches = vec![batch_of(&["a", "b", "c"], 10), batch_of(&["d"], 11)];
    let crc_before = batches[0][17..21].to_vec();
    let appended = log.append(&mut batches, 5, 0).unwrap();
    assert_eq!((appended[0].base_offset, appended[0].last_offset), (0, 2));
    assert_eq!((appended[1].base_offset, appended[1].last_offset), (3, 3));
    assert_eq!(log.end_offset(), 4);

    let read = log.read(0, 1 << 20, u64::MAX).unwrap();
    assert_eq!(read.next_offset, 4);
    let headers: Vec<_> = read.batches().map(|b| b.unwrap().0).collect();
    assert_eq!(headers[1].base_offset, 3);
    assert_eq!(headers[0].leader_epoch, 5);
    assert_eq!(
        &read.bytes[17..21],
        crc_before.as_slice(),
        "the CRC is not touched"
    );
    for item in read.batches() {
        let (header, bytes) = item.unwrap();
        batch::validate_stored(bytes, &header).unwrap();
    }
    assert_eq!(
        values_of(&read),
        vec![
            (0, "a".into()),
            (1, "b".into()),
            (2, "c".into()),
            (3, "d".into())
        ]
    );
}

/// UC: UC-LOG-003
#[test]
fn a_read_returns_whole_batches_up_to_max_bytes_and_never_past_the_confirmed_end() {
    let tmp = tempfile::tempdir().unwrap();
    let log = open(tmp.path(), LogConfig::default());
    for i in 0..10 {
        let value = format!("v{i}");
        log.append(&mut [batch_of(&[&value, &value], 1)], 0, 0)
            .unwrap();
    }
    let one = batch_of(&["v0", "v0"], 1).len();
    // An offset in the middle of a batch returns that whole batch.
    let read = log.read(3, one * 2, u64::MAX).unwrap();
    assert_eq!(read.batches().count(), 2);
    assert_eq!(read.batches().next().unwrap().unwrap().0.base_offset, 2);
    assert_eq!(read.next_offset, 6);
    // At least one batch, even with a tiny limit.
    let read = log.read(0, 1, u64::MAX).unwrap();
    assert_eq!(read.batches().count(), 1);
    // The confirmed end stops the read.
    let read = log.read(0, 1 << 20, 6).unwrap();
    assert_eq!(read.next_offset, 6);
    assert!(log.read(6, 1 << 20, 6).unwrap().bytes.is_empty());
    // The end itself is empty, past it is out of range.
    assert!(log.read(20, 1 << 20, u64::MAX).unwrap().bytes.is_empty());
    assert!(matches!(
        log.read(21, 1 << 20, u64::MAX),
        Err(LogError::OutOfRange {
            offset: 21,
            start: 0,
            end: 20
        })
    ));
}

/// UC: UC-LOG-004
#[test]
fn segments_roll_by_size_and_a_closed_segment_is_read_through_its_index_after_a_restart() {
    let tmp = tempfile::tempdir().unwrap();
    {
        let log = open(tmp.path(), small_config());
        for i in 0..200 {
            let value = format!("value-{i:04}");
            log.append(&mut [batch_of(&[&value], 1_000 + i)], 0, 0)
                .unwrap();
        }
        assert!(log.segment_count() > 3, "{} segments", log.segment_count());
        log.flush().unwrap();
    }
    let bases = segment::list_bases(tmp.path()).unwrap();
    assert!(
        tmp.path()
            .join(segment::file_name(bases[1], "index"))
            .is_file()
    );
    assert!(
        tmp.path()
            .join(segment::file_name(bases[1], "timeindex"))
            .is_file()
    );

    let log = open(tmp.path(), small_config());
    assert_eq!(log.end_offset(), 200);
    let all = read_all(&log, 0);
    assert_eq!(all.len(), 200);
    assert_eq!(all[137], (137, "value-0137".into()));
    let read = log.read(137, 1, u64::MAX).unwrap();
    assert_eq!(values_of(&read), vec![(137, "value-0137".into())]);
}

/// UC: UC-LOG-004
#[test]
fn a_segment_rolls_by_age() {
    let tmp = tempfile::tempdir().unwrap();
    let config = LogConfig {
        segment_max_age_ms: 1_000,
        ..LogConfig::default()
    };
    let log = open(tmp.path(), config);
    log.append(&mut [batch_of(&["a"], 1)], 0, 10_000).unwrap();
    log.append(&mut [batch_of(&["b"], 1)], 0, 10_500).unwrap();
    assert_eq!(log.segment_count(), 1);
    log.append(&mut [batch_of(&["c"], 1)], 0, 11_000).unwrap();
    assert_eq!(log.segment_count(), 2);
    assert_eq!(read_all(&log, 0).len(), 3);
}

/// UC: UC-LOG-005
#[test]
fn the_offset_for_a_time_is_the_first_record_at_or_after_it() {
    let tmp = tempfile::tempdir().unwrap();
    let log = open(tmp.path(), small_config());
    for i in 0..100i64 {
        let value = format!("{i}");
        let records = [
            record(&value, 1_000 + i * 10),
            record(&value, 1_000 + i * 10 + 5),
        ];
        log.append(&mut [batch::encode(&records, None)], 0, 0)
            .unwrap();
    }
    assert_eq!(log.offset_for_time(0).unwrap(), Some(0));
    assert_eq!(log.offset_for_time(1_000).unwrap(), Some(0));
    assert_eq!(log.offset_for_time(1_003).unwrap(), Some(1));
    assert_eq!(log.offset_for_time(1_005).unwrap(), Some(1));
    assert_eq!(log.offset_for_time(1_006).unwrap(), Some(2));
    assert_eq!(log.offset_for_time(1_500).unwrap(), Some(100));
    assert_eq!(log.offset_for_time(1_995).unwrap(), Some(199));
    assert_eq!(log.offset_for_time(1_996).unwrap(), None);
}

/// UC: UC-LOG-006
#[test]
fn an_incomplete_batch_at_the_end_is_cut_when_the_log_opens() {
    let tmp = tempfile::tempdir().unwrap();
    {
        let log = open(tmp.path(), LogConfig::default());
        log.append(&mut [batch_of(&["a"], 1), batch_of(&["b"], 1)], 0, 0)
            .unwrap();
    }
    let path = tmp.path().join(segment::file_name(0, "log"));
    let mut bytes = std::fs::read(&path).unwrap();
    let torn = batch_of(&["c", "d"], 1);
    bytes.extend_from_slice(&torn[..torn.len() / 2]);
    std::fs::write(&path, &bytes).unwrap();

    let log = open(tmp.path(), LogConfig::default());
    assert_eq!(log.end_offset(), 2);
    log.append(&mut [batch_of(&["e"], 1)], 0, 0).unwrap();
    assert_eq!(
        read_all(&log, 0),
        vec![(0, "a".into()), (1, "b".into()), (2, "e".into())]
    );
}

/// UC: UC-LOG-006
#[test]
fn a_bad_batch_after_the_recovery_point_cuts_the_log_and_before_it_fails_the_open() {
    let tmp = tempfile::tempdir().unwrap();
    {
        let log = open(tmp.path(), LogConfig::default());
        log.append(&mut [batch_of(&["a"], 1), batch_of(&["b"], 1)], 0, 0)
            .unwrap();
    }
    let path = tmp.path().join(segment::file_name(0, "log"));
    let mut bytes = std::fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    std::fs::write(&path, &bytes).unwrap();
    // Nothing was synced: the bad batch is cut.
    let log = open(tmp.path(), LogConfig::default());
    assert_eq!(log.end_offset(), 1);
    log.append(&mut [batch_of(&["b2"], 1)], 0, 0).unwrap();
    log.flush().unwrap();
    drop(log);

    // After a flush the same damage is corruption.
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[batch::HEADER_LEN + 2] ^= 0xff;
    std::fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        PartitionLog::open(tmp.path(), "topic-id", 0, LogConfig::default()),
        Err(LogError::Corrupt { .. })
    ));
}

/// UC: UC-LOG-007
#[test]
fn retention_removes_closed_segments_by_age_and_by_size_never_the_active_one() {
    let tmp = tempfile::tempdir().unwrap();
    let log = open(tmp.path(), small_config());
    for i in 0..200i64 {
        log.append(&mut [batch_of(&["0123456789"], 1_000 + i)], 0, 0)
            .unwrap();
    }
    let segments = log.segment_count();
    assert!(segments >= 4);
    // By size: keeps at least `max_bytes`.
    let removed = log.enforce_retention(0, None, Some(8192)).unwrap();
    assert!(removed > 0);
    assert!(log.size_bytes() >= 8192);
    assert!(log.start_offset() > 0);
    let start = log.start_offset();
    assert_eq!(read_all(&log, start).first().unwrap().0, start);
    assert!(matches!(
        log.read(0, 1, u64::MAX),
        Err(LogError::OutOfRange { .. })
    ));
    assert!(!tmp.path().join(segment::file_name(0, "log")).exists());
    // By age: everything is old, only the active segment stays.
    log.enforce_retention(1_000_000, Some(1_000), None).unwrap();
    assert_eq!(log.segment_count(), 1);
    assert_eq!(log.end_offset(), 200);
}

/// UC: UC-LOG-008
#[test]
fn the_epoch_history_says_where_an_epoch_ends_and_a_truncation_cuts_back_to_a_batch() {
    let tmp = tempfile::tempdir().unwrap();
    let log = open(tmp.path(), small_config());
    log.begin_epoch(1).unwrap();
    for _ in 0..60 {
        log.append(&mut [batch_of(&["a1", "a2"], 1)], 1, 0).unwrap();
    }
    log.begin_epoch(2).unwrap();
    for _ in 0..60 {
        log.append(&mut [batch_of(&["b"], 1)], 2, 0).unwrap();
    }
    assert_eq!(log.end_offset_for_epoch(1), Some((1, 120)));
    assert_eq!(log.end_offset_for_epoch(2), Some((2, 180)));
    assert_eq!(log.end_offset_for_epoch(9), Some((2, 180)));
    assert_eq!(log.end_offset_for_epoch(0), None);
    assert!(log.segment_count() > 2);

    // 51 is inside the batch 50..51: the batch goes whole.
    log.truncate(51).unwrap();
    assert_eq!(log.end_offset(), 50);
    assert_eq!(log.latest_epoch(), Some((1, 0)));
    assert_eq!(read_all(&log, 0).len(), 50);
    log.begin_epoch(3).unwrap();
    log.append(&mut [batch_of(&["c"], 1)], 3, 0).unwrap();
    assert_eq!(read_all(&log, 49).last().unwrap(), &(50, "c".into()));
    drop(log);
    let log = open(tmp.path(), small_config());
    assert_eq!(log.end_offset(), 51);
    assert_eq!(log.meta().epochs, vec![(1, 0), (3, 50)]);
}

/// UC: UC-LOG-009
#[test]
fn a_replica_appends_the_primary_bytes_only_where_its_log_ends() {
    let tmp = tempfile::tempdir().unwrap();
    let primary = open(&tmp.path().join("p"), LogConfig::default());
    let replica = open(&tmp.path().join("r"), LogConfig::default());
    primary.begin_epoch(4).unwrap();
    primary
        .append(&mut [batch_of(&["a", "b"], 1), batch_of(&["c"], 1)], 4, 0)
        .unwrap();
    let fetched = primary.read(0, 1 << 20, u64::MAX).unwrap();
    assert_eq!(replica.append_replicated(&fetched.bytes, 0).unwrap(), 3);
    assert_eq!(replica.latest_epoch(), Some((4, 0)));
    assert!(matches!(
        replica.append_replicated(&fetched.bytes, 0),
        Err(LogError::NotContiguous {
            expected: 3,
            got: 0
        })
    ));
    let mut damaged = fetched.bytes.clone();
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    let fresh = open(&tmp.path().join("f"), LogConfig::default());
    assert!(matches!(
        fresh.append_replicated(&damaged, 0),
        Err(LogError::InvalidBatch(_))
    ));
    assert_eq!(fresh.end_offset(), 0, "nothing of a bad fetch is written");
    assert_eq!(read_all(&replica, 0), read_all(&primary, 0));
}

/// UC: UC-LOG-010
#[test]
fn a_record_id_is_a_guid_v7_that_carries_its_time_partition_and_offset() {
    use crate::core::id;
    let record = id::record_id(1_791_288_000_123, 999, 123_456_789_012);
    assert!(id::is_guid_v7(&record), "{record}");
    assert_eq!(id::unix_millis_of(&record), Some(1_791_288_000_123));
    assert_eq!(id::parse_record_id(&record), Some((999, 123_456_789_012)));
    assert_eq!(
        id::record_id(1_791_288_000_123, 999, 123_456_789_012),
        record,
        "the same record, the same id"
    );
    let later = id::record_id(1_791_288_000_123, 999, 123_456_789_013);
    assert!(later > record);
    assert_eq!(
        id::parse_record_id(&id::record_id(1, 0, id::MAX_RECORD_OFFSET)),
        Some((0, id::MAX_RECORD_OFFSET))
    );
    assert_eq!(id::parse_record_id("not-an-id"), None);
}

/// UC: UC-LOG-002
#[test]
fn the_decoder_never_panics_on_arbitrary_bytes() {
    let good = batch_of(&["abc", "def"], 7);
    for cut in 0..good.len() {
        let _ = batch::validate(&good[..cut], 1 << 20);
        for _ in batch::Batches::new(&good[..cut]) {}
    }
    for i in 0..good.len() {
        let mut flipped = good.clone();
        flipped[i] ^= 0x5a;
        let _ = batch::validate(&flipped, 1 << 20);
        for r in batch::Records::of_batch(&flipped) {
            let _ = r;
        }
    }
}

fn keyed(pairs: &[(&str, Option<&str>)], timestamp: i64) -> Vec<u8> {
    let records: Vec<_> = pairs
        .iter()
        .map(|(key, value)| NewRecord {
            timestamp,
            key: Some(key.as_bytes()),
            value: value.map(str::as_bytes),
            headers: Vec::new(),
        })
        .collect();
    batch::encode(&records, None)
}

/// Every record of the log: offset, key and value.
fn entries(log: &PartitionLog) -> Vec<(u64, String, Option<String>)> {
    let mut out = Vec::new();
    let mut offset = log.start_offset();
    loop {
        let read = log.read(offset, 1 << 20, u64::MAX).unwrap();
        if read.bytes.is_empty() {
            return out;
        }
        for item in read.batches() {
            let (header, bytes) = item.unwrap();
            for r in batch::Records::of_batch(bytes) {
                let r = r.unwrap();
                let text = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
                out.push((
                    header.base_offset as u64 + r.offset_delta as u64,
                    text(r.key.unwrap()),
                    r.value.map(text),
                ));
            }
        }
        offset = read.next_offset;
    }
}

/// UC: UC-LOG-038
#[test]
fn compaction_keeps_the_newest_record_of_each_key_without_moving_offsets() {
    let dir = tempfile::tempdir().unwrap();
    // One batch per segment.
    let config = LogConfig {
        segment_max_bytes: 4096,
        segment_max_age_ms: 1,
        ..small_config()
    };
    let log = open(dir.path(), config.clone());
    for (at, pairs) in [
        vec![("a", Some("1")), ("b", Some("1"))],
        vec![("a", Some("2"))],
        vec![("c", Some("1")), ("b", Some("2"))],
        vec![("a", Some("3"))],
    ]
    .into_iter()
    .enumerate()
    {
        log.append(&mut [keyed(&pairs, 1000)], 1, 1000 + at as u64 * 10)
            .unwrap();
    }
    assert_eq!(log.segment_count(), 4);
    let before = log.size_bytes();
    let done = log
        .compact(u64::MAX, 2000, CompactRules::default())
        .unwrap();
    // The active segment (offset 5) is not rewritten and its key does not remove anything yet.
    assert_eq!(done.removed, 2, "a@0 and b@1");
    let expected = vec![
        (2, "a".to_owned(), Some("2".to_owned())),
        (3, "c".to_owned(), Some("1".to_owned())),
        (4, "b".to_owned(), Some("2".to_owned())),
        (5, "a".to_owned(), Some("3".to_owned())),
    ];
    assert_eq!(entries(&log), expected);
    assert_eq!((log.start_offset(), log.end_offset()), (0, 6));
    assert!(log.size_bytes() < before);
    assert_eq!(log.compacted(), 5);
    // The batch that lost every record stays as a header: the offsets have no hole.
    let first = log.read(0, 1, u64::MAX).unwrap();
    let (header, _) = first.batches().next().unwrap().unwrap();
    assert_eq!((header.record_count, header.last_offset()), (0, 1));
    drop(log);
    // The rewritten segments open again, with or without their indexes.
    std::fs::remove_file(dir.path().join(format!("{:020}.timeindex", 2))).unwrap();
    std::fs::write(dir.path().join(format!("{:020}.compacting", 0)), b"half").unwrap();
    let log = open(dir.path(), config);
    assert_eq!(entries(&log), expected);
    assert!(!dir.path().join(format!("{:020}.compacting", 0)).exists());
}

/// UC: UC-LOG-039
#[test]
fn a_tombstone_removes_its_key_and_goes_later_itself() {
    let dir = tempfile::tempdir().unwrap();
    let config = LogConfig {
        segment_max_age_ms: 1,
        ..small_config()
    };
    let log = open(dir.path(), config);
    for (at, pairs) in [
        vec![("a", Some("1"))],
        vec![("a", None)],
        vec![("b", Some("1"))],
    ]
    .into_iter()
    .enumerate()
    {
        log.append(&mut [keyed(&pairs, 1000)], 1, 1000 + at as u64 * 10)
            .unwrap();
    }
    let rules = CompactRules {
        tombstone_retention_ms: 500,
        ..CompactRules::default()
    };
    // First pass: the older record goes; the tombstone stays, even already old, for the readers to see it.
    let first = log.compact(u64::MAX, 10_000, rules).unwrap();
    assert_eq!(first.removed, 1);
    assert_eq!(first.tombstones_due, Some(10_000));
    assert_eq!(entries(&log).len(), 2);
    // A later pass, past the tombstone retention: it goes too.
    let second = log.compact(u64::MAX, 20_000, rules).unwrap();
    assert_eq!(second.removed, 1);
    assert_eq!(second.tombstones_due, None);
    assert_eq!(
        entries(&log),
        vec![(2, "b".to_owned(), Some("1".to_owned()))]
    );
}

/// UC: UC-LOG-038
#[test]
fn compaction_waits_for_the_confirmed_end_and_takes_several_passes_with_few_keys() {
    let dir = tempfile::tempdir().unwrap();
    let config = LogConfig {
        segment_max_age_ms: 1,
        ..small_config()
    };
    let log = open(dir.path(), config);
    for i in 0..6u64 {
        let key = if i % 2 == 0 { "a" } else { "b" };
        log.append(&mut [keyed(&[(key, Some("v"))], 1000)], 1, 1000 + i * 10)
            .unwrap();
    }
    let rules = CompactRules {
        max_keys: 1,
        ..CompactRules::default()
    };
    assert_eq!(
        log.compact(0, 2000, rules).unwrap(),
        Compaction::default(),
        "nothing is confirmed"
    );
    // One key per pass: each pass moves on by one batch.
    for _ in 0..8 {
        log.compact(u64::MAX, 2000, rules).unwrap();
    }
    assert_eq!(log.compacted(), 5);
    let kept: Vec<u64> = entries(&log).into_iter().map(|(o, ..)| o).collect();
    assert_eq!(kept.last(), Some(&5));
    let all = log
        .compact(u64::MAX, 2000, CompactRules::default())
        .unwrap();
    let kept: Vec<u64> = entries(&log).into_iter().map(|(o, ..)| o).collect();
    assert!(kept.len() <= 3, "{kept:?} {all:?}");
}

/// The batch `plain` with its records compressed by `codec` into `records`, as a Kafka client writes it.
fn compressed_as(plain: &[u8], codec: i16, records: &[u8]) -> Vec<u8> {
    let mut out = plain[..batch::HEADER_LEN].to_vec();
    out.extend_from_slice(records);
    let length = i32::try_from(out.len() - batch::LENGTH_PREFIX).unwrap();
    out[8..12].copy_from_slice(&length.to_be_bytes());
    with_attributes(&out, codec)
}

fn gzip(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

fn lz4(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = lz4_flex::frame::FrameEncoder::new(Vec::new());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

fn zstd(data: &[u8]) -> Vec<u8> {
    ruzstd::encoding::compress_to_vec(data, ruzstd::encoding::CompressionLevel::Fastest)
}

fn snappy_raw(data: &[u8]) -> Vec<u8> {
    snap::raw::Encoder::new().compress_vec(data).unwrap()
}

/// The xerial framing of the Java client: magic, versions, then each block with its length.
fn snappy_xerial(data: &[u8], block: usize) -> Vec<u8> {
    let mut out = vec![
        0x82, b'S', b'N', b'A', b'P', b'P', b'Y', 0, 0, 0, 0, 1, 0, 0, 0, 1,
    ];
    for chunk in data.chunks(block) {
        let raw = snappy_raw(chunk);
        out.extend_from_slice(&u32::try_from(raw.len()).unwrap().to_be_bytes());
        out.extend_from_slice(&raw);
    }
    out
}

/// UC: UC-LOG-049
#[test]
fn a_compressed_batch_becomes_the_same_batch_with_its_records_written_out() {
    let values: Vec<String> = (0..50)
        .map(|i| format!("value-{i}-{}", "x".repeat(i)))
        .collect();
    let values: Vec<&str> = values.iter().map(String::as_str).collect();
    let plain = batch_of(&values, 7);
    let records = &plain[batch::HEADER_LEN..];
    for (codec, bytes) in [
        (compression::GZIP, gzip(records)),
        (compression::SNAPPY, snappy_raw(records)),
        (compression::SNAPPY, snappy_xerial(records, 100)),
        (compression::LZ4, lz4(records)),
        (compression::ZSTD, zstd(records)),
    ] {
        let sent = compressed_as(&plain, codec, &bytes);
        let stored = compression::decompress(&sent, 1 << 20)
            .unwrap()
            .expect("written out");
        // The same bytes the client would have sent without compression: header, offsets, CRC.
        assert_eq!(stored, plain, "codec {codec}");
        assert!(batch::validate(&stored, 1 << 20).is_ok());
    }
    // Not compressed: nothing to do.
    assert_eq!(compression::decompress(&plain, 1 << 20), Ok(None));
}

/// UC: UC-LOG-049
#[test]
fn a_compressed_batch_that_does_not_decompress_or_inflates_past_the_limit_is_refused() {
    let plain = batch_of(&["a", "b", "c"], 1);
    let records = &plain[batch::HEADER_LEN..];
    // Garbage under each codec.
    for codec in 1..=4 {
        let sent = compressed_as(&plain, codec, b"not compressed at all");
        assert!(
            matches!(
                compression::decompress(&sent, 1 << 20),
                Err(BatchError::BadCompression(_))
            ),
            "codec {codec}"
        );
    }
    // A codec Kafka does not have.
    assert_eq!(
        compression::decompress(&compressed_as(&plain, 5, &gzip(records)), 1 << 20),
        Err(BatchError::Compressed(5))
    );
    // The CRC is checked over the compressed bytes, before anything is decompressed.
    let mut bad_crc = compressed_as(&plain, compression::GZIP, &gzip(records));
    bad_crc[17] ^= 1;
    assert!(matches!(
        compression::decompress(&bad_crc, 1 << 20),
        Err(BatchError::BadCrc { .. })
    ));
    // A small batch that inflates past the limit stops at the limit, for every codec.
    let big = vec![0u8; 4 << 20];
    for (codec, bytes) in [
        (compression::GZIP, gzip(&big)),
        (compression::SNAPPY, snappy_xerial(&big, 64 << 10)),
        (compression::LZ4, lz4(&big)),
        (compression::ZSTD, zstd(&big)),
    ] {
        let sent = compressed_as(&plain, codec, &bytes);
        assert!(sent.len() < 1 << 20, "codec {codec}: {}", sent.len());
        assert_eq!(
            compression::decompress(&sent, 1 << 20),
            Err(BatchError::TooLarge),
            "codec {codec}"
        );
    }
    // A transactional batch stays one, and a control batch is left for validate to refuse with its own reason.
    let transactional = compressed_as(&plain, compression::GZIP | 0x10, &gzip(records));
    let written_out = compression::decompress(&transactional, 1 << 20)
        .unwrap()
        .unwrap();
    assert!(
        batch::parse_header(&written_out)
            .unwrap()
            .is_transactional()
    );
    let control = compressed_as(&plain, compression::GZIP | 0x20, &gzip(records));
    assert_eq!(compression::decompress(&control, 1 << 20), Ok(None));
}

/// A batch of the producer, in a transaction or not, with the values as records.
fn produced(values: &[&str], id: i64, epoch: i16, sequence: i32, transactional: bool) -> Vec<u8> {
    let records: Vec<_> = values.iter().map(|v| record(v, 1)).collect();
    let mut bytes = batch::encode(
        &records,
        Some(Producer {
            id,
            epoch,
            base_sequence: sequence,
        }),
    );
    if transactional {
        batch::make_transactional(&mut bytes);
    }
    bytes
}

fn settled(log: &PartitionLog, with_aborted: bool) -> Vec<(u64, String)> {
    let end = log.stable_end(log.end_offset());
    let mut out = Vec::new();
    let mut offset = log.start_offset();
    while offset < end {
        let read = log
            .read_settled(offset, 1 << 20, end, with_aborted)
            .unwrap();
        assert!(read.next_offset > offset);
        out.extend(values_of(&read));
        offset = read.next_offset;
    }
    out
}

fn texts(found: &[(u64, String)]) -> Vec<&str> {
    found.iter().map(|(_, v)| v.as_str()).collect()
}

/// UC: UC-LOG-053
#[test]
fn an_open_transaction_holds_the_stable_end_until_its_marker_is_confirmed() {
    let tmp = tempfile::tempdir().unwrap();
    let log = open(tmp.path(), LogConfig::default());
    log.append(&mut [produced(&["a"], 1, 0, 0, false)], 1, 1)
        .unwrap();
    log.append(&mut [produced(&["b", "c"], 2, 0, 0, true)], 1, 1)
        .unwrap();
    log.append(&mut [produced(&["d"], 1, 0, 1, false)], 1, 1)
        .unwrap();
    assert_eq!(log.stable_end(4), 1);
    assert_eq!(texts(&settled(&log, false)), ["a"]);

    let marker = log.append_marker(2, 0, true, 1, 2).unwrap();
    assert_eq!(marker, 4);
    // The quorum does not have the marker yet.
    assert_eq!(log.stable_end(4), 1);
    assert_eq!(log.stable_end(5), 5);
    assert_eq!(texts(&settled(&log, false)), ["a", "b", "c", "d"]);
    assert!(log.aborted_between(0, 5).is_empty());
}

/// UC: UC-LOG-053
#[test]
fn an_aborted_transaction_is_left_out_and_listed() {
    let tmp = tempfile::tempdir().unwrap();
    let log = open(tmp.path(), LogConfig::default());
    log.append(&mut [produced(&["a"], 7, 0, 0, true)], 1, 1)
        .unwrap();
    log.append(&mut [produced(&["x"], 8, 0, 0, true)], 1, 1)
        .unwrap();
    log.append_marker(7, 1, false, 1, 2).unwrap();
    assert_eq!(log.stable_end(3), 1, "the other one is still open");
    log.append_marker(8, 0, true, 1, 2).unwrap();
    // The same producer again, with the epoch the abort gave it.
    log.append(&mut [produced(&["b"], 7, 1, 0, true)], 1, 1)
        .unwrap();
    log.append_marker(7, 1, true, 1, 2).unwrap();

    assert_eq!(texts(&settled(&log, false)), ["x", "b"]);
    assert_eq!(texts(&settled(&log, true)), ["a", "x", "b"]);
    assert_eq!(
        log.aborted_between(0, 6),
        [Aborted {
            producer_id: 7,
            first: 0,
            last: 2
        }]
    );
    // The old instance is told that it was replaced, not that it lost records.
    let old = batch::parse_header(&produced(&["z"], 7, 0, 1, true)).unwrap();
    assert_eq!(
        log.check_producer(&[old]),
        ProducerCheck::Fenced { epoch: 1 }
    );
    // What is on disk is what a Kafka client reads: a control batch.
    let raw = log.read(2, 1 << 20, 3).unwrap();
    let (header, bytes) = raw.batches().next().unwrap().unwrap();
    assert!(header.is_control() && header.is_transactional());
    assert_eq!(batch::marker_commits(bytes), Some(false));
}

/// UC: UC-LOG-054
#[test]
fn the_producers_and_the_transactions_come_back_when_the_log_opens_again() {
    let tmp = tempfile::tempdir().unwrap();
    let mut before = None;
    // Without a clean stop, with one, and with segments that rolled in between.
    for (clean, rounds) in [(false, 2), (true, 2), (false, 90)] {
        let dir = tmp.path().join(format!("{clean}-{rounds}"));
        let expected = {
            let log = open(&dir, small_config());
            for n in 0..rounds {
                log.append(&mut [produced(&["gone"], 5, 0, n, true)], 1, 1)
                    .unwrap();
                log.append_marker(5, 0, n % 2 == 0, 1, 2).unwrap();
            }
            log.append(&mut [produced(&["open"], 6, 3, 0, true)], 1, 1)
                .unwrap();
            log.append(&mut [produced(&["after"], 9, 0, 0, false)], 1, 1)
                .unwrap();
            if clean {
                log.checkpoint().unwrap();
            }
            (
                log.stable_end(u64::MAX),
                log.aborted_between(0, u64::MAX),
                log.producer(5)
                    .map(|p| (p.epoch, p.last_sequence, p.marker)),
                log.producer(6).and_then(|p| p.open).map(|(first, _)| first),
            )
        };
        let log = open(&dir, small_config());
        let after = (
            log.stable_end(u64::MAX),
            log.aborted_between(0, u64::MAX),
            log.producer(5)
                .map(|p| (p.epoch, p.last_sequence, p.marker)),
            log.producer(6).and_then(|p| p.open).map(|(first, _)| first),
        );
        assert_eq!(after, expected, "clean: {clean}, rounds: {rounds}");
        assert_eq!(after.1.len() as i32, rounds / 2);
        assert_eq!(after.0, after.3.unwrap());
        let next = batch::parse_header(&produced(&["n"], 9, 0, 1, false)).unwrap();
        assert_eq!(log.check_producer(&[next]), ProducerCheck::Append);
        before = Some(after);
    }
    assert!(before.is_some());
}

/// UC: UC-LOG-054
#[test]
fn a_cut_takes_back_the_end_of_a_transaction() {
    let tmp = tempfile::tempdir().unwrap();
    let log = open(tmp.path(), small_config());
    log.append(&mut [produced(&["a"], 1, 0, 0, true)], 1, 1)
        .unwrap();
    for n in 1..60 {
        log.append(&mut [produced(&["b"], 1, 0, n, true)], 1, 1)
            .unwrap();
    }
    log.append_marker(1, 0, false, 1, 2).unwrap();
    assert_eq!(log.stable_end(61), 61);
    log.truncate(60).unwrap();
    assert_eq!(log.stable_end(60), 0);
    assert!(log.aborted_between(0, 100).is_empty());
    log.append_marker(1, 0, true, 2, 2).unwrap();
    assert_eq!(settled(&log, false).len(), 60);
}

/// UC: UC-LOG-055
#[test]
fn compaction_drops_what_was_aborted_and_keeps_the_markers() {
    let tmp = tempfile::tempdir().unwrap();
    let log = open(tmp.path(), small_config());
    let keyed = |key: &'static str, value: &str, sequence: i32| {
        let mut bytes = batch::encode(
            &[NewRecord {
                timestamp: 1,
                key: Some(key.as_bytes()),
                value: Some(value.as_bytes()),
                headers: Vec::new(),
            }],
            Some(Producer {
                id: 1,
                epoch: 0,
                base_sequence: sequence,
            }),
        );
        batch::make_transactional(&mut bytes);
        bytes
    };
    log.append(&mut [keyed("own", "kept", 0)], 1, 1).unwrap();
    log.append_marker(1, 0, true, 1, 2).unwrap();
    log.append(&mut [keyed("own", "aborted", 1)], 1, 1).unwrap();
    log.append_marker(1, 0, false, 1, 2).unwrap();
    for _ in 0..100 {
        log.append(&mut [batch_of(&["filler"], 1)], 1, 1).unwrap();
    }
    let done = log
        .compact(log.end_offset(), 10, CompactRules::default())
        .unwrap();
    assert!(done.segments > 0);
    // Whoever reads the bytes as they are finds no aborted record, and the markers in their place.
    let raw = log.read(0, 1 << 20, 4).unwrap();
    let kinds: Vec<(bool, bool, i32)> = raw
        .batches()
        .map(|item| item.unwrap().0)
        .take_while(|h| h.base_offset < 4)
        .map(|h| (h.is_control(), h.is_transactional(), h.record_count))
        .collect();
    assert_eq!(
        kinds,
        [
            (false, false, 1),
            (true, true, 1),
            (false, false, 0),
            (true, true, 1)
        ]
    );
    assert_eq!(texts(&settled(&log, false))[0], "kept");
    // A replica that copies the compacted log agrees on everything.
    let copy_dir = tempfile::tempdir().unwrap();
    let copy = open(copy_dir.path(), small_config());
    let mut offset = 0;
    while offset < log.end_offset() {
        let read = log.read(offset, 1 << 20, u64::MAX).unwrap();
        copy.append_replicated(&read.bytes, 1).unwrap();
        offset = read.next_offset;
    }
    assert_eq!(copy.stable_end(u64::MAX), u64::MAX);
    assert_eq!(settled(&copy, false), settled(&log, false));
    assert_eq!(copy.producer(1).map(|p| p.last_sequence), Some(1));
}

/// UC: UC-LOG-056
#[test]
fn the_batch_of_a_one_batch_producer_is_found_in_the_log() {
    let tmp = tempfile::tempdir().unwrap();
    let id = producers::ONCE | 77;
    {
        let log = open(tmp.path(), LogConfig::default());
        log.append(&mut [batch_of(&["before"], 5)], 1, 1).unwrap();
        log.append(&mut [produced(&["a", "b"], id, 0, 0, false)], 1, 1)
            .unwrap();
        assert!(log.producers().is_empty(), "it is not one of the producers");
        log.append(&mut [produced(&["c"], 3, 0, 0, false)], 1, 1)
            .unwrap();
        log.checkpoint().unwrap();
    }
    let log = open(tmp.path(), LogConfig::default());
    let header = batch::parse_header(&produced(&["a", "b"], id, 0, 0, false)).unwrap();
    // Not in memory after the restart: looked for from the time it was written.
    assert_eq!(log.check_producer(&[header]), ProducerCheck::Append);
    assert_eq!(log.find_once(id, 1).unwrap(), Some((1, 2)));
    assert_eq!(
        log.check_producer(&[header]),
        ProducerCheck::Duplicate(vec![(1, 2)])
    );
    assert_eq!(log.find_once(producers::ONCE | 78, 1).unwrap(), None);
}
