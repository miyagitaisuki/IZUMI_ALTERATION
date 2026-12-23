# ComfyUI API Workflows cho NetaYume local

Thư mục này chứa các file workflow xuất từ `D:\AI\ComfyUI-Personal` theo định dạng **API Format** (*Settings → Enable Dev Mode → Save (API Format)*):

1. `netayume_t2i.api.json`: Workflow sinh ảnh nền hoặc nhân vật 16:9 bằng NetaYume-Lumina v4 (`CFG 4–7`, `40–50 steps`, `Euler a / normal` hoặc `res_multistep / linear_quadratic`, hỗ trợ gắn LoRA `izumi_netayume_v4`, `hana_netayume_v4`, `fumi_netayume_v4`, `nagi_netayume_v4`).
2. `remove_bg.api.json`: Workflow tách nền nhận ảnh đã upload qua `/upload/image` và chạy node BiRefNet hoặc BRIA RMBG 2.0 để trả về PNG RGBA trong suốt.

Mốc 3 sẽ nạp và tham số hóa các file này từ lõi Rust (không hardcode ID node rải rác).
