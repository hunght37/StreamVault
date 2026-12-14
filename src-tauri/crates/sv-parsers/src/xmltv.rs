use std::io::BufRead;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use sv_core::{AppError, EpgChannel, EpgDisplayName, EpgIcon, EpgProgram};

use crate::error::ParserError;
use crate::xmltv_decode::{open_xmltv_decoder, DecompressionLimitError, XmltvParseOptions};
use crate::xmltv_time::{parse_xmltv_date, parse_xmltv_epoch};

const MAX_XMLTV_ELEMENT_TEXT_BYTES: usize = 1024 * 1024;
const XMLTV_SCRATCH_SHRINK_CAP: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmltvBatch {
    Channels(Vec<EpgChannel>),
    Programs(Vec<EpgProgram>),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct XmltvParseStats {
    pub total_channels: usize,
    pub total_programs: usize,
}

/// Streams an XMLTV feed (plain `.xml`, `.xml.gz`, or `.xml.xz`) in bounded-memory batches.
pub fn parse_xmltv_stream<R, F>(
    reader: R,
    source_url: Option<&str>,
    on_batch: F,
) -> Result<XmltvParseStats, ParserError>
where
    R: BufRead,
    F: FnMut(XmltvBatch) -> Result<(), AppError>,
{
    parse_xmltv_stream_with_options(
        reader,
        XmltvParseOptions {
            source_url: source_url.map(str::to_string),
            ..Default::default()
        },
        on_batch,
    )
}

/// Streams an XMLTV feed with explicit compression, batch size, and source options.
pub fn parse_xmltv_stream_with_options<R, F>(
    reader: R,
    options: XmltvParseOptions,
    mut on_batch: F,
) -> Result<XmltvParseStats, ParserError>
where
    R: BufRead,
    F: FnMut(XmltvBatch) -> Result<(), AppError>,
{
    let decoded = open_xmltv_decoder(reader, &options)?;
    parse_xmltv_inner(decoded, &options, &mut on_batch)
}

struct PendingProgram {
    program: EpgProgram,
    valid_timestamps: bool,
}

struct ParseState<'a, F> {
    source_url: Option<&'a str>,
    channel_batch_size: usize,
    program_batch_size: usize,
    channels: Vec<EpgChannel>,
    programs: Vec<EpgProgram>,
    stats: XmltvParseStats,
    current_channel: Option<EpgChannel>,
    current_program: Option<PendingProgram>,
    current_lang: String,
    text_buf: String,
    in_rating: bool,
    on_batch: &'a mut F,
}

impl<'a, F> ParseState<'a, F>
where
    F: FnMut(XmltvBatch) -> Result<(), AppError>,
{
    fn flush_channels(&mut self) -> Result<(), ParserError> {
        if !self.channels.is_empty() {
            let batch = std::mem::take(&mut self.channels);
            (self.on_batch)(XmltvBatch::Channels(batch))?;
        }
        Ok(())
    }

    fn flush_programs(&mut self) -> Result<(), ParserError> {
        if !self.programs.is_empty() {
            let batch = std::mem::take(&mut self.programs);
            (self.on_batch)(XmltvBatch::Programs(batch))?;
        }
        Ok(())
    }

    fn push_text_capped(&mut self, text: &str) {
        let remaining = MAX_XMLTV_ELEMENT_TEXT_BYTES.saturating_sub(self.text_buf.len());
        if remaining == 0 || text.is_empty() {
            return;
        }
        if text.len() <= remaining {
            self.text_buf.push_str(text);
        } else {
            let mut end = remaining;
            while end > 0 && !text.is_char_boundary(end) {
                end -= 1;
            }
            self.text_buf.push_str(&text[..end]);
        }
    }

    fn clear_text_buf(&mut self) {
        self.text_buf.clear();
        if self.text_buf.capacity() > XMLTV_SCRATCH_SHRINK_CAP {
            self.text_buf.shrink_to(XMLTV_SCRATCH_SHRINK_CAP);
        }
    }
}

fn parse_xmltv_inner<R, F>(
    reader: R,
    options: &XmltvParseOptions,
    on_batch: &mut F,
) -> Result<XmltvParseStats, ParserError>
where
    R: BufRead,
    F: FnMut(XmltvBatch) -> Result<(), AppError>,
{
    let mut xml = Reader::from_reader(reader);
    xml.config_mut().trim_text(false);

    let channel_batch_size = options.channel_batch_size.max(1);
    let program_batch_size = options.program_batch_size.max(1);

    let mut state = ParseState {
        source_url: options.source_url.as_deref(),
        channel_batch_size,
        program_batch_size,
        channels: Vec::with_capacity(channel_batch_size),
        programs: Vec::with_capacity(program_batch_size),
        stats: XmltvParseStats::default(),
        current_channel: None,
        current_program: None,
        current_lang: String::new(),
        text_buf: String::new(),
        in_rating: false,
        on_batch,
    };

    let mut buf = Vec::with_capacity(4096);
    loop {
        buf.clear();
        if buf.capacity() > XMLTV_SCRATCH_SHRINK_CAP {
            buf.shrink_to(XMLTV_SCRATCH_SHRINK_CAP);
        }
        match xml.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => handle_start(&xml, e, false, &mut state)?,
            Ok(Event::Empty(ref e)) => handle_start(&xml, e, true, &mut state)?,
            Ok(Event::Text(e)) => {
                if state.current_channel.is_some() || state.current_program.is_some() {
                    let text = e
                        .unescape()
                        .map_err(|err| ParserError::Malformed(err.to_string()))?;
                    state.push_text_capped(&text);
                }
            }
            Ok(Event::CData(e)) => {
                if state.current_channel.is_some() || state.current_program.is_some() {
                    let text = xml
                        .decoder()
                        .decode(&e)
                        .map_err(|err| ParserError::Malformed(err.to_string()))?;
                    state.push_text_capped(&text);
                }
            }
            Ok(Event::End(ref e)) => handle_end(e.name().as_ref(), &mut state)?,
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(quick_xml::Error::Io(io_err)) => {
                if io_err
                    .get_ref()
                    .and_then(|e| e.downcast_ref::<DecompressionLimitError>())
                    .is_some()
                {
                    return Err(ParserError::Decompression(io_err.to_string()));
                }
                return Err(ParserError::Io(std::io::Error::new(
                    io_err.kind(),
                    io_err.to_string(),
                )));
            }
            Err(err) => return Err(ParserError::Malformed(err.to_string())),
        }
    }

    state.flush_channels()?;
    state.flush_programs()?;
    Ok(state.stats)
}

fn handle_start<R: BufRead, F: FnMut(XmltvBatch) -> Result<(), AppError>>(
    xml: &Reader<R>,
    e: &BytesStart<'_>,
    is_empty: bool,
    state: &mut ParseState<'_, F>,
) -> Result<(), ParserError> {
    let name = e.name();
    state.clear_text_buf();

    match name.as_ref() {
        b"channel" => {
            let id = read_attr(xml, e, b"id")?.unwrap_or_default();
            state.current_channel = Some(EpgChannel {
                id,
                display_name: Vec::new(),
                icon: Vec::new(),
                url: Vec::new(),
                source_url: state.source_url.map(str::to_string),
            });
            if is_empty {
                finalize_channel(state)?;
            }
        }
        b"programme" => {
            state.flush_channels()?;
            let channel = read_attr(xml, e, b"channel")?.unwrap_or_default();
            let raw_start = read_attr(xml, e, b"start")?.unwrap_or_default();
            let raw_stop = read_attr(xml, e, b"stop")?.unwrap_or_default();
            let trimmed_stop = raw_stop.trim();

            let start_iso = parse_xmltv_date(&raw_start);
            let start_ts = parse_xmltv_epoch(&raw_start);
            let (stop_iso, stop_ts, stop_valid) = if trimmed_stop.is_empty() {
                (Some(String::new()), None, true)
            } else {
                let parsed_stop = parse_xmltv_date(trimmed_stop);
                let parsed_ts = parse_xmltv_epoch(trimmed_stop);
                (parsed_stop.clone(), parsed_ts, parsed_stop.is_some())
            };

            state.current_program = Some(PendingProgram {
                program: EpgProgram {
                    channel,
                    start: start_iso.clone().unwrap_or_default(),
                    stop: stop_iso.unwrap_or_default(),
                    start_timestamp: start_ts,
                    stop_timestamp: stop_ts,
                    source_url: state.source_url.map(str::to_string),
                    ..Default::default()
                },
                valid_timestamps: start_iso.is_some() && stop_valid,
            });
            if is_empty {
                finalize_program(state)?;
            }
        }
        b"icon" => {
            let src = read_attr(xml, e, b"src")?.unwrap_or_default();
            let width = read_attr(xml, e, b"width")?.and_then(|v| v.parse::<u32>().ok());
            let height = read_attr(xml, e, b"height")?.and_then(|v| v.parse::<u32>().ok());
            if let Some(ch) = state.current_channel.as_mut() {
                ch.icon.push(EpgIcon { src, width, height });
            } else if let Some(pending) = state.current_program.as_mut() {
                if pending.program.icon_url.is_none() && !src.is_empty() {
                    pending.program.icon_url = Some(src);
                }
            }
        }
        b"display-name" | b"title" | b"desc" | b"category" => {
            state.current_lang = read_attr(xml, e, b"lang")?.unwrap_or_default();
        }
        b"rating" if !is_empty => {
            state.in_rating = true;
        }
        _ => {}
    }

    Ok(())
}

fn handle_end<F: FnMut(XmltvBatch) -> Result<(), AppError>>(
    name: &[u8],
    state: &mut ParseState<'_, F>,
) -> Result<(), ParserError> {
    let text = state.text_buf.trim().to_string();

    if let Some(ch) = state.current_channel.as_mut() {
        match name {
            b"display-name" => ch.display_name.push(EpgDisplayName {
                lang: std::mem::take(&mut state.current_lang),
                value: text,
            }),
            b"url" if !text.is_empty() => ch.url.push(text),
            b"channel" => finalize_channel(state)?,
            _ => {}
        }
    } else if let Some(pending) = state.current_program.as_mut() {
        match name {
            b"title" if pending.program.title.is_empty() && !text.is_empty() => {
                pending.program.title = text;
            }
            b"desc" if pending.program.desc.is_none() && !text.is_empty() => {
                pending.program.desc = Some(text);
            }
            b"category" if pending.program.category.is_none() && !text.is_empty() => {
                pending.program.category = Some(text);
            }
            b"date" if !text.is_empty() => {
                pending.program.date = Some(text);
            }
            b"episode-num" if pending.program.episode_num.is_none() && !text.is_empty() => {
                pending.program.episode_num = Some(text);
            }
            b"value" if state.in_rating && pending.program.rating.is_none() && !text.is_empty() => {
                pending.program.rating = Some(text);
            }
            b"rating" => state.in_rating = false,
            b"programme" => finalize_program(state)?,
            _ => {}
        }
    }

    state.clear_text_buf();
    Ok(())
}

fn finalize_channel<F: FnMut(XmltvBatch) -> Result<(), AppError>>(
    state: &mut ParseState<'_, F>,
) -> Result<(), ParserError> {
    if let Some(ch) = state.current_channel.take() {
        state.channels.push(ch);
        state.stats.total_channels += 1;
        if state.channels.len() >= state.channel_batch_size {
            state.flush_channels()?;
        }
    }
    Ok(())
}

fn finalize_program<F: FnMut(XmltvBatch) -> Result<(), AppError>>(
    state: &mut ParseState<'_, F>,
) -> Result<(), ParserError> {
    state.in_rating = false;
    if let Some(pending) = state.current_program.take() {
        if pending.valid_timestamps {
            state.programs.push(pending.program);
        }
        state.stats.total_programs += 1;
        if state.programs.len() >= state.program_batch_size {
            state.flush_channels()?;
            state.flush_programs()?;
        }
    }
    Ok(())
}

fn read_attr<R: BufRead>(
    xml: &Reader<R>,
    e: &BytesStart<'_>,
    key: &[u8],
) -> Result<Option<String>, ParserError> {
    for attr_res in e.attributes() {
        let attr = attr_res.map_err(|err| ParserError::Malformed(err.to_string()))?;
        if attr.key.as_ref() == key {
            let val = attr
                .decode_and_unescape_value(xml.decoder())
                .map_err(|err| ParserError::Malformed(err.to_string()))?;
            return Ok(Some(val.into_owned()));
        }
    }
    Ok(None)
}
