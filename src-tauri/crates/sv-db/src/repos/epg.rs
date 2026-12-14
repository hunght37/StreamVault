use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};
use sv_core::{EpgChannel, EpgChannelMapping, EpgProgram};

use crate::error::{map_sqlite_err, DbResult};
pub use crate::repos::epg_queries::{
    get_epg_channels, get_epg_programs, get_now_playing_batch, search_epg_channels,
};
use crate::writer::{OperationContext, BATCH_SIZE};

pub fn upsert_epg_batch(
    conn: &mut Connection,
    ctx: &mut OperationContext,
    source_url: &str,
    channels: &[EpgChannel],
    programs: &[EpgProgram],
    refresh_source: bool,
) -> DbResult<(usize, usize)> {
    let mut ch_count = 0usize;
    {
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        if refresh_source {
            tx.execute("DELETE FROM epg_programs WHERE source_url = ?1", [source_url])
                .map_err(map_sqlite_err)?;
            tx.execute(
                "DELETE FROM epg_channel_names WHERE source_url = ?1",
                [source_url],
            )
            .map_err(map_sqlite_err)?;
            tx.execute(
                "DELETE FROM epg_channel_sources WHERE source_url = ?1",
                [source_url],
            )
            .map_err(map_sqlite_err)?;
            tx.execute(
                "DELETE FROM epg_channels
                 WHERE source_url = ?1
                   AND NOT EXISTS (SELECT 1 FROM epg_programs WHERE epg_programs.channel_id = epg_channels.id)
                   AND NOT EXISTS (SELECT 1 FROM epg_channel_sources WHERE epg_channel_sources.channel_id = epg_channels.id)",
                [source_url],
            )
            .map_err(map_sqlite_err)?;
        }

        let mut ins_ch = tx
            .prepare_cached(
                "INSERT INTO epg_channels (id, display_name, icon_url, url, source_url, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
                 ON CONFLICT(id) DO UPDATE SET
                    display_name = excluded.display_name,
                    icon_url = excluded.icon_url,
                    url = excluded.url,
                    updated_at = excluded.updated_at",
            )
            .map_err(map_sqlite_err)?;
        let mut ins_src = tx
            .prepare_cached(
                "INSERT INTO epg_channel_sources
                    (channel_id, source_url, display_name, icon_url, url, updated_at, write_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                     (SELECT COALESCE(MAX(write_order), 0) + 1 FROM epg_channel_sources WHERE channel_id = ?1))
                 ON CONFLICT(channel_id, source_url) DO UPDATE SET
                    display_name = excluded.display_name,
                    icon_url = excluded.icon_url,
                    url = excluded.url,
                    updated_at = excluded.updated_at,
                    write_order = excluded.write_order",
            )
            .map_err(map_sqlite_err)?;
        let mut ins_name = tx
            .prepare_cached(
                "INSERT OR IGNORE INTO epg_channel_names (channel_id, source_url, display_name)
                 VALUES (?1, ?2, ?3)",
            )
            .map_err(map_sqlite_err)?;

        for ch in channels {
            let display = ch
                .display_name
                .first()
                .map(|d| d.value.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&ch.id);
            let icon = ch.icon.first().map(|i| i.src.as_str());
            let url = ch.url.first().map(String::as_str);

            ins_ch
                .execute(params![ch.id, display, icon, url, source_url])
                .map_err(map_sqlite_err)?;
            ins_src
                .execute(params![ch.id, source_url, display, icon, url])
                .map_err(map_sqlite_err)?;

            let mut names: HashSet<&str> = ch
                .display_name
                .iter()
                .map(|d| d.value.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if names.is_empty() {
                names.insert(display.trim());
            }
            for name in names {
                if !name.is_empty() {
                    ins_name
                        .execute(params![ch.id, source_url, name])
                        .map_err(map_sqlite_err)?;
                }
            }
            ch_count += 1;
        }
        drop(ins_ch);
        drop(ins_src);
        drop(ins_name);
        tx.commit().map_err(map_sqlite_err)?;
    }

    let total_progs = programs.len() as u64;
    let mut prog_count = 0usize;
    for chunk in programs.chunks(BATCH_SIZE) {
        ctx.check_cancelled()?;
        let tx = conn.transaction().map_err(map_sqlite_err)?;
        let mut chunk_inserted = 0usize;
        {
            let mut ins_prog = tx
                .prepare_cached(
                    "INSERT INTO epg_programs
                        (channel_id, start, stop, title, description, category, icon_url, rating, episode_num, source_url)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                )
                .map_err(map_sqlite_err)?;
            for p in chunk {
                let effective_src = p.source_url.as_deref().unwrap_or(source_url);
                match ins_prog.execute(params![
                    p.channel,
                    p.start,
                    p.stop,
                    p.title,
                    p.desc,
                    p.category,
                    p.icon_url,
                    p.rating,
                    p.episode_num,
                    effective_src,
                ]) {
                    Ok(changed) => {
                        chunk_inserted += changed;
                    }
                    Err(rusqlite::Error::SqliteFailure(err, _))
                        if err.code == rusqlite::ErrorCode::ConstraintViolation => {}
                    Err(err) => return Err(map_sqlite_err(err)),
                }
            }
        }
        tx.commit().map_err(map_sqlite_err)?;
        prog_count += chunk_inserted;
        ctx.report_progress("saving-epg-programs", prog_count as u64, Some(total_progs));
    }

    Ok((ch_count, prog_count))
}

pub fn save_epg_mapping(
    conn: &mut Connection,
    channel_key: &str,
    epg_channel_id: &str,
    playlist_id: Option<&str>,
) -> DbResult<()> {
    conn.execute(
        "INSERT INTO epg_channel_mappings (channel_key, epg_channel_id, playlist_id, updated_at)
         VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
         ON CONFLICT(channel_key) DO UPDATE SET
            epg_channel_id = excluded.epg_channel_id,
            playlist_id = excluded.playlist_id,
            updated_at = excluded.updated_at",
        params![channel_key, epg_channel_id, playlist_id],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}

pub fn get_epg_mapping(conn: &Connection, channel_key: &str) -> DbResult<Option<EpgChannelMapping>> {
    conn.query_row(
        "SELECT id, channel_key, epg_channel_id, playlist_id
         FROM epg_channel_mappings WHERE channel_key = ?1",
        [channel_key],
        |r| {
            Ok(EpgChannelMapping {
                id: r.get(0)?,
                channel_key: r.get(1)?,
                epg_channel_id: r.get(2)?,
                playlist_id: r.get(3)?,
            })
        },
    )
    .optional()
    .map_err(map_sqlite_err)
}

pub fn delete_epg_mapping(conn: &mut Connection, channel_key: &str) -> DbResult<()> {
    conn.execute(
        "DELETE FROM epg_channel_mappings WHERE channel_key = ?1",
        [channel_key],
    )
    .map_err(map_sqlite_err)?;
    Ok(())
}
