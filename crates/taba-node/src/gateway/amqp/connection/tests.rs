use super::*;

/// UC: UC-GTW-050
#[test]
fn the_stream_offset_argument_says_where_a_consumer_starts() {
    let start =
        |field: Field| stream_start(&Table::from([("x-stream-offset".into(), field)]), 7_200_000);
    assert_eq!(stream_start(&Table::new(), 0).unwrap(), StreamStart::Next);
    assert_eq!(start(Field::string("first")).unwrap(), StreamStart::First);
    assert_eq!(start(Field::string("last")).unwrap(), StreamStart::Last);
    assert_eq!(start(Field::string("next")).unwrap(), StreamStart::Next);
    assert_eq!(start(Field::I64(42)).unwrap(), StreamStart::Offset(42));
    assert_eq!(start(Field::I32(-1)).unwrap(), StreamStart::Offset(0));
    assert_eq!(start(Field::Timestamp(5)).unwrap(), StreamStart::At(5000));
    assert_eq!(
        start(Field::string("1h")).unwrap(),
        StreamStart::At(3_600_000)
    );
    assert!(start(Field::string("yesterday")).is_err());
    assert!(start(Field::Bool(true)).is_err());
    let filter = Table::from([("x-stream-filter".into(), Field::string("a"))]);
    assert!(stream_start(&filter, 0).is_err());
}

/// UC: UC-GTW-032
#[test]
fn the_password_is_read_from_plain_and_amqplain() {
    assert_eq!(
        password("PLAIN", b"\0guest\0tb_x.y").as_deref(),
        Some("tb_x.y")
    );
    assert_eq!(password("PLAIN", b"\0only-user").as_deref(), None);
    let mut table = Writer::default();
    table.table(&Table::from([
        ("LOGIN".into(), Field::string("user")),
        ("PASSWORD".into(), Field::string("tb_a.b")),
    ]));
    // AMQPLAIN sends the table without its length.
    assert_eq!(
        password("AMQPLAIN", &table.buf[4..]).as_deref(),
        Some("tb_a.b")
    );
    assert_eq!(password("EXTERNAL", b""), None);
}
