# Văn Phòng (VanPhong)

App desktop cho **nhân viên văn phòng** (không phải lập trình viên): xem & kiểm chữ ký PDF, soát hợp đồng Word.
Giao tiếp với người dùng bằng tiếng Việt. Giao diện **chỉ tiếng Việt**, chữ dễ hiểu, không thuật ngữ kỹ thuật.

Tách từ DevStation (D:\devstation): phần PDF chép sang (repo riêng, không dùng chung code). Sửa lỗi PDF ở một bên
thì cân nhắc sửa cả bên kia.

## Stack
Tauri 2 (Rust) + React 19 + TypeScript + Vite + Zustand. Một cửa sổ duy nhất (không đa cửa sổ, không phân quyền theo cửa sổ như DevStation).
Việc nặng (đọc/ghi file, kiểm chữ ký, xử lý .docx) chạy phía Rust qua `invoke`.

## Giao diện — hướng "Bàn làm việc"
- Nền sáng (`--bg #f5f6f8`, thẻ trắng), font Segoe UI 14px, bo góc mềm (thẻ 10–14px, nút 8px), đổ bóng nhẹ.
  KHÁC DevStation (tối, vuông, kiểu IDE) — đây là app cho dân văn phòng.
- Menu trái: Trang chủ / PDF / Soát văn bản. Ở Trang chủ menu rộng có chữ; vào trang làm việc thì thu gọn (icon + chữ nhỏ).
- Mọi nút có chữ kèm icon `lucide-react` đứng trước. Không emoji làm icon.
- Lời lẽ đời thường: "Che thông tin" (không phải "Redact"), "Chữ ký hợp lệ", "Lưu bản đã soát"…
- Thông báo trạng thái bằng dải `.banner ok|warn|bad|info`; lỗi hiển thị tại chỗ.
- Xoá / ghi đè / thao tác không hoàn tác phải hỏi xác nhận.
- Không bao giờ ghi đè file gốc của người dùng — luôn lưu ra file mới.

## Cấu trúc
- `src/App.tsx` — khung: menu trái + các trang (trang đã mở giữ trong DOM).
- `src/store/nav.ts` — trang hiện tại, `openFile(path)` (theo đuôi file → đúng trang), `pickFiles`, kéo-thả `openDropped`;
  mỗi trang gọi `registerOpener(kind, fn)` / `registerDropper(kind, fn)` khi nạp.
- `src/store/recent.ts` — file mở gần đây dùng chung (PDF + Word), hiện ở Trang chủ. Trang mở file xong gọi `addRecent`.
- `src/pages/Home.tsx` — Trang chủ. `src/pages/pdf/` — PDF. `src/pages/review/` — Soát văn bản.
- `src/ui/` — component dùng chung (Modal, confirm, Loading…).
- Rust: `src-tauri/src/pdf*.rs` (PDF), `docx*.rs` (Soát văn bản), `main.rs` đăng ký lệnh.

## Lệnh
- `npm run app:dev` — chạy app (Vite port 1440).
- `npm run build` — typecheck + build frontend. `npm test` — vitest. `cargo test` trong `src-tauri`.
