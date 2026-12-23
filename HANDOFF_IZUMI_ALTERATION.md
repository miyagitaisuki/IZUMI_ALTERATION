# HANDOFF — `IZUMI_ALTERATION` (Pure Rust Headless YouTube Thumbnail Engine + MCP)

- **Ngày bàn giao:** 2026-12-23
- **Người nhận:** Aoi (Hermes Agent local trên `kouhaku-0706`)
- **Repo đích:** `D:\AI\IZUMI_ALTERATION` (GitHub: `miyagitaisuki/IZUMI_ALTERATION`)
- **Hợp đồng khóa REQ (BẮT BUỘC ĐỌC TRƯỚC KHI LÀM):** `contracts/HD-20261223-izumi-alteration.md`

---

## 1. Bối cảnh & Kiến trúc đã chốt

- **Mục tiêu:** Xây dựng repo **Pure Rust headless CLI + MCP `stdio` Server** chuyên tạo và chỉnh sửa thumbnail YouTube (`1280×720`) dùng **NetaYume-Lumina v4** chạy trên ComfyUI cục bộ, tách biệt hoàn toàn với `D:\AI\izumi-studio-rust`.
- **Không làm ở v1:** Không dựng GUI desktop (Tauri/Konva); không tạo bất kỳ file `.py` nào; không dùng ControlNet (NetaYume-Lumina không có ControlNet chính thức ổn định — dùng prompt không gian trái/phải + tách nền BiRefNet/RMBG + ghép lớp); không tự bật/tắt tiến trình ComfyUI; không làm inpaint/outpaint bằng mask tự do ở v1.
- **Môi trường cục bộ (`kouhaku-0706`):**
  - Windows 11, RTX 5060 Ti 16GB (`sm_120`), 32GB RAM.
  - ComfyUI cá nhân tại `D:\AI\ComfyUI-Personal` (endpoint mặc định `127.0.0.1:8188`).
  - 4 LoRA NetaYume-Lumina v4 đã cài sẵn: `izumi_netayume_v4-000004.safetensors`, `hana_netayume_v4-000004.safetensors`, `fumi_netayume_v4-000004.safetensors`, `nagi_netayume_v4.safetensors`.
  - **Ràng buộc ổ đĩa:** Ổ `C:\` gần đầy — mọi output, cache, font tải thêm mặc định nằm tại `E:\AI\izumi-alteration-out` (đã cấu hình trong `config.example.toml` và `src/config.rs`).

---

## 2. Trạng thái hiện tại (Cuối Mốc 1)

Đã khởi tạo `git init -b main` và tạo 15 file khung Mốc 1 (`PY_COUNT=0`), đã `git add -A`:
- `contracts/HD-20261223-izumi-alteration.md` (Hợp đồng REQ-01..REQ-06 & CẤM-01..CẤM-03) và `contracts/HD-20261223-izumi-alteration-ci.md`
- `.github/workflows/ci.yml` (CI `windows-latest`: Zero-Python Guard, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `Swatinem/rust-cache@v2`)
- `Cargo.toml` (edition 2024, MSRV `1.91`, `unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`)
- `.gitignore`, `README.md`, `config.example.toml`, `workflows/README.md`
- 4 preset `thumb.toml`: `presets/character_left.toml`, `presets/character_right.toml`, `presets/versus_split.toml`, `presets/kanji_focus.toml`
- Mã nguồn Rust: `src/lib.rs`, `src/error.rs`, `src/config.rs`, `src/spec.rs`, `src/main.rs` (kèm unit test cho `AppConfig` và `ThumbnailSpec`; `tracing` đã trỏ ra `stderr` để sạch `stdout` cho MCP `stdio`).

**Lý do chuyển giao:** Sandbox của Nagi không truy cập được `C:\Users\miyag\.cargo\bin`, `~/.gitconfig` và remote GitHub nên chưa chạy được `cargo clippy/test` và `git push --force`. Aoi thực thi trực tiếp trên máy local để chạy gate thật và đi tiếp Mốc 2–4.

---

## 3. Lộ trình thực thi cho Aoi (4 Mốc — DỪNG CỨNG sau mỗi mốc)

### Mốc 1 (Hoàn tất xác minh & đẩy nhánh orphan)
1. Chạy gate kiểm chứng:
   ```powershell
   cd D:\AI\IZUMI_ALTERATION
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   cargo run -- list-presets
   ```
2. Sửa ngay nếu có lỗi compile/clippy/fmt.
3. Tạo commit orphan đầu tiên và `force-push` lên `main` của repo `miyagitaisuki/IZUMI_ALTERATION` (thầy đã duyệt xóa sạch lịch sử cũ ở `4C`):
   ```powershell
   git add -A
   git commit -m "chore: reset repo for Pure Rust NetaYume thumbnail engine (M1 scaffold)"
   gh repo set-default miyagitaisuki/IZUMI_ALTERATION
   # hoặc gắn remote origin tới miyagitaisuki/IZUMI_ALTERATION rồi:
   git push -u --force origin main
   ```
4. Theo dõi workflow **CI** (`.github/workflows/ci.yml`, `windows-latest`) chạy xanh 4/4 cổng trên GitHub Actions sau khi push (`gh run watch`).
5. **DỪNG CỨNG Mốc 1:** Báo exit code thực tế của 4 lệnh local, hash commit `main` và trạng thái CI xanh trên GitHub.

### Mốc 2 (Spike & Engine Compose 1280×720 — `REQ-02`)
1. Thêm `takumi` (và `image` crate) vào `Cargo.toml`.
2. Xây dựng module `src/render.rs` hỗ trợ compose offline 100% (không cần ComfyUI chạy):
   - Nạp font tiếng Việt + tiếng Nhật (từ `paths.fonts_dir` hoặc font hệ thống Windows như Noto Sans / Segoe UI / Meiryo).
   - Render canvas `1280×720` (PNG/WebP) từ `ThumbnailSpec` (`thumb.toml`) + ảnh nền tùy chọn + ảnh nhân vật RGBA tùy chọn.
   - **Spike kiểm dấu Việt + Kanji bắt buộc:** Test chuỗi chứa dấu tổ hợp nặng (`ệ`, `ổ`, `ữ`, `ắ`, `ồ`) + Kanji dày nét (`縁`, `取`, `文法`) với viền ngoài (`paint-order: stroke fill`, `stroke-linejoin: round`).
   - **Fallback thuần Rust bắt buộc:** Nếu `takumi` cắt dấu khi stroke dày hoặc chưa hỗ trợ `feMorphology`, tự cài đặt bộ **dilate alpha + outer glow thuần Rust** bằng `image` crate cho lớp viền sticker nhân vật (và/hoặc `resvg` nếu cần cho lớp SVG text).
   - Xuất kèm 2 ảnh kiểm tra: `*_safe_zone.png` (vẽ khung cảnh báo góc dưới-phải `230×110px` vùng badge thời lượng YouTube) và `*_168px.png` (thu nhỏ bề ngang `168px` kiểm độ đọc sidebar).
3. Thêm subcommand CLI `compose` và unit/smoke test sinh ảnh thật vào `E:\AI\izumi-alteration-out\m2-smoke\`.
4. **DỪNG CỨNG Mốc 2:** Chạy gate `fmt/clippy/test`, kiểm tra ảnh PNG thật (1280×720, safe_zone, 168px) và nộp đường dẫn ảnh.

### Mốc 3 (ComfyUI NetaYume Client, Tách nền & Biến thể A/B — `REQ-03`, `REQ-04`)
1. Thêm `reqwest`, `tokio`, `tokio-tungstenite`, `uuid` vào `Cargo.toml`.
2. Chuẩn bị 2 template workflow API JSON trong `workflows/` khớp với `D:\AI\ComfyUI-Personal`:
   - `workflows/netayume_t2i.api.json` (NetaYume-Lumina v4, `CFG 4–7`, `Euler a / res_multistep`, hỗ trợ chọn LoRA & seed/prompt).
   - `workflows/remove_bg.api.json` (tách nền BiRefNet hoặc BRIA RMBG 2.0 trả PNG RGBA).
3. Xây dựng `src/comfyui.rs`:
   - `health_check` (`GET /system_stats`)
   - `generate_art` (`POST /prompt` + lắng nghe `/ws` + `GET /history/{prompt_id}` + `GET /view`)
   - `remove_bg` (`POST /upload/image` + chạy `remove_bg.api.json` → PNG RGBA có alpha)
   - `free_vram` (`POST /free` với `{"unload_models": true, "free_memory": true}`)
   - Bắt lỗi rõ ràng khi ComfyUI chưa bật, timeout hoặc sai tên node (tuyệt đối không panic).
4. Xây dựng `src/variants.rs` (`render_ab_variants`): sinh đồng thời ≥ 2 biến thể (khác tiêu đề/màu/nhân vật/seed) lưu vào `E:\AI\izumi-alteration-out`.
5. Thêm các CLI subcommand: `health-check`, `generate-art`, `remove-bg`, `render-ab`, `free-vram`. Viết unit test mock HTTP + chạy smoke test thật với ComfyUI local (nếu ComfyUI chưa bật thì báo rõ `BLOCKED` phần smoke live, vẫn pass full mock test).
6. **DỪNG CỨNG Mốc 3:** Nộp kết quả gate + bằng chứng chạy `render-ab` trên `E:\AI\izumi-alteration-out`.

### Mốc 4 (MCP `stdio` Server & Nghiệm thu `@con-do` — `REQ-05`, `REQ-06`)
1. Thêm `base64` vào `Cargo.toml` và xây dựng `src/mcp.rs` + subcommand `izumi-alteration mcp` (JSON-RPC 2.0 qua `stdin`/`stdout`, toàn bộ log đi ra `stderr`).
2. Expose đủ **7 MCP tools**:
   - `health_check`
   - `list_presets`
   - `generate_art`
   - `remove_bg`
   - `compose_thumbnail`
   - `render_ab_variants`
   - `free_vram`
3. Các tool trả ảnh (`generate_art`, `remove_bg`, `compose_thumbnail`, `render_ab_variants`) **bắt buộc** trả về cả text JSON metadata (đường dẫn file, kích thước, seed) lẫn **MCP image content block** (`{"type": "image", "mimeType": "image/png", "data": "<base64>"}`) để AI tự xem ảnh và tinh chỉnh vòng lặp.
4. Viết integration test gọi binary `izumi-alteration mcp` qua `stdio` kiểm tra `initialize` → `tools/list` (đủ 7 tool) → `tools/call` (`list_presets`, `compose_thumbnail` trả image block hợp lệ).
5. Chạy full gate (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) và chạy nghiệm thu **`@con-do`** đối chiếu 1-1 toàn bộ `REQ-01..REQ-06` và `CẤM-01..CẤM-03` trong `contracts/HD-20261223-izumi-alteration.md`.

---

## 4. Quy chuẩn cứng bắt buộc (Global Rust-First)
- **0 file `.py`** trong toàn repo.
- **Không `unwrap()` / `expect()` / `panic!()`** trong production code (`Cargo.toml` đã bật `deny`).
- Mọi `.clone()` có comment `// CLONE_REASON: ...`.
- Dùng `thiserror` ở thư viện (`AlterationError`), `anyhow` ở tầng CLI/MCP; mọi lỗi đều có context rõ ràng.
- Không báo ĐẠT khi chưa chạy lệnh kiểm chứng **sau lần sửa cuối**; vướng gì ghi `BLOCKED` kèm lý do và đã thử gì.
