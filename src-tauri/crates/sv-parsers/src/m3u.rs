use std::io::{BufRead, BufReader, Cursor};

use sv_core::models::channel::sanitize_header_value;
use sv_core::{Channel, ChannelCatchup};

use crate::error::ParserError;
use crate::kodiprop::extract_drm_from_raw;
use crate::m3u_attrs::{parse_extm3u_header, parse_m3u_attributes, M3uHeader};

pub const M3U_AUTO_IMPORT_EPG_URL_LIMIT: usize = 5;
pub const M3U_RECOMMENDED_EPG_URL_LIMIT: usize = 12;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedM3uPlaylist {
    pub header: M3uHeader,
    pub items: Vec<Channel>,
}

/// Parses an M3U/M3U8 playlist from an in-memory string.
pub fn parse_m3u_str(input: &str) -> Result<ParsedM3uPlaylist, ParserError> {
    parse_m3u_reader(BufReader::new(Cursor::new(input.as_bytes())))
}

/// Parses an M3U/M3U8 playlist from any streaming `BufRead` source.
pub fn parse_m3u_reader<R: BufRead>(reader: R) -> Result<ParsedM3uPlaylist, ParserError> {
    let mut items = Vec::new();
    let header = parse_m3u_stream(reader, |channel| {
        items.push(channel);
        Ok(())
    })?;
    Ok(ParsedM3uPlaylist { header, items })
}

/// Streams channels from an M3U/M3U8 `BufRead` source with bounded memory.
pub fn parse_m3u_stream<R, F>(mut reader: R, mut on_channel: F) -> Result<M3uHeader, ParserError>
where
    R: BufRead,
    F: FnMut(Channel) -> Result<(), sv_core::AppError>,
{
    let mut header = M3uHeader::default();
    let mut saw_header = false;
    let mut line_buf = String::new();
    let mut first_line = true;
    let mut pending = PendingEntry::default();

    loop {
        line_buf.clear();
        let bytes_read = reader.read_line(&mut line_buf)?;
        if bytes_read == 0 {
            break;
        }

        let mut line = line_buf.trim_end_matches(['\r', '\n']);
        if first_line {
            line = line.strip_prefix('\u{FEFF}').unwrap_or(line);
            first_line = false;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if !saw_header && starts_with_ignore_ascii_case(trimmed, "#EXTM3U") {
            saw_header = true;
            header = parse_extm3u_header(trimmed);
            continue;
        }

        if trimmed.starts_with('#') {
            handle_directive(trimmed, &mut pending);
            continue;
        }

        if pending.has_extinf {
            let channel = pending.finalize(trimmed);
            on_channel(channel)?;
        } else {
            pending.reset();
        }
    }

    Ok(header)
}

#[derive(Default)]
struct PendingEntry {
    has_extinf: bool,
    channel: Channel,
    raw_lines: Vec<String>,
}

impl PendingEntry {
    fn reset(&mut self) {
        self.has_extinf = false;
        self.channel = Channel::default();
        self.raw_lines.clear();
    }

    fn finalize(&mut self, url: &str) -> Channel {
        self.raw_lines.push(url.to_string());
        let raw_block = self.raw_lines.join("\n");
        let drm = extract_drm_from_raw(Some(&raw_block));

        let mut ch = std::mem::take(&mut self.channel);
        ch.url = url.to_string();
        ch.drm = drm;
        ch.raw = Some(raw_block);
        self.reset();
        ch
    }
}

fn handle_directive(line: &str, pending: &mut PendingEntry) {
    if let Some(after) = strip_prefix_ignore_ascii_case(line, "#EXTINF:") {
        if pending.has_extinf {
            pending.reset();
        }
        pending.has_extinf = true;
        pending.raw_lines.push(line.to_string());
        parse_extinf_into(after, &mut pending.channel);
        return;
    }

    if let Some(after) = strip_prefix_ignore_ascii_case(line, "#EXTGRP:") {
        let group_title = after.trim();
        if !group_title.is_empty() {
            pending.channel.group.title = group_title.to_string();
        }
        pending.raw_lines.push(line.to_string());
        return;
    }

    if let Some(after) = strip_prefix_ignore_ascii_case(line, "#EXTVLCOPT:") {
        parse_extvlcopt_into(after, &mut pending.channel);
        pending.raw_lines.push(line.to_string());
        return;
    }

    if starts_with_ignore_ascii_case(line, "#KODIPROP:") {
        pending.raw_lines.push(line.to_string());
    }
}

fn parse_extinf_into(after_prefix: &str, ch: &mut Channel) {
    let trimmed = after_prefix.trim_start();
    let attr_start = trimmed
        .find(|c: char| c.is_whitespace() || c == ',')
        .unwrap_or(trimmed.len());
    let rest = &trimmed[attr_start..];
    let (attrs, title) = parse_m3u_attributes(rest, true);

    if let Some(v) = attrs.get("tvg-id") {
        ch.tvg.id = v.clone();
    }
    if let Some(v) = attrs.get("tvg-name") {
        ch.tvg.name = v.clone();
    }
    if let Some(v) = attrs.get("tvg-url") {
        ch.tvg.url = v.clone();
    }
    if let Some(v) = attrs.get("tvg-logo") {
        ch.tvg.logo = v.clone();
    }
    if let Some(v) = attrs.get("tvg-rec") {
        ch.tvg.rec = v.clone();
    }
    if let Some(v) = attrs.get("group-title") {
        ch.group.title = v.clone();
    }
    if let Some(v) = attrs.get("timeshift").filter(|s| !s.is_empty()) {
        ch.timeshift = Some(v.clone());
    }
    if let Some(v) = attrs.get("epg-params").filter(|s| !s.is_empty()) {
        ch.epg_params = Some(v.clone());
    }
    if let Some(v) = attrs.get("radio") {
        ch.radio = v.clone();
    }

    let catchup_type = attrs
        .get("catchup")
        .or_else(|| attrs.get("catchup-type"))
        .filter(|s| !s.is_empty())
        .cloned();
    let catchup_source = attrs
        .get("catchup-source")
        .filter(|s| !s.is_empty())
        .cloned();
    let catchup_days = attrs
        .get("catchup-days")
        .filter(|s| !s.is_empty())
        .cloned();

    if catchup_type.is_some() || catchup_source.is_some() || catchup_days.is_some() {
        ch.catchup = Some(ChannelCatchup {
            catchup_type,
            source: catchup_source,
            days: catchup_days,
        });
    }

    ch.name = title.trim().to_string();
}

fn parse_extvlcopt_into(after_prefix: &str, ch: &mut Channel) {
    let Some((raw_key, raw_val)) = after_prefix.split_once('=') else {
        return;
    };
    let key = raw_key.trim().to_ascii_lowercase();
    let Some(clean_val) = sanitize_header_value(raw_val) else {
        return;
    };
    match key.as_str() {
        "http-user-agent" => ch.http.user_agent = clean_val,
        "http-referrer" | "http-referer" => ch.http.referrer = clean_val,
        "http-origin" => ch.http.origin = clean_val,
        _ => {}
    }
}

fn starts_with_ignore_ascii_case(haystack: &str, prefix: &str) -> bool {
    haystack
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn strip_prefix_ignore_ascii_case<'a>(haystack: &'a str, prefix: &str) -> Option<&'a str> {
    if starts_with_ignore_ascii_case(haystack, prefix) {
        Some(&haystack[prefix.len()..])
    } else {
        None
    }
}
