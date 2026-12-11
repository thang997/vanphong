---
name: Văn Phòng
description: App desktop cho nhân viên văn phòng — xem & kiểm chữ ký PDF, soát hợp đồng Word.
colors:
  accent: "#0f5bd8"
  accent-hover: "#0b4cb8"
  accent-soft: "#e8f0fe"
  accent-solid: "#0f5bd8"
  accent-solid-hover: "#0b4cb8"
  on-solid: "#ffffff"
  pdf-red: "#d93025"
  word-blue: "#1a5fd0"
  pdf-solid: "#d93025"
  word-solid: "#1a5fd0"
  star: "#b08800"
  ok: "#1a7f37"
  ok-soft: "#dafbe1"
  ok-tint: "#f6fef8"
  ok-text: "#116329"
  ok-border: "#aceebb"
  warn: "#9a6700"
  warn-soft: "#fff4d6"
  warn-tint: "#fffbef"
  warn-text: "#7d4e00"
  warn-border: "#f2d58a"
  danger: "#cf222e"
  danger-solid: "#cf222e"
  danger-solid-hover: "#a40e26"
  danger-soft: "#fde2e1"
  danger-tint: "#fff6f6"
  danger-text: "#a40e26"
  danger-border: "#f5b5b9"
  info-text: "#0b4cb8"
  info-border: "#c9d6f2"
  bg: "#f5f6f8"
  surface: "#ffffff"
  surface-2: "#f8f9fb"
  hover: "#eef0f3"
  border: "#e3e5e8"
  border-strong: "#d0d4da"
  border-hover: "#b9bfc7"
  divider: "#f0f1f3"
  text: "#1f2328"
  text-2: "#3b4250"
  muted: "#656d76"
  placeholder: "#6a737d"
  input-border: "#8a929c"
  canvas: "#e6e8ec"
  paper: "#ffffff"
  toast-bg: "#1f2328"
  dark-bg: "#16191f"
  dark-surface: "#1f232b"
  dark-surface-2: "#262b34"
  dark-border: "#323843"
  dark-text: "#e7eaf0"
  dark-muted: "#9ba4b2"
  dark-accent: "#6aa5ff"
  dark-accent-solid: "#2f6fe0"
  dark-canvas: "#101318"
  dark-pdf-solid: "#c93a33"
  dark-word-solid: "#2f6fe0"
  dark-input-border: "#6e7787"
  paper-text: "#111111"
typography:
  display:
    fontFamily: "Segoe UI, system-ui, -apple-system, Roboto, Helvetica Neue, Arial, sans-serif"
    fontSize: "26px"
    fontWeight: 650
    lineHeight: 1.3
  headline:
    fontFamily: "Segoe UI, system-ui, sans-serif"
    fontSize: "20px"
    fontWeight: 650
    lineHeight: 1.35
  title:
    fontFamily: "Segoe UI, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 650
    lineHeight: 1.4
  body:
    fontFamily: "Segoe UI, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.45
    fontFeature: "tnum"
  control:
    fontFamily: "Segoe UI, system-ui, sans-serif"
    fontSize: "13.5px"
    fontWeight: 400
    lineHeight: 1.45
  sub:
    fontFamily: "Segoe UI, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.45
  small:
    fontFamily: "Segoe UI, system-ui, sans-serif"
    fontSize: "12.5px"
    fontWeight: 400
    lineHeight: 1.45
  label:
    fontFamily: "Segoe UI, system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    lineHeight: 1.2
  mono:
    fontFamily: "Consolas, Cascadia Mono, Menlo, monospace"
    fontSize: "12.5px"
rounded:
  paper: "2px"
  tag: "4px"
  xs: "6px"
  sm: "8px"
  md: "10px"
  lg: "12px"
  xl: "14px"
  pill: "999px"
spacing:
  xxs: "4px"
  xs: "8px"
  sm: "12px"
  md: "16px"
  lg: "24px"
  xl: "32px"
  xxl: "48px"
components:
  button:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
    typography: "{typography.control}"
    rounded: "{rounded.sm}"
    padding: "7px 14px"
  button-hover:
    backgroundColor: "{colors.surface-2}"
  button-primary:
    backgroundColor: "{colors.accent-solid}"
    textColor: "{colors.on-solid}"
    typography: "{typography.control}"
    rounded: "{rounded.sm}"
    padding: "7px 14px"
  button-primary-hover:
    backgroundColor: "{colors.accent-solid-hover}"
  button-danger-primary:
    backgroundColor: "{colors.danger-solid}"
    textColor: "{colors.on-solid}"
    rounded: "{rounded.sm}"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.muted}"
    rounded: "{rounded.sm}"
  button-small:
    typography: "{typography.small}"
    padding: "4px 9px"
  icon-button:
    backgroundColor: "transparent"
    textColor: "{colors.muted}"
    rounded: "{rounded.xs}"
    padding: "5px"
  input:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
    typography: "{typography.control}"
    rounded: "{rounded.sm}"
    padding: "7px 10px"
  card:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.md}"
  task-card:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.xl}"
    padding: "20px"
  modal:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.xl}"
  nav-item:
    backgroundColor: "transparent"
    textColor: "{colors.text-2}"
    rounded: "{rounded.sm}"
    padding: "10px 12px"
  nav-item-active:
    backgroundColor: "{colors.accent-soft}"
    textColor: "{colors.accent}"
  banner-ok:
    backgroundColor: "{colors.ok-soft}"
    textColor: "{colors.ok-text}"
    padding: "10px 16px"
  banner-warn:
    backgroundColor: "{colors.warn-soft}"
    textColor: "{colors.warn-text}"
  banner-bad:
    backgroundColor: "{colors.danger-soft}"
    textColor: "{colors.danger-text}"
  banner-info:
    backgroundColor: "{colors.accent-soft}"
    textColor: "{colors.info-text}"
  file-tag:
    backgroundColor: "{colors.pdf-solid}"
    textColor: "{colors.on-solid}"
    typography: "{typography.label}"
    rounded: "{rounded.tag}"
    padding: "2px 6px"
  file-tab:
    textColor: "{colors.muted}"
    typography: "{typography.sub}"
    padding: "6px 6px 6px 12px"
  file-tab-active:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
  toast:
    backgroundColor: "{colors.toast-bg}"
    textColor: "{colors.on-solid}"
    rounded: "{rounded.md}"
    padding: "10px 16px"
---

# Design System: Văn Phòng

## Overview

**Creative North Star: "Bàn làm việc gọn gàng"**

Văn Phòng là một bàn làm việc sạch: nền xám nhạt như mặt bàn, trên đó là những tấm thẻ trắng bo góc mềm, mỗi thẻ là một việc. Giấy tờ (trang PDF, trang Word xem trước) luôn trắng như giấy thật, đặt trên nền "canvas" tối hơn một bậc để nổi lên như tờ giấy trên bàn. Người dùng là nhân viên văn phòng, không phải lập trình viên: mọi thứ phải đọc được ngay, mọi nút nói rõ nó làm gì.

Đây là giao diện **vận hành** (người dùng đến để làm xong một việc), nên cá tính nằm ở sự chính xác và tiết chế: chữ Segoe UI quen thuộc của Windows, một màu xanh dương làm điểm nhấn, ba màu trạng thái (xanh lá / vàng / đỏ) dùng đúng nghĩa. Mật độ vừa phải, không dày như công cụ lập trình. Theme tối là "than chì ấm", không phải đen tuyền; thẻ nổi lên bằng độ sáng thay vì bóng đổ.

Hướng này cố ý khác DevStation (tối, góc vuông, kiểu IDE): không góc vuông sắc, không chữ đơn cách cho giao diện chung, không thuật ngữ kỹ thuật.

**Key Characteristics:**
- Thẻ trắng bo mềm trên nền xám nhạt; trang giấy luôn trắng.
- Một màu nhấn xanh dương (`accent`); đỏ PDF và xanh Word chỉ để nhận diện loại file.
- Nút luôn có chữ, icon `lucide-react` đứng trước; không emoji.
- Trạng thái nói bằng dải thông báo (`.banner`) và màu ngữ nghĩa, kèm icon, không chỉ bằng màu.
- Song ngữ Việt / Anh; mọi chữ đi qua `tr()`.

## Colors

Bảng màu trung tính lạnh nhẹ, một màu nhấn xanh dương, ba họ màu trạng thái, mỗi họ có đủ năm sắc độ (chữ, nền nhạt, nền rất nhạt, chữ đậm, viền). Mọi màu khai báo ở `src/styles.css` dưới dạng biến CSS, ở **cả hai** khối `:root` (sáng) và `:root[data-theme="dark"]` (tối). Giá trị ở phần đầu tệp là theme sáng; các khoá `dark-*` là đối ứng tối của vài màu chủ chốt để tham chiếu.

### Primary
- **Xanh văn phòng** (`accent` / `accent-solid`): nút chính, chữ liên kết, mục menu đang chọn, viền ô nhập khi đang gõ, vòng focus. Ở theme tối tách thành hai: `--accent` sáng hơn cho chữ, `--accent-solid` đậm hơn làm nền nút để chữ trắng vẫn đạt ≥4.5:1.
- **Xanh nền nhạt** (`accent-soft`): nền mục menu đang chọn, nền ô icon trong Cài đặt, quầng sáng focus (3px).

### Secondary
- **Đỏ PDF** (`pdf-red`) và **Xanh Word** (`word-blue`): chỉ để nhận diện loại file — ô icon ở Trang chủ, nhãn `PDF` / `DOCX`, icon tab, icon menu. Không dùng làm màu hành động.
- **Vàng sao** (`star`): icon ngôi sao ở thẻ "App mở PDF mặc định".

### Tertiary — màu trạng thái
- **Xanh hợp lệ** (`ok-*`): chữ ký hợp lệ, lỗi đã sửa, cập nhật đã tải.
- **Vàng cảnh báo** (`warn-*`): chữ ký chưa xác định được, ghi chú cần lưu ý.
- **Đỏ nguy hiểm** (`danger-*`): chữ ký không hợp lệ, lỗi, chế độ Che thông tin, nút xoá.
- **Thông tin** (`info-text`, `info-border` trên nền `accent-soft`): hướng dẫn, mẹo.

Nền đặc dưới chữ trắng (nhãn PDF/DOCX, ô icon thẻ việc) dùng `--pdf-solid` / `--word-solid`: ở theme tối đậm hơn `--pdf` / `--word` để chữ trắng vẫn đạt ≥4.5:1.

Mỗi họ: `--x` (chữ/icon), `--x-soft` (nền dải, chip), `--x-tint` (nền thẻ rất nhạt), `--x-text` (chữ trên nền soft), `--x-border` (viền).

### Neutral
- **Mặt bàn** (`bg`): nền app, nền thanh tab PDF.
- **Thẻ trắng** (`surface`), **thẻ phụ** (`surface-2`): nền thẻ, menu, bảng bên; `surface-2` cho rê chuột và khối phụ bên trong thẻ.
- **Rê chuột** (`hover`), **viền** (`border`, `border-strong`, `border-hover`, `divider`).
- **Chữ** (`text`), **chữ phụ** (`text-2`), **chữ mờ** (`muted`), **gợi ý ô nhập** (`placeholder`, ≥4.5:1).
- **Viền ô nhập** (`input-border`): đậm hơn `border-strong`, ≥3:1 so với nền thẻ để ranh giới ô nhập nhìn thấy được.
- **Ánh xanh** (`--accent-glow`, `accent` pha 35%): thanh kéo khi rê chuột, nháy viền sau khi cập nhật.
- **Canvas** (`canvas`): nền quanh trang giấy, tối hơn mặt bàn một bậc.

### Named Rules
**Quy tắc Mọi màu qua biến.** Không viết mã màu trong CSS hay `style=` của component. Màu mới phải khai báo ở cả hai khối theme trong `src/styles.css`. `--bg` phải khớp `theme_bg()` trong `src-tauri/src/files.rs`.

**Quy tắc Giấy luôn trắng.** Bên trong `.rv-paper` và trang PDF, màu cố định (giấy trắng, chữ `#111`, đánh dấu lỗi đỏ nhạt) ở cả hai theme. Ngoại lệ màu cố định khác chỉ gồm: toast (luôn nền tối, icon màu sáng cố định), ảnh xem trước theme trong Cài đặt, bản in.

**Quy tắc Màu nhận diện không phải màu hành động.** Đỏ PDF / xanh Word chỉ đánh dấu loại file; nút xoá dùng `danger`, nút chính dùng `accent-solid`.

## Typography

**Font giao diện:** Segoe UI (dự phòng system-ui, -apple-system, Roboto, Helvetica Neue, Arial)
**Font đơn cách:** Consolas (dự phòng Cascadia Mono, Menlo) — chỉ cho mã băm, số sê-ri chứng thư (`.mono`).
**Font trang Word xem trước:** theo mẫu soát (mặc định Times New Roman) — thuộc "giấy", không phải giao diện.

**Character:** Một họ chữ duy nhất, quen mắt người dùng Windows; thứ bậc tạo bằng cỡ chữ và độ đậm 600–650, không dùng chữ in hoa toàn bộ. Số dùng chữ số đều bề (`tabular-nums`) để cột số thẳng hàng.

### Hierarchy
- **Display** (650, 26px): lời chào ở Trang chủ, tiêu đề trang Cài đặt — một lần mỗi trang.
- **Headline** (650, 20px): tiêu đề thẻ lớn ở màn hình trống (PDF, Soát văn bản).
- **Title** (650, 16px): tiêu đề thẻ, tiêu đề hộp thoại, tên mục trong Cài đặt.
- **Body** (400, 14px, line-height 1.45): chữ thường, mục menu.
- **Control** (400, 13.5px): chữ trên nút, ô nhập, mục danh sách chọn, menu chuột phải.
- **Sub** (400, 13px): chữ thanh tab, gợi ý kéo-thả, ghi chú trong thẻ.
- **Small** (400, 12.5px): dòng phụ, đường dẫn file, thời gian, ghi chú; `.small`.
- **Label** (600–700, 11px): nhãn `PDF`/`DOCX`, số đếm, chữ menu thu gọn.

### Named Rules
**Quy tắc Bảy cỡ chữ.** Cỡ chữ chỉ viết qua biến: `--fs-display` 26 / `--fs-headline` 20 / `--fs-title` 16 / `--fs-body` 14 / `--fs-control` 13.5 / `--fs-small` 12.5 / `--fs-label` 11px, cộng `--fs-sub` 13px cho chữ phụ (thanh tab, ghi chú). Không viết `font-size` bằng số.

## Layout

**Khung cố định:** menu trái + vùng trang. Menu rộng 200px (chữ đầy đủ) ở Trang chủ và Cài đặt; thu gọn 76px (icon + chữ nhỏ bên dưới) ở các trang làm việc, chuyển đổi trong 0.15s. Các trang đã mở được giữ trong DOM (ẩn bằng `visibility`), không vẽ lại khi quay về.

**Trang đọc (Trang chủ, Cài đặt, màn hình trống):** cột giữa, rộng tối đa 820–880px, lề 32px hai bên, 36/48px trên/dưới, các thẻ cách nhau 16px. Thẻ việc ở Trang chủ chia lưới tự co (`minmax(280px, 1fr)`).

**Trang làm việc (PDF, Soát văn bản):** xếp dọc — thanh tab file → thanh công cụ (nền `surface`, viền dưới) → dải thông báo (nếu có) → thân. Thân chia ngang: vùng giấy (nền `canvas`, cuộn) + bảng bên phải (PDF: kéo đổi rộng; Soát văn bản: 360px cố định).

**Nhịp khoảng cách:** 4 / 8 / 12 / 16 / 24 / 32 / 48px. Khoảng giữa các nút trong một hàng 8px; khoảng giữa icon và chữ trong nút 7px.

**Mốc chiều rộng:**
- **Giảm chuyển động:** khi Windows bật "giảm hiệu ứng", mọi chuyển động trang trí tắt (styles.css); vòng xoay và thanh tiến trình đang tải vẫn chạy.
- Cửa sổ tối thiểu **900 × 600** (`tauri.conf.json`), mặc định 1280 × 820. Mọi trang phải dùng được ở 900px với menu thu gọn.
- **≤ 760px** (Cài đặt): bỏ thụt lề trái của thân mục, ba thẻ theme xếp một cột.
- **Bảng bên PDF ≤ 340px** (container query): ẩn icon trên ba nút chuyển thẻ để nút đóng không bị đẩy ra ngoài.
- Thanh công cụ PDF được phép xuống dòng (`flex-wrap`); thanh tab cuộn ngang.

## Elevation & Depth

Hệ thống gần như phẳng, độ sâu tạo bằng lớp màu (mặt bàn → thẻ trắng → khối phụ `surface-2`) và viền mảnh. Bóng chỉ có ba mức, đều rất nhẹ. Ở theme tối, thẻ nổi bằng độ sáng nền, bóng đậm hơn để còn thấy được.

### Shadow Vocabulary
- **Bóng thẻ** (`--shadow`: `0 1px 2px rgba(16,24,40,.05)`): thẻ, thẻ việc, nút đang chọn trong nhóm nút chuyển.
- **Bóng nổi** (`--shadow-float`: `0 8px 28px rgba(16,24,40,.16)`): hộp thoại, menu thả xuống, menu chuột phải, toast, nhãn "đang tải lại".
- **Bóng giấy** (`--page-shadow`: `0 2px 10px rgba(16,24,40,.18)`): trang PDF, trang Word, ảnh thu nhỏ trang.

### Named Rules
**Quy tắc Phẳng khi nghỉ.** Thẻ trong danh sách (thẻ chữ ký, mục lỗi) không có bóng lúc nghỉ; chỉ thêm `--shadow` hoặc quầng `accent-soft` 3px khi rê chuột / đang chọn.

## Shapes

Góc bo mềm, tăng theo kích thước vật thể: vật càng lớn bo càng nhiều. Không góc vuông sắc trên giao diện; chỉ trang giấy bo 2px cho giống giấy thật. Bo góc chỉ viết qua biến `--radius-*` (`paper`, `tag`, `xs`, `sm`, `radius`, `lg`, `xl`, `pill`); ngoại lệ duy nhất là ảnh xem trước theme thu nhỏ trong Cài đặt.

- **Giấy** 2px — trang PDF, khung đánh dấu che thông tin.
- **Nhãn** 4px — nhãn PDF/DOCX.
- **Rất nhỏ** 6px — nút icon, mục trong menu/danh sách chọn, nút trong nhóm chuyển.
- **Nhỏ** 8px (`--radius-sm`) — nút, ô nhập, hộp phụ, dải thông báo trong thẻ, tab (chỉ bo hai góc trên).
- **Vừa** 10px (`--radius`) — thẻ, thẻ chữ ký, mục lỗi, menu nổi, toast.
- **Lớn** 12px — thẻ chọn theme / ngôn ngữ, ô icon thẻ việc.
- **Rất lớn** 14px — thẻ việc Trang chủ, hộp thoại.
- **Viên thuốc** 999px — chip trạng thái, nhãn "đang tải lại", huy hiệu số đếm.

## Components

### Buttons
Mềm mại và rõ ràng: luôn có chữ, icon đứng trước, cách 7px.
- **Shape:** bo 8px, viền 1px.
- **Mặc định:** nền `surface`, viền `border-strong`, chữ 13.5px, đệm 7px 14px.
- **Chính** (`.primary`): nền `accent-solid`, chữ trắng đậm 600. Tối đa một nút chính trong mỗi vùng việc.
- **Nguy hiểm** (`.danger`): chữ đỏ, viền đỏ nhạt; `.danger.primary` nền đỏ đặc — chỉ cho thao tác không hoàn tác, luôn sau hộp xác nhận.
- **Mờ** (`.ghost`): không nền, chữ `muted`; dùng trên thanh công cụ và tiêu đề thẻ.
- **Nhỏ** (`.small`): 12.5px, đệm 4px 9px.
- **Icon** (`.icon-btn`): chỉ cho đóng / xoá / điều hướng nhỏ, bắt buộc có `title` + `aria-label` qua `tr()`.
- **Liên kết** (`.link-btn`): chữ `accent`, gạch chân khi rê chuột.
- **Trạng thái:** rê chuột → nền `surface-2`, viền `border-hover`; focus bàn phím → viền ngoài 2px `accent` cách 2px; vô hiệu → mờ 50%; đang chạy → `<span class="spinner">` trong nút + đổi nhãn bằng `Swap` để nút không đổi bề rộng.

### Nhóm nút chuyển (`.seg`)
Nền `seg-bg`, các nút trong suốt; nút đang chọn nền `surface` + bóng thẻ + chữ đậm.

### Cards / Containers
- **Thẻ** (`.card`): bo 10px, nền `surface`, viền `border`, bóng thẻ. Đầu thẻ (`.card-head`) đệm 10px 16px, chữ 600, viền dưới.
- **Thẻ trạng thái** (thẻ chữ ký, mục kiểm, mục lỗi): nền `*-tint` + viền `*-border` theo trạng thái.
- **Danh sách trong thẻ** (`.recent-row`): hàng ngăn bằng `divider`, rê chuột nền `surface-2`.

### Inputs / Fields
- **Kiểu:** nền `surface`, viền `input-border`, bo 8px, đệm 7px 10px, chữ 13.5px.
- **Focus:** viền `accent` + quầng 3px `accent-soft`.
- **Lỗi:** chữ lỗi `.error-text` (đỏ) ngay dưới ô; khối lỗi lớn dùng `.error-box`.
- **Nhãn:** đặt trên ô, 12.5px đậm 600, màu `text-2` (`.rv-field`).
- **Danh sách chọn:** dùng `Picker` (`src/ui/Picker.tsx`), không dùng `<select>` gốc. Esc trong bảng chọn chỉ đóng bảng, không đóng hộp thoại chứa nó.
- **Biến thể:** `input.input-compact` (ô nhỏ trong cụm nút, vd. ô số trang); `input.input-bare` (ô nằm trong một khung khác đã có viền và quầng focus, vd. ô tìm). Không dùng `!important` để đè kiểu ô nhập.

### Navigation
Menu trái nền `surface`, viền phải. Mục menu: icon 20px mang màu nhận diện (Trang chủ xanh, PDF đỏ, Soát văn bản xanh Word, Cài đặt xám), chữ `text-2`. Đang chọn: nền `accent-soft`, chữ `accent` đậm. Cuối menu: nút "Có bản mới" (nền `ok-soft`), Cài đặt, số phiên bản 11px.

### Thanh tab file
Lớp dùng chung `.file-tabs pdf|docx` + `.file-tab` (styles.css), dùng ở cả trang PDF và Soát văn bản. Nền thanh `bg`; tab bo hai góc trên 8px, chữ 13px `muted`, icon màu loại file; tab đang mở nền `surface` + viền + chữ đậm, nối liền với thanh công cụ bên dưới. Nút "Mở thêm" là nút mờ nhỏ có chữ ở cuối. Bàn phím: ←/→ chuyển tab, Delete đóng tab, bấm chuột giữa đóng tab; chỉ tab đang mở nhận Tab.

### Dải thông báo (`.banner ok|warn|bad|info`)
Chạy hết chiều ngang dưới thanh công cụ, đệm 10px 16px, chữ đậm 600, icon đầu dải, nút hành động ở cuối dải. Dải kết quả chữ ký lớn hơn (`--fs-title` 16px, icon 22px). Trong thẻ (Cài đặt) thêm bo 8px + viền đủ bốn cạnh.

### Hộp thoại
Dùng `Modal` (`src/ui/Modal.tsx`, portal vào `body`) và `confirmDialog` (`src/ui/confirm.tsx`, nhận cả lời nhắn có chữ đậm từ `rich()`). Hộp có biểu mẫu dài truyền `footer` để hàng nút nằm cố định dưới đáy (có viền trên). Không trang nào tự viết hộp thoại riêng. Bo 14px, bóng nổi, nền mờ `backdrop`, đặt cách đỉnh 7vh. Đầu hộp: tiêu đề 16px đậm + nút đóng; nút hành động xếp phải, nút chính ở cuối. Esc / bấm ra ngoài đóng; Tab xoay vòng trong hộp; đóng thì trả focus.

### Toast
Thông báo ngắn ở giữa đáy cửa sổ, luôn nền tối, bo 10px, icon màu trạng thái. Dùng cho kết quả thao tác (đã lưu, đã sao chép); lỗi cần xử lý thì hiện tại chỗ, không dùng toast.

### Đang tải / trống
- Đang tải: `Loading` (`src/ui/Loading.tsx`) — vòng xoay 16px + chữ `muted`; trong nút dùng vòng xoay theo màu chữ.
- Trống: `EmptyHero` (`src/ui/EmptyHero.tsx`) trong `.empty-page > .empty-inner` (cột giữa tối đa 820px) — ô icon màu loại file bên trái, tiêu đề, một câu mô tả, một nút chính + nút phụ, các dòng ghi chú (gợi ý kéo-thả), rồi thẻ "mở gần đây".

### Danh sách mở gần đây
`RecentList` (`src/ui/RecentList.tsx`) trong một `.card` có `.card-head`. Mỗi hàng là một nút mở (nhãn loại file, tên, thư mục, thời gian) + nút bỏ khỏi danh sách hiện khi rê chuột / focus. ↑/↓/Home/End chuyển hàng, Enter/Space mở, Delete bỏ khỏi danh sách.

### Nhãn loại file (`.ftag`)
Chữ trắng 11px đậm 700 trên nền `--pdf-solid` / `--word-solid`, bo 4px, rộng tối thiểu 40px.

## Do's and Don'ts

### Do:
- **Do** đặt mọi màu qua biến trong `src/styles.css`, khai báo ở cả hai theme.
- **Do** dùng icon `lucide-react` trước chữ trên mọi nút; nút chỉ có icon phải có `title` và `aria-label` qua `tr()`.
- **Do** báo trạng thái bằng `.banner ok|warn|bad|info` kèm icon, không chỉ đổi màu.
- **Do** hỏi xác nhận trước khi xoá, ghi đè, đóng khi chưa lưu; luôn lưu ra file mới.
- **Do** giữ trang giấy trắng ở cả hai theme.

### Don't:
- **Don't** dùng emoji làm icon.
- **Don't** dùng thuật ngữ kỹ thuật trong chữ hiển thị ("Redact", "Hash", "Certificate chain" → "Che thông tin", "Chuỗi chứng thư"…).
- **Don't** dùng góc vuông sắc, nền đen tuyền, hay giao diện kiểu IDE của DevStation.
- **Don't** đặt hai nút chính (`.primary`) cạnh tranh trong cùng một vùng việc.
- **Don't** viết chuỗi giao diện thẳng trong code (kể cả `title`, `aria-label`, `placeholder`).

### Quy ước khi viết phần mới
1. **Chỉ dùng giá trị đã khai báo.** Màu qua biến `--*`; cỡ chữ qua `--fs-*`; bo góc qua `--radius-*`; khoảng cách theo nhịp 4/8/12/16/24/32/48. Không viết giá trị cứng; cần giá trị mới thì thêm vào `styles.css` và tệp này trước.
2. **Tái sử dụng trước khi tạo mới.** Thành phần dùng chung ở `src/ui/`: `Modal` (có `footer`), `confirmDialog`, `EmptyHero`, `RecentList`, `Loading`, `toast`, `Picker`, `ContextMenu`, `Resizable` (thanh kéo), `Swap` (nhãn đổi không đổi bề rộng), `listNav` (di chuyển bằng phím mũi tên trong danh sách), `ShortcutsSheet`. Lớp CSS dùng chung ở `styles.css` / `ui/ui.css`: `button` + `.primary/.danger/.ghost/.small/.icon-btn/.link-btn`, `.card` + `.card-head`, `.banner`, `.file-tabs`/`.file-tab`, `.empty-page`/`.empty-inner`, `input.input-compact`/`.input-bare`, `.seg`, `.recent-list/.recent-row`, `.ftag`, `.error-box`, `.spinner`, `.drop-hint`, `.file-drop`. CSS riêng của trang đặt cạnh trang (`pages/<trang>/*.css`) với tiền tố trang (`pdf-`, `rv-`, `st-`).
3. **Đủ trạng thái cho mỗi thành phần tương tác:** bình thường, rê chuột, đang chọn (`.on` + `aria-selected`/`aria-current`), focus bàn phím (viền ngoài `accent`), vô hiệu (mờ 50%, không đổi nền khi rê), đang tải (vòng xoay + `Swap`), lỗi (chữ đỏ tại chỗ hoặc `.banner bad`), trống (thẻ hướng dẫn có nút hành động).
4. **Mốc chiều rộng:** kiểm tra ở 900px (cửa sổ nhỏ nhất, menu thu gọn 76px) và 1280px (mặc định). Thanh công cụ được xuống dòng; bảng bên dùng container query khi hẹp; trang đọc giữ cột giữa tối đa 820–880px.
5. **Chữ hiển thị:** lời lẽ đời thường, câu ngắn, xưng hô trung tính; chỉ viết hoa chữ đầu câu/nhãn ("Lưu bản đã soát", không "Lưu Bản Đã Soát"); không in hoa toàn bộ trừ nhãn loại file. Ngày giờ theo `locale()` (vi-VN: `dd/mm/yyyy`, `HH:mm`; en-GB tương ứng); thời gian gần đây dùng "Hôm nay", "Hôm qua". Số dùng dấu chấm phân cách hàng nghìn và dấu phẩy thập phân kiểu Việt Nam qua `toLocaleString(locale())`; tiền tệ (nếu có) dạng `1.250.000 ₫`. Mọi chuỗi thêm vào cả `vi.json` và `en.json`.
