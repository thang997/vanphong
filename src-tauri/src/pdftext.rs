//! **Sửa chữ trong PDF** (giống Acrobat, bản đầu: sửa từng dòng) bằng **PDFium** (`pdfium.dll` đi kèm bản cài —
//! `scripts/get-pdfium.mjs`; giấy phép BSD/Apache, gọi thẳng hàm C qua `pdfium-render`).
//!
//! Cách làm (học từ trình sửa chữ của Stirling-PDF, phần MIT): đọc các đối tượng chữ trên trang → gom thành DÒNG
//! (cùng đường chân chữ, liền nhau). Sửa một dòng = vẽ dòng mới rồi **xoá thật** các đối tượng chữ cũ (không che trắng):
//! 1. Thử phông gốc của dòng (mượn đúng phông đã nhúng) → đọc lại chữ vừa vẽ; khớp từng ký tự mới nhận
//!    (phông bị cắt bớt / bảng mã cũ thiếu chữ thì PDFium lặng lẽ thay bằng mã rác — phải tự kiểm, như Stirling).
//! 2. Không được → phông cùng họ có trong Windows (Times New Roman, Arial…, nhúng đủ bộ, CID → gõ được tiếng Việt).
//!
//! Danh sách sửa luôn được **áp lại từ file gốc** (xem trước = file tạm; hoàn tác = bỏ bước cuối rồi áp lại) → mỗi phông
//! chỉ nhúng một lần, file có chữ ký số chỉ thêm MỘT lần lưu nối tiếp. Dòng được tìm lại theo vị trí + nội dung cũ.
//! Lưu: file có chữ ký → lưu nối thêm (bản lúc ký vẫn nguyên → chữ ký kiểm đúng cho bản đó, báo đã sửa sau khi ký);
//! file thường → ghi lại toàn bộ rồi dọn đối tượng mồ côi (lopdf `prune_objects`) để nội dung cũ không còn trong file.

use pdfium_render::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::{c_int, c_ulong, c_void};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use unicode_normalization::UnicodeNormalization;

/// Các hàm PDFium đã nạp (một lần cho cả app). PDFium không an toàn đa luồng → mọi thao tác đi qua `GATE`.
static LIB: OnceLock<Result<Box<dyn PdfiumLibraryBindings>, String>> = OnceLock::new();
static GATE: Mutex<()> = Mutex::new(());

const FPDF_INCREMENTAL: u32 = 1;
const FPDF_FONT_TRUETYPE: c_int = 2;
const RENDER_INVISIBLE: i32 = 3;

/// Nơi tìm `pdfium.dll`: cạnh exe (bản cài + `tauri dev` chép tài nguyên vào `target/debug`), thư mục cha
/// (test: `target/debug/deps`), và khi dựng debug thì `src-tauri/pdfium/` (do script tải về).
fn lib_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            v.push(d.join("pdfium.dll"));
            if let Some(p) = d.parent() {
                v.push(p.join("pdfium.dll"));
            }
        }
    }
    #[cfg(debug_assertions)]
    v.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("pdfium").join("pdfium.dll"));
    v
}

fn lib() -> Result<&'static dyn PdfiumLibraryBindings, String> {
    LIB.get_or_init(|| {
        let path = lib_candidates()
            .into_iter()
            .find(|p| p.is_file())
            .ok_or("Thiếu thư viện PDFium (pdfium.dll) — hãy cài lại app")?;
        let b = Pdfium::bind_to_library(&path).map_err(|e| format!("Không nạp được PDFium: {e}"))?;
        unsafe { b.FPDF_InitLibrary() };
        Ok(b)
    })
    .as_ref()
    .map(|b| b.as_ref())
    .map_err(|e| e.clone())
}

/* ── Vỏ RAII cho tài liệu / trang / lớp chữ ── */

struct Doc {
    l: &'static dyn PdfiumLibraryBindings,
    h: FPDF_DOCUMENT,
    /// PDFium đọc thẳng từ vùng nhớ này suốt đời tài liệu.
    _bytes: Box<[u8]>,
}

impl Doc {
    fn open(l: &'static dyn PdfiumLibraryBindings, bytes: Vec<u8>) -> Result<Doc, String> {
        let bytes = bytes.into_boxed_slice();
        let h = unsafe { l.FPDF_LoadMemDocument64(&bytes, None) };
        if h.is_null() {
            let code = unsafe { l.FPDF_GetLastError() };
            return Err(match code {
                4 => "File PDF có mật khẩu — chưa sửa chữ được".into(),
                3 | 2 => "File không phải PDF hoặc đã hỏng".into(),
                _ => format!("PDFium không mở được file (mã {code})"),
            });
        }
        Ok(Doc { l, h, _bytes: bytes })
    }
    fn pages(&self) -> u32 {
        unsafe { self.l.FPDF_GetPageCount(self.h) }.max(0) as u32
    }
    fn page(&self, i: u32) -> Result<Page, String> {
        if i >= self.pages() {
            return Err(format!("Không có trang {}", i + 1));
        }
        let h = unsafe { self.l.FPDF_LoadPage(self.h, i as c_int) };
        if h.is_null() {
            return Err(format!("Không đọc được trang {}", i + 1));
        }
        Ok(Page { l: self.l, h })
    }
    fn signed(&self) -> bool {
        unsafe { self.l.FPDF_GetSignatureCount(self.h) > 0 }
    }
    fn save(&self, incremental: bool) -> Result<Vec<u8>, String> {
        #[repr(C)]
        struct Sink {
            fw: FPDF_FILEWRITE,
            buf: Vec<u8>,
        }
        unsafe extern "C" fn write_block(this: *mut FPDF_FILEWRITE, data: *const c_void, size: c_ulong) -> c_int {
            // `fw` là trường đầu của `Sink` (repr(C)) → con trỏ tới nó cũng là con trỏ tới cả Sink.
            let sink = unsafe { &mut *(this as *mut Sink) };
            if size > 0 {
                sink.buf.extend_from_slice(unsafe { std::slice::from_raw_parts(data as *const u8, size as usize) });
            }
            1
        }
        let mut sink = Sink { fw: FPDF_FILEWRITE { version: 1, WriteBlock: Some(write_block) }, buf: Vec::new() };
        let flags = if incremental { FPDF_INCREMENTAL } else { 0 };
        let ok = unsafe { self.l.FPDF_SaveAsCopy(self.h, &mut sink.fw, flags) };
        if !self.l.is_true(ok) {
            return Err("PDFium không ghi được file".into());
        }
        Ok(sink.buf)
    }
}

impl Drop for Doc {
    fn drop(&mut self) {
        unsafe { self.l.FPDF_CloseDocument(self.h) }
    }
}

struct Page {
    l: &'static dyn PdfiumLibraryBindings,
    h: FPDF_PAGE,
}

impl Drop for Page {
    fn drop(&mut self) {
        unsafe { self.l.FPDF_ClosePage(self.h) }
    }
}

/// Lớp chữ của trang — đọc theo danh sách đối tượng TRONG BỘ NHỚ (đối tượng vừa thêm/xoá đều thấy) → tạo lại sau mỗi lần sửa.
struct TextPage {
    l: &'static dyn PdfiumLibraryBindings,
    h: FPDF_TEXTPAGE,
}

impl TextPage {
    fn load(p: &Page) -> Result<TextPage, String> {
        let h = unsafe { p.l.FPDFText_LoadPage(p.h) };
        if h.is_null() {
            return Err("Không đọc được chữ của trang".into());
        }
        Ok(TextPage { l: p.l, h })
    }
    /// Chữ (Unicode) của một đối tượng chữ.
    fn text_of(&self, obj: FPDF_PAGEOBJECT) -> String {
        let n = unsafe { self.l.FPDFTextObj_GetText(obj, self.h, std::ptr::null_mut(), 0) } as usize;
        if n <= 2 {
            return String::new();
        }
        let mut buf = vec![0u16; n / 2];
        unsafe { self.l.FPDFTextObj_GetText(obj, self.h, buf.as_mut_ptr(), n as c_ulong) };
        while buf.last() == Some(&0) {
            buf.pop();
        }
        String::from_utf16_lossy(&buf)
    }
}

impl Drop for TextPage {
    fn drop(&mut self) {
        unsafe { self.l.FPDFText_ClosePage(self.h) }
    }
}

/* ── Đọc đối tượng chữ → dòng ── */

#[derive(Clone)]
struct Item {
    obj: FPDF_PAGEOBJECT,
    text: String,
    /// left, bottom, right, top
    b: [f32; 4],
    m: FS_MATRIX,
    /// Cỡ chữ trong trạng thái chữ (chưa nhân ma trận).
    unscaled: f32,
    /// Cỡ chữ thật trên trang (pt).
    size: f32,
    font: FPDF_FONT,
}

fn matrix(l: &dyn PdfiumLibraryBindings, obj: FPDF_PAGEOBJECT) -> Option<FS_MATRIX> {
    let mut m = FS_MATRIX { a: 0.0, b: 0.0, c: 0.0, d: 0.0, e: 0.0, f: 0.0 };
    l.is_true(unsafe { l.FPDFPageObj_GetMatrix(obj, &mut m) }).then_some(m)
}

fn bounds(l: &dyn PdfiumLibraryBindings, obj: FPDF_PAGEOBJECT) -> Option<[f32; 4]> {
    let (mut a, mut b, mut c, mut d) = (0f32, 0f32, 0f32, 0f32);
    l.is_true(unsafe { l.FPDFPageObj_GetBounds(obj, &mut a, &mut b, &mut c, &mut d) }).then_some([a, b, c, d])
}

/// Các đối tượng chữ nằm thẳng trên trang (bỏ chữ ẩn — lớp OCR, chữ xoay — bản đầu chưa sửa được).
fn items(p: &Page, tp: &TextPage) -> Vec<Item> {
    let l = p.l;
    let n = unsafe { l.FPDFPage_CountObjects(p.h) };
    let mut out = Vec::new();
    for i in 0..n.max(0) {
        let obj = unsafe { l.FPDFPage_GetObject(p.h, i) };
        if obj.is_null() || unsafe { l.FPDFPageObj_GetType(obj) } as u32 != FPDF_PAGEOBJ_TEXT {
            continue;
        }
        if unsafe { l.FPDFTextObj_GetTextRenderMode(obj) } as i32 == RENDER_INVISIBLE {
            continue;
        }
        let (Some(m), Some(b)) = (matrix(l, obj), bounds(l, obj)) else { continue };
        if m.b.abs() > 1e-3 || m.c.abs() > 1e-3 || m.a <= 0.0 || m.d <= 0.0 {
            continue;
        }
        let mut unscaled = 0f32;
        if !l.is_true(unsafe { l.FPDFTextObj_GetFontSize(obj, &mut unscaled) }) || unscaled <= 0.0 {
            continue;
        }
        let text = tp.text_of(obj);
        if text.is_empty() {
            continue;
        }
        let font = unsafe { l.FPDFTextObj_GetFont(obj) };
        out.push(Item { obj, text, b, m, unscaled, size: unscaled * m.d, font });
    }
    out
}

/// Gom đối tượng thành dòng: cùng đường chân chữ (lệch < 1/4 cỡ chữ), rồi cắt ở khoảng trống lớn (Tab, cột bảng).
fn group_lines(items: &[Item]) -> Vec<Vec<usize>> {
    let mut idx: Vec<usize> = (0..items.len()).collect();
    idx.sort_by(|&a, &b| items[b].m.f.total_cmp(&items[a].m.f).then(items[a].b[0].total_cmp(&items[b].b[0])));
    let mut rows: Vec<(f32, f32, Vec<usize>)> = Vec::new(); // (đường chân chữ, cỡ, đối tượng)
    for i in idx {
        let it = &items[i];
        match rows.last_mut() {
            Some((f, s, v)) if (it.m.f - *f).abs() <= 0.25 * s.max(it.size) => {
                v.push(i);
                *s = s.max(it.size);
            }
            _ => rows.push((it.m.f, it.size, vec![i])),
        }
    }
    let mut out = Vec::new();
    for (_, _, mut v) in rows {
        v.sort_by(|&a, &b| items[a].b[0].total_cmp(&items[b].b[0]));
        let mut cur: Vec<usize> = Vec::new();
        for i in v {
            if let Some(&last) = cur.last() {
                let gap = items[i].b[0] - items[last].b[2];
                let size = items[i].size.max(items[last].size);
                if gap > 1.2 * size || gap < -0.5 * size {
                    out.push(std::mem::take(&mut cur));
                }
            }
            cur.push(i);
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    out.retain(|v| v.iter().any(|&i| !items[i].text.trim().is_empty()));
    out
}

/// Chữ của dòng: nối các đối tượng, thêm dấu cách khi giữa hai đối tượng có khoảng trống mà chữ không có sẵn.
fn line_text(items: &[Item], line: &[usize]) -> String {
    let mut s = String::new();
    for (k, &i) in line.iter().enumerate() {
        let t = &items[i].text;
        if k > 0 {
            let prev = &items[line[k - 1]];
            let gap = items[i].b[0] - prev.b[2];
            if gap > 0.15 * items[i].size && !s.ends_with(char::is_whitespace) && !t.starts_with(char::is_whitespace) {
                s.push(' ');
            }
        }
        s.push_str(t);
    }
    norm(&s)
}

/// So sánh chữ: NFC, gộp khoảng trắng, bỏ khoảng trắng hai đầu.
fn norm(s: &str) -> String {
    let s: String = s.nfc().collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn union(items: &[Item], line: &[usize]) -> [f32; 4] {
    let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for &i in line {
        let b = items[i].b;
        r = [r[0].min(b[0]), r[1].min(b[1]), r[2].max(b[2]), r[3].max(b[3])];
    }
    r
}

/* ── Phông ── */

struct FontInfo {
    /// Tên phông (bỏ tiền tố cắt bớt "ABCDEF+").
    name: String,
    bold: bool,
    italic: bool,
    serif: bool,
}

fn font_info(l: &dyn PdfiumLibraryBindings, font: FPDF_FONT) -> FontInfo {
    let mut name = if font.is_null() { String::new() } else { raw_font_name(l, font) };
    if name.len() > 7 && name.as_bytes()[6] == b'+' && name[..6].bytes().all(|c| c.is_ascii_uppercase()) {
        name = name[7..].to_string();
    }
    let low = name.to_ascii_lowercase();
    let (weight, flags, mut angle) = if font.is_null() {
        (400, 0, 0)
    } else {
        let mut a: c_int = 0;
        unsafe { l.FPDFFont_GetItalicAngle(font, &mut a) };
        (unsafe { l.FPDFFont_GetWeight(font) }, unsafe { l.FPDFFont_GetFlags(font) }, a)
    };
    if angle.abs() > 45 {
        angle = 0;
    }
    FontInfo {
        bold: weight >= 600 || low.contains("bold") || low.contains("black") || low.contains("heavy"),
        italic: angle != 0 || low.contains("italic") || low.contains("oblique"),
        serif: (flags >= 0 && flags & 2 != 0) || ["times", "roman", "serif", "cambria", "georgia", "garamond", "book"].iter().any(|k| low.contains(k)) && !low.contains("sans"),
        name,
    }
}

/// Họ phông có sẵn trong Windows: (khoá nhận dạng trong tên, tên hiển thị, [thường, đậm, nghiêng, đậm nghiêng]).
const FAMILIES: &[(&str, &str, [&str; 4])] = &[
    ("timesnewroman", "Times New Roman", ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"]),
    ("times", "Times New Roman", ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"]),
    ("arial", "Arial", ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"]),
    ("helvetica", "Arial", ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"]),
    ("calibri", "Calibri", ["calibri.ttf", "calibrib.ttf", "calibrii.ttf", "calibriz.ttf"]),
    ("cambria", "Cambria", ["cambria.ttc", "cambriab.ttf", "cambriai.ttf", "cambriaz.ttf"]),
    ("tahoma", "Tahoma", ["tahoma.ttf", "tahomabd.ttf", "tahoma.ttf", "tahomabd.ttf"]),
    ("verdana", "Verdana", ["verdana.ttf", "verdanab.ttf", "verdanai.ttf", "verdanaz.ttf"]),
    ("segoeui", "Segoe UI", ["segoeui.ttf", "segoeuib.ttf", "segoeuii.ttf", "segoeuiz.ttf"]),
    ("couriernew", "Courier New", ["cour.ttf", "courbd.ttf", "couri.ttf", "courbi.ttf"]),
    ("courier", "Courier New", ["cour.ttf", "courbd.ttf", "couri.ttf", "courbi.ttf"]),
    ("georgia", "Georgia", ["georgia.ttf", "georgiab.ttf", "georgiai.ttf", "georgiaz.ttf"]),
];
const SERIF: usize = 0;
const SANS: usize = 2;

fn fonts_dir() -> PathBuf {
    std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows")).join("Fonts")
}

/// Phông trong máy thay cho phông gốc: cùng họ nếu có, không thì Times New Roman (chân) / Arial (không chân).
/// Trả (tên hiển thị, đường dẫn file, cùng họ với phông gốc?).
fn system_font(fi: &FontInfo) -> Option<(&'static str, PathBuf, bool)> {
    let key: String = fi.name.to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let style = (fi.bold as usize) | ((fi.italic as usize) << 1);
    let dir = fonts_dir();
    let pick = |i: usize| {
        let (_, show, files) = FAMILIES[i];
        // .ttc (bộ nhiều phông) PDFium không nạp được làm phông nhúng → bỏ qua kiểu đó.
        [files[style], files[style & 1], files[0]]
            .into_iter()
            .filter(|f| f.ends_with(".ttf"))
            .map(|f| dir.join(f))
            .find(|p| p.is_file())
            .map(|p| (show, p))
    };
    if let Some(i) = FAMILIES.iter().position(|(k, _, _)| key.contains(k)) {
        if let Some((show, p)) = pick(i) {
            return Some((show, p, true));
        }
    }
    let i = if fi.serif { SERIF } else { SANS };
    pick(i).or_else(|| pick(if i == SERIF { SANS } else { SERIF })).map(|(s, p)| (s, p, false))
}

/* ── Sửa một dòng ── */

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    /// Trang (0-based).
    pub page: u32,
    /// Khung dòng lúc bấm sửa [trái, dưới, phải, trên] (toạ độ PDF) — để tìm lại đúng dòng.
    pub rect: [f32; 4],
    /// Chữ cũ của dòng (như `pdf_text_lines` trả về).
    pub old: String,
    /// Chữ mới. Rỗng = xoá dòng.
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// Vẽ lại bằng đúng phông gốc của dòng.
    pub kept_font: bool,
    /// Phông đã dùng (tên hiển thị).
    pub font: String,
    /// Phông thay thế không cùng họ với phông gốc (chữ có thể trông khác).
    pub other_family: bool,
    /// Dòng mới dài hơn chỗ cũ — có thể đè lên chữ bên cạnh.
    pub wider: bool,
}

/* ── Bảng mã ngược của phông gốc (chữ → mã ký tự), đọc từ ToUnicode ──
 * `FPDFText_SetText` tự đổi Unicode → mã theo phông, nhưng với phông Word nhúng cắt bớt (Identity-H) nó KHÔNG tìm được
 * chữ tiếng Việt dù phông có (đọc lại ra "ÿ"). Như Stirling ("cmap / content-stream" resolver): tự đọc ToUnicode của phông
 * trong file, đảo ngược thành chữ → mã, rồi đặt mã thẳng bằng `FPDFText_SetCharcodes`. */

/// Tên phông (BaseFont, giữ cả tiền tố cắt bớt) → các bảng chữ → mã (một tên có thể ứng với nhiều phông trong file).
type CodeMaps = HashMap<String, Vec<HashMap<char, u32>>>;

fn hex_bytes(s: &str) -> Vec<u8> {
    let h: Vec<u8> = s.bytes().filter(|c| c.is_ascii_hexdigit()).collect();
    h.chunks(2).filter_map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect()
}

fn hex_code(s: &str) -> u32 {
    hex_bytes(s).iter().fold(0u32, |a, &b| (a << 8) | b as u32)
}

/// Chuỗi UTF-16BE (hex) → một ký tự sau NFC (vd "00EA0303" ê + dấu ngã → "ễ"); nhiều ký tự thì bỏ.
fn hex_char(s: &str) -> Option<char> {
    let b = hex_bytes(s);
    let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    let t: String = String::from_utf16(&u).ok()?.nfc().collect();
    let mut it = t.chars();
    let c = it.next()?;
    it.next().is_none().then_some(c)
}

/// Đọc CMap ToUnicode (bfchar / bfrange, kể cả dạng mảng) → chữ → mã. Mã nhỏ nhất thắng khi một chữ có nhiều mã.
fn parse_tounicode(cmap: &str) -> HashMap<char, u32> {
    let mut map = HashMap::new();
    let mut put = |c: char, code: u32| {
        map.entry(c).and_modify(|v: &mut u32| *v = (*v).min(code)).or_insert(code);
    };
    let toks: Vec<String> = {
        let mut v = Vec::new();
        let mut cur = String::new();
        let mut in_hex = false;
        for ch in cmap.chars() {
            match ch {
                '<' => {
                    in_hex = true;
                    cur.clear();
                }
                '>' if in_hex => {
                    in_hex = false;
                    v.push(format!("<{}", std::mem::take(&mut cur)));
                }
                '[' | ']' if !in_hex => v.push(ch.to_string()),
                c if in_hex => cur.push(c),
                c if c.is_whitespace() => {
                    if !cur.is_empty() {
                        v.push(std::mem::take(&mut cur));
                    }
                }
                c => cur.push(c),
            }
        }
        if !cur.is_empty() && !in_hex {
            v.push(cur);
        }
        v
    };
    // Token hex giữ dấu '<' ở đầu để phân biệt với chữ thường ("1 beginbfchar").
    let hex = |t: &str| t.strip_prefix('<').map(str::to_string);
    let mut i = 0;
    let mut mode = "";
    while i < toks.len() {
        let t = toks[i].as_str();
        match t {
            "beginbfchar" | "beginbfrange" => {
                mode = if t == "beginbfchar" { "char" } else { "range" };
                i += 1;
                continue;
            }
            "endbfchar" | "endbfrange" => {
                mode = "";
                i += 1;
                continue;
            }
            _ => {}
        }
        match mode {
            "char" => {
                if let (Some(src), Some(dst)) = (hex(t), toks.get(i + 1).and_then(|d| hex(d))) {
                    if let Some(c) = hex_char(&dst) {
                        put(c, hex_code(&src));
                    }
                    i += 2;
                    continue;
                }
            }
            "range" => {
                if let (Some(lo), Some(hi)) = (hex(t), toks.get(i + 1).and_then(|d| hex(d))) {
                    let (lo, hi) = (hex_code(&lo), hex_code(&hi));
                    if toks.get(i + 2).map(String::as_str) == Some("[") {
                        let mut k = i + 3;
                        let mut code = lo;
                        while k < toks.len() && toks[k] != "]" {
                            if let Some(c) = hex(&toks[k]).and_then(|d| hex_char(&d)) {
                                put(c, code);
                            }
                            code += 1;
                            k += 1;
                        }
                        i = k + 1;
                        continue;
                    }
                    if let Some(dst) = toks.get(i + 2).and_then(|d| hex(d)) {
                        // Đích tăng dần theo ký tự cuối (chỉ áp cho đích 1 đơn vị UTF-16).
                        let base = hex_bytes(&dst);
                        if base.len() == 2 && hi >= lo && hi - lo < 0x10000 {
                            let start = u16::from_be_bytes([base[0], base[1]]) as u32;
                            for (k, code) in (lo..=hi).enumerate() {
                                if let Some(c) = char::from_u32(start + k as u32) {
                                    put(c, code);
                                }
                            }
                        } else if let Some(c) = hex_char(&dst) {
                            put(c, lo);
                        }
                        i += 3;
                        continue;
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    map
}

/// Bảng chữ → mã của mọi phông có ToUnicode trong file (đọc bằng lopdf). Lỗi đọc → bảng rỗng (chỉ mất đường giữ phông gốc).
fn code_maps(bytes: &[u8]) -> CodeMaps {
    let mut out: CodeMaps = HashMap::new();
    let Ok(d) = lopdf::Document::load_mem(bytes) else { return out };
    for obj in d.objects.values() {
        let Ok(dict) = obj.as_dict() else { continue };
        if dict.get(b"Type").and_then(|t| t.as_name()).ok() != Some(b"Font".as_slice()) {
            continue;
        }
        let Some(name) = dict.get(b"BaseFont").and_then(|n| n.as_name()).ok().map(|n| String::from_utf8_lossy(n).into_owned()) else { continue };
        let Ok(tu) = dict.get(b"ToUnicode").and_then(|r| r.as_reference()) else { continue };
        let Some(content) = d.get_object(tu).ok().and_then(|o| o.as_stream().ok()).and_then(|s| s.decompressed_content().ok().or_else(|| Some(s.content.clone()))) else { continue };
        let map = parse_tounicode(&String::from_utf8_lossy(&content));
        if !map.is_empty() {
            out.entry(name).or_default().push(map);
        }
    }
    out
}

fn raw_font_name(l: &dyn PdfiumLibraryBindings, font: FPDF_FONT) -> String {
    let n = unsafe { l.FPDFFont_GetBaseFontName(font, std::ptr::null_mut(), 0) };
    if n <= 1 {
        return String::new();
    }
    let mut buf = vec![0u8; n];
    unsafe { l.FPDFFont_GetBaseFontName(font, buf.as_mut_ptr() as *mut _, n) };
    while buf.last() == Some(&0) {
        buf.pop();
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// Đuôi thêm vào tên PostScript của phông Windows trước khi nhúng.
const RENAME_SUFFIX: &str = "-VP";

/// Đổi tên PostScript (name ID 6) của phông TrueType thành `<tên cũ><suffix>`: dựng bảng `name` mới đặt ở cuối file rồi
/// trỏ mục lục bảng tới đó (bảng cũ để nguyên, không ai đọc).
///
/// Vì sao: khi ghi lại nội dung trang, PDFium gom phông theo (tên phông, loại) — phông Windows "TimesNewRomanPSMT" trùng
/// tên phông Word đã nhúng (bản cắt bớt) → chữ mới bị trỏ sang phông cắt bớt: thiếu nét (ữ, ặ…) và chép chữ ra sai.
fn rename_ttf(data: &[u8], suffix: &str) -> Option<Vec<u8>> {
    let be16 = |o: usize| data.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let be32 = |o: usize| data.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let ver = be32(0)?;
    if ver != 0x0001_0000 && ver != 0x7472_7565 {
        return None; // .ttc / OpenType CFF: không đổi
    }
    let n = be16(4)? as usize;
    let rec = (0..n).map(|i| 12 + 16 * i).find(|&r| data.get(r..r + 4) == Some(b"name"))?;
    let (off, len) = (be32(rec + 8)? as usize, be32(rec + 12)? as usize);
    let tbl = data.get(off..off + len)?;
    let t16 = |o: usize| tbl.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let count = t16(2)? as usize;
    let storage = t16(4)? as usize;
    // Tên PostScript cũ (ưu tiên bản Windows UTF-16BE, rồi bản Mac).
    let mut ps: Option<String> = None;
    let mut recs = Vec::new();
    for i in 0..count {
        let r = 6 + 12 * i;
        let (plat, enc, lang, id, slen, soff) = (t16(r)?, t16(r + 2)?, t16(r + 4)?, t16(r + 6)?, t16(r + 8)? as usize, t16(r + 10)? as usize);
        let s = tbl.get(storage + soff..storage + soff + slen)?.to_vec();
        if id == 6 {
            let name = if plat == 1 {
                String::from_utf8_lossy(&s).into_owned()
            } else {
                String::from_utf16_lossy(&s.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>())
            };
            if ps.is_none() || plat == 3 {
                ps = Some(name);
            }
        }
        recs.push((plat, enc, lang, id, s));
    }
    let new_ps = format!("{}{suffix}", ps?);
    let mut strings = Vec::new();
    let mut table = Vec::new();
    table.extend_from_slice(&0u16.to_be_bytes());
    table.extend_from_slice(&(recs.len() as u16).to_be_bytes());
    table.extend_from_slice(&((6 + 12 * recs.len()) as u16).to_be_bytes());
    for (plat, enc, lang, id, s) in &recs {
        let s: Vec<u8> = if *id != 6 {
            s.clone()
        } else if *plat == 1 {
            new_ps.as_bytes().to_vec()
        } else {
            new_ps.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()
        };
        for v in [*plat, *enc, *lang, *id, s.len() as u16, strings.len() as u16] {
            table.extend_from_slice(&v.to_be_bytes());
        }
        strings.extend_from_slice(&s);
    }
    table.extend_from_slice(&strings);
    let mut out = data.to_vec();
    while out.len() % 4 != 0 {
        out.push(0);
    }
    let new_off = out.len();
    let sum = table.chunks(4).fold(0u32, |acc, c| {
        let mut w = [0u8; 4];
        w[..c.len()].copy_from_slice(c);
        acc.wrapping_add(u32::from_be_bytes(w))
    });
    out.extend_from_slice(&table);
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out[rec + 4..rec + 8].copy_from_slice(&sum.to_be_bytes());
    out[rec + 8..rec + 12].copy_from_slice(&(new_off as u32).to_be_bytes());
    out[rec + 12..rec + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
    Some(out)
}

/// Phông Windows đã nạp vào tài liệu (mỗi file một lần). Phải `FPDFFont_Close` khi xong.
struct Fonts<'a> {
    doc: &'a Doc,
    loaded: HashMap<PathBuf, FPDF_FONT>,
}

impl<'a> Fonts<'a> {
    fn get(&mut self, path: &Path) -> Result<FPDF_FONT, String> {
        if let Some(&f) = self.loaded.get(path) {
            return Ok(f);
        }
        let data = std::fs::read(path).map_err(|e| format!("Không đọc được phông {}: {e}", path.display()))?;
        let data = rename_ttf(&data, RENAME_SUFFIX).ok_or_else(|| format!("Phông {} không dùng được (không phải TrueType)", path.display()))?;
        let f =unsafe { self.doc.l.FPDFText_LoadFont(self.doc.h, data.as_ptr(), data.len() as u32, FPDF_FONT_TRUETYPE, 1) };
        if f.is_null() {
            return Err(format!("PDFium không nạp được phông {}", path.display()));
        }
        self.loaded.insert(path.to_path_buf(), f);
        Ok(f)
    }
}

impl Drop for Fonts<'_> {
    fn drop(&mut self) {
        for &f in self.loaded.values() {
            unsafe { self.doc.l.FPDFFont_Close(f) }
        }
    }
}

/// Mẫu vẽ dòng mới: cỡ / màu / phông của đối tượng nhiều chữ nhất (không phải dấu đầu dòng "o", "-"), vị trí bắt đầu
/// của đối tượng đầu dòng.
struct Template<'a> {
    style: &'a Item,
    m: FS_MATRIX,
}

fn template<'a>(items: &'a [Item], line: &[usize]) -> Template<'a> {
    let count = |it: &Item| it.text.chars().filter(|c| !c.is_whitespace()).count();
    let first = line.iter().map(|&i| &items[i]).find(|it| count(it) > 0).unwrap_or(&items[line[0]]);
    let style = line.iter().map(|&i| &items[i]).max_by_key(|it| count(it)).unwrap_or(first);
    let mut m = style.m;
    m.e = first.m.e;
    Template { style, m }
}

/// Vẽ `text` bằng phông `font` (phông Windows đã đổi tên) thành đối tượng MỚI theo mẫu `t` → đọc lại; khớp thì giữ,
/// không thì gỡ bỏ. Trả đối tượng mới.
fn draw(doc: &Doc, page: &Page, font: FPDF_FONT, t: &Template, text: &str) -> Result<Option<FPDF_PAGEOBJECT>, String> {
    let l = doc.l;
    let first = t.style;
    let obj = unsafe { l.FPDFPageObj_CreateTextObj(doc.h, font, first.unscaled) };
    if obj.is_null() {
        return Ok(None);
    }
    if !l.is_true(unsafe { l.FPDFText_SetText_str(obj, text) }) {
        unsafe { l.FPDFPageObj_Destroy(obj) };
        return Ok(None);
    }
    unsafe {
        l.FPDFPageObj_SetMatrix(obj, &t.m);
        let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 255u32);
        if l.is_true(l.FPDFPageObj_GetFillColor(first.obj, &mut r, &mut g, &mut b, &mut a)) {
            l.FPDFPageObj_SetFillColor(obj, r, g, b, a);
        }
        l.FPDFPage_InsertObject(page.h, obj);
    }
    if drew(doc, page, obj, text, first.size)? {
        return Ok(Some(obj));
    }
    unsafe {
        l.FPDFPage_RemoveObject(page.h, obj);
        l.FPDFPageObj_Destroy(obj);
    }
    Ok(None)
}

/// Đối tượng `obj` đã vẽ đúng `text` chưa: đọc lại chữ (phông thiếu chữ → PDFium thay bằng mã rác → chữ đọc ra khác)
/// và bề rộng (mã rác thường không có nét → rộng gần bằng 0).
fn drew(doc: &Doc, page: &Page, obj: FPDF_PAGEOBJECT, text: &str, size: f32) -> Result<bool, String> {
    let tp = TextPage::load(page)?;
    let back = norm(&tp.text_of(obj));
    drop(tp);
    let visible = text.chars().filter(|c| !c.is_whitespace()).count() as f32;
    let width = bounds(doc.l, obj).map(|b| b[2] - b[0]).unwrap_or(0.0);
    let ok = back == norm(text) && width >= visible * size * 0.15;
    #[cfg(test)]
    if !ok {
        eprintln!("drew: không khớp — đọc lại “{back}” (rộng {width:.1}) ≠ “{}”", norm(text));
    }
    Ok(ok)
}

/// Giữ phông gốc: dùng lại MỘT đối tượng chữ có sẵn của dòng (đặt chữ mới vào, dời về đầu dòng).
///
/// Không tạo đối tượng mới với phông gốc: Word nhúng mỗi phông hai lần CÙNG TÊN (bản TrueType WinAnsi cho chữ Latin +
/// bản Type0 Identity-H cho tiếng Việt); khi ghi lại trang, PDFium tìm phông cho đối tượng MỚI theo tên → trỏ nhầm sang
/// bản WinAnsi → chữ hỏng. Đối tượng có sẵn giữ nguyên tên tài nguyên phông của nó.
///
/// Mã ký tự lấy từ ToUnicode (bảng tra theo TÊN phông — hai bản cùng tên nên có thể áp nhầm sang bản WinAnsi; đọc lại sẽ
/// phát hiện và thử đối tượng kế). Cuối cùng thử để PDFium tự mã hoá (đủ cho chữ Latin trong phông WinAnsi).
/// Trả đối tượng đã dùng, hoặc None. Đối tượng thử hỏng thuộc dòng nên bị xoá cùng dòng.
fn reuse_original(doc: &Doc, page: &Page, items: &[Item], line: &[usize], t: &Template, text: &str, maps: &CodeMaps) -> Result<Option<FPDF_PAGEOBJECT>, String> {
    let l = doc.l;
    let text: String = text.nfc().collect();
    // Ứng viên mỗi phông một đối tượng; ưu tiên đối tượng đang chứa chữ ngoài ASCII (thường là bản Type0 có đủ tiếng Việt),
    // rồi đối tượng nhiều chữ.
    let mut cands: Vec<&Item> = Vec::new();
    for it in line.iter().map(|&i| &items[i]) {
        if !it.font.is_null() && !cands.iter().any(|c| c.font == it.font) {
            cands.push(it);
        }
    }
    cands.sort_by_key(|it| (!it.text.chars().any(|c| !c.is_ascii()), std::cmp::Reverse(it.text.chars().count())));
    let place = |it: &Item| {
        let mut m = it.m;
        m.e = t.m.e;
        m.f = t.m.f;
        unsafe { l.FPDFPageObj_SetMatrix(it.obj, &m) };
    };
    for it in &cands {
        let maps_for = maps.get(&raw_font_name(l, it.font)).into_iter().flatten();
        for codes in maps_for.filter_map(|map| text.chars().map(|c| map.get(&c).copied()).collect::<Option<Vec<u32>>>()) {
            if l.is_true(unsafe { l.FPDFText_SetCharcodes(it.obj, codes.as_ptr(), codes.len()) }) {
                place(it);
                if drew(doc, page, it.obj, &text, it.size)? {
                    return Ok(Some(it.obj));
                }
            }
        }
    }
    for it in &cands {
        if l.is_true(unsafe { l.FPDFText_SetText_str(it.obj, &text) }) {
            place(it);
            if drew(doc, page, it.obj, &text, it.size)? {
                return Ok(Some(it.obj));
            }
        }
    }
    Ok(None)
}

fn edit_line(doc: &Doc, page: &Page, items: &[Item], line: &[usize], text: &str, fonts: &mut Fonts, maps: &CodeMaps) -> Result<Outcome, String> {
    let l = doc.l;
    let old_box = union(items, line);
    let t = template(items, line);
    let first = t.style;
    let fi = font_info(l, first.font);
    let text = text.trim();
    let mut out = Outcome { kept_font: true, font: fi.name.clone(), other_family: false, wider: false };
    let mut new_obj = None;
    if !text.is_empty() {
        new_obj = reuse_original(doc, page, items, line, &t, text, maps)?;
        if new_obj.is_none() {
            let (show, path, same) = system_font(&fi).ok_or("Không tìm thấy phông phù hợp trong máy để vẽ chữ mới")?;
            let f = fonts.get(&path)?;
            new_obj = draw(doc, page, f, &t, text)?;
            if new_obj.is_none() {
                return Err(format!("Phông {show} trong máy không có đủ chữ cho “{text}”"));
            }
            out = Outcome { kept_font: false, font: show.to_string(), other_family: !same, wider: false };
        }
    }
    // Xoá THẬT các đối tượng chữ cũ của dòng (không che trắng) — trừ đối tượng đã dùng lại cho chữ mới.
    for &i in line {
        if Some(items[i].obj) == new_obj {
            continue;
        }
        unsafe {
            if l.is_true(l.FPDFPage_RemoveObject(page.h, items[i].obj)) {
                l.FPDFPageObj_Destroy(items[i].obj);
            }
        }
    }
    if let Some(obj) = new_obj {
        // Dòng cũ căn giữa vùng chữ của trang (quốc hiệu, tiêu đề; vùng chữ = từ chữ trái nhất tới chữ phải nhất) →
        // dòng mới cũng căn giữa quanh cùng tâm.
        let (left, right) = items.iter().fold((f32::MAX, f32::MIN), |(a, b), it| (a.min(it.b[0]), b.max(it.b[2])));
        let (block_c, block_w) = ((left + right) / 2.0, right - left);
        let old_c = (old_box[0] + old_box[2]) / 2.0;
        if let (Some(b), Some(mut m)) = (bounds(l, obj), matrix(l, obj)) {
            if block_w > 0.0 && (old_c - block_c).abs() < 3.0 && old_box[0] > left + 0.1 * block_w {
                m.e += old_c - (b[0] + b[2]) / 2.0;
                unsafe { l.FPDFPageObj_SetMatrix(obj, &m) };
            }
        }
        // Đè chữ khác: dòng mới chồng lên đối tượng chữ khác (ngoài dòng) hoặc tràn quá lề phải của vùng chữ.
        if let Some(b) = bounds(l, obj) {
            let pad = 0.1 * first.size;
            let overlaps = items.iter().enumerate().any(|(i, it)| {
                !line.contains(&i) && !it.text.trim().is_empty() && it.b[0] < b[2] - pad && it.b[2] > b[0] + pad && it.b[1] < b[3] - pad && it.b[3] > b[1] + pad
            });
            out.wider = overlaps || b[2] > right + first.size || b[0] < left - first.size;
        }
    }
    Ok(out)
}

/// Dòng khớp lệnh sửa: cùng chữ cũ, khung gần nhất (lệch < nửa cỡ chữ mỗi cạnh trái/dưới).
fn find_line(items: &[Item], lines: &[Vec<usize>], e: &Edit) -> Option<usize> {
    let want = norm(&e.old);
    lines
        .iter()
        .enumerate()
        .filter(|(_, ln)| line_text(items, ln) == want)
        .map(|(k, ln)| {
            let r = union(items, ln);
            let d = (r[0] - e.rect[0]).abs() + (r[1] - e.rect[1]).abs() + (r[2] - e.rect[2]).abs() + (r[3] - e.rect[3]).abs();
            (k, d, items[ln[0]].size)
        })
        .filter(|&(_, d, size)| d < 2.0 * size.max(4.0))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _, _)| k)
}

/// Áp `edits` (theo thứ tự) lên `bytes` → byte file mới + kết quả từng dòng + file có chữ ký?
fn apply(bytes: Vec<u8>, edits: &[Edit]) -> Result<(Vec<u8>, Vec<Outcome>, bool), String> {
    let (out, outs, signed) = apply_raw(bytes, edits)?;
    let out = if signed { out } else { prune(out)? };
    Ok((out, outs, signed))
}

/// Như `apply` nhưng trả nguyên byte PDFium ghi (chưa dọn).
fn apply_raw(bytes: Vec<u8>, edits: &[Edit]) -> Result<(Vec<u8>, Vec<Outcome>, bool), String> {
    let l = lib()?;
    let maps = code_maps(&bytes);
    let doc = Doc::open(l, bytes)?;
    let signed = doc.signed();
    let mut outs = Vec::new();
    let mut pages: HashMap<u32, Page> = HashMap::new();
    {
        let mut fonts = Fonts { doc: &doc, loaded: HashMap::new() };
        for e in edits {
            if !pages.contains_key(&e.page) {
                pages.insert(e.page, doc.page(e.page)?);
            }
            let page = &pages[&e.page];
            let tp = TextPage::load(page)?;
            let its = items(page, &tp);
            drop(tp);
            let lines = group_lines(&its);
            let k = find_line(&its, &lines, e).ok_or_else(|| format!("Không tìm thấy dòng “{}” ở trang {} — hãy mở lại chế độ sửa", e.old, e.page + 1))?;
            outs.push(edit_line(&doc, page, &its, &lines[k], &e.text, &mut fonts, &maps)?);
        }
        for p in pages.values() {
            if !l.is_true(unsafe { l.FPDFPage_GenerateContent(p.h) }) {
                return Err("PDFium không ghi lại được nội dung trang".into());
            }
        }
    }
    drop(pages);
    let out = doc.save(signed)?;
    Ok((out, outs, signed))
}

/// Ghi lại toàn bộ (file không có chữ ký): PDFium giữ cả luồng nội dung cũ đã bỏ (mồ côi) → chữ cũ vẫn nằm trong
/// file. Dọn đối tượng mồ côi bằng lopdf rồi ghi lại.
fn prune(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let mut d = lopdf::Document::load_mem(&bytes).map_err(|e| format!("Không dọn được file sau khi sửa: {e}"))?;
    d.prune_objects();
    let mut out = Vec::new();
    d.save_to(&mut out).map_err(|e| format!("Không ghi được file sau khi sửa: {e}"))?;
    Ok(out)
}

/* ── Lệnh cho giao diện ── */

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub text: String,
    /// [trái, dưới, phải, trên] toạ độ PDF.
    pub rect: [f32; 4],
    /// Cỡ chữ thật (pt).
    pub size: f32,
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    pub serif: bool,
}

fn read_lines(bytes: Vec<u8>, page: u32) -> Result<Vec<Line>, String> {
    let l = lib()?;
    let doc = Doc::open(l, bytes)?;
    let p = doc.page(page)?;
    let tp = TextPage::load(&p)?;
    let its = items(&p, &tp);
    drop(tp);
    let lines = group_lines(&its);
    Ok(lines
        .iter()
        .map(|ln| {
            let first = ln.iter().map(|&i| &its[i]).find(|it| !it.text.trim().is_empty()).unwrap_or(&its[ln[0]]);
            let fi = font_info(l, first.font);
            Line { text: line_text(&its, ln), rect: union(&its, ln), size: first.size, font: fi.name, bold: fi.bold, italic: fi.italic, serif: fi.serif }
        })
        .collect())
}

/// Các dòng chữ sửa được của một trang (0-based) — cho lớp phủ "Sửa chữ".
#[tauri::command]
pub async fn pdf_text_lines(path: String, page: u32) -> Result<Vec<Line>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path).map_err(|e| format!("Không đọc được file: {e}"))?;
        let _g = GATE.lock().unwrap_or_else(|e| e.into_inner());
        read_lines(bytes, page)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    /// File kết quả (file tạm khi xem trước, hoặc nơi người dùng chọn khi lưu).
    pub path: String,
    pub edits: Vec<Outcome>,
    /// File có chữ ký số → đã lưu nối thêm (bản lúc ký vẫn còn nguyên bên trong).
    pub signed: bool,
}

fn same_path(a: &str, b: &str) -> bool {
    let canon = |p: &str| std::fs::canonicalize(p).map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_else(|_| p.to_lowercase());
    canon(a) == canon(b)
}

/// Áp các dòng đã sửa lên file `source` (luôn từ file gốc). `out` = nơi lưu (người dùng chọn); không có → file tạm để
/// xem trước. `prev` = file tạm xem trước lần trước (xoá đi). Không bao giờ ghi đè `source`.
#[tauri::command]
pub async fn pdf_text_apply(source: String, edits: Vec<Edit>, out: Option<String>, prev: Option<String>) -> Result<Applied, String> {
    if edits.is_empty() {
        return Err("Chưa sửa dòng nào".into());
    }
    if out.as_deref().is_some_and(|o| same_path(o, &source)) {
        return Err("Không ghi đè file gốc — hãy chọn tên khác".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&source).map_err(|e| format!("Không đọc được file: {e}"))?;
        let (data, outcomes, signed) = {
            let _g = GATE.lock().unwrap_or_else(|e| e.into_inner());
            apply(bytes, &edits)?
        };
        let tmp_dir = crate::pdfedit::temp_dir()?;
        let dest = match &out {
            Some(o) => PathBuf::from(o),
            None => tmp_dir.join(format!("edit-{}.pdf", crate::pdfedit::stamp())),
        };
        // Ghi ra file tạm cạnh đích rồi đổi tên: lỗi giữa chừng không để lại file hỏng.
        let part = dest.with_extension(format!("vp-{}.pdf", crate::pdfedit::stamp()));
        std::fs::write(&part, &data).map_err(|e| format!("Không ghi được file: {e}"))?;
        if let Err(e) = std::fs::rename(&part, &dest) {
            let _ = std::fs::remove_file(&part);
            return Err(format!("Không ghi được file: {e}"));
        }
        if let Some(p) = prev {
            let pp = PathBuf::from(&p);
            let ours = pp.parent().is_some_and(|d| same_path(&d.to_string_lossy(), &tmp_dir.to_string_lossy()))
                && pp.file_name().is_some_and(|n| n.to_string_lossy().starts_with("edit-"));
            if ours && pp != dest {
                let _ = std::fs::remove_file(pp);
            }
        }
        Ok(Applied { path: dest.to_string_lossy().into_owned(), edits: outcomes, signed })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ToUnicode kiểu Word: bfchar, bfrange tăng dần, bfrange dạng mảng, đích hai ký tự (ê + dấu ngã → ễ).
    #[test]
    fn tounicode_reverse() {
        let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
            1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
            2 beginbfchar\n<0003> <0020>\n<00FF> <0111>\nendbfchar\n\
            3 beginbfrange\n<0044> <0046> <0061>\n<0069> <006B> [<00E1> <00E0> <00E2>]\n<04C9> <04C9> [<00EA0303>]\nendbfrange\nendcmap";
        let m = parse_tounicode(cmap);
        assert_eq!(m.get(&' '), Some(&0x03));
        assert_eq!(m.get(&'đ'), Some(&0xFF));
        assert_eq!((m.get(&'a'), m.get(&'b'), m.get(&'c')), (Some(&0x44), Some(&0x45), Some(&0x46)));
        assert_eq!((m.get(&'á'), m.get(&'à'), m.get(&'â')), (Some(&0x69), Some(&0x6A), Some(&0x6B)));
        assert_eq!(m.get(&'ễ'), Some(&0x04C9));
        assert_eq!(m.len(), 9);
    }

    /// Đổi tên PostScript trong bảng `name` của phông TrueType thật trong máy.
    #[test]
    fn renames_ttf() {
        let p = fonts_dir().join("times.ttf");
        let Ok(data) = std::fs::read(&p) else { return };
        let out = rename_ttf(&data, "-VP").unwrap();
        let s = String::from_utf8_lossy(&out);
        // Tên mới (bản Mac, ASCII) có trong file; bảng mới nằm cuối file.
        assert!(s.contains("TimesNewRomanPSMT-VP"));
        assert!(out.len() > data.len());
    }

    /// Thử trên PDF thật: `VP_PDF=file.pdf [VP_OUT=thư-mục] cargo test pdftext_real -- --ignored --nocapture`.
    /// In các dòng trang 1, sửa vài dòng (giữ phông / phải thay phông), lưu ra VP_OUT, đọc lại kiểm chữ mới có, chữ cũ mất
    /// (kể cả trong luồng nội dung mồ côi).
    #[test]
    #[ignore]
    fn pdftext_real() {
        let src = std::env::var("VP_PDF").expect("VP_PDF");
        let out_dir = PathBuf::from(std::env::var("VP_OUT").unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned()));
        let bytes = std::fs::read(&src).unwrap();
        if let Err(e) = lopdf::Document::load_mem(&bytes) {
            println!("lopdf: {e}");
        }
        let maps = code_maps(&bytes);
        println!("bảng mã: {:?}", maps.iter().map(|(k, v)| (k, v.iter().map(|m| m.len()).collect::<Vec<_>>())).collect::<Vec<_>>());
        let lines = read_lines(bytes.clone(), 0).unwrap();
        for (i, ln) in lines.iter().enumerate() {
            println!("{i:3} {:>5.1}pt {:<28} [{:.0},{:.0},{:.0},{:.0}] {}", ln.size, ln.font, ln.rect[0], ln.rect[1], ln.rect[2], ln.rect[3], ln.text);
        }
        let pick = |pred: &dyn Fn(&Line) -> bool| lines.iter().find(|l| pred(l)).expect("không có dòng phù hợp");
        // 1) Dòng thường: bỏ từ cuối — chỉ dùng chữ đã có trong dòng (phông gốc phải dùng được).
        let a = lines.iter().find(|l| l.text.starts_with("Hai bên")).unwrap_or_else(|| pick(&|l| l.text.split(' ').count() > 4 && !l.bold));
        let a_new = a.text.rsplit_once(' ').unwrap().0.to_string();
        // 2) Dòng khác, chữ mới hoàn toàn (tiếng Việt có dấu hiếm: ỡ, ặ, ữ) — thường phải thay phông.
        let b = pick(&|l| l.text.chars().count() > 10 && l.text != a.text);
        let edits = vec![
            Edit { page: 0, rect: a.rect, old: a.text.clone(), text: a_new },
            Edit { page: 0, rect: b.rect, old: b.text.clone(), text: "Chữ mới: ỡ ặ ữ Ỹ — thử sửa".into() },
        ];
        let (raw, _, _) = apply_raw(bytes.clone(), &edits).unwrap();
        std::fs::write(out_dir.join("pdftext-raw.pdf"), &raw).unwrap();
        let (data, outs, signed) = apply(bytes, &edits).unwrap();
        println!("signed={signed} outcomes={outs:#?}");
        let out = out_dir.join("pdftext-out.pdf");
        std::fs::write(&out, &data).unwrap();
        println!("→ {}", out.display());
        let after = read_lines(data.clone(), 0).unwrap();
        for ln in after.iter().filter(|l| !lines.iter().any(|o| o.text == l.text)) {
            println!("mới: {:>5.1}pt {:<24} [{:.0},{:.0},{:.0},{:.0}] {}", ln.size, ln.font, ln.rect[0], ln.rect[1], ln.rect[2], ln.rect[3], ln.text);
        }
        for e in &edits {
            assert!(after.iter().any(|l| l.text == norm(&e.text)), "thiếu dòng mới: {}", e.text);
            assert!(!after.iter().any(|l| l.text == norm(&e.old)), "dòng cũ vẫn còn: {}", e.old);
        }
        // Không còn luồng nội dung cũ nào (mồ côi) chứa đúng byte luồng nội dung trang 1 ban đầu.
        let orig = lopdf::Document::load_mem(&std::fs::read(&src).unwrap()).unwrap();
        let newd = lopdf::Document::load_mem(&data).unwrap();
        let page_streams = |d: &lopdf::Document| -> Vec<Vec<u8>> {
            let (_, &pid) = d.get_pages().iter().next().unwrap();
            d.get_page_contents(pid).into_iter().filter_map(|id| d.get_object(id).ok()?.as_stream().ok()?.decompressed_content().ok()).collect()
        };
        let old_streams = page_streams(&orig);
        let all_new: Vec<Vec<u8>> = newd.objects.values().filter_map(|o| o.as_stream().ok()?.decompressed_content().ok()).collect();
        for s in &old_streams {
            assert!(!all_new.iter().any(|n| n == s), "luồng nội dung cũ của trang 1 vẫn còn trong file");
        }
        println!("ok: {} dòng sau sửa, {} đối tượng", after.len(), newd.objects.len());
    }
}
