# StreamVault Project Management & Workflow Design

Tài liệu này mô tả thiết kế vận hành **GitHub Projects / Milestones / Issues / Templates** gắn liền với quy trình mã nguồn trong [StreamVault](../../README.md).

## 1. Cấu Trúc Dự Án Trong Repository & GitHub

| Thành phần | Vị trí | Mục đích |
| --- | --- | --- |
| **Product Roadmap** | [ROADMAP.md](../../ROADMAP.md) | Theo dõi toàn cảnh các Milestone (`v0.1.0` -> `v0.5.0`), danh sách bug đã xác minh và lộ trình tính năng. |
| **Milestone Plans** | `.plans/<topic>.md` | Đặc tả thiết kế kỹ thuật trước khi triển khai các task lớn. |
| **Change Records** | [`.changes/`](../../.changes/README.md) | Bắt buộc có 1 file `.md` cho mỗi sửa đổi (`pnpm run changes:validate`), dùng làm nguồn sinh Release Notes tự động. |
| **GitHub Issue Forms** | `.github/ISSUE_TEMPLATE/` | Biểu mẫu chuẩn hóa `bug_report.yml` và `feature_request.yml` gắn sẵn label & khu vực hệ thống. |
| **PR Template** | `.github/PULL_REQUEST_TEMPLATE.md` | Checklist bắt buộc trước khi merge vào `develop` hoặc `main`. |
| **GitHub Milestones** | GitHub Repository Milestones | Nhóm các issue theo từng phiên bản phát hành (`v0.2.0`, `v0.3.0`, `v0.4.0`, `v0.5.0`). |

## 2. Thiết Kế Bảng GitHub Project (Kanban Columns)

Khi tổ chức trên **GitHub Projects** cho repository `hunght37/StreamVault`, dùng 5 cột trạng thái tiêu chuẩn cùng các trường tùy biến (`Milestone`, `Priority`, `Area`):

1. **Backlog**: Các issue đã ghi nhận trong Roadmap hoặc người dùng báo lỗi, chưa lên lịch phiên bản gần nhất.
2. **Ready (Current Milestone)**: Issue thuộc Milestone đang làm (ví dụ `v0.3.0`), đã xác minh rõ nguyên nhân gốc rễ hoặc spec trong `.plans/`.
3. **In Progress**: Đã tạo nhánh `<type>/<kebab-slug>` từ `develop` và đang triển khai code + test.
4. **In Review**: Đã mở Pull Request vào `develop`, đang chạy GitHub Actions (`ci.yml`: governance, `changes:validate`, `commit:validate`, `typecheck`, `vitest`, `cargo test`).
5. **Done**: Đã merge vào `develop` (và sẵn sàng gom vào `release/next` khi tích hợp lên `main`).

## 3. Hệ Thống Nhãn (Labels) Chuẩn Hóa

- **Loại công việc (`type:*`):** `type: bug`, `type: feature`, `type: tech-debt`
- **Độ ưu tiên (`priority:*`):**
  - `priority: p0` — Lỗi hỏng luồng chính (crash, mất dữ liệu, deadlock DVR, phát/tải sai)
  - `priority: p1` — Lỗi chức năng rõ ràng hoặc suy giảm trải nghiệm
  - `priority: p2` — Cải tiến, làm sạch mã nguồn, tối ưu hóa
- **Phân hệ (`area:*`):** `area: player`, `area: dvr`, `area: downloads`, `area: epg`, `area: collections`, `area: backup`, `area: portals`, `area: remote`, `area: ui`, `area: db`, `area: build`, `area: docs`

## 4. Vòng Đời Thực Thi Một Issue

1. Mở hoặc chọn Issue thuộc Milestone mục tiêu trên GitHub (kèm label `type:*`, `priority:*`, `area:*`).
2. Tạo nhánh từ `develop`:
   ```powershell
   git checkout develop
   git checkout -b fix/<issue-slug>   # hoặc feat/<issue-slug>
   ```
3. (Nếu bài toán lớn) Lưu thiết kế chi tiết tại `.plans/<slug>.md`.
4. Viết test thất bại trước -> sửa mã nguồn -> tạo bản ghi `.changes/<area>-<slug>.md`.
5. Chạy đầy đủ kiểm tra cục bộ:
   - `pnpm run agents:validate`
   - `pnpm run skills:validate`
   - `pnpm run changes:validate`
   - `pnpm run commit:validate`
   - `pnpm run i18n:validate`
   - `pnpm run typecheck` && `pnpm test`
   - `cargo test --workspace --manifest-path src-tauri/Cargo.toml`
6. Commit đúng Conventional Commits kèm `Refs #<issue>` hoặc `Fixes #<issue>` trong body, mở PR vào `develop` -> merge vào `develop` -> tích hợp vào `main` để CI Release PR (`release/next`) gom changelog và phát hành phiên bản mới.
