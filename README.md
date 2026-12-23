# IZUMI_ALTERATION

Repo **Pure Rust headless CLI + MCP (`stdio`) Server** chuyên tạo và chỉnh sửa thumbnail YouTube (`1280×720`) dựa trên **NetaYume-Lumina v4** chạy trên ComfyUI cục bộ (`127.0.0.1:8188`), tách biệt hoàn toàn với `izumi-studio-rust`.

## Nguyên tắc kiến trúc
- **Pure Rust 100% (0 file `.py`)**: Không tạo Python orchestrator/wrapper.
- **Headless & AI-first**: Điều khiển qua CLI hoặc MCP `stdio` (`izumi-alteration mcp`) với bộ 7 tool tách bước và trả về MCP image block.
- **An toàn dung lượng ổ đĩa**: Output và cache mặc định trỏ về `E:\AI\izumi-alteration-out` qua `config.toml`.

## Cấu trúc thư mục
- `contracts/`: Hợp đồng giao việc (`HD-...`) dùng cho kiểm chứng và nghiệm thu.
- `presets/`: Bộ mẫu bố cục `thumb.toml` (`character_left`, `character_right`, `versus_split`, `kanji_focus`).
- `workflows/`: File workflow ComfyUI API JSON cho NetaYume t2i và tách nền BiRefNet/RMBG.
- `src/`: Mã nguồn Rust (`config`, `spec`, `error`, `main`, và các module render/comfyui/mcp ở các mốc tiếp theo).

## Bắt đầu nhanh
```powershell
Copy-Item config.example.toml config.toml
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
```
