HỢP ĐỒNG GIAO VIỆC HD-20261223-izumi-alteration-ci — Thiết lập GitHub Actions CI
[1] MỤC TIÊU & PHẠM VI
- Mục tiêu: Tạo workflow CI windows-latest (4 cổng Pure Rust) cho IZUMI_ALTERATION và đồng bộ HANDOFF cho Aoi.
- Được sửa: .github/workflows/ci.yml, HANDOFF_IZUMI_ALTERATION.md | Cấm đụng: src/, Cargo.toml, presets/, repo khác.
[2] REQ ĐẠT/HỎNG (rớt 1 [BẮT BUỘC] = FAIL)
- REQ-01 [BẮT BUỘC] (R1): Runner windows-latest, trigger push/PR(main)+workflow_dispatch, concurrency PR-only, permissions read, timeout — Kiểm: đọc .github/workflows/ci.yml.
- REQ-02 [BẮT BUỘC] (R2): Đủ 4 cổng (Zero-Python pwsh, cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test) + Swatinem/rust-cache@v2 — Kiểm: đọc ci.yml.
- REQ-03 [BẮT BUỘC] (R3): YAML parse sạch 0 lỗi; HANDOFF_IZUMI_ALTERATION.md có cập nhật mục CI cho Aoi — Kiểm: parser YAML exit 0 + đọc HANDOFF.
- REQ-04 [BẮT BUỘC] (R4): Đạt nghiệm thu độc lập /con-do đối chiếu hợp đồng này — Kiểm: bảng QC /con-do 100% ĐẠT.
[3] CẤM (ràng buộc âm)
- CẤM-01: Cấm tạo file .py mới, thêm runner Linux/macOS, hoặc chạy smoke GPU/ComfyUI trên CI.
- CẤM-02: Cấm đụng file ngoài phạm vi hoặc tự thêm bước không có trong Bản chốt (như cargo doc).
- CẤM-03: Cấm báo ĐẠT khi chưa chạy lệnh kiểm chứng YAML và mở đọc lại file SAU lần sửa cuối.
[4] BẰNG CHỨNG KHI NỘP
- Chạy SAU lần sửa cuối: kết quả parse YAML exit 0, git status, đường dẫn file đã sửa + bảng khai REQ-01..04.
[5] ĐIỂM DỪNG & NGHIỆM THU
- 1 chặng duy nhất: thực thi theo /can-than rồi nghiệm thu bắt buộc bằng /con-do trước khi giao.
- Không làm được: ghi BLOCKED + lý do; Nghiệm thu: /con-do đọc file này, kiểm từng REQ và CẤM.

## KẾT QUẢ NGHIỆM THU 2026-12-23
- Trạng thái cuối: NEEDS FIX → ĐÃ VÁ (1 vòng) → PASS-L2
- Số lỗi KHAI SAI: 0
- Ma trận rút gọn: REQ-01 ĐẠT | REQ-02 ĐẠT (đã vá W-01, N-01) | REQ-03 ĐẠT (YAML_PARSE_POST_FIX=OK + HANDOFF đã cập nhật & xác nhận Vòng 1) | REQ-04 ĐẠT (Vòng 2 PASS-L2, 0 Blocker/0 Warning) | CẤM-01..03 ĐẠT.

