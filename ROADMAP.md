# StreamVault Product Roadmap & Bug Tracker

Tài liệu này định nghĩa lộ trình phát triển, các mốc phát hành (Milestones) và danh sách các lỗi thực tế đã kiểm chứng trong mã nguồn cần khắc phục cho **StreamVault (Windows 10/11 x64)**.

Xem cấu trúc vận hành dự án chi tiết tại [docs/development/project-management.md](docs/development/project-management.md) và quy tắc Git tại [docs/development/git-workflow.md](docs/development/git-workflow.md).

---

## 1. Tổng Quan Các Mốc Phát Hành (Milestones)

| Phiên bản | Trạng thái | Mục tiêu chính |
| --- | --- | --- |
| **v0.1.0** | Đã phát hành | Nền tảng sạch Tauri v2 + React 19 + Rust (`sv-core`, `sv-db`, `sv-parsers`, `sv-portals`, `sv-mpv`, `sv-media`, `sv-remote`), trình phát lai `NativeHwnd` / `WglOffscreen` / `ShakaWeb`, EPG XMLTV, Download, DVR, Khóa phụ huynh PIN, 7 theme, `en`/`vi`. |
| **v0.1.1** | Đã phát hành | Sửa lỗi Phóng to/Toàn màn hình, neo Live Player nội tuyến + nút Quay lại Tổng quan, sửa FFmpeg DVR whitelist/HLS reconnect + nút Record trên Player, nhập EPG XML cục bộ/dán trực tiếp, và hiển thị danh sách kênh M3U trong Live DVR. |
| **v0.2.0** | Đang chờ cắt Release | Quy tắc `.changes/` & Conventional Commits bắt buộc, tách nhánh `main`/`develop`/topic, GitHub Actions Release PR tự động, `tauri-plugin-updater` ký số + `latest.json` và tự động tắt runtime sạch khi cập nhật. *(Chờ mở khóa GitHub Actions billing hoặc build release thủ công.)* |
| **v0.3.0** | Kế hoạch tiếp theo | Khắc phục toàn bộ **17 nhóm bug đã audit** (Playback cục bộ, tiến độ tải `N_m3u8DL-RE`, deadlock stderr DVR, Series Autoplay/UpNext, Collections/Backup, MPV headers/dimensions/fit, EPG time window, `sv-remote` volume/proxy, CSP trailer). |
| **v0.4.0** | Kế hoạch | Nối các tùy chọn Settings chưa hoạt động (`systemTheme`, `showCaptions`, `embeddedMpvScreenResolution`, `m3uVodDetails`, `playerUpNextRail`), UI chọn phụ đề ngoài/`sub-delay`/`fit`, phím tắt `Space`/`M`/`F`, System Tray, Autostart, xóa file trên đĩa, PIN bảo mật LAN Remote, và bỏ toàn bộ chuỗi UI viết cứng. |
| **v0.5.0** | Kế hoạch | Streaming M3U lớn vào SQLite (`parse_m3u_stream`), bật `rusqlite` `dbstat`, tách ~52 tệp vượt 300 dòng về dưới ngưỡng chuẩn, và mở rộng Playwright E2E cho Backup, Remote, Discover, Autoplay, Failover. |

---

## 2. Danh Sách Bug Thực Tế Cần Sửa (Đã Xác Minh Trong Mã Nguồn — Mục Tiêu `v0.3.0`)

### Mức P0 — Lỗi Nặng Ảnh Hưởng Trực Tiếp Trải Nghiệm Chính

1. **Phát tệp Download/DVR cục bộ lỗi khi chọn ShakaWeb hoặc External Player (`mpv.exe`/`vlc.exe`):**
   - `src/features/player/resolvePlaybackEngine.ts` chưa ép `embedded-mpv` (`native-hwnd`/`wgl-offscreen`) cho `contentType === 'download' | 'recording'`, khiến phát ngoại tuyến từ `OfflineDetailPage` / `RecordingsList` đẩy đường dẫn cục bộ Windows vào `get_shaka_proxy_url` hoặc `external_player` (cả hai đều từ chối non-`http(s)://`).
2. **Sai tiến độ tải `N_m3u8DL-RE`, race ghi DB, sót thư mục `.sv-tmp` và lỗi VOD Retry:**
   - `src-tauri/crates/sv-media/src/download_worker.rs` gửi phần trăm `pct` vào `bytes_downloaded` và `total_bytes: Some(100)` khiến UI `DownloadQueueList.tsx` hiển thị `"45 B / 100 B"`; hàm `download_catchup_ts` tạo các `tokio::spawn` ghi DB không chờ hoàn tất dễ ghi đè trạng thái xong.
   - `src-tauri/crates/sv-media/src/download_queue.rs` chưa dọn `save_dir/.sv-tmp/<id>` khi hủy/xóa và hàm `retry()` truyền nhầm `item.xtream_id` thay vì `content_id` vào `resolver.resolve_vod_stream`.
3. **DVR `N_m3u8DL-RE` có thể deadlock ống `stderr`, kill thô & timer hẹn giờ mồ côi:**
   - `src-tauri/crates/sv-media/src/dvr_n_m3u8dl.rs` mở `.stderr(Stdio::piped())` nhưng không bao giờ đọc/drain pipe, và gọi `child.kill()` trực tiếp khi dừng; `dvr_capture.rs` xóa `tmp_dir` ngay trước khi báo lỗi; `dvr_manager.rs` không kiểm tra số dòng `UPDATE` khi chuyển sang `recording`; `dvr_scheduler.rs` spawn timer dừng không lưu `JoinHandle` để hủy.
4. **Mở Series từ Collections (`Favorites`, `Recently Viewed`, `Global Search`, `WatchedTab`) bị lỗi phát trực tiếp như Episode:**
   - `GlobalFavoritesPage.tsx`, `RecentlyViewedPage.tsx`, `GlobalSearchPage.tsx` gắn `contentType: 'episode'` với `series_id` và hardcode `.mp4` trong `WatchedTab.tsx` / `resolveCollectionPlaybackSync`, thay vì mở `SeriesDetailPage` hoặc lấy đúng `container_extension`.
   - `useLiveChannels.ts` lưu kênh M3U yêu thích trong `playlist.favorites` JSON thay vì đồng bộ bảng `favorites` của SQLite nên không hiện ở `GlobalFavoritesPage` / `Dashboard`.
5. **Series Autoplay không chạy trên `NativeHwnd` / `WglOffscreen` và `UpNextOverlay` ẩn video quá sớm:**
   - `src/features/player/PlayerStage.tsx` chỉ truyền `onEnded` cho `ShakaClearKeyPlayer`, thiếu ở `WglCanvasStage` và `NativeHwndDock`; `UpNextOverlay.tsx` gọi `acquireNativeHwndHide()` ngay khi còn 15 giây khiến video đen sớm trước khi hết tập; `routeHelpers.ts` truyền sai ID khi gọi `stalkerGetSeasons` cho Stalker.
6. **Backup Export/Import thiếu dữ liệu người dùng và không làm mới Settings/Parental sau khi Restore:**
   - `backup_export.rs` & `backup_import.rs` bỏ qua `favorites`, `recently_viewed`, `playback_positions`, `source_pins`, `locked_group_titles`, và `locked_categories` của Stalker, đồng thời bỏ qua Xtream khi thiếu mật khẩu.
   - `BackupSection.tsx` & `BackupRestorePanel.tsx` chỉ gọi `loadPlaylists()` sau khi import mà quên `loadSettings()` và `refreshStatus()`.

### Mức P1 — Lỗi Chức Năng, Giao Diện & Giao Thức

7. **MPV rò rỉ `User-Agent`/`Referer` cũ, thiếu độ phân giải stream & `SetVideoFit` `"fill"` sai:**
   - `mpv_instance.rs` chỉ reset `http-header-fields` mà không xóa `user-agent`/`referrer` cũ khi chuyển sang nguồn không có header; `SetVideoFit` đặt cùng `panscan=1.0` cho cả `"cover"` và `"fill"`.
   - `mpv_events.rs` không quan sát thuộc tính kích thước khung hình (`video-params/w`, `video-params/h`) khiến popover thông số luồng luôn hiển thị `'—'`.
8. **`WglSession` tiêu thụ khung hình khi ẩn & `reset_app_data` bỏ sót worker:**
   - `wgl_session.rs` vẫn gọi `mpv_render_context_update` khi tile `!visible`.
   - `commands/settings.rs` (`reset_app_data`) chưa dừng `download_manager` và `dvr_scheduler` trước khi xóa sạch bảng DB.
9. **EPG Page bỏ sót chương trình hiện tại nếu kênh có >200 bản ghi cũ & lỗi tìm kiếm VOD toàn danh mục:**
   - `EpgPage.tsx` gọi `getEpgPrograms({ channelId, limit: 200 })` không truyền `fromEpochSecs`/`toEpochSecs` nên các feed có dữ liệu quá khứ chỉ nhận 200 mục cũ nhất.
   - `CatalogGrid.tsx` chỉ lọc từ khóa trên 120 mục trang hiện tại thay vì truy vấn SQLite toàn danh mục.
10. **CSP chặn Trailer YouTube/HTTPS, Export M3U rỗng với Xtream/Stalker, và lỗi `sv-remote` / `shaka_proxy`:**
    - `tauri.conf.json` thiếu `frame-src https://www.youtube-nocookie.com` và `https:` trong `media-src`, chặn `TrailerBackdrop.tsx`.
    - `serialize_channels_to_m3u` chỉ đọc dữ liệu M3U nên xuất file rỗng cho nguồn Xtream/Stalker.
    - `remote_ui.html` nhân `* 100` khi `volume <= 1` (`1%` thành `100%`), còn `shaka_proxy.rs` chưa đặt timeout upstream và chưa cập nhật base URL sau redirect `302`.
11. **Lỗi phụ trợ khác (Stalker, Xtream, TLS, Duplicate IPC Listeners):**
    - `stalker_ops.rs` lấy mù `files.first()` khi phát phim; `playlist_ops.rs` dùng `.unwrap_or_default()` nuốt lỗi tải danh mục Xtream; `playlist_refresh.rs` làm mất `auto_import_epg`; `state.rs` chưa áp dụng `trusted_insecure_tls_hosts` cho `PortalHttpClient`; `PlayerStage`/`DownloadsPage`/`DvrPage` đăng ký trùng listener sự kiện đã có ở `App.tsx` (và thiếu guard `disposed` khi unmount).

---

## 3. Lộ Trình Tính Năng (`v0.4.0` → `v0.5.0`)

### Mốc `v0.4.0` — Hoàn Thiện Player, Settings, System Integration & Ngôn Ngữ
- **Nối các tùy chọn Settings đang chờ:**
  - Chế độ giao diện theo hệ thống (`systemLightTheme` / `systemDarkTheme`), `showCaptions`, `embeddedMpvScreenResolution`, `m3uVodDetails`, và UI thanh **Up Next** bên cạnh trình phát (`playerUpNextRail`).
- **Điều khiển Player & Phím tắt:**
  - Chọn tệp phụ đề ngoài (`add-subtitle`), chỉnh độ trễ phụ đề (`set-subtitle-delay`), nút chuyển tỉ lệ/fit (`SetVideoFit`) trong `TracksPopover` / `PictureControlsPanel`.
  - Bổ sung phím tắt `Space` (tạm dừng/phát), `M` (tắt tiếng), `F` (toàn màn hình) khớp với `KeyboardShortcutsDialog`.
  - Picture-in-Picture & Always-on-Top; sửa `ToastHost` không bị cửa sổ con `NativeHwnd` che.
  - Hoàn thiện `SeriesDetailPage` (menu đa nguồn, failover, liên kết trang diễn viên `ActorPage`).
- **Tích hợp Windows & Tiện ích:**
  - System Tray (thu gọn xuống khay hệ thống, báo trạng thái đang ghi DVR), Khởi động cùng Windows (Autostart), thông báo Windows native.
  - Tùy chọn xóa file thật trên đĩa cho Recordings & Downloads; dọn ảnh bìa mồ côi (`ArtworkCache::cleanup_orphans`).
  - Tìm kiếm nội dung chương trình trong EPG, hỗ trợ Stalker catch-up trong `ProgramDetailDialog`, bảo mật PIN/rate-limit cho LAN Remote + điều khiển Play/Pause & chọn kênh.
  - Chuyển toàn bộ chuỗi tiếng Anh viết cứng còn sót ở `Settings`, `Player`, `DVR`, `Downloads`, `Collections`, `Discover` sang khóa `t(...)` chuẩn `en`/`vi`.

### Mốc `v0.5.0` — Mở Rộng Quy Mô, Streaming M3U & Kiến Trúc Sạch
- Nạp M3U dung lượng lớn theo luồng trực tiếp qua `parse_m3u_stream` thay vì giữ toàn bộ JSON trong bộ nhớ.
- Kích hoạt feature `dbstat` trên `rusqlite` để `storage.rs` đo dung lượng từng phân vùng SQLite chính xác.
- Tái cấu trúc 52 tệp sản xuất vượt 300 dòng (hiện tất cả đều dưới trần cứng 450 dòng) về ngưỡng mục tiêu `<= 300` dòng.
- Mở rộng Playwright E2E bao phủ Backup/Restore, LAN Remote, Discover/TMDB/Actor, VOD Multi-source/Failover và Series Autoplay.
