use super::*;

/// UC: UC-GTW-041
#[test]
fn every_primitive_round_trips_in_both_encodings() {
    for compact in [false, true] {
        let mut w = Writer::new();
        w.i8(-3)
            .bool(true)
            .i16(-2)
            .i32(70_000)
            .i64(-9_000_000_000)
            .uuid(&[7; 16])
            .uvarint(300)
            .string("taba", compact)
            .nullable_string(None, compact)
            .bytes(b"\x00\x01", compact)
            .nullable_bytes(None, compact)
            .array(&[1i32, 2, 3], compact, |w, v| {
                w.i32(*v);
            })
            .null_array(compact)
            .tags_if(compact);
        let mut r = Reader::new(&w.buf);
        assert_eq!(r.i8().unwrap(), -3);
        assert!(r.bool().unwrap());
        assert_eq!(r.i16().unwrap(), -2);
        assert_eq!(r.i32().unwrap(), 70_000);
        assert_eq!(r.i64().unwrap(), -9_000_000_000);
        assert_eq!(r.uuid().unwrap(), [7; 16]);
        assert_eq!(r.uvarint().unwrap(), 300);
        assert_eq!(r.string(compact).unwrap(), "taba");
        assert_eq!(r.nullable_string(compact).unwrap(), None);
        assert_eq!(r.bytes(compact).unwrap(), b"\x00\x01");
        assert_eq!(r.nullable_bytes(compact).unwrap(), None);
        assert_eq!(r.array(compact, Reader::i32).unwrap(), vec![1, 2, 3]);
        assert_eq!(r.array_len(compact).unwrap(), None);
        r.tags_if(compact).unwrap();
        assert_eq!(r.remaining(), 0, "compact={compact}");
    }
}

/// UC: UC-GTW-041
#[test]
fn tagged_fields_are_skipped() {
    let mut w = Writer::new();
    // Two tagged fields: tag 0 with 3 bytes, tag 5 with 1 byte; then an i16.
    w.uvarint(2)
        .uvarint(0)
        .uvarint(3)
        .raw(b"abc")
        .uvarint(5)
        .uvarint(1)
        .raw(b"z")
        .i16(9);
    let mut r = Reader::new(&w.buf);
    r.tagged_fields().unwrap();
    assert_eq!(r.i16().unwrap(), 9);
}

/// UC: UC-GTW-041
#[test]
fn the_request_header_has_the_client_id_and_the_tags_only_when_flexible() {
    let mut w = Writer::new();
    w.i16(18)
        .i16(3)
        .i32(42)
        .nullable_string(Some("app"), false)
        .uvarint(0)
        .raw(b"rest");
    let mut r = Reader::new(&w.buf);
    let header = RequestHeader::read(&mut r, |k, v| k == 18 && v >= 3).unwrap();
    assert_eq!(
        header,
        RequestHeader {
            api_key: 18,
            api_version: 3,
            correlation_id: 42,
            client_id: Some("app".into()),
        }
    );
    assert_eq!(r.remaining(), 4);

    let mut w = Writer::new();
    w.i16(0)
        .i16(8)
        .i32(1)
        .nullable_string(None, false)
        .raw(b"x");
    let mut r = Reader::new(&w.buf);
    let header = RequestHeader::read(&mut r, |_, _| false).unwrap();
    assert_eq!(header.client_id, None);
    assert_eq!(r.remaining(), 1);
}

/// UC: UC-GTW-041
#[test]
fn a_frame_waits_for_its_size_and_a_bad_size_is_an_error() {
    assert_eq!(frame_size(&[0, 0, 0], 100), Ok(None));
    assert_eq!(frame_size(&[0, 0, 0, 10, 1], 100), Ok(Some(10)));
    assert!(frame_size(&[0, 0, 1, 0], 100).is_err());
    assert!(frame_size(&[0xff, 0xff, 0xff, 0xff], 100).is_err());
    let frame = response_frame(7, false, b"ab");
    assert_eq!(frame, vec![0, 0, 0, 6, 0, 0, 0, 7, b'a', b'b']);
    assert_eq!(response_frame(7, true, b"")[8], 0);
}

/// UC: UC-GTW-041
#[test]
fn truncated_or_malformed_input_is_an_error_and_never_a_panic() {
    let mut r = Reader::new(&[0, 5, b'a']);
    assert_eq!(r.string(false), Err(CodecError::Truncated));
    // A length below -1.
    assert!(Reader::new(&[0xff, 0xfe]).string(false).is_err());
    // A varint that never ends.
    assert!(Reader::new(&[0x80; 6]).uvarint().is_err());
    // An array longer than what is left, before anything is allocated.
    assert!(
        Reader::new(&[0x7f, 0xff, 0xff, 0xff])
            .array_len(false)
            .is_err()
    );
    // Not UTF-8.
    assert!(Reader::new(&[0, 1, 0xff]).string(false).is_err());
    // Every prefix of a valid header fails cleanly.
    let mut w = Writer::new();
    w.i16(3)
        .i16(8)
        .i32(1)
        .nullable_string(Some("client"), false);
    for end in 0..w.buf.len() {
        assert!(RequestHeader::read(&mut Reader::new(&w.buf[..end]), |_, _| false).is_err());
    }
}
