use std::io::{BufReader, Cursor, Write};

use flate2::write::GzEncoder;
use flate2::Compression;
use sv_parsers::{
    parse_xmltv_stream_with_options, ParserError, XmltvParseOptions,
};
use xz2::write::XzEncoder;

#[test]
fn xmltv_gzip_and_xz_decompression_bombs_return_decompression_error() {
    let mut xml = String::from("<tv><channel id=\"c1\"><display-name>One</display-name></channel>");
    for i in 0..200 {
        xml.push_str(&format!(
            "<programme start=\"20261214080000 +0000\" stop=\"20261214090000 +0000\" channel=\"c1\"><title>Show {i}</title></programme>"
        ));
    }
    xml.push_str("</tv>");
    assert!(xml.len() > 8192);

    // .gz bomb exceeding max_decompressed_bytes
    let mut gz_enc = GzEncoder::new(Vec::new(), Compression::best());
    gz_enc.write_all(xml.as_bytes()).expect("gz write");
    let gz_bytes = gz_enc.finish().expect("gz finish");

    let gz_err = parse_xmltv_stream_with_options(
        BufReader::new(Cursor::new(gz_bytes)),
        XmltvParseOptions {
            source_url: Some("https://epg.example.invalid/bomb.xml.gz".into()),
            max_decompressed_bytes: Some(4096),
            ..Default::default()
        },
        |_| Ok(()),
    )
    .expect_err("gz exceeding max_decompressed_bytes must fail");
    assert!(
        matches!(gz_err, ParserError::Decompression(_)),
        "expected ParserError::Decompression for gz bomb, got {gz_err:?}"
    );

    // .xz bomb exceeding max_decompressed_bytes
    let mut xz_enc = XzEncoder::new(Vec::new(), 6);
    xz_enc.write_all(xml.as_bytes()).expect("xz write");
    let xz_bytes = xz_enc.finish().expect("xz finish");

    let xz_err = parse_xmltv_stream_with_options(
        BufReader::new(Cursor::new(xz_bytes)),
        XmltvParseOptions {
            source_url: Some("https://epg.example.invalid/bomb.xml.xz".into()),
            max_decompressed_bytes: Some(4096),
            ..Default::default()
        },
        |_| Ok(()),
    )
    .expect_err("xz exceeding max_decompressed_bytes must fail");
    assert!(
        matches!(xz_err, ParserError::Decompression(_)),
        "expected ParserError::Decompression for xz bomb, got {xz_err:?}"
    );
}
