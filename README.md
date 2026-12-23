# IZUMI_ALTERATION

Repo **Pure Rust headless CLI + MCP (`stdio`) Server** chuyên tạo và chỉnh sửa thumbnail YouTube (`1280×720`) dựa trên **NetaYume-Lumina v4** chạy trên ComfyUI cục bộ (`127.0.0.1:8188`), tách biệt hoàn toàn với `izumi-studio-rust`.

## Nguyên tắc kiến trúc
- **Pure Rust 100% (0 file `.py`)**: Không tạo Python orchestrator/wrapper.
- **Headless & AI-first**: Điều khiển qua CLI hoặc MCP `stdio` (`izumi-alteration mcp`) với bộ 7 tool tách bước và trả về MCP image block.
- **An toàn dung lượng ổ đĩa**: Output và cache mặc định trỏ về `E:\AI\izumi-alteration-out` qua `config.toml`.

## Cấu trúc thư mục
- `contracts/`: Hợp đồng giao việc (`HD-...`) dùng cho kiểm chứng và nghiệm thu.
- `presets/`: Bộ mẫu bố cục `thumb.toml` (`character_left`, `character_right`, `versus_split`, `kanji_focus`, `izumi_podcast_left`).
- `workflows/`: File workflow ComfyUI API JSON cho NetaYume t2i và tách nền BiRefNet/RMBG.
- `src/`: Mã nguồn Rust (`config`, `spec`, `error`, `render`, `main`, và các module comfyui/mcp ở các mốc tiếp theo).
- `tests/`: Smoke test sinh ảnh thật vào `E:\AI\izumi-alteration-out\m2-smoke\`.

## Gu thumbnail IZUMI (`presets/izumi_podcast_left.toml`)
Mô phỏng đúng phong cách các video đã phát hành: illustration nhân vật bên phải, **overlay navy gradient bên trái** (`[canvas.overlay]`: `color`, `opacity`, `hold_percent`, `fade_end_percent`), **badge pill đỏ** canh trái (`badge.anchor = "left"`, `badge.font_size_px`), **headline nhiều dòng căn trái** (`headline.align = "left"`, `headline.lines = [{ text, fill_color }]`, `font_family = "Segoe UI Black"`, `font_weight`, `line_height`), và **dải subtext pill trắng chữ navy** (`subtext_bg_color`, `subtext_text_color`, `subtext_font_size_px`, `subtext_padding_x_px`, `subtext_padding_y_px`, `subtext_radius_px`, `subtext_margin_top_px`).

## Bắt đầu nhanh
```powershell
Copy-Item config.example.toml config.toml
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
# Compose offline (không cần ComfyUI): render 1 thumbnail + bản _safe_zone + bản _168px
cargo run -- compose --preset presets/izumi_podcast_left.toml --background E:\AI\izumi-alteration-out\m2-smoke\demo_bg_from_ref.png --out-dir E:\AI\izumi-alteration-out\m2-smoke --stem demo
```
