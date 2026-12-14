use rusqlite::Connection;

use crate::error::{is_busy_or_locked_error, map_sqlite_err, DbResult};

pub const EPG_START_INSTANT_INDEX: &str = "idx_epg_programs_start_instant_v1";
const STARTUP_INDEX_ROW_LIMIT: i64 = 10_000;

const SPACE: &str =
    "char(9,10,11,12,13,32,160,5760,8192,8193,8194,8195,8196,8197,8198,8199,8200,8201,8202,8232,8233,8239,8287,12288,65279)";

const EPG_NAMED_OFFSETS: &[(&str, &str)] = &[
    ("Z", "Z"),
    ("UT", "Z"),
    ("UTC", "Z"),
    ("GMT", "Z"),
    ("BST", "+01:00"),
    ("EST", "-05:00"),
    ("EDT", "-04:00"),
    ("CST", "-06:00"),
    ("CDT", "-05:00"),
    ("MST", "-07:00"),
    ("MDT", "-06:00"),
    ("PST", "-08:00"),
    ("PDT", "-07:00"),
];

pub fn epg_sql_is_iso_datetime(timestamp: &str) -> String {
    format!(
        "({timestamp} GLOB '????-??-??[T ]??:??*'
        AND (substr({timestamp}, 9, 2) < '29'
             OR date(substr({timestamp}, 1, 10), '+0 days') = substr({timestamp}, 1, 10)))"
    )
}

pub fn epg_sql_has_submillisecond_digits(timestamp: &str) -> String {
    format!("({timestamp} GLOB '*.[0-9][0-9][0-9][0-9]*')")
}

pub fn epg_sql_colon_offset(timestamp: &str) -> String {
    format!(
        "CASE
        WHEN substr({timestamp}, -5) GLOB '[+-][0-9][0-9][0-9][0-9]' THEN
            rtrim(substr({timestamp}, 1, length({timestamp}) - 5), char(9, 10, 13, 32))
            || substr({timestamp}, -5, 3) || ':' || substr({timestamp}, -2)
    END"
    )
}

pub fn epg_sql_timestamp<F>(timestamp: &str, native: F, legacy: &str) -> String
where
    F: Fn(&str) -> String,
{
    let with_colon_offset = epg_sql_colon_offset(timestamp);
    let is_iso = epg_sql_is_iso_datetime(timestamp);
    let has_subms = epg_sql_has_submillisecond_digits(timestamp);
    let n1 = native(timestamp);
    let n2 = native(&with_colon_offset);
    format!(
        "CASE WHEN {is_iso}
                   AND substr({timestamp}, 12, 2) < '24'
                   AND NOT {has_subms}
              THEN COALESCE({n1}, {n2}, {legacy})
              ELSE {legacy} END"
    )
}

fn named_offset(zone: &str, len_filter: Option<usize>) -> String {
    let alternatives: Vec<String> = EPG_NAMED_OFFSETS
        .iter()
        .filter(|(name, _)| len_filter.is_none_or(|l| name.len() == l))
        .map(|(name, offset)| format!("WHEN '{name}' THEN '{offset}'"))
        .collect();
    format!("CASE upper({zone}) {} END", alternatives.join(" "))
}

fn compact_start(value: &str) -> String {
    let date = format!(
        "substr({value}, 1, 4) || '-' || substr({value}, 5, 2) || '-' || substr({value}, 7, 2)"
    );
    let second = format!("substr({value}, 13, 2) GLOB '[0-9][0-9]'");
    let zone = format!("ltrim(substr({value}, CASE WHEN {second} THEN 15 ELSE 13 END), {SPACE})");
    let named = named_offset(&zone, None);
    let offset = format!(
        "COALESCE({named}, CASE
        WHEN {zone} = '' THEN 'Z'
        WHEN {zone} GLOB '[+-][0-9][0-9][0-9][0-9]' THEN substr({zone}, 1, 3) || ':' || substr({zone}, 4)
        WHEN {zone} GLOB '[+-][0-9][0-9]:[0-9][0-9]' THEN {zone}
    END)"
    );
    format!(
        "CASE WHEN date({date}, '+0 days') = ({date}) THEN
        unixepoch(({date}) || 'T' || substr({value}, 9, 2) || ':' || substr({value}, 11, 2)
            || ':' || (CASE WHEN {second} THEN substr({value}, 13, 2) ELSE '00' END) || ({offset}), 'subsec')
    END"
    )
}

fn with_named_offset(value: &str) -> String {
    let named: Vec<String> = [3usize, 2usize]
        .iter()
        .map(|&length| {
            let zone_expr = format!("substr({value}, -{length})");
            let map = named_offset(&zone_expr, Some(length));
            format!(
                "rtrim(substr({value}, 1, length({value}) - {length}), {SPACE}) || ({map})"
            )
        })
        .collect();
    format!("COALESCE({})", named.join(", "))
}

fn iso_with_named_offset(value: &str) -> String {
    let is_iso = epg_sql_is_iso_datetime(value);
    let has_subms = epg_sql_has_submillisecond_digits(value);
    let with_named = with_named_offset(value);
    format!(
        "CASE WHEN {is_iso}
                   AND NOT {has_subms}
              THEN unixepoch({with_named}, 'subsec') END"
    )
}

fn precise_iso_start(value: &str) -> String {
    let decimal = format!("instr({value}, '.')");
    let tail = format!("substr({value}, {decimal} + 1)");
    let truncated = format!("substr({value}, 1, {decimal} + 3) || ltrim({tail}, '0123456789')");
    let is_iso = epg_sql_is_iso_datetime(value);
    let has_subms = epg_sql_has_submillisecond_digits(value);
    let trunc_paren = format!("({truncated})");
    let colon = epg_sql_colon_offset(&trunc_paren);
    let named = with_named_offset(&trunc_paren);
    format!(
        "CASE WHEN {is_iso}
                  AND {has_subms}
                  AND substr({value}, 12, 2) < '24' THEN COALESCE(
                      unixepoch(({truncated}), 'subsec'),
                      unixepoch({colon}, 'subsec'),
                      unixepoch({named}, 'subsec')
                  ) END"
    )
}

/// Pure SQLite expression for `idx_epg_programs_start_instant_v1` (no UDFs).
pub fn epg_start_instant(column: &str) -> String {
    let trimmed = format!("trim({column}, {SPACE})");
    let native = |v: &str| format!("unixepoch({v}, 'subsec')");
    let iso_named_col = iso_with_named_offset(column);
    let precise_col = precise_iso_start(column);
    let compact_trim = compact_start(&trimmed);
    let iso_named_trim = iso_with_named_offset(&trimmed);
    let inner_ts = epg_sql_timestamp(&trimmed, native, &iso_named_trim);
    let precise_trim = precise_iso_start(&trimmed);
    let twelve_digits = "[0-9]".repeat(12);
    let legacy = format!(
        "COALESCE(
            CASE WHEN {column} GLOB '????-??-??[T ]??:??*[A-Za-z][A-Za-z]'
                 THEN {iso_named_col} END,
            {precise_col},
            CASE
                WHEN {trimmed} GLOB '{twelve_digits}*' THEN {compact_trim}
                WHEN {trimmed} GLOB '????-??-??*' THEN COALESCE({inner_ts}, {precise_trim})
            END
        )"
    );
    epg_sql_timestamp(column, native, &legacy)
}

pub fn create_epg_start_instant_index_sql() -> String {
    format!(
        "CREATE INDEX IF NOT EXISTS {EPG_START_INSTANT_INDEX} ON epg_programs({})",
        epg_start_instant("start")
    )
}

pub fn has_epg_start_search_index(conn: &Connection) -> DbResult<bool> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sqlite_schema WHERE type = 'index' AND name = ?1",
            [EPG_START_INSTANT_INDEX],
            |row| row.get(0),
        )
        .ok();
    Ok(exists.is_some())
}

pub fn prepare_small_epg_start_search_index(conn: &Connection) -> DbResult<()> {
    if has_epg_start_search_index(conn)? {
        return Ok(());
    }

    let large: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM epg_programs LIMIT 1 OFFSET ?1",
            [STARTUP_INDEX_ROW_LIMIT],
            |row| row.get(0),
        )
        .ok();
    if large.is_some() {
        return Ok(());
    }

    let prev_timeout: i64 = conn
        .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
        .unwrap_or(5000);
    let _ = conn.execute_batch("PRAGMA busy_timeout = 0;");
    let res = conn.execute_batch(&create_epg_start_instant_index_sql());
    let _ = conn.execute_batch(&format!("PRAGMA busy_timeout = {prev_timeout};"));

    match res {
        Ok(()) => Ok(()),
        Err(err) if is_busy_or_locked_error(&err) => Ok(()),
        Err(err) => Err(map_sqlite_err(err)),
    }
}
