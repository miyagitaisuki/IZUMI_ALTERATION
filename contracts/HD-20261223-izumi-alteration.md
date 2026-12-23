HỢP ĐỒNG GIAO VIỆC HD-20261223-izumi-alteration — Pure Rust Headless Thumbnail + MCP
[1] MỤC TIÊU & PHẠM VI
- Mục tiêu: Repo Pure Rust headless CLI + MCP stdio tạo/edit thumbnail YouTube (1280x720) dùng NetaYume local.
- Được sửa: D:\AI\IZUMI_ALTERATION (reset orphan main) | Cấm đụng: izumi-studio-rust, ComfyUI-Personal, ổ C:\.
[2] REQ ĐẠT/HỎNG (rớt 1 [BẮT BUỘC] = FAIL)
- REQ-01 [BẮT BUỘC] (R1): Reset orphan sạch, 0 file .py, build/lint/test xanh — Kiểm: cargo clippy --all-targets -- -D warnings && cargo test exit 0.
- REQ-02 [BẮT BUỘC] (R2): Compose 1280x720 rõ dấu Việt (ệ,ổ,ữ)+Kanji viền ngoài, viền sticker nhân vật, safe_zone + 168px — Kiểm: mở PNG render thật.
- REQ-03 [BẮT BUỘC] (R3,R4): Client ComfyUI HTTP/WS (config.toml 127.0.0.1:8188): generate_art, remove_bg (BiRefNet/RMBG), free_vram — Kiểm: test mock + smoke local.
- REQ-04 [BẮT BUỘC] (R5): Có >=3 preset thumb.toml trong presets/, render_ab_variants xuất >=2 biến thể về E:\AI\izumi-alteration-out — Kiểm: chạy CLI + đếm file.
- REQ-05 [BẮT BUỘC] (R6): Binary `izumi-alteration mcp` (stdio JSON-RPC) đủ 7 tool, tool ảnh trả MCP image block — Kiểm: test stdio request/response thật.
- REQ-06 [BẮT BUỘC] (R7): Output/cache mặc định trên E:\, đạt 4 checkpoint và nghiệm thu /con-do — Kiểm: đọc config.toml + báo cáo /con-do.
[3] CẤM (ràng buộc âm)
- CẤM-01: Cấm tạo mới file .py, dùng unwrap()/expect() trong code sản phẩm, hay hardcode đường dẫn ổ C:\.
- CẤM-02: Cấm TODO/FIXME/placeholder, cắt góc tính năng, hoặc sửa/skip test để qua gate.
- CẤM-03: Cấm báo ĐẠT khi chưa chạy lệnh kiểm chứng SAU lần sửa cuối (không làm được phải ghi BLOCKED).
[4] BẰNG CHỨNG KHI NỘP
- Chạy SAU lần sửa cuối: lệnh cargo fmt/clippy/test, ảnh PNG 1280x720/safe_zone/168px thật, log stdio MCP + bảng khai REQ-01..06.
[5] ĐIỂM DỪNG & NGHIỆM THU
- Mốc 1 (Reset+Khung) → Mốc 2 (Spike chữ/viền) → Mốc 3 (ComfyUI+A/B) → Mốc 4 (MCP+/con-do): DỪNG CỨNG cuối mỗi mốc, nộp bằng chứng, chờ duyệt.
- Không làm được: ghi BLOCKED + lý do; Nghiệm thu cuối: /con-do đọc file này, kiểm từng REQ và CẤM.
