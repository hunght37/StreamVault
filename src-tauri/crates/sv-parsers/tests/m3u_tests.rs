use std::collections::BTreeMap;
use std::io::{BufReader, Cursor};

use sv_core::{Channel, ChannelCatchup, ChannelDrm, ChannelTvg, EpgProgram};
use sv_parsers::{
    apply_channel_name_strip, extract_drm_from_raw, get_m3u_archive_days,
    get_m3u_catchup_window_end_seconds, get_playback_media_extension_from_url,
    has_episode_marker, is_clear_key_license_type, is_dash_stream_url, is_likely_m3u_movie,
    is_likely_m3u_vod, is_m3u_catchup_playback_supported, parse_m3u_reader, parse_m3u_str,
    resolve_m3u_catchup_url, strip_country_prefix,
};

#[test]
fn parses_m3u_with_utf8_bom_header_attributes_extgrp_extvlcopt_and_kodiprop() {
    let raw_m3u = "\u{FEFF}#EXTM3U url-tvg=\"https://epg.example.test/guide.xml.gz\" x-tvg-url='https://epg.example.test/backup.xml,file:///etc/passwd'\r\n\
#KODIPROP:inputstream.adaptive.license_type=clearkey\r\n\
#KODIPROP:inputstream.adaptive.license_key=00112233445566778899aabbccddeeff:ffeeddccbbaa99887766554433221100\r\n\
#EXTINF:-1 tvg-id=\"news.one\" tvg-name=\"News One\" tvg-logo=\"https://img.example.test/news.png\" tvg-rec=\"7\" group-title=\"News, World\" timeshift=\"3\" catchup=\"shift\" catchup-days=\"5\" radio=\"false\",US | News One, HD\r\n\
#EXTVLCOPT:http-user-agent=StreamAgent/1.0\r\n\
#EXTVLCOPT:http-referrer=https://ref.example.test/\r\n\
#EXTVLCOPT:http-origin=https://origin.example.test\r\n\
https://cdn.example.test/live/news.mpd\r\n\
#EXTINF:-1 tvg-id=\"radio.one\",Chill Radio\r\n\
#EXTGRP:Music Stations\r\n\
https://cdn.example.test/audio/chill.mp3\r\n";

    let parsed = parse_m3u_reader(BufReader::new(Cursor::new(raw_m3u.as_bytes())))
        .expect("M3U with BOM should parse");

    assert_eq!(
        parsed.header.epg_urls,
        vec![
            "https://epg.example.test/backup.xml".to_string(),
            "https://epg.example.test/guide.xml.gz".to_string(),
        ],
        "header EPG extraction must ignore non-http file:// URLs and prioritize x-tvg-url before url-tvg"
    );

    assert_eq!(parsed.items.len(), 2);

    let first = &parsed.items[0];
    assert_eq!(first.name, "US | News One, HD");
    assert_eq!(first.tvg.id, "news.one");
    assert_eq!(first.tvg.name, "News One");
    assert_eq!(first.tvg.logo, "https://img.example.test/news.png");
    assert_eq!(first.tvg.rec, "7");
    assert_eq!(first.group.title, "News, World");
    assert_eq!(first.timeshift.as_deref(), Some("3"));
    assert_eq!(
        first.catchup.as_ref().and_then(|c| c.catchup_type.as_deref()),
        Some("shift")
    );
    assert_eq!(
        first.catchup.as_ref().and_then(|c| c.days.as_deref()),
        Some("5")
    );
    assert_eq!(first.http.user_agent, "StreamAgent/1.0");
    assert_eq!(first.http.referrer, "https://ref.example.test/");
    assert_eq!(first.http.origin, "https://origin.example.test");
    assert_eq!(first.url, "https://cdn.example.test/live/news.mpd");
    assert!(is_dash_stream_url(&first.url));

    let mut expected_keys = BTreeMap::new();
    expected_keys.insert(
        "00112233445566778899aabbccddeeff".to_string(),
        "ffeeddccbbaa99887766554433221100".to_string(),
    );
    assert_eq!(
        first.drm,
        Some(ChannelDrm {
            license_type: "clearkey".to_string(),
            supported: true,
            clear_keys: Some(expected_keys),
        })
    );

    let second = &parsed.items[1];
    assert_eq!(second.name, "Chill Radio");
    assert_eq!(second.group.title, "Music Stations");
    assert_eq!(second.drm, None);
}

#[test]
fn parses_m3u_str_strips_utf8_bom_bytes_even_in_middle_of_empty_prefix() {
    let input = "\u{FEFF}#EXTM3U\n#EXTINF:-1,Demo\nhttps://cdn.example.test/live.m3u8\n";
    let parsed = parse_m3u_str(input).expect("parse_m3u_str should succeed");
    assert_eq!(parsed.items.len(), 1);
    assert_eq!(parsed.items[0].name, "Demo");
}

#[test]
fn kodiprop_extracts_clearkey_formats_and_marks_widevine_unsupported() {
    assert!(is_clear_key_license_type("ClearKey"));
    assert!(is_clear_key_license_type("org.w3.clearkey"));
    assert!(!is_clear_key_license_type("com.widevine.alpha"));

    // 1) Comma-separated hex & dashed UUID hex
    let raw_pairs = "\
#KODIPROP:inputstream.adaptive.license_type=org.w3.clearkey\n\
#KODIPROP:inputstream.adaptive.license_key=00112233-4455-6677-8899-AABBCCDDEEFF:ffeeddccbbaa99887766554433221100,0123456789abcdef0123456789abcdef:fedcba9876543210fedcba9876543210\n";
    let drm_pairs = extract_drm_from_raw(Some(raw_pairs)).expect("should parse pairs");
    assert!(drm_pairs.supported);
    assert_eq!(drm_pairs.license_type, "org.w3.clearkey");
    let keys = drm_pairs.clear_keys.expect("keys");
    assert_eq!(
        keys.get("00112233445566778899aabbccddeeff").map(String::as_str),
        Some("ffeeddccbbaa99887766554433221100")
    );
    assert_eq!(
        keys.get("0123456789abcdef0123456789abcdef").map(String::as_str),
        Some("fedcba9876543210fedcba9876543210")
    );

    // 2) W3C ClearKey JSON with base64url (unpadded)
    // 00112233445566778899aabbccddeeff -> ABEiM0RVZneImaq7zN3u_w
    // ffeeddccbbaa99887766554433221100 -> _-7dzLuqmYh3ZlVEMyIRAA
    let raw_w3c = "\
#KODIPROP:inputstream.adaptive.license_type=clearkey\n\
#KODIPROP:inputstream.adaptive.license_key={\"keys\":[{\"kty\":\"oct\",\"kid\":\"ABEiM0RVZneImaq7zN3u_w\",\"k\":\"_-7dzLuqmYh3ZlVEMyIRAA\"}]}\n";
    let drm_w3c = extract_drm_from_raw(Some(raw_w3c)).expect("should parse W3C JSON");
    assert!(drm_w3c.supported);
    assert_eq!(
        drm_w3c
            .clear_keys
            .as_ref()
            .and_then(|m| m.get("00112233445566778899aabbccddeeff"))
            .map(String::as_str),
        Some("ffeeddccbbaa99887766554433221100")
    );

    // 3) Plain {kid: key} JSON with standard base64 + padded
    let raw_plain_json = "\
#KODIPROP:inputstream.adaptive.drm_legacy=clearkey|{\"ABEiM0RVZneImaq7zN3u/w==\":\"/+7dzLuqmYh3ZlVEMyIRAA==\"}\n";
    let drm_plain = extract_drm_from_raw(Some(raw_plain_json)).expect("should parse plain JSON");
    assert!(drm_plain.supported);
    assert_eq!(
        drm_plain
            .clear_keys
            .as_ref()
            .and_then(|m| m.get("00112233445566778899aabbccddeeff"))
            .map(String::as_str),
        Some("ffeeddccbbaa99887766554433221100")
    );

    // 4) Implicit ClearKey without license_type
    let raw_implicit = "#KODIPROP:inputstream.adaptive.license_key=00112233445566778899aabbccddeeff:ffeeddccbbaa99887766554433221100\n";
    let drm_implicit = extract_drm_from_raw(Some(raw_implicit)).expect("implicit clearkey");
    assert!(drm_implicit.supported);
    assert_eq!(drm_implicit.license_type, "clearkey");

    // 5) Widevine & PlayReady -> supported: false
    let raw_widevine = "\
#KODIPROP:inputstream.adaptive.license_type=com.widevine.alpha\n\
#KODIPROP:inputstream.adaptive.license_key=https://license.example.test/wv\n";
    let drm_wv = extract_drm_from_raw(Some(raw_widevine)).expect("widevine should return Some");
    assert!(!drm_wv.supported);
    assert_eq!(drm_wv.license_type, "com.widevine.alpha");
    assert_eq!(drm_wv.clear_keys, None);

    let raw_playready = "#KODIPROP:inputstream.adaptive.drm_legacy=com.microsoft.playready|https://license.example.test/pr\n";
    let drm_pr = extract_drm_from_raw(Some(raw_playready)).expect("playready should return Some");
    assert!(!drm_pr.supported);
    assert_eq!(drm_pr.license_type, "com.microsoft.playready");

    // 6) ClearKey with license server URL instead of keys -> supported: false
    let raw_ck_url = "\
#KODIPROP:inputstream.adaptive.license_type=org.w3.clearkey\n\
#KODIPROP:inputstream.adaptive.license_key=https://keys.example.test/clearkey\n";
    let drm_ck_url = extract_drm_from_raw(Some(raw_ck_url)).expect("clearkey url");
    assert!(!drm_ck_url.supported);
}

#[test]
fn resolves_catchup_source_templates_and_shift_urls() {
    let program = EpgProgram {
        channel: "ch1".to_string(),
        start: "20261214083000 +0000".to_string(),
        stop: "20261214093000 +0000".to_string(),
        title: "Morning Show".to_string(),
        start_timestamp: Some(1_797_237_000),
        stop_timestamp: Some(1_797_240_600),
        ..Default::default()
    };
    let now = 1_797_245_000;

    // Shift mode (explicit type="shift", checks catchup-days / timeshift / tvg-rec)
    let shift_channel = Channel {
        url: "https://live.example.test/ch1/index.m3u8?token=abc".to_string(),
        name: "Channel 1".to_string(),
        timeshift: Some("3".to_string()),
        catchup: Some(ChannelCatchup {
            catchup_type: Some("shift".to_string()),
            source: None,
            days: None,
        }),
        ..Default::default()
    };
    assert_eq!(get_m3u_archive_days(&shift_channel), 3);
    assert!(is_m3u_catchup_playback_supported(&shift_channel));
    let shift_url = resolve_m3u_catchup_url(&shift_channel, &program, Some(now))
        .expect("shift URL should resolve");
    assert!(shift_url.contains("token=abc"));
    assert!(shift_url.contains("utc=1797237000"));
    assert!(shift_url.contains("lutc=1797245000"));
    assert_eq!(get_m3u_catchup_window_end_seconds(Some(&shift_url)), Some(now));

    // Source mode without template placeholders appends utc & lutc
    let source_plain = Channel {
        url: "https://live.example.test/ch1/index.m3u8".to_string(),
        name: "Channel 1".to_string(),
        tvg: ChannelTvg {
            rec: "7".to_string(),
            ..Default::default()
        },
        catchup: Some(ChannelCatchup {
            catchup_type: Some("default".to_string()),
            source: Some("https://archive.example.test/ch1/stream.m3u8".to_string()),
            days: None,
        }),
        ..Default::default()
    };
    let plain_url = resolve_m3u_catchup_url(&source_plain, &program, Some(now))
        .expect("source URL should resolve");
    assert_eq!(
        plain_url,
        "https://archive.example.test/ch1/stream.m3u8?utc=1797237000&lutc=1797245000"
    );

    // Source mode WITH template placeholders
    let source_tmpl = Channel {
        url: "https://live.example.test/ch1/index.m3u8".to_string(),
        name: "Channel 1".to_string(),
        catchup: Some(ChannelCatchup {
            catchup_type: Some("default".to_string()),
            source: Some(
                "https://archive.example.test/{Y}/{m}/{d}/{H}/{M}/{S}/archive.m3u8?start=${start}&end={end}&utc={utc}&duration={duration}&offset={offset}"
                    .to_string(),
            ),
            days: Some("5".to_string()),
        }),
        ..Default::default()
    };
    let tmpl_url = resolve_m3u_catchup_url(&source_tmpl, &program, Some(now))
        .expect("template URL should resolve");
    assert_eq!(
        tmpl_url,
        "https://archive.example.test/2026/12/14/08/30/00/archive.m3u8?start=1797237000&end=1797240600&utc=1797237000&duration=3600&offset=8000"
    );

    // Zero archive days -> unsupported
    let no_archive = Channel {
        url: "https://live.example.test/ch1/index.m3u8".to_string(),
        name: "No Archive".to_string(),
        ..Default::default()
    };
    assert!(!is_m3u_catchup_playback_supported(&no_archive));
    assert_eq!(resolve_m3u_catchup_url(&no_archive, &program, Some(now)), None);
}

#[test]
fn strips_country_prefixes_identically_to_reference() {
    assert_eq!(strip_country_prefix("US | CNN"), "CNN");
    assert_eq!(strip_country_prefix("UK - BBC One"), "BBC One");
    assert_eq!(strip_country_prefix("FR|TF1"), "TF1");
    assert_eq!(strip_country_prefix("|DE| ARD"), "ARD");
    assert_eq!(strip_country_prefix("US: CNN"), "CNN");
    assert_eq!(strip_country_prefix("ES - A3 - Sports"), "A3 - Sports");
    assert_eq!(strip_country_prefix("4K-DE - Cinema"), "Cinema");
    assert_eq!(strip_country_prefix("Sky - Sports F1"), "Sky - Sports F1");
    assert_eq!(strip_country_prefix("DUNE - Part Two"), "DUNE - Part Two");
    assert_eq!(strip_country_prefix("NCIS: LA"), "NCIS: LA");
    assert_eq!(strip_country_prefix("1917 - Trailer"), "1917 - Trailer");
    assert_eq!(strip_country_prefix("BBC One"), "BBC One");
    assert_eq!(strip_country_prefix("US | "), "US |");
    assert_eq!(apply_channel_name_strip(Some("US | CNN"), false), "US | CNN");
    assert_eq!(apply_channel_name_strip(Some("US | CNN"), true), "CNN");
}

#[test]
fn detects_m3u_vod_and_movies_accurately() {
    assert_eq!(
        get_playback_media_extension_from_url("https://cdn.example.test/live/ch.php?format=hls"),
        "m3u8"
    );
    assert_eq!(
        get_playback_media_extension_from_url("https://cdn.example.test/film.MKV?token=1"),
        "mkv"
    );

    let mp4_movie = Channel {
        url: "https://vod.example.test/films/sample_film.mp4".to_string(),
        name: "Sample Film (2024)".to_string(),
        ..Default::default()
    };
    assert!(is_likely_m3u_vod(&mp4_movie));
    assert!(is_likely_m3u_movie(&mp4_movie));

    let xtream_movie_hls = Channel {
        url: "https://vod.example.test/movie/user1/pass1/12345.m3u8".to_string(),
        name: "Another Film".to_string(),
        ..Default::default()
    };
    assert!(is_likely_m3u_vod(&xtream_movie_hls));
    assert!(is_likely_m3u_movie(&xtream_movie_hls));

    let episode_file = Channel {
        url: "https://vod.example.test/shows/show_s01e02.mkv".to_string(),
        name: "Show S01E02".to_string(),
        ..Default::default()
    };
    assert!(has_episode_marker(Some(&episode_file.name)));
    assert!(is_likely_m3u_vod(&episode_file));
    assert!(!is_likely_m3u_movie(&episode_file));

    let series_path = Channel {
        url: "https://vod.example.test/series/user1/pass1/999.mp4".to_string(),
        name: "Pilot".to_string(),
        ..Default::default()
    };
    assert!(is_likely_m3u_vod(&series_path));
    assert!(!is_likely_m3u_movie(&series_path));

    let film_4x4 = Channel {
        url: "https://vod.example.test/films/4x4.mp4".to_string(),
        name: "4x4".to_string(),
        ..Default::default()
    };
    assert!(!has_episode_marker(Some("4x4")));
    assert!(is_likely_m3u_movie(&film_4x4));

    let cyrillic_ep = Channel {
        url: "https://vod.example.test/ep.mp4".to_string(),
        name: "Шоу 2 серия".to_string(),
        ..Default::default()
    };
    assert!(has_episode_marker(Some(&cyrillic_ep.name)));
    assert!(!is_likely_m3u_movie(&cyrillic_ep));

    let dash_channel = Channel {
        url: "https://live.example.test/manifest.mpd".to_string(),
        name: "Live DASH".to_string(),
        ..Default::default()
    };
    assert!(!is_likely_m3u_vod(&dash_channel));

    let radio_channel = Channel {
        url: "https://vod.example.test/movie/radio.mp4".to_string(),
        name: "Radio".to_string(),
        radio: "true".to_string(),
        ..Default::default()
    };
    assert!(!is_likely_m3u_vod(&radio_channel));

    let query_ext_vod = Channel {
        url: "https://vod.example.test/play?extension=mkv".to_string(),
        name: "Sample Movie".to_string(),
        ..Default::default()
    };
    assert!(is_likely_m3u_vod(&query_ext_vod));
    assert!(is_likely_m3u_movie(&query_ext_vod));

    let star_wars = Channel {
        url: "https://vod.example.test/movie/starwars.mp4".to_string(),
        name: "Star Wars: Episode 1".to_string(),
        ..Default::default()
    };
    assert!(has_episode_marker(Some(&star_wars.name)));
    assert!(!is_likely_m3u_movie(&star_wars));
}

#[test]
fn handles_m3u_edge_cases_and_catchup_append_mode() {
    // Control chars in EXTVLCOPT stripped; duplicate EPG URLs deduplicated; quoted '=' preserved
    let raw = "\
#EXTM3U tvg-url=\"https://epg.example.test/a.xml https://epg.example.test/a.xml\"\n\
#EXTINF:-1 tvg-id=\"id=1\" catchup=\"append\" catchup-source=\"?utc={utc}&lutc={lutc}\" catchup-days=\"2\",Channel\n\
#EXTVLCOPT:http-user-agent=Agent\u{0007}One\n\
https://live.example.test/ch.m3u8\n";
    let parsed = parse_m3u_str(raw).expect("parse edge cases");
    assert_eq!(parsed.header.epg_urls, vec!["https://epg.example.test/a.xml"]);
    assert_eq!(parsed.items[0].tvg.id, "id=1");
    assert_eq!(parsed.items[0].http.user_agent, "AgentOne");

    let program = EpgProgram {
        channel: "id=1".to_string(),
        start: "20261214080000 -0030".to_string(),
        stop: "20261214090000 -0030".to_string(),
        title: "Test".to_string(),
        ..Default::default()
    };
    let resolved = resolve_m3u_catchup_url(&parsed.items[0], &program, Some(1_797_245_000))
        .expect("append catchup should resolve using XMLTV start timestamp");
    assert_eq!(
        resolved,
        "https://live.example.test/ch.m3u8?utc=1797237000&lutc=1797245000"
    );

    // Invalid ClearKey length (not 128-bit) -> supported: false
    let bad_len = "\
#KODIPROP:inputstream.adaptive.license_type=clearkey\n\
#KODIPROP:inputstream.adaptive.license_key=00112233:ffeeddcc\n";
    let drm = extract_drm_from_raw(Some(bad_len)).expect("returns Some with supported=false");
    assert!(!drm.supported);
    assert_eq!(drm.clear_keys, None);
}

