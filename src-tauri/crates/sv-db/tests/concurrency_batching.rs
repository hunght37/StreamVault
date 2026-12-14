use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sv_core::{
    AppError, DbOperationEvent, EpgChannel, EpgDisplayName, EpgProgram, Playlist, PlaylistType,
    XtreamCatalogItemType, XtreamContentType,
};
use sv_db::{DbHandle, XtreamCategoryInput, XtreamContentInput, BATCH_SIZE};

fn temp_db_path(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("sv_db_conc_{name}_{nanos}_{}.db", std::process::id()))
}

struct TempDb(PathBuf);
impl TempDb {
    fn new(name: &str) -> Self {
        Self(temp_db_path(name))
    }
}
impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(format!("{}-wal", self.0.display()));
        let _ = std::fs::remove_file(format!("{}-shm", self.0.display()));
    }
}

fn synthetic_playlist(id: &str) -> Playlist {
    Playlist {
        id: id.to_string(),
        title: format!("Synthetic {id}"),
        playlist_type: Some(PlaylistType::Xtream),
        ..Playlist::default()
    }
}

#[tokio::test]
async fn batch_20k_cooperative_cancellation_and_throttled_progress() {
    let tmp = TempDb::new("cancel_20k");
    let events: Arc<Mutex<Vec<(Instant, DbOperationEvent)>>> = Arc::new(Mutex::new(Vec::new()));
    let events_cb = Arc::clone(&events);

    let db = DbHandle::open_with_progress(
        &tmp.0,
        Some(Arc::new(move |evt| {
            if let Ok(mut guard) = events_cb.lock() {
                guard.push((Instant::now(), evt));
            }
        })),
    )
    .expect("open db");

    db.upsert_playlist(synthetic_playlist("pl-cancel"))
        .await
        .expect("upsert playlist");
    db.save_xtream_categories(
        "pl-cancel".into(),
        XtreamContentType::Movies,
        vec![XtreamCategoryInput {
            category_id: 1,
            category_name: "Movies".into(),
        }],
        vec![],
        vec![],
    )
    .await
    .expect("save categories");

    let items: Vec<XtreamContentInput> = (1..=20_000)
        .map(|i| XtreamContentInput {
            category_xtream_id: 1,
            xtream_id: i,
            title: format!("Synthetic Movie {i}"),
            rating: Some("7.5".into()),
            added: Some("1700000000".into()),
            catalog_added: Some(1700000000),
            poster_url: None,
            backdrop_url: None,
            tmdb_id: None,
            release_year: Some(2024),
            original_title: None,
            epg_channel_id: None,
            tv_archive: None,
            tv_archive_duration: None,
            direct_source: None,
            content_type: XtreamCatalogItemType::Movie,
        })
        .collect();

    // Cancel after the first 5,000-row batch commits (when first progress event arrives).
    let db_for_cancel = db.clone();
    let op_id = "import-20k-cancel";
    let cancel_task = tokio::spawn(async move {
        loop {
            let count: i64 = db_for_cancel
                .read(|conn| {
                    conn.query_row("SELECT COUNT(*) FROM content", [], |r| r.get(0))
                        .map_err(|e| AppError::database(e.to_string()))
                })
                .await
                .unwrap_or(0);
            if count >= BATCH_SIZE as i64 {
                db_for_cancel.cancel_operation(op_id);
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });

    let res = db
        .save_xtream_content(op_id, "pl-cancel".into(), XtreamCatalogItemType::Movie, items)
        .await;
    let _ = cancel_task.await;

    assert!(
        matches!(res, Err(AppError::Cancelled { .. })),
        "expected Cancelled error, got {res:?}"
    );

    let persisted: i64 = db
        .read(|conn| {
            conn.query_row("SELECT COUNT(*) FROM content", [], |r| r.get(0))
                .map_err(|e| AppError::database(e.to_string()))
        })
        .await
        .expect("count");
    assert!(
        persisted >= BATCH_SIZE as i64 && persisted < 20_000,
        "expected partial 5000-row batch commit (<20k), got {persisted}"
    );
    assert_eq!(persisted % BATCH_SIZE as i64, 0, "must stop on 5000-row boundary");

    // Also verify progress throttle emits at most once per 100ms for intermediate batches
    let emitted = events.lock().unwrap();
    assert!(!emitted.is_empty(), "expected at least one DbOperationEvent");
    for pair in emitted.windows(2) {
        let dt = pair[1].0.duration_since(pair[0].0);
        if pair[1].1.processed < pair[1].1.total.unwrap_or(u64::MAX)
            && pair[0].1.phase == pair[1].1.phase
        {
            assert!(
                dt >= Duration::from_millis(90),
                "progress events fired too close together: {dt:?}"
            );
        }
    }
    drop(emitted);

    db.drain_and_shutdown(Duration::from_secs(2))
        .await
        .expect("shutdown");
}

#[tokio::test]
async fn concurrent_300k_write_and_read_epg_zero_sqlite_busy() {
    let tmp = TempDb::new("300k_epg_concurrent");
    let db = DbHandle::open(&tmp.0).expect("open db");

    db.upsert_playlist(synthetic_playlist("pl-300k"))
        .await
        .expect("upsert playlist");
    db.save_xtream_categories(
        "pl-300k".into(),
        XtreamContentType::Movies,
        vec![XtreamCategoryInput {
            category_id: 1,
            category_name: "Massive".into(),
        }],
        vec![],
        vec![],
    )
    .await
    .expect("save categories");

    // Seed EPG channels and programs first
    let epg_channels = vec![EpgChannel {
        id: "ch.news.1".into(),
        display_name: vec![EpgDisplayName {
            lang: "en".into(),
            value: "Synthetic News 1".into(),
        }],
        icon: vec![],
        url: vec![],
        source_url: Some("https://example.invalid/epg.xml".into()),
    }];
    let epg_programs = vec![
        EpgProgram {
            id: None,
            channel: "ch.news.1".into(),
            start: "2026-06-01T10:00:00Z".into(),
            stop: "2026-06-01T12:00:00Z".into(),
            title: "Morning Live".into(),
            desc: Some("Live bulletin".into()),
            category: Some("News".into()),
            start_timestamp: None,
            stop_timestamp: None,
            date: None,
            episode_num: None,
            icon_url: None,
            rating: None,
            source_url: Some("https://example.invalid/epg.xml".into()),
        },
        EpgProgram {
            id: None,
            channel: "ch.news.1".into(),
            start: "2026-06-01T12:00:00Z".into(),
            stop: "2026-06-01T14:00:00Z".into(),
            title: "Afternoon Live".into(),
            desc: None,
            category: Some("News".into()),
            start_timestamp: None,
            stop_timestamp: None,
            date: None,
            episode_num: None,
            icon_url: None,
            rating: None,
            source_url: Some("https://example.invalid/epg.xml".into()),
        },
    ];
    db.upsert_epg_batch(
        "seed-epg",
        "https://example.invalid/epg.xml".into(),
        epg_channels,
        epg_programs,
        true,
    )
    .await
    .expect("seed epg");

    // Prepare 300,000 rows
    let items: Vec<XtreamContentInput> = (1..=300_000)
        .map(|i| XtreamContentInput {
            category_xtream_id: 1,
            xtream_id: i,
            title: format!("Catalog Item {i}"),
            rating: None,
            added: Some("1700000000".into()),
            catalog_added: None,
            poster_url: None,
            backdrop_url: None,
            tmdb_id: None,
            release_year: None,
            original_title: None,
            epg_channel_id: None,
            tv_archive: None,
            tv_archive_duration: None,
            direct_source: None,
            content_type: XtreamCatalogItemType::Movie,
        })
        .collect();

    let writer_db = db.clone();
    let writer_handle = tokio::spawn(async move {
        writer_db
            .save_xtream_content(
                "import-300k",
                "pl-300k".into(),
                XtreamCatalogItemType::Movie,
                items,
            )
            .await
    });

    // Concurrently hammer `read_epg` while the 300k write is running in 5,000-row WAL transactions
    let reader_db = db.clone();
    let now_epoch = chrono::DateTime::parse_from_rfc3339("2026-06-01T11:00:00Z")
        .unwrap()
        .timestamp() as f64;
    let reader_handle = tokio::spawn(async move {
        let mut reads = 0usize;
        for _ in 0..80 {
            let batch = reader_db
                .get_now_playing_batch(vec!["ch.news.1".into()], now_epoch)
                .await
                .expect("read_epg must never hit SQLITE_BUSY");
            assert_eq!(batch.len(), 1);
            assert_eq!(
                batch[0].current.as_ref().map(|p| p.title.as_str()),
                Some("Morning Live")
            );
            assert_eq!(
                batch[0].next.as_ref().map(|p| p.title.as_str()),
                Some("Afternoon Live")
            );
            reads += 1;
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        reads
    });

    let written = writer_handle.await.expect("writer join").expect("300k write");
    let epg_reads = reader_handle.await.expect("reader join");
    assert_eq!(written, 300_000);
    assert_eq!(epg_reads, 80);

    db.drain_and_shutdown(Duration::from_secs(5))
        .await
        .expect("shutdown");
}
