use std::io::{BufReader, Cursor, Write};

use flate2::write::GzEncoder;
use flate2::Compression;
use sv_parsers::{
    parse_xmltv_date, parse_xmltv_epoch, parse_xmltv_epoch_f64, parse_xmltv_stream,
    parse_xmltv_stream_with_options, XmltvBatch, XmltvParseOptions,
    DEFAULT_XMLTV_CHANNEL_BATCH_SIZE, DEFAULT_XMLTV_PROGRAM_BATCH_SIZE,
};
use xz2::write::XzEncoder;

#[test]
fn parses_xmltv_timestamps_including_negative_half_hour_and_named_zones() {
    // Critical edge case: -0030 must NOT lose sign when "-00" parses to 0!
    // 2026-12-14 08:00:00 -00:30 == 2026-12-14 08:30:00Z
    let iso_neg_half = parse_xmltv_date("20261214080000 -0030").expect("-0030 should parse");
    assert_eq!(iso_neg_half, "2026-12-14T08:30:00.000Z");

    let epoch_neg_half = parse_xmltv_epoch("20261214080000 -0030").expect("-0030 epoch");
    let epoch_utc = parse_xmltv_epoch("20261214083000 +0000").expect("+0000 epoch");
    assert_eq!(epoch_neg_half, epoch_utc);

    // +0030 == 07:30:00Z
    assert_eq!(
        parse_xmltv_date("20261214080000 +0030").as_deref(),
        Some("2026-12-14T07:30:00.000Z")
    );

    // Named zones
    assert_eq!(
        parse_xmltv_date("20261214120000 Z").as_deref(),
        Some("2026-12-14T12:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 UTC").as_deref(),
        Some("2026-12-14T12:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 GMT").as_deref(),
        Some("2026-12-14T12:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 BST").as_deref(),
        Some("2026-12-14T11:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 EST").as_deref(),
        Some("2026-12-14T17:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 EDT").as_deref(),
        Some("2026-12-14T16:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 CST").as_deref(),
        Some("2026-12-14T18:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 CDT").as_deref(),
        Some("2026-12-14T17:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 MST").as_deref(),
        Some("2026-12-14T19:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 MDT").as_deref(),
        Some("2026-12-14T18:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 PST").as_deref(),
        Some("2026-12-14T20:00:00.000Z")
    );
    assert_eq!(
        parse_xmltv_date("20261214120000 PDT").as_deref(),
        Some("2026-12-14T19:00:00.000Z")
    );

    // Compact without seconds + annotation
    assert_eq!(
        parse_xmltv_date("202612140800 -0030 (NST)").as_deref(),
        Some("2026-12-14T08:30:00.000Z")
    );
    // Unbalanced annotation fails
    assert_eq!(parse_xmltv_date("202612140800 -0030 (NST"), None);

    // ISO 8601 forms & subsecond truncation
    assert_eq!(
        parse_xmltv_date("2026-12-14T08:30:15.123456+02:00").as_deref(),
        Some("2026-12-14T06:30:15.123Z")
    );
    assert_eq!(
        parse_xmltv_date("2026-12-14").as_deref(),
        Some("2026-12-14T00:00:00.000Z")
    );
    let subsec = parse_xmltv_epoch_f64("2026-12-14T00:00:00.500Z").expect("f64 epoch");
    assert!((subsec.fract() - 0.5).abs() < 1e-6);

    // 24:00 midnight rollover
    assert_eq!(
        parse_xmltv_date("20261214240000 +0000").as_deref(),
        Some("2026-12-15T00:00:00.000Z")
    );
}

fn sample_xmltv_doc(channel_count: usize, program_count: usize) -> String {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><tv>");
    for i in 0..channel_count {
        xml.push_str(&format!(
            "<channel id=\"ch.{i}\"><display-name lang=\"en\">Channel &amp; {i}</display-name><icon src=\"https://img.example.test/{i}.png\" width=\"64\" height=\"64\"/><url>https://site.example.test/{i}</url></channel>"
        ));
    }
    for j in 0..program_count {
        let ch = j % channel_count.max(1);
        xml.push_str(&format!(
            "<programme start=\"20261214080000 -0030\" stop=\"20261214090000 -0030\" channel=\"ch.{ch}\">\
            <title lang=\"en\">Show {j}</title>\
            <desc lang=\"en\">Desc {j}</desc>\
            <category lang=\"en\">News</category>\
            <date>20261214</date>\
            <episode-num system=\"onscreen\">S01E01</episode-num>\
            <icon src=\"https://img.example.test/p{j}.jpg\"/>\
            <rating system=\"MPAA\"><value>PG</value></rating>\
            </programme>"
        ));
    }
    xml.push_str("</tv>");
    xml
}

#[test]
fn streams_plain_xmltv_in_default_batches_of_100_channels_and_1000_programs() {
    assert_eq!(DEFAULT_XMLTV_CHANNEL_BATCH_SIZE, 100);
    assert_eq!(DEFAULT_XMLTV_PROGRAM_BATCH_SIZE, 1000);

    let xml = sample_xmltv_doc(205, 2005);
    let mut channel_batch_sizes = Vec::new();
    let mut program_batch_sizes = Vec::new();
    let mut sample_program = None;
    let mut sample_channel = None;

    let stats = parse_xmltv_stream(
        BufReader::new(Cursor::new(xml.as_bytes())),
        Some("https://epg.example.test/guide.xml"),
        |batch| {
            match batch {
                XmltvBatch::Channels(chs) => {
                    channel_batch_sizes.push(chs.len());
                    if sample_channel.is_none() {
                        sample_channel = chs.into_iter().next();
                    }
                }
                XmltvBatch::Programs(progs) => {
                    program_batch_sizes.push(progs.len());
                    if sample_program.is_none() {
                        sample_program = progs.into_iter().next();
                    }
                }
            }
            Ok(())
        },
    )
    .expect("plain XMLTV should parse");

    assert_eq!(stats.total_channels, 205);
    assert_eq!(stats.total_programs, 2005);
    assert_eq!(channel_batch_sizes, vec![100, 100, 5]);
    assert_eq!(program_batch_sizes, vec![1000, 1000, 5]);

    let ch = sample_channel.expect("sample channel");
    assert_eq!(ch.id, "ch.0");
    assert_eq!(ch.display_name[0].value, "Channel & 0");
    assert_eq!(ch.icon[0].width, Some(64));
    assert_eq!(
        ch.source_url.as_deref(),
        Some("https://epg.example.test/guide.xml")
    );

    let prog = sample_program.expect("sample program");
    assert_eq!(prog.channel, "ch.0");
    assert_eq!(prog.start, "2026-12-14T08:30:00.000Z");
    assert_eq!(prog.stop, "2026-12-14T09:30:00.000Z");
    assert_eq!(prog.title, "Show 0");
    assert_eq!(prog.desc.as_deref(), Some("Desc 0"));
    assert_eq!(prog.category.as_deref(), Some("News"));
    assert_eq!(prog.episode_num.as_deref(), Some("S01E01"));
    assert_eq!(prog.rating.as_deref(), Some("PG"));
    assert_eq!(
        prog.icon_url.as_deref(),
        Some("https://img.example.test/p0.jpg")
    );
}

#[test]
fn streams_gzip_and_xz_xmltv_automatically_via_magic_bytes() {
    let xml = sample_xmltv_doc(3, 4);

    // .xml.gz
    let mut gz_encoder = GzEncoder::new(Vec::new(), Compression::default());
    gz_encoder.write_all(xml.as_bytes()).expect("gz write");
    let gz_bytes = gz_encoder.finish().expect("gz finish");

    let mut gz_channels = 0usize;
    let mut gz_programs = 0usize;
    let gz_stats = parse_xmltv_stream(
        BufReader::new(Cursor::new(gz_bytes)),
        Some("https://epg.example.test/guide.xml.gz"),
        |batch| {
            match batch {
                XmltvBatch::Channels(chs) => gz_channels += chs.len(),
                XmltvBatch::Programs(progs) => gz_programs += progs.len(),
            }
            Ok(())
        },
    )
    .expect("gzip XMLTV should parse");
    assert_eq!(gz_stats.total_channels, 3);
    assert_eq!(gz_stats.total_programs, 4);
    assert_eq!(gz_channels, 3);
    assert_eq!(gz_programs, 4);

    // .xml.xz
    let mut xz_encoder = XzEncoder::new(Vec::new(), 6);
    xz_encoder.write_all(xml.as_bytes()).expect("xz write");
    let xz_bytes = xz_encoder.finish().expect("xz finish");

    let mut xz_channels = 0usize;
    let mut xz_programs = 0usize;
    let xz_stats = parse_xmltv_stream_with_options(
        BufReader::new(Cursor::new(xz_bytes)),
        XmltvParseOptions {
            source_url: Some("https://epg.example.test/guide.xml.xz".to_string()),
            ..Default::default()
        },
        |batch| {
            match batch {
                XmltvBatch::Channels(chs) => xz_channels += chs.len(),
                XmltvBatch::Programs(progs) => xz_programs += progs.len(),
            }
            Ok(())
        },
    )
    .expect("xz XMLTV should parse");
    assert_eq!(xz_stats.total_channels, 3);
    assert_eq!(xz_stats.total_programs, 4);
    assert_eq!(xz_channels, 3);
    assert_eq!(xz_programs, 4);
}

#[test]
fn handles_uncompressed_xml_with_gz_extension_cdata_cancellation_and_corrupt_gz() {
    // 1) Already-decompressed XML served from a .xml.gz URL (e.g. HTTP Content-Encoding)
    let plain_xml = "\u{FEFF}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
        <tv><channel id=\"c1\"><display-name>One</display-name></channel>\
        <programme start=\"202612140800 +2\" channel=\"c1\"><title>Show</title><desc><![CDATA[Line <1>]]></desc></programme>\
        <programme start=\"invalid\" channel=\"c1\"><title>Bad</title></programme></tv>";

    let mut ch_count = 0usize;
    let mut programs = Vec::new();
    let stats = parse_xmltv_stream(
        BufReader::new(Cursor::new(plain_xml.as_bytes())),
        Some("https://epg.example.test/guide.xml.gz"),
        |batch| {
            match batch {
                XmltvBatch::Channels(chs) => ch_count += chs.len(),
                XmltvBatch::Programs(progs) => programs.extend(progs),
            }
            Ok(())
        },
    )
    .expect("plain XML under .gz URL should pass through");

    assert_eq!(ch_count, 1);
    assert_eq!(stats.total_programs, 2);
    assert_eq!(programs.len(), 1);
    assert_eq!(programs[0].start, "2026-12-14T06:00:00.000Z");
    assert_eq!(programs[0].stop, "");
    assert_eq!(programs[0].desc.as_deref(), Some("Line <1>"));

    // 2) Corrupt .gz bytes with .gz extension fail cleanly
    let corrupt = [0x1f, 0x8b, 0x08, 0x00, 0xff, 0xff, 0xff, 0xff];
    let err = parse_xmltv_stream(
        BufReader::new(Cursor::new(&corrupt)),
        Some("https://epg.example.test/corrupt.xml.gz"),
        |_| Ok(()),
    )
    .expect_err("corrupt gzip must fail");
    let app_err: sv_core::AppError = err.into();
    assert!(matches!(app_err, sv_core::AppError::Io { .. }));

    // 3) Callback cancellation stops streaming immediately
    let large_xml = sample_xmltv_doc(5, 25);
    let cancel_err = parse_xmltv_stream_with_options(
        BufReader::new(Cursor::new(large_xml.as_bytes())),
        XmltvParseOptions {
            channel_batch_size: 2,
            program_batch_size: 5,
            ..Default::default()
        },
        |_batch| {
            Err(sv_core::AppError::Cancelled {
                operation_id: Some("op-1".to_string()),
            })
        },
    )
    .expect_err("cancellation should propagate");
    let cancel_app_err: sv_core::AppError = cancel_err.into();
    assert!(matches!(
        cancel_app_err,
        sv_core::AppError::Cancelled { .. }
    ));
}

