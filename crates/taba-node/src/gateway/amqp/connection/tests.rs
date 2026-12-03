use super::*;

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
