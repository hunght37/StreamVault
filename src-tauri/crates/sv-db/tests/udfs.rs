use rusqlite::Connection;
use sv_db::udfs::configure_connection;

#[test]
fn epg_fold_channel_key_handles_unicode_and_null() {
    let conn = Connection::open_in_memory().expect("open memory");
    configure_connection(&conn, false).expect("configure");

    let cases = [
        ("TRT 1 HD", "trt 1 hd"),
        ("CANAL+ ÉÉN", "canal+ één"),
        ("Кино ТВ", "кино тв"),
        ("İstanbul TV", "i\u{307}stanbul tv"),
    ];
    for (input, expected) in cases {
        let actual: String = conn
            .query_row("SELECT epg_fold_channel_key(?1)", [input], |r| r.get(0))
            .unwrap();
        assert_eq!(actual, expected, "input={input}");
    }

    let null_res: Option<String> = conn
        .query_row("SELECT epg_fold_channel_key(NULL)", [], |r| r.get(0))
        .unwrap();
    assert_eq!(null_res, None);
}

#[test]
fn xmltv_legacy_epoch_handles_negative_half_hour_named_zones_and_iso() {
    let conn = Connection::open_in_memory().expect("open memory");
    configure_connection(&conn, false).expect("configure");

    let eval = |ts: &str| -> Option<f64> {
        conn.query_row("SELECT xmltv_legacy_epoch(?1)", [ts], |r| r.get(0))
            .unwrap()
    };

    // 2026-01-15 12:00:00 -0030 == 2026-01-15 12:30:00Z
    let expected_minus_0030 = chrono::DateTime::parse_from_rfc3339("2026-01-15T12:30:00Z")
        .unwrap()
        .timestamp() as f64;
    assert_eq!(eval("20260115120000 -0030"), Some(expected_minus_0030));

    // +0530: 2026-01-15 18:00:00 +0530 == 2026-01-15 12:30:00Z
    assert_eq!(eval("20260115180000 +0530"), Some(expected_minus_0030));

    // Named timezones: Z, UTC, GMT, BST, EST, EDT, CST, CDT, MST, MDT, PST, PDT
    let base_utc = chrono::DateTime::parse_from_rfc3339("2026-06-01T12:00:00Z")
        .unwrap()
        .timestamp() as f64;
    assert_eq!(eval("20260601120000 Z"), Some(base_utc));
    assert_eq!(eval("20260601120000 UTC"), Some(base_utc));
    assert_eq!(eval("20260601120000 GMT"), Some(base_utc));
    assert_eq!(eval("20260601130000 BST"), Some(base_utc));
    assert_eq!(eval("20260601070000 EST"), Some(base_utc));
    assert_eq!(eval("20260601080000 EDT"), Some(base_utc));
    assert_eq!(eval("20260601060000 CST"), Some(base_utc));
    assert_eq!(eval("20260601070000 CDT"), Some(base_utc));
    assert_eq!(eval("20260601050000 MST"), Some(base_utc));
    assert_eq!(eval("20260601060000 MDT"), Some(base_utc));
    assert_eq!(eval("20260601040000 PST"), Some(base_utc));
    assert_eq!(eval("20260601050000 PDT"), Some(base_utc));

    // ISO timestamps and annotations
    assert_eq!(eval("2026-06-01T12:00:00Z"), Some(base_utc));
    assert_eq!(eval("2026-06-01 12:00:00 +0000"), Some(base_utc));
    assert_eq!(eval("2026-06-01T08:00:00 EDT (Eastern)"), Some(base_utc));
    assert_eq!(eval("2026-06-01T12:00:00.500123Z"), Some(base_utc + 0.5));
    assert_eq!(eval("not-a-date"), None);
}
