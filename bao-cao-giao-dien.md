# Báo cáo rà soát giao diện — Văn Phòng

**Thời điểm:** 11/12/2026 · **Chế độ:** khởi tạo (sinh DESIGN.md rồi rà soát toàn dự án)
**Phạm vi:** `src/**/*.{css,tsx}`, `index.html`, `public/theme-init.js`
**Cách kiểm:** trình dò tự động của impeccable (`impeccable detect`, 0 phát hiện), đọc mã, đo độ tương phản, chụp màn hình app đang chạy (Trang chủ, PDF, Soát văn bản, Cài đặt; sáng + tối; 1280 × 820).

## Kết quả sửa (11/12/2026) — đã sửa cả 13 mục

| # | Đã làm |
|---|---|
| 1 | Thêm `--pdf-solid` / `--word-solid` (tối: `#c93a33` 5.08:1, `#2f6fe0` 4.70:1) cho nhãn PDF/DOCX và ô icon thẻ việc. |
| 2 | Bỏ `Modal` + `Confirm` riêng của Soát văn bản; `ui/Modal` thêm `footer`, `confirmDialog` nhận lời nhắn có chữ đậm. Hộp "Đổi mẫu" và hỏi "Đóng file?" dùng hộp chung. |
| 3 | Biến `--input-border` (sáng `#8a929c` 3.15:1, tối `#6e7787` 3.49:1) cho ô nhập và ô tìm PDF. |
| 4 | Component `ui/RecentList.tsx` dùng ở Trang chủ, PDF, Soát văn bản: hàng = nút mở + nút bỏ (hết lồng nút), Enter/Space/↑/↓/Home/End/Delete. |
| 5 | Component `ui/EmptyHero.tsx` + lớp `.empty-page/.empty-inner`: hai màn hình trống cùng bố cục, cùng bề rộng 820px; trang Soát văn bản có nút bỏ khỏi danh sách gần đây. |
| 6 | Lớp chung `.file-tabs pdf|docx` + `.file-tab`; tab Soát văn bản thêm ←/→, Delete, chuột giữa như PDF; nút "Mở thêm" có chữ ở cả hai trang. |
| 7 | Ô "Giãn dòng" dùng `Picker`; Esc trong bảng chọn chỉ đóng bảng, không đóng hộp thoại. |
| 8 | Biến `--fs-*` (8 bậc); không còn `font-size` viết bằng số trong CSS. |
| 9 | Nút "Đặt làm app mở PDF mặc định" hạ thành nút thường. |
| 10 | `prefers-reduced-motion`: tắt chuyển động trang trí, giữ vòng xoay và thanh tiến trình. |
| 11 | `--placeholder` sáng `#6a737d` (4.82:1). |
| 12 | Gộp khai báo trùng của `.rv-mark.on`. |
| 13 | Lớp `input.input-compact` / `input.input-bare`; bỏ hết `!important` đè ô nhập. |
| — | Biến bo góc `--radius-paper/tag/xs/sm/radius/lg/xl/pill`, `--accent-glow`; không còn bo góc viết bằng số (trừ ảnh xem trước theme). |

Kiểm lại: `npm run build` qua, `npm test` 7/7 qua, `impeccable detect src` 0 phát hiện (màu giấy, icon toast, ảnh xem trước theme ghi ngoại lệ có lý do trong `.impeccable/config.json`), chụp màn hình Trang chủ / PDF (trống + mở file + ô tìm) / Soát văn bản (trống + mở file + hộp "Đổi mẫu" + bảng chọn) ở cả hai theme.

**Còn lại / gợi ý tiếp:** thanh công cụ PDF ở cửa sổ 1280px khi mở ô tìm bị đẩy nút "⋯" xuống dòng thứ hai (có từ trước); nút "Xoá danh sách" ở Trang chủ xoá ngay không hỏi xác nhận.

## Tóm tắt (lúc rà soát, trước khi sửa)

### Điểm kỹ thuật (audit, thang 0–4)

| Hạng mục | Điểm | Nhận xét |
|---|---|---|
| Khả năng truy cập | 3 | Focus rõ, nút icon có nhãn, hộp thoại giữ Tab. Trừ điểm: nhãn PDF/DOCX ở theme tối thiếu tương phản, viền ô nhập quá nhạt, hàng "mở gần đây" lồng nút trong nút. |
| Hiệu năng | 4 | Trang nạp lười, trang ẩn giữ trong DOM bằng `content-visibility`, không thấy vẽ lại thừa. |
| Theme sáng / tối | 4 | Mọi màu qua biến, hai khối theme đầy đủ, ngoại lệ (giấy, toast, ảnh xem trước) có ghi chú. |
| Cỡ màn hình | 3 | Cửa sổ tối thiểu 900px, menu thu gọn, container query ở bảng bên PDF. Chưa có chế độ giảm chuyển động. |
| Mẫu xấu / giá trị cứng | 2 | Cỡ chữ (16 cỡ) và bo góc (13 giá trị) rải rác; hộp thoại và thanh tab mỗi trang viết một kiểu. |
| **Tổng** | **16 / 20** | Tốt — chủ yếu là việc đồng bộ, không có lỗi chặn người dùng. |

### Điểm trải nghiệm (critique, thang 0–4)

| Hạng mục | Điểm | Nhận xét |
|---|---|---|
| Thứ bậc thị giác | 3 | Trang chủ rõ ràng; màn hình trống PDF có hai nút chính tranh nhau. |
| Nhất quán giữa các trang | 2 | Màn hình trống PDF (ngang, 820px) và Soát văn bản (dọc, 560px) khác bố cục; danh sách gần đây chỗ có nút xoá chỗ không; hộp thoại Soát văn bản khác hộp thoại chung. |
| Độ rõ của chữ | 4 | Lời lẽ đời thường, không thuật ngữ, song ngữ đầy đủ. |
| Phản hồi trạng thái | 4 | Dải thông báo, vòng xoay trong nút, toast, xác nhận trước thao tác không hoàn tác. |

### Số lỗi theo mức độ

| Nghiêm trọng | Cao | Trung bình | Thấp |
|---|---|---|---|
| 0 | 2 | 7 | 4 |

## Bảng lỗi

| # | Mức | Vị trí | Mô tả | Vi phạm quy ước DESIGN.md | Lệnh gợi ý |
|---|---|---|---|---|---|
| 1 | Cao | `src/styles.css:108-109`, `src/styles.css:271` | Theme tối: chữ trắng 10.5px trên nhãn `PDF` (`#ee5a50`) chỉ đạt 3.38:1, `DOCX` (`#4f8ef0`) 3.25:1 — dưới mức 4.5:1 cho chữ nhỏ. Theme sáng đạt (4.77 / 5.85). | Components › Nhãn loại file; Overview (≥4.5:1) | `polish` — thêm biến `--pdf-solid` / `--word-solid` đậm hơn cho nền nhãn ở theme tối |
| 2 | Cao | `src/pages/review/Dialogs.tsx:7-45`, `src/pages/review/review.css:127-138` | Trang Soát văn bản tự viết `Modal` riêng: không portal, căn giữa (hộp chung cách đỉnh 7vh), `z-index: 50`, Esc bắt ở pha capture nên đóng hộp kể cả khi có lớp khác ở trên, dùng `aria-label` thay vì `aria-labelledby`, có viền chân hộp còn hộp chung không. Kèm `Confirm` riêng (`Dialogs.tsx:48`) thay cho `confirmDialog`. | Quy ước 2 (tái sử dụng `Modal`, `confirmDialog`) | `extract` — thêm vùng chân (`footer`) cho `ui/Modal`, chuyển ProfileModal / Confirm sang dùng chung |
| 3 | Trung bình | `src/styles.css:155`, `src/styles.css:186` | Viền nút và ô nhập (`--border-strong`) chỉ 1.49:1 (sáng) / 1.74:1 (tối) so với nền — dưới 3:1 cho ranh giới thành phần (WCAG 1.4.11). Ô nhập khó thấy với người mắt kém. | Inputs / Fields | `polish` — chỉ tăng viền ô nhập (biến mới `--input-border`), giữ nút như cũ |
| 4 | Trung bình | `src/pages/Home.tsx:57-65`, `src/pages/review/index.tsx:134-136` | Hàng "mở gần đây" là `role="button"` chứa nút xoá bên trong (nút lồng nút); chỉ nhận Enter, không nhận Space; Trang chủ và Soát văn bản không có di chuyển bằng phím mũi tên (`listNav`) như trang PDF (`pdf/index.tsx:101`). | Quy ước 2, 3 (đủ trạng thái, dùng `listNav`) | `extract` — tách component `RecentList` dùng chung cho ba trang |
| 5 | Trung bình | `src/pages/pdf/pdf.css:189-190`, `src/pages/review/review.css:120-125` | Màn hình trống hai trang khác nhau: PDF là thẻ ngang icon bên trái, rộng 820px; Soát văn bản là thẻ dọc icon bên trên, rộng 560px. Danh sách gần đây trang Soát văn bản không có nút xoá như Trang chủ. | Components › Đang tải / trống | `layout` |
| 6 | Trung bình | `src/pages/pdf/pdf.css:6-20`, `src/pages/review/review.css:6-22` | Hai thanh tab file viết hai lần: nền `--bg` vs `--surface-2`, khoảng cách 2px vs 4px, cách nối tab đang mở với thanh dưới khác nhau. | Components › Thanh tab file; Quy ước 2 | `extract` — lớp `.file-tabs` / `.file-tab` dùng chung |
| 7 | Trung bình | `src/pages/review/Dialogs.tsx:122` | Ô "Giãn dòng" dùng `<select>` gốc của trình duyệt, trong khi cả app dùng `Picker` — danh sách thả xuống trông khác hẳn (và theo theme hệ thống). | Inputs / Fields (dùng `Picker`) | `extract` |
| 8 | Trung bình | rải rác — `pdf.css:33,67` (14.5px), `review.css:31,78` (15px), `styles.css:236` (11.5px), `pdf.css:63` (10px), `styles.css:216` (17px) | 16 cỡ chữ khác nhau; nhiều cỡ chỉ lệch 0.5–1px so với cỡ chuẩn nên không tạo thứ bậc, chỉ gây lệch. | Quy tắc Bảy cỡ chữ | `typeset` |
| 9 | Trung bình | `src/pages/pdf/index.tsx` (thẻ "App mở PDF mặc định") | Màn hình trống PDF có hai nút chính màu xanh đặc ("Mở file PDF" và "Đặt làm app mở PDF mặc định") trong cùng tầm mắt; việc chính bị loãng. | Don't: hai nút `.primary` trong một vùng | `layout` — hạ nút thứ hai thành nút thường |
| 10 | Thấp | `src/ui/ui.css:77,86`, `src/pages/pdf/pdf.css:184-185`, `src/pages/review/review.css:68,71`, `src/styles.css:212` | Không tôn trọng cài đặt "giảm chuyển động" của Windows (`prefers-reduced-motion`): toast trượt, nháy viền, thanh tiến trình trượt, menu co giãn. | Layout (mốc màn hình / trợ năng) | `harden` |
| 11 | Thấp | `src/styles.css:19` | Chữ gợi ý ô nhập (`--placeholder`) theme sáng 3.73:1 — đọc hơi khó với người lớn tuổi. | Colors › Neutral | `polish` |
| 12 | Thấp | `src/pages/review/review.css:68,70` | `.rv-mark.on` khai báo viền hai lần (một bằng biến, một bằng mã cố định) — dòng 70 thừa vì giấy luôn trắng nên chỉ cần mã cố định. | Quy tắc Giấy luôn trắng | `polish` |
| 13 | Thấp | `src/pages/pdf/pdf.css:40,52` | Dùng `!important` để đè kiểu ô nhập (ô số trang, ô tìm) — dấu hiệu thiếu biến thể ô nhập gọn. | Quy ước 2 | `extract` — thêm `input.compact` |

**Không tính là lỗi** (ngoại lệ đã ghi trong DESIGN.md): màu cố định trong trang giấy (`review.css:62-71`, `pdf.css:82,136`), icon toast (`ui.css:80-83`), ảnh xem trước theme (`settings.css:34-37`), bản in (`pdf.css:225`).

## Giá trị cứng nên gom vào biến

| Giá trị | Số lần | Nơi dùng | Đề xuất |
|---|---|---|---|
| `border-radius: 14px` | 3 | thẻ việc, `.modal`, `.rv-modal` | `--radius-xl` |
| `border-radius: 12px` | 3 | thẻ chọn theme / ngôn ngữ, ô icon thẻ việc | `--radius-lg` |
| `border-radius: 6px` | 5 (+1 `!important`) | nút icon, mục menu / picker, nút nhóm chuyển | `--radius-xs` |
| `border-radius: 999px` / `2em` | 5 | chip, huy hiệu, nhãn đang tải lại | `--radius-pill` (gộp một cách viết) |
| `border-radius: 8px` (viết số thay vì biến) | 4 + 2 tab | thumbnail, hộp phụ Soát văn bản, tab | dùng `--radius-sm` sẵn có |
| `border-radius: 10px` (viết số thay vì biến) | 6 | menu nổi, toast, thẻ lỗi, ô thống kê | dùng `--radius` sẵn có |
| `font-size: 13px` | 22 | chữ phụ khắp nơi | `--fs-sub` |
| `font-size: 13.5px` | 11 | nút, ô nhập, menu | `--fs-control` |
| `font-size: 12.5px` / `12px` | 9 / 8 | dòng phụ, ghi chú | gộp về `--fs-small` 12.5px |
| `color-mix(in srgb, var(--accent) 30%/45%, transparent)` | 2 | thanh kéo, nháy viền | `--accent-glow` |

## Đã tạo

- `DESIGN.md` — nguồn chuẩn giao diện (định hướng "Bàn làm việc gọn gàng", màu, chữ, bố cục, bóng, bo góc, thành phần, quy ước khi viết phần mới).
- `.impeccable/design.json` — tệp phụ cho công cụ impeccable (bóng, chuyển động, mốc màn hình, mẫu thành phần).
