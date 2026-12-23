use super::*;

fn every_type() -> Table {
    let mut nested = Table::new();
    nested.insert("k".into(), Field::string("v"));
    BTreeMap::from([
        ("bool".into(), Field::Bool(true)),
        ("i8".into(), Field::I8(-3)),
        ("u8".into(), Field::U8(200)),
        ("i16".into(), Field::I16(-300)),
        ("u16".into(), Field::U16(60000)),
        ("i32".into(), Field::I32(-7)),
        ("u32".into(), Field::U32(4_000_000_000)),
        ("i64".into(), Field::I64(9_000_000_000)),
        ("f32".into(), Field::F32(1.5)),
        ("f64".into(), Field::F64(-2.25)),
        (
            "dec".into(),
            Field::Decimal {
                scale: 2,
                value: 1234,
            },
        ),
        ("str".into(), Field::LongString(vec![0xff, 0x00, b'a'])),
        ("bytes".into(), Field::Bytes(vec![0, 1, 2])),
        (
            "arr".into(),
            Field::Array(vec![Field::I32(1), Field::string("x")]),
        ),
        ("ts".into(), Field::Timestamp(1_700_000_000)),
        ("tab".into(), Field::Table(nested)),
        ("void".into(), Field::Void),
    ])
}

/// UC: UC-GTW-031
#[test]
fn a_field_table_of_every_type_round_trips_with_its_types() {
    let table = every_type();
    let mut w = Writer::default();
    w.table(&table);
    assert_eq!(Reader::new(&w.buf).table().unwrap(), table);
}

/// UC: UC-GTW-031
#[test]
fn bits_share_an_octet_and_a_field_after_them_starts_a_new_one() {
    let mut w = Writer::method(60, 20);
    w.short(0)
        .shortstr("q")
        .shortstr("tag")
        .bit(false)
        .bit(true)
        .bit(false)
        .bit(true);
    w.table(&Table::new());
    let method = Method::decode(&w.buf).unwrap();
    assert_eq!(
        method,
        Method::BasicConsume {
            queue: "q".into(),
            consumer_tag: "tag".into(),
            no_local: false,
            no_ack: true,
            exclusive: false,
            no_wait: true,
            arguments: Table::new(),
        }
    );
}

/// UC: UC-GTW-031
#[test]
fn a_frame_waits_for_its_bytes_and_a_bad_one_is_an_error() {
    let mut out = Vec::new();
    Frame {
        kind: FRAME_BODY,
        channel: 3,
        payload: b"hello".to_vec(),
    }
    .write(&mut out);
    for cut in 0..out.len() {
        assert_eq!(Frame::parse(&out[..cut], 131_072).unwrap(), None, "{cut}");
    }
    let (frame, used) = Frame::parse(&out, 131_072).unwrap().unwrap();
    assert_eq!(
        (frame.channel, frame.payload.as_slice(), used),
        (3, &b"hello"[..], out.len())
    );

    let mut bad_end = out.clone();
    *bad_end.last_mut().unwrap() = 0;
    assert!(Frame::parse(&bad_end, 131_072).is_err());
    assert!(Frame::parse(&out, 8).is_err(), "larger than frame-max");
    let mut bad_kind = out;
    bad_kind[0] = 9;
    assert!(Frame::parse(&bad_kind, 131_072).is_err());
}

/// UC: UC-GTW-031
#[test]
fn a_content_header_keeps_every_property() {
    let header = ContentHeader {
        class: 60,
        body_size: 300_000,
        properties: Properties {
            content_type: Some("application/json".into()),
            content_encoding: Some("utf-8".into()),
            headers: Some(every_type()),
            delivery_mode: Some(2),
            priority: Some(3),
            correlation_id: Some("c".into()),
            reply_to: Some("r".into()),
            expiration: Some("60000".into()),
            message_id: Some("m".into()),
            timestamp: Some(1_700_000_000),
            kind: Some("t".into()),
            user_id: Some("u".into()),
            app_id: Some("a".into()),
            cluster_id: None,
        },
    };
    assert_eq!(ContentHeader::decode(&header.encode()).unwrap(), header);
    let empty = ContentHeader {
        class: 60,
        body_size: 0,
        properties: Properties::default(),
    };
    assert_eq!(ContentHeader::decode(&empty.encode()).unwrap(), empty);
}

/// UC: UC-GTW-031
#[test]
fn truncated_or_malformed_input_is_an_error_and_never_a_panic() {
    let mut w = Writer::default();
    w.table(&every_type());
    for cut in 0..w.buf.len() {
        let _ = Reader::new(&w.buf[..cut]).table();
    }
    assert!(Reader::new(&[0, 0, 0, 2, 1, b'a']).table().is_err());
    // A table nested deeper than the limit.
    let mut deep = Table::new();
    for _ in 0..40 {
        deep = BTreeMap::from([("n".into(), Field::Table(deep))]);
    }
    let mut w = Writer::default();
    w.table(&deep);
    assert!(Reader::new(&w.buf).table().is_err());
    assert!(Method::decode(&[0, 60]).is_err());
    let tx = [
        (10, Method::TxSelect),
        (20, Method::TxCommit),
        (30, Method::TxRollback),
    ];
    for (method, expected) in tx {
        assert_eq!(Method::decode(&[0, 90, 0, method]).unwrap(), expected);
    }
    assert_eq!(
        Method::decode(&[0, 90, 0, 99]).unwrap(),
        Method::Other {
            class: 90,
            method: 99
        }
    );
}
