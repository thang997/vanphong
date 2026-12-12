# Văn Phòng (VanPhong)

App desktop cho **nhân viên văn phòng** (không phải lập trình viên): xem & kiểm chữ ký PDF, soát hợp đồng Word, tạo phụ lục hợp đồng.
Giao tiếp với người dùng bằng tiếng Việt. Giao diện **song ngữ Việt / Anh** (mặc định tiếng Việt), chữ dễ hiểu, không thuật ngữ kỹ thuật.

Tách từ DevStation (D:\devstation): phần PDF chép sang (repo riêng, không dùng chung code). Sửa lỗi PDF ở một bên
thì cân nhắc sửa cả bên kia.

## Stack
Tauri 2 (Rust) + React 19 + TypeScript + Vite + Zustand. Một cửa sổ duy nhất (không đa cửa sổ, không phân quyền theo cửa sổ như DevStation).
Việc nặng (đọc/ghi file, kiểm chữ ký, xử lý .docx) chạy phía Rust qua `invoke`.

## Giao diện — hướng "Bàn làm việc"
- Font Segoe UI 14px, bo góc mềm (thẻ 10–14px, nút 8px), đổ bóng nhẹ. KHÁC DevStation (tối, vuông, kiểu IDE) — đây là app
  cho dân văn phòng. Sáng: nền `#f5f6f8`, thẻ trắng. Tối: than chì ấm (`--bg #16191f`, thẻ `#1f232b`), cùng bố cục bo mềm.
- Menu trái: Trang chủ / PDF / Soát văn bản / Tạo phụ lục; cuối menu: nút "Có bản mới vX" (khi đã tải xong bản cập nhật), **Cài đặt**,
  số phiên bản nhỏ. Menu rộng (có chữ) hoặc thu gọn (icon + chữ nhỏ) do người dùng bấm nút "Thu gọn / Mở rộng menu" ở cuối menu, nhớ ở localStorage `vanphong.navWide` — không tự đổi khi chuyển trang.
- Mọi nút có chữ kèm icon `lucide-react` đứng trước. Không emoji làm icon.
- Lời lẽ đời thường: "Che thông tin" (không phải "Redact"), "Chữ ký hợp lệ", "Lưu bản đã soát"…
- Thông báo trạng thái bằng dải `.banner ok|warn|bad|info`; lỗi hiển thị tại chỗ.
- Xoá / ghi đè / thao tác không hoàn tác phải hỏi xác nhận.
- Không bao giờ ghi đè file gốc của người dùng — luôn lưu ra file mới.

## Ngôn ngữ (Việt / Anh) — `src/store/lang.ts`, `src/locales/{vi,en}.json`
- **KHÔNG viết chuỗi giao diện thẳng trong code** (kể cả title, aria-label, placeholder, toast, confirmDialog, banner).
  Thêm khoá vào CẢ HAI file JSON (cùng cấu trúc, khoá `<nhóm>.<tên>`: common, nav, app, home, settings, update, keys,
  pdf, sig, redact, review, appx). Test `src/store/lang.test.ts` bắt lệch khoá / lệch biến `{tên}` giữa hai file.
- `vi.json` là gốc, nằm sẵn trong bundle; kiểu `TKey` sinh từ vi.json → gõ sai/thiếu khoá là lỗi build. `en.json` tải lười
  (`loadLang()` ở main.tsx trước lần vẽ đầu). Thiếu bản dịch thì lùi về tiếng Việt.
- Trong component: `const tr = useT(); tr("pdf.find")`, biến `tr("pdf.pageN", { n })` (`tr` cố định theo ngôn ngữ — đưa vào
  deps an toàn). Ngoài component: `t(...)` (đọc lúc gọi; gọi trong lúc render của component có useT thì vẫn đổi theo).
  Chuỗi chứa phần tử React: `rich(tr("review.closeText"), { name: <b>…</b> })`. Ngày/số: `locale()` (vi-VN / en-GB).
- Lưu localStorage `vanphong.lang`; đổi ở Cài đặt → vẽ lại ngay. Tiếng Anh: lời lẽ văn phòng đơn giản.
- Còn tiếng Việt phía Rust (lỗi trả về từ `docx*.rs`, `pdf*.rs`, `mupdf.rs`, `files.rs`, ghi chú/nhãn trong báo cáo soát
  `reason`/`changes.label`/`notes`) — chưa dịch.

## Theme Sáng / Tối / Theo Windows — `src/store/theme.ts`
- Lựa chọn lưu localStorage `vanphong.theme` (`light` | `dark` | `system`); `system` theo `prefers-color-scheme` (đổi ngay khi
  Windows đổi). `public/theme-init.js` (script đồng bộ trong `<head>`; CSP chặn script inline) đặt `<html data-theme>` trước lần
  vẽ đầu; `initTheme()` thêm thanh tiêu đề native (`setTheme`, quyền `core:window:allow-set-theme`) + lệnh Rust `ui_theme_set`
  (đổi màu nền cửa sổ + nhớ ở `%LOCALAPPDATA%/VanPhong/theme`; `files::apply_saved_theme` áp lúc setup → mở app theme tối
  không nháy nền sáng).
- **Mọi màu trong CSS đi qua biến** ở `src/styles.css` (khối `:root` + `:root[data-theme="dark"]`, thêm màu mới thì khai báo ở
  CẢ HAI). Nút chính dùng `--accent-solid` + `--on-solid` (chữ trắng ≥4.5:1), chữ/link dùng `--accent`. Trạng thái: `--ok/-soft/-tint/-text/-border`
  (tương tự warn, danger). `--canvas` = nền quanh trang giấy. `--bg` phải khớp `theme_bg()` trong `files.rs`.
- Ngoại lệ màu cố định: **trang PDF và trang Word xem trước luôn trắng như giấy thật** (màu bên trong `.rv-paper` cố định),
  toast (luôn nền tối), ảnh xem trước theme trong Cài đặt, bản in.

## Cài đặt — `src/pages/settings/` (trang nạp lười, ghim cuối menu trái)
- Giao diện (3 thẻ có ảnh xem trước), Ngôn ngữ, Phím tắt (`ShortcutTable`), Giới thiệu (version `getVersion()` + "Kiểm tra
  cập nhật"), Dữ liệu (xuất/nhập cài đặt).
- **Bảng phím tắt** `src/ui/ShortcutsSheet.tsx`: F1 ở mọi trang mở hộp thoại; thêm phím tắt mới thì ghi vào `SHORTCUT_GROUPS` (khoá `keys.*`).
- **Xuất / nhập cài đặt** `src/ui/configTransfer.ts`: dump toàn bộ localStorage ra JSON `{app:"VanPhong",format:1,data}`; hộp thoại
  Lưu/Mở do Rust mở (`files::config_export` / `config_import`). Nhập: hỏi xác nhận → ghi đè khoá trùng → `location.reload()`.
  Không gồm chứng thư tin cậy (Rust lưu `pdf-trust.json`).

## Tự cập nhật (tauri-plugin-updater) — port từ DevStation
- App đọc `https://github.com/thang997/vanphong/releases/latest/download/latest.json` (repo phải public), kiểm chữ ký bằng
  `plugins.updater.pubkey` trong `tauri.conf.json`; `bundle.createUpdaterArtifacts: true`; NSIS `installMode: "quiet"`.
- **Private key: `~/.tauri/vanphong.key` (không mật khẩu), NGOÀI repo** (`*.key` đã gitignore); public key `~/.tauri/vanphong.key.pub`.
  Mất khoá = máy đã cài không nhận cập nhật nữa → phải sao lưu.
- `src-tauri/src/update.rs` giữ bản đã tải phía Rust: `update_check` (UI gọi 3s sau khi mở + mỗi 30 phút, `startUpdater()` ở
  App; bỏ qua ở `app:dev`) tải ngầm → phát `vp-update` → nút "Có bản mới vX" → hộp thoại ghi chú: **Khởi động lại ngay**
  (`update_install`) / **Để sau** = tắt hẳn app là cài (`install_on_exit` ở `RunEvent::Exit`). `defer_if_installing()` chạy đầu
  `main` (chỉ bản cài): mở lại app khi trình cài ngầm (`vanphong-*-installer`) chưa xong → chờ rồi mở bản mới, không nháy cửa sổ.
  UI: `src/ui/updater.tsx`. Quyền: `updater:default`, `process:allow-restart`.
- Phát hành: `npm run ship -- --notes-file <file>` (chỉ trên `main`: tăng version ở tauri.conf.json + package.json +
  package-lock.json + Cargo.toml → test → commit + push → `release.mjs`), hoặc tăng version tay rồi
  `npm run release -- --notes-file <file>` (build có ký → `release/v<version>/` gồm setup.exe + latest.json; có token
  `GITHUB_TOKEN` hoặc `~/.tauri/github-token` thì tự tạo GitHub Release `v<version>` + upload, không thì upload tay, KHÔNG tick pre-release).
- Bản 0.1.0 chưa có updater → máy cài 0.1.0 phải cài tay bản kế tiếp một lần.

## Icon
- `npm run icons` (`scripts/make-icons.mjs`, vẽ bằng code: ô vuông xanh dương + tờ giấy gấp góc + dấu tích xanh lá) sinh
  `src-tauri/icons/*` (ico, png, icns) + `public/favicon.png` (cũng là logo ở menu trái và Cài đặt).

## Cấu trúc
- `src/App.tsx` — khung: menu trái + các trang (trang đã mở giữ trong DOM).
- `src/store/nav.ts` — trang hiện tại, `openFile(path)` (theo đuôi file → đúng trang), `pickFiles`, kéo-thả `openDropped`;
  mỗi trang gọi `registerOpener(kind, fn)` / `registerDropper(kind, fn)` khi nạp.
- `src/store/recent.ts` — file mở gần đây dùng chung (PDF + Word), hiện ở Trang chủ. Trang mở file xong gọi `addRecent`.
- `src/pages/Home.tsx` — Trang chủ. `src/pages/pdf/` — PDF. `src/pages/review/` — Soát văn bản. `src/pages/appendix/` — Tạo phụ lục.
- `src/ui/` — component dùng chung (Modal, confirm, Loading, toast, updater, ShortcutsSheet, configTransfer…).
- `src/store/lang.ts` (ngôn ngữ), `src/store/theme.ts` (theme), `src/pages/settings/` (Cài đặt).
- Rust: `src-tauri/src/pdf*.rs` (PDF), `docx*.rs` (Soát văn bản; `docx/appendix.rs` + `docx/xlsx.rs` = Tạo phụ lục), `files.rs` (file mở từ Explorer, theme cửa sổ, xuất/nhập cài đặt), `update.rs` (tự cập nhật), `main.rs` đăng ký lệnh.

## Tạo phụ lục — `src/pages/appendix/`, `src-tauri/src/docx/appendix.rs`, `docx/xlsx.rs`
- Vào: hợp đồng gốc .docx (đọc số HĐ, loại HĐ, ngày ký, căn cứ, hai bên từ bảng/đoạn "BÊN …: tên", giá trị HĐ, % VAT, thứ tự
  ô ký) + bảng khối lượng (.xlsx tự đọc bằng zip+XML, hoặc dán bảng Tab từ Excel). Dòng tiêu đề nhận theo tên cột (TT, Nội dung,
  Ký mã hiệu, Hãng, Xuất xứ, ĐVT, KL/SL, Đơn giá, Thành tiền); lấy dòng tới "Tổng/Cộng/Thuế"; số làm tròn (khử nhiễu 2069999.99…).
- Ra: file .docx MỚI theo mẫu PL01 (TNR 13, lề 2/2/2/3 cm, bảng 12): quốc hiệu, PHỤ LỤC nn, căn cứ, hai bên, Điều 1 bảng + tổng/VAT,
  Điều 2 giá trị trước/sau + bằng chữ (`money_words`), Điều 3 điều khoản chung, khối ký. Cột ký mã hiệu/hãng/xuất xứ trống hết thì bỏ.
- Tiền tính giống nhau ở TS (`api.ts` amount/totals) và Rust: thành tiền = round(KL × đơn giá), VAT = round(tổng × %).
- Lời văn trong phụ lục (căn cứ hay dùng, điều khoản chung, câu dẫn Điều 1) là nội dung văn bản → luôn tiếng Việt, nằm phía Rust.
- Lưu: gợi ý `<tên hợp đồng>-PL<số>.docx` cạnh hợp đồng; chặn lưu đè hợp đồng gốc. Test thật:
  `VP_DOCX=… VP_XLSX=… VP_OUT=… cargo test appendix_real -- --ignored --nocapture`.

## Sửa chữ PDF — `src/pages/pdf/EditText.tsx`, `src-tauri/src/pdftext.rs` (khoá locale `pedit.*`)
- Dùng PDFium (crate `pdfium-render`, gọi thẳng hàm `FPDF_*`, khoá chung `GATE`). `pdfium.dll` (bblanchon/pdfium-binaries
  chromium/8179, kiểm SHA-256) do `scripts/get-pdfium.mjs` tải về `src-tauri/pdfium/` (gitignore; chạy ở postinstall,
  beforeDev/BuildCommand), đóng gói qua `bundle.resources` kèm `pdfium-LICENSE.txt`.
- Sửa từng dòng (không dàn lại đoạn). Danh sách sửa luôn áp lại từ file gốc → bản xem trước ở `%TEMP%\vanphong-pdf\edit-*.pdf`;
  Hoàn tác = bỏ sửa cuối rồi áp lại. Mỗi sửa tìm lại dòng bằng chữ cũ + vị trí.
- Font: ưu tiên dùng lại object chữ gốc của dòng (giữ font nhúng; mã ký tự lấy từ ToUnicode đảo ngược → `FPDFText_SetCharcodes`,
  vì `SetText` không mã hoá được tiếng Việt vào font Identity-H của Word). Không được thì nhúng font Windows cùng họ, **đổi tên
  thêm "-VP"** (PDFium gộp font trùng tên khi sinh nội dung → trỏ nhầm font). Sau khi sửa đọc lại để kiểm chữ.
- Lưu: file chưa ký → lưu đầy đủ rồi lopdf dọn object mồ côi; file **có chữ ký → lưu nối thêm** (chữ ký bản cũ vẫn kiểm được,
  app báo sửa sau khi ký). Không ghi đè file gốc. Hạn chế: dòng nhiều kiểu chữ gộp về một kiểu; nhúng nguyên font hệ thống
  (+~0,7 MB/kiểu); không hỗ trợ PDF scan, font TCVN3/VNI, chữ xoay. Đang sửa chữ thì khoá Che thông tin.
- Test thật: `VP_PDF=… VP_OUT=… cargo test pdftext_real -- --ignored --nocapture`.

## Lệnh
- `npm run app:dev` — chạy app (Vite port 1440).
- `npm run build` — typecheck + build frontend. `npm test` — vitest. `cargo test` trong `src-tauri`.
- `npm run release` / `npm run ship` — phát hành bản tự cập nhật (xem trên). `npm run icons` — sinh lại icon. `npm run pdfium` — tải pdfium.dll.
- Chụp màn hình khi chạy: `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333 npm run app:dev` rồi `node scripts/cdp-shot.mjs out.png "<js>"`.
