//! Đọc bảng khối lượng từ Excel (.xlsx) hoặc bảng dán từ clipboard (cột cách nhau bằng Tab):
//! tìm dòng tiêu đề theo tên cột, lấy các dòng hàng hoá tới dòng "Tổng / Cộng", đọc % thuế VAT nếu có.
//!
//! Tự đọc .xlsx bằng zip + XML (sharedStrings, sheet, kiểu ô `s` / `str` / `inlineStr` / số) — không cần thư viện Excel.

use super::xml::{self, El, Node};
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read};

/// Một dòng hàng hoá / công việc.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub name: String,
    pub code: String,
    pub maker: String,
    pub origin: String,
    pub unit: String,
    pub qty: f64,
    pub price: f64,
}

/// Kết quả đọc bảng.
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    pub items: Vec<Item>,
    /// % thuế VAT ghi trong bảng (dòng "Thuế VAT 8%").
    pub vat: Option<f64>,
    /// Số ở dòng "Tổng cộng" (chưa thuế) trong bảng — để đối chiếu.
    pub total: Option<f64>,
    /// Tên trang tính đã lấy.
    pub sheet: String,
}

#[derive(Clone, Debug, Default)]
struct Cell {
    text: String,
    /// Ô kiểu số (giữ nguyên giá trị gốc, vd. 2069999.9999999998).
    num: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Col {
    Tt,
    Name,
    Code,
    Maker,
    Origin,
    Unit,
    Qty,
    Price,
    Amount,
}

fn norm(s: &str) -> String {
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn col_of(h: &str) -> Option<Col> {
    let h = norm(h);
    let h = h.trim_matches(|c: char| c == '.' || c == ':' || c == '*');
    if h.is_empty() {
        return None;
    }
    let has = |k: &str| h.contains(k);
    Some(if has("thành tiền") || h == "tổng tiền" || has("giá trị (") {
        Col::Amount
    } else if has("đơn giá") {
        Col::Price
    } else if has("đvt") || h.starts_with("đơn vị") || h == "đv" {
        Col::Unit
    } else if matches!(h, "kl" | "sl" | "sl/kl" | "kl/sl" | "qty") || has("số lượng") || has("khối lượng") {
        Col::Qty
    } else if has("xuất xứ") || has("nước sản xuất") || has("nguồn gốc") {
        Col::Origin
    } else if has("hãng") || has("nhà sản xuất") || has("thương hiệu") {
        Col::Maker
    } else if has("mã hiệu") || has("ký hiệu") || has("model") || has("mã hàng") || has("mã sản phẩm") || has("mã sp") {
        Col::Code
    } else if matches!(h, "tt" | "stt" | "số tt" | "no" | "#") {
        Col::Tt
    } else if has("nội dung") || has("tên") || has("danh mục") || has("hạng mục") || has("mô tả") || has("diễn giải")
        || has("chủng loại")
    {
        Col::Name
    } else {
        return None;
    })
}

/// Đọc số viết kiểu Việt ("1.882.000", "2,5") hoặc kiểu Anh ("1,882,000", "2.5").
pub fn parse_num(s: &str) -> Option<f64> {
    let low = s.to_lowercase();
    let t: String = low
        .trim()
        .trim_end_matches("vnđ")
        .trim_end_matches("vnd")
        .trim_end_matches('đ')
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')) {
        return None;
    }
    if !t.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let dots = t.matches('.').count();
    let commas = t.matches(',').count();
    // nhóm nghìn: mọi phần sau dấu tách đều đúng 3 chữ số
    let grouped = |sep: char| t.split(sep).skip(1).all(|g| g.len() == 3);
    let clean = if dots > 0 && commas > 0 {
        let (thou, dec) = if t.rfind('.') > t.rfind(',') { (',', '.') } else { ('.', ',') };
        t.replace(thou, "").replace(dec, ".")
    } else if dots > 0 {
        if dots > 1 || grouped('.') { t.replace('.', "") } else { t }
    } else if commas > 0 {
        if commas > 1 || grouped(',') { t.replace(',', "") } else { t.replace(',', ".") }
    } else {
        t
    };
    clean.parse::<f64>().ok()
}

fn round_to(x: f64, places: i32) -> f64 {
    let m = 10f64.powi(places);
    let r = (x * m).round() / m;
    if r == 0.0 { 0.0 } else { r }
}

impl Cell {
    fn value(&self) -> Option<f64> {
        self.num.or_else(|| parse_num(&self.text))
    }
}

/// % trong chữ, vd. "Thuế VAT 8%" → 8.
fn percent_in(s: &str) -> Option<f64> {
    let i = s.find('%')?;
    let head = &s[..i];
    let start = head
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == ' ')
        .last()
        .map(|(j, _)| j)?;
    parse_num(head[start..].trim())
}

/// Tìm dòng tiêu đề + lấy hàng hoá trong lưới ô.
fn extract(grid: &[Vec<Cell>]) -> Option<Sheet> {
    // dòng tiêu đề: nhiều cột nhận ra nhất, phải có cột tên + (số lượng hoặc đơn giá)
    let mut best: Option<(usize, Vec<(Col, usize)>)> = None;
    for (r, row) in grid.iter().enumerate().take(60) {
        let mut cols: Vec<(Col, usize)> = vec![];
        for (c, cell) in row.iter().enumerate() {
            if let Some(k) = col_of(&cell.text) {
                if !cols.iter().any(|(x, _)| *x == k) {
                    cols.push((k, c));
                }
            }
        }
        let has = |k: Col| cols.iter().any(|(x, _)| *x == k);
        if has(Col::Name) && (has(Col::Qty) || has(Col::Price)) && best.as_ref().map(|b| cols.len() > b.1.len()).unwrap_or(true)
        {
            best = Some((r, cols));
        }
    }
    let (head, cols) = best?;
    let at = |k: Col| cols.iter().find(|(x, _)| *x == k).map(|(_, c)| *c);
    let name_c = at(Col::Name)?;
    let get = |row: &Vec<Cell>, k: Col| -> Cell { at(k).and_then(|c| row.get(c).cloned()).unwrap_or_default() };
    let txt = |row: &Vec<Cell>, k: Col| {
        use unicode_normalization::UnicodeNormalization;
        get(row, k).text.split_whitespace().collect::<Vec<_>>().join(" ").nfc().collect::<String>()
    };

    let mut out = Sheet::default();
    let mut end = grid.len();
    for (r, row) in grid.iter().enumerate().skip(head + 1) {
        // dòng tổng / thuế: ở cột tên hoặc các cột trước nó
        let lead = row.iter().take(name_c + 1).map(|c| norm(&c.text)).collect::<Vec<_>>().join(" ");
        let lead = lead.trim();
        let qty = get(row, Col::Qty).value();
        if lead.starts_with("tổng")
            || lead.starts_with("cộng")
            || lead.starts_with("thuế")
            || (lead.contains("vat") && qty.is_none())
        {
            end = r;
            break;
        }
        let name = txt(row, Col::Name);
        let price = get(row, Col::Price).value();
        // bỏ dòng trống, dòng đánh số cột "(1) (2) …", dòng nhóm không có số
        if name.is_empty() || parse_num(name.trim_matches(|c| c == '(' || c == ')')).is_some() {
            continue;
        }
        if qty.is_none() && price.is_none() {
            continue;
        }
        out.items.push(Item {
            name,
            code: txt(row, Col::Code),
            maker: txt(row, Col::Maker),
            origin: txt(row, Col::Origin),
            unit: txt(row, Col::Unit),
            qty: round_to(qty.unwrap_or(1.0), 3),
            price: round_to(price.unwrap_or(0.0), 2),
        });
    }
    for row in grid.iter().skip(end).take(8) {
        let all = row.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ");
        let low = norm(&all);
        if out.vat.is_none() && (low.contains("vat") || low.contains("gtgt") || low.starts_with("thuế")) {
            out.vat = percent_in(&all);
        }
        if out.total.is_none() && (low.starts_with("tổng") || low.starts_with("cộng")) && !low.contains("vat") {
            out.total = at(Col::Amount).and_then(|c| row.get(c)).and_then(|c| c.value()).map(|v| round_to(v, 0));
        }
    }
    if out.items.is_empty() {
        return None;
    }
    Some(out)
}

/* ───────────────────────── Bảng dán (Tab) ───────────────────────── */

/// Tách văn bản dán từ Excel: cột cách nhau bằng Tab, dòng bằng xuống dòng; ô có xuống dòng nằm trong "…".
fn split_tsv(s: &str) -> Vec<Vec<Cell>> {
    let mut rows = vec![];
    let mut row = vec![];
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    let mut at_start = true;
    while let Some(c) = chars.next() {
        match c {
            '"' if at_start => {
                // ô có ngoặc kép: tới dấu " đơn lẻ
                while let Some(d) = chars.next() {
                    if d == '"' {
                        if chars.peek() == Some(&'"') {
                            chars.next();
                            cur.push('"');
                        } else {
                            break;
                        }
                    } else {
                        cur.push(d);
                    }
                }
                at_start = false;
            }
            '\t' => {
                row.push(Cell { text: std::mem::take(&mut cur), num: None });
                at_start = true;
            }
            '\r' => {}
            '\n' => {
                row.push(Cell { text: std::mem::take(&mut cur), num: None });
                rows.push(std::mem::take(&mut row));
                at_start = true;
            }
            _ => {
                cur.push(c);
                at_start = false;
            }
        }
    }
    if !cur.is_empty() || !row.is_empty() {
        row.push(Cell { text: cur, num: None });
        rows.push(row);
    }
    rows
}

pub fn from_text(s: &str) -> Result<Sheet, String> {
    extract(&split_tsv(s)).ok_or_else(|| {
        "Không nhận ra bảng: cần chép cả dòng tiêu đề (có cột Nội dung / Tên hàng và cột Khối lượng hoặc Đơn giá).".into()
    })
}

/* ───────────────────────── .xlsx ───────────────────────── */

/// Chữ của phần tử và mọi phần tử con (bỏ phần phiên âm `rPh`).
fn deep_text(e: &El) -> String {
    let mut s = String::new();
    for c in &e.children {
        match c {
            Node::Text(t) => s.push_str(&xml::unescape(t)),
            Node::El(x) if x.local() != "rPh" => s.push_str(&deep_text(x)),
            _ => {}
        }
    }
    s
}

fn find<'a>(e: &'a El, local: &str) -> Option<&'a El> {
    e.elements().find(|x| x.local() == local)
}

fn attr<'a>(e: &'a El, name: &str) -> Option<String> {
    e.attrs.iter().find(|(k, _)| xml::local(k) == name && (name != "id" || k.contains(':'))).map(|(_, v)| xml::unescape(v))
}

/// "H12" → cột 7 (đếm từ 0).
fn col_index(r: &str) -> Option<usize> {
    let letters: String = r.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    if letters.is_empty() {
        return None;
    }
    Some(letters.chars().fold(0usize, |n, c| n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)) - 1)
}

fn sheet_grid(doc: &El, shared: &[String]) -> Vec<Vec<Cell>> {
    let mut grid = vec![];
    let Some(data) = find(doc, "sheetData") else { return grid };
    for row in data.elements().filter(|e| e.local() == "row") {
        let r = attr(row, "r").and_then(|v| v.parse::<usize>().ok()).map(|v| v.saturating_sub(1)).unwrap_or(grid.len());
        if r > 100_000 {
            break;
        }
        while grid.len() <= r {
            grid.push(vec![]);
        }
        let mut cells: Vec<Cell> = vec![];
        for c in row.elements().filter(|e| e.local() == "c") {
            let ci = attr(c, "r").and_then(|v| col_index(&v)).unwrap_or(cells.len());
            if ci > 200 {
                continue;
            }
            let v = find(c, "v").map(deep_text);
            let cell = match attr(c, "t").as_deref() {
                Some("s") => Cell {
                    text: v.and_then(|i| i.trim().parse::<usize>().ok()).and_then(|i| shared.get(i).cloned()).unwrap_or_default(),
                    num: None,
                },
                Some("inlineStr") => Cell { text: find(c, "is").map(deep_text).unwrap_or_default(), num: None },
                Some("str") | Some("b") => Cell { text: v.unwrap_or_default(), num: None },
                Some("e") => Cell::default(),
                _ => {
                    let raw = v.unwrap_or_default();
                    Cell { num: raw.trim().parse::<f64>().ok(), text: raw }
                }
            };
            while cells.len() <= ci {
                cells.push(Cell::default());
            }
            cells[ci] = cell;
        }
        grid[r] = cells;
    }
    grid
}

pub fn from_xlsx(bytes: &[u8]) -> Result<Sheet, String> {
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return Err("File Excel đời cũ (.xls) hoặc đang đặt mật khẩu. Hãy mở bằng Excel và lưu lại dạng .xlsx.".into());
    }
    let bad = || "File không phải bảng tính Excel (.xlsx) hoặc đã bị hỏng.".to_string();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| bad())?;
    let mut read = |name: &str| -> Option<String> {
        let mut f = zip.by_name(name).ok()?;
        let mut s = String::new();
        f.read_to_string(&mut s).ok()?;
        Some(s)
    };
    let wb = xml::parse(&read("xl/workbook.xml").ok_or_else(bad)?).map_err(|_| bad())?;
    let rels = read("xl/_rels/workbook.xml.rels").and_then(|s| xml::parse(&s).ok());
    let shared: Vec<String> = read("xl/sharedStrings.xml")
        .and_then(|s| xml::parse(&s).ok())
        .map(|d| d.root.elements().filter(|e| e.local() == "si").map(deep_text).collect())
        .unwrap_or_default();
    let target = |id: &str| -> Option<String> {
        let r = rels.as_ref()?;
        let rel = r.root.elements().find(|e| e.raw_attr("Id") == Some(id))?;
        Some(super::resolve("xl/", &xml::unescape(rel.raw_attr("Target")?)))
    };
    let mut sheets = vec![];
    if let Some(list) = find(&wb.root, "sheets") {
        for s in list.elements().filter(|e| e.local() == "sheet") {
            if attr(s, "state").map(|v| v != "visible").unwrap_or(false) {
                continue;
            }
            let name = attr(s, "name").unwrap_or_default();
            if let Some(path) = attr(s, "id").and_then(|id| target(&id)) {
                sheets.push((name, path));
            }
        }
    }
    let mut found: Option<Sheet> = None;
    for (name, path) in sheets {
        let Some(src) = read(&path) else { continue };
        let Ok(doc) = xml::parse(&src) else { continue };
        if let Some(mut s) = extract(&sheet_grid(&doc.root, &shared)) {
            s.sheet = name;
            // trang có nhiều dòng hàng nhất
            if found.as_ref().map(|f| s.items.len() > f.items.len()).unwrap_or(true) {
                found = Some(s);
            }
        }
    }
    found.ok_or_else(|| {
        "Không tìm thấy bảng hàng hoá trong file Excel: cần có dòng tiêu đề với cột Nội dung / Tên hàng và cột Khối lượng \
         hoặc Đơn giá."
            .into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(parse_num("1.882.000"), Some(1882000.0));
        assert_eq!(parse_num("1,882,000"), Some(1882000.0));
        assert_eq!(parse_num("2,5"), Some(2.5));
        assert_eq!(parse_num("2.5"), Some(2.5));
        assert_eq!(parse_num("1.882"), Some(1882.0));
        assert_eq!(parse_num("1.234.567,5"), Some(1234567.5));
        assert_eq!(parse_num("575.000 đ"), Some(575000.0));
        assert_eq!(parse_num("Gói"), None);
        assert_eq!(parse_num(""), None);
        assert_eq!(percent_in("Thuế VAT 8%"), Some(8.0));
        assert_eq!(percent_in("VAT (10%)"), Some(10.0));
        assert_eq!(col_index("H12"), Some(7));
        assert_eq!(col_index("AA1"), Some(26));
    }

    #[test]
    fn pasted_table() {
        let s = "BẢNG KHỐI LƯỢNG\n\
                 STT\tNội dung công việc\tKý mã hiệu\tHãng sản xuất\tXuất xứ\tĐVT\tKL\tĐơn giá\tThành tiền\n\
                 1\tCáp nối chuyên dụng 10m\tLBB4116/10\tBosch\tTrung Quốc\tSợi\t1\t1.882.000\t1.882.000\n\
                 2\t\"Vật tư phụ (ống luồn dây,\nhộp gen điện)\"\t\t\t\tGói\t1\t2.300.000\t2.300.000\n\
                 \t\t\t\t\t\t\t\t\n\
                 \tTỔNG CỘNG\t\t\t\t\t\t\t4.182.000\n\
                 \tThuế VAT 8%\t\t\t\t\t\t\t334.560\n";
        let sh = from_text(s).unwrap();
        assert_eq!(sh.items.len(), 2);
        assert_eq!(sh.items[0].code, "LBB4116/10");
        assert_eq!(sh.items[1].name, "Vật tư phụ (ống luồn dây, hộp gen điện)");
        assert_eq!(sh.items[1].price, 2300000.0);
        assert_eq!(sh.vat, Some(8.0));
        assert_eq!(sh.total, Some(4182000.0));
        assert!(from_text("a\tb\n1\t2").is_err());
    }

    /// File Excel mẫu của người dùng: `VP_XLSX="…xlsx" cargo test xlsx_real -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn xlsx_real() {
        let p = std::env::var("VP_XLSX").expect("VP_XLSX");
        let sh = from_xlsx(&std::fs::read(p).unwrap()).unwrap();
        println!("{sh:#?}");
    }
}
