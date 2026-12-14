use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::extract::{Path, RawQuery};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use sv_core::{AppError, HostConnectivityGuard, TmdbSettings, UrlSafetyPolicy};
use sv_db::tmdb::get_tmdb_metadata;
use sv_db::DbHandle;
use sv_portals::{PortalHttpClient, TmdbClient, TmdbMediaType};
use tokio::net::TcpListener;

static TMDB_DB_COUNTER: AtomicUsize = AtomicUsize::new(1);

struct TempDb {
    path: PathBuf,
    db: DbHandle,
}

impl TempDb {
    fn open() -> Self {
        let id = TMDB_DB_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "sv_portals_tmdb_test_{}_{}.db",
            std::process::id(),
            id
        ));
        let _ = std::fs::remove_file(&path);
        let db = DbHandle::open(&path).expect("open temp db");
        Self { path, db }
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn parse_raw_query(raw: Option<String>) -> BTreeMap<String, String> {
    raw.map(|s| {
        url::form_urlencoded::parse(s.as_bytes())
            .into_owned()
            .collect()
    })
    .unwrap_or_default()
}

async fn spawn_mock_tmdb() -> (String, Arc<AtomicUsize>) {
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_search = Arc::clone(&hits);
    let hits_movie = Arc::clone(&hits);
    let hits_person = Arc::clone(&hits);
    let hits_trend = Arc::clone(&hits);
    let hits_rec = Arc::clone(&hits);

    let app = Router::new()
        .route(
            "/3/search/movie",
            get(move |RawQuery(raw): RawQuery| {
                let hits = Arc::clone(&hits_search);
                async move {
                    let q = parse_raw_query(raw);
                    hits.fetch_add(1, Ordering::SeqCst);
                    let lang = q.get("language").cloned().unwrap_or_default();
                    Json(json!({
                        "results": [{ "id": 603, "title": format!("Matrix ({lang})") }]
                    }))
                }
            }),
        )
        .route(
            "/3/movie/{id}",
            get(move |Path(id): Path<i64>, RawQuery(raw): RawQuery| {
                let hits = Arc::clone(&hits_movie);
                async move {
                    let q = parse_raw_query(raw);
                    hits.fetch_add(1, Ordering::SeqCst);
                    if id == 999999 {
                        return (StatusCode::NOT_FOUND, Json(json!({ "status_code": 34 }))).into_response();
                    }
                    let lang = q.get("language").cloned().unwrap_or_default();
                    Json(json!({
                        "id": id,
                        "title": format!("Movie {id} [{lang}]")
                    }))
                    .into_response()
                }
            }),
        )
        .route(
            "/3/person/{id}",
            get(move |Path(id): Path<i64>| {
                let hits = Arc::clone(&hits_person);
                async move {
                    hits.fetch_add(1, Ordering::SeqCst);
                    if id == 888888 {
                        return (StatusCode::NOT_FOUND, Json(json!({ "status_code": 34 }))).into_response();
                    }
                    Json(json!({ "id": id, "name": "Synthetic Actor" })).into_response()
                }
            }),
        )
        .route(
            "/3/configuration",
            get(|| async { Json(json!({ "images": {} })) }),
        )
        .route(
            "/3/trending/movie/week",
            get(move || {
                let hits = Arc::clone(&hits_trend);
                async move {
                    hits.fetch_add(1, Ordering::SeqCst);
                    Json(json!({ "results": [{ "id": 100, "title": "Trending Film" }] }))
                }
            }),
        )
        .route(
            "/3/movie/{id}/recommendations",
            get(move |Path(id): Path<i64>| -> std::pin::Pin<Box<dyn std::future::Future<Output = Response> + Send>> {
                let hits = Arc::clone(&hits_rec);
                Box::pin(async move {
                    hits.fetch_add(1, Ordering::SeqCst);
                    Json(json!({ "results": [{ "id": id + 1, "title": "Rec Film" }] })).into_response()
                })
            }),
        );

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}/3"), hits)
}

#[tokio::test]
async fn tmdb_opt_in_language_caching_and_negative_cache() {
    let (base_url, hits) = spawn_mock_tmdb().await;
    let temp = TempDb::open();
    let guard = Arc::new(HostConnectivityGuard::new());
    let http = PortalHttpClient::new(guard, UrlSafetyPolicy::allow_private()).expect("http");

    // Opt-in enforcement
    let disabled = TmdbClient::with_base_url(
        &base_url,
        TmdbSettings {
            enabled: false,
            api_key: Some("synthetic-key".to_string()),
        },
        http.clone(),
        Some(temp.db.clone()),
    );
    assert!(!disabled.is_enabled());
    assert!(matches!(
        disabled.search_movie("Matrix", Some(1999), "en-US", None).await,
        Err(AppError::Validation { .. })
    ));
    assert_eq!(hits.load(Ordering::SeqCst), 0);

    let client = TmdbClient::with_base_url(
        &base_url,
        TmdbSettings {
            enabled: true,
            api_key: Some("synthetic-key".to_string()),
        },
        http,
        Some(temp.db.clone()),
    );

    // Language-scoped caching: en-US vs vi-VN
    let en = client.get_details(TmdbMediaType::Movie, 603, "en", None).await.expect("en").expect("some");
    assert_eq!(en["title"], "Movie 603 [en-US]");
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Second en-US fetch hits SQLite cache (still 1 HTTP hit)
    let en_cached = client.get_details(TmdbMediaType::Movie, 603, "en-US", None).await.expect("en cached").expect("some");
    assert_eq!(en_cached["title"], "Movie 603 [en-US]");
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // vi-VN fetches separately and caches under vi-VN
    let vi = client.get_details(TmdbMediaType::Movie, 603, "vi", None).await.expect("vi").expect("some");
    assert_eq!(vi["title"], "Movie 603 [vi-VN]");
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    // Negative caching on 404 (tmdb_id = None stored in SQLite)
    let missing1 = client.get_details(TmdbMediaType::Movie, 999999, "en-US", None).await.expect("404 ok none");
    assert!(missing1.is_none());
    assert_eq!(hits.load(Ordering::SeqCst), 3);

    let missing2 = client.get_details(TmdbMediaType::Movie, 999999, "en-US", None).await.expect("404 cached");
    assert!(missing2.is_none());
    assert_eq!(hits.load(Ordering::SeqCst), 3);

    let neg_row = temp
        .db
        .read(|conn| get_tmdb_metadata(conn, "movie", "id:999999|v2", "en-US"))
        .await
        .expect("read neg")
        .expect("neg row exists");
    assert_eq!(neg_row.tmdb_id, None);

    // Person (positive + 404 negative cache), search, trending, recommendations, validate_api_key
    let person = client.get_person(50, "en-US", None).await.expect("person").expect("some");
    assert_eq!(person["name"], "Synthetic Actor");
    let hits_before_neg_person = hits.load(Ordering::SeqCst);
    assert!(client.get_person(888888, "en-US", None).await.expect("person 404").is_none());
    assert!(client.get_person(888888, "en-US", None).await.expect("person neg cached").is_none());
    assert_eq!(hits.load(Ordering::SeqCst), hits_before_neg_person + 1);

    assert_eq!(client.search_movie("Matrix", Some(1999), "en-US", None).await.expect("search").len(), 1);
    assert_eq!(client.get_trending(TmdbMediaType::Movie, "en-US", None).await.expect("trending").len(), 1);
    assert_eq!(client.get_recommendations(TmdbMediaType::Movie, 603, "en-US", None).await.expect("recs").len(), 1);
    assert!(client.validate_api_key(None).await);
}
