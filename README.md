# StreamVault

Trình phát IPTV kiêm hệ thống ghi hình cá nhân (DVR) gọn nhẹ cho Windows 10/11 x64, hỗ trợ quản lý lịch phát sóng EPG và hẹn giờ thu chương trình tự động.

Được xây dựng trên **Tauri v2**, **React 19**, **TypeScript**, **Tailwind CSS v4**, **`@tanstack/react-virtual`** và **Rust** (`tokio`, `reqwest`, `rusqlite`, `quick-xml`, `serde`, `raw-window-handle`, `windows-sys`), lấy cảm hứng từ [4gray/iptvnator](https://github.com/4gray/iptvnator).

---

## Tính năng chính

- **Đa nguồn IPTV:**
  - **M3U / M3U8** (tệp nội bộ, URL tự động làm mới, dán văn bản, `#KODIPROP` ClearKey DRM, M3U catch-up).
  - **Xtream Codes** (Live, VOD, Series, Catch-up, chuẩn hóa múi giờ máy chủ `serverTimezone`, khôi phục VOD thiếu metadata, tìm và ghim nguồn VOD đa máy chủ).
  - **Stalker / Ministra** (chuẩn hóa MAC `00:1A:79`, ghim serial/device-id, tái sử dụng handshake token, watchdog `get_events`, hỗ trợ cả 3 chế độ Series).
- **Trình phát lai trên Windows (`sv-mpv` + `ShakaWeb`):**
  - **`NativeHwnd` (mặc định):** Nhúng `libmpv-2.dll` qua Win32 child `HWND` (`raw-window-handle` + `windows-sys`) với giải mã phần cứng `d3d11va`, đồng bộ tọa độ DPI, chống che hộp thoại (`mpv_set_hidden`), tinh chỉnh màu sắc/âm thanh/phụ đề, thông số luồng phát và chống ngủ màn hình.
  - **`WglOffscreen` (Multiview & Canvas Overlay):** Kết xuất OpenGL 3.2 Core offscreen cho chế độ **Multiview 1–4 luồng** (PiP, Song song, Lưới 2×2, Tiêu điểm 3:1).
  - **`ShakaWeb`:** Dùng `shaka-player` qua loopback HTTP header/CORS proxy cho các luồng DASH / ClearKey EME (`#KODIPROP`).
  - Hỗ trợ mở trình phát ngoài (`mpv.exe`, `vlc.exe`) theo cấu hình người dùng.
- **EPG & Catch-up:** Phân tích XMLTV streaming (`.xml`, `.gz`, `.xz`) bằng `quick-xml`, lưu SQLite theo lô, Timeline ngang & Danh sách dọc ảo hóa, ánh xạ kênh thủ công và xem lại Catch-up.
- **Tải xuống & Live DVR (`N_m3u8DL-RE.exe` + `ffmpeg.exe` + `reqwest`):**
  - Tải HLS/DASH/Catch-up/`--key` qua `N_m3u8DL-RE.exe`; tải MP4/MKV trực tiếp qua `reqwest` hỗ trợ `Range`/`If-Range` và kiểm tra khớp 256 KiB cuối tệp; lưu ảnh bìa ngoại tuyến SHA-256 (`streamvault-artwork://`).
  - Ghi hình Live DVR thủ công & hẹn giờ theo EPG (`N_m3u8DL-RE.exe --live-real-time-merge` cho HLS/DASH, `ffmpeg.exe` cho RTSP/RTMP/raw TS, chạy ẩn với `CREATE_NO_WINDOW`).
- **Tiện ích & Trải nghiệm:** Dashboard tùy biến, Tìm kiếm toàn cục SQLite FTS5 (`trigram remove_diacritics 1`), Yêu thích theo thư mục/danh sách, Khóa phụ huynh PIN (lọc trực tiếp ở SQLite), TMDB tùy chọn, Điều khiển từ xa qua LAN HTTP, Sao lưu/Khôi phục JSON, Command Palette (`Ctrl+K`), 7 bộ theme, và giao diện Tiếng Việt / Tiếng Anh (`vi` / `en`).

---

## Cài đặt & Sử dụng (Windows 10/11 x64)

1. Tải bản cài đặt **`StreamVault_0.1.1_x64_en-US.msi`** hoặc bản giải nén chạy ngay **`StreamVault-v0.1.1-windows-x64-portable.zip`** tại mục [Releases](https://github.com/hunght37/StreamVault/releases/latest).
2. `libmpv-2.dll` và `cacert.pem` đã được đóng gói sẵn cạnh `streamvault.exe`.
3. **(Tùy chọn cho tải HLS/DASH và ghi hình DVR):** Cài đặt `N_m3u8DL-RE.exe` và `ffmpeg.exe` vào `PATH` của Windows hoặc trỏ đường dẫn trực tiếp trong **Cài đặt → Phát lại / Tải xuống & DVR**.

---

## Phát triển từ mã nguồn (Windows MSVC)

Yêu cầu: Windows 10/11 x64, Rust (`stable-x86_64-pc-windows-msvc`), Node.js `>= 22`, `pnpm`, Visual Studio 2022 Build Tools (`VC Tools` + `lib.exe`), Windows SDK.

```powershell
# 1. Cài dependencies frontend
pnpm install

# 2. Tải libmpv-2.dll (kiểm tra SHA-256), sinh mpv.lib qua VS lib.exe và staged cacert.pem
powershell -ExecutionPolicy Bypass -File tools/mpv/setup-mpv-dev.ps1

# 3. Chạy phát triển
pnpm tauri dev

# 4. Kiểm tra tự động
pnpm run agents:validate
pnpm run skills:validate
pnpm run changes:validate
pnpm run commit:validate
pnpm run i18n:validate
pnpm run typecheck
pnpm test
cargo test --workspace --manifest-path src-tauri/Cargo.toml
pnpm test:e2e

# 5. Đóng gói bản Windows
pnpm tauri build --bundles msi
node tools/mpv/verify-windows-bundle.mjs --target-dir src-tauri/target/release
```

---

## Quản Lý Dự Án & Lộ Trình

- **Lộ trình & Danh sách Bug đang theo dõi:** Xem [ROADMAP.md](ROADMAP.md).
- **Quy trình Issue, Project Board & Nhánh:** Xem [Quản lý Project](docs/development/project-management.md) và [Quy tắc Git Commit & Branch](docs/development/git-workflow.md).
- **Quy tắc ghi nhận thay đổi:** Mọi chỉnh sửa mã nguồn/tài liệu phải đi kèm bản ghi trong [`.changes/`](.changes/README.md).

---

## Ghi nhận & Giấy phép

- Dự án tham khảo và kế thừa các mẫu kỹ thuật sạch từ [4gray/iptvnator](https://github.com/4gray/iptvnator) theo giấy phép MIT (xem chi tiết tại [NOTICE.md](NOTICE.md) và [LICENSE.md](LICENSE.md)).
- StreamVault sử dụng thương hiệu, biểu tượng và định danh độc lập (`com.streamvault.app`), không đi kèm danh sách kênh hay nội dung truyền hình nào.
- Xem [LICENSE](LICENSE) và [LICENSE.md](LICENSE.md) để biết thông tin cấp phép chi tiết.
