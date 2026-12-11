//! Tạo phụ lục hợp đồng: đọc thông tin từ hợp đồng gốc (số HĐ, căn cứ, hai bên, giá trị, khối ký) + bảng khối lượng
//! (Excel / bảng dán) → sinh file .docx mới theo mẫu phụ lục chuẩn (Times New Roman 13, lề 2/2/3/2 cm).
//!
//! Lời văn trong phụ lục (căn cứ hay dùng, điều khoản chung, câu dẫn Điều 1) là nội dung văn bản → luôn tiếng Việt.

use super::xlsx::{self, Item, Sheet};
use super::xml::{self, El, Node};
use super::{base_name, Package, Source};
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Write};
use std::path::Path;
use std::sync::Arc;

/* ───────────────────────── Dữ liệu ───────────────────────── */

/// Một bên ký: "BÊN MUA (Bên A)" + tên + các dòng thông tin ("Địa chỉ: …", "Đại diện: …\tChức vụ: …").
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Party {
    pub head: String,
    pub name: String,
    pub lines: Vec<String>,
}

/// Toàn bộ nội dung phụ lục (người dùng sửa được mọi trường trước khi lưu).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Draft {
    /// Số phụ lục: "01".
    pub number: String,
    /// "Hợp đồng kinh tế".
    pub contract_kind: String,
    pub contract_no: String,
    /// Ngày ký hợp đồng "22/10/2026" (để gợi ý căn cứ).
    pub contract_date: String,
    /// "ngày …… tháng …… năm ……" trong câu "Hôm nay, …, chúng tôi gồm có:".
    pub date: String,
    pub bases: Vec<String>,
    pub parties: Vec<Party>,
    /// Câu sau "Điều 1.": "Điều chỉnh tăng khối lượng của hàng hóa như sau:".
    pub lead: String,
    /// Giảm khối lượng → giá trị sau phụ lục = trước − tổng.
    pub decrease: bool,
    pub items: Vec<Item>,
    /// % thuế VAT.
    pub vat: f64,
    /// Giá trị hợp đồng trước khi ký phụ lục (VNĐ).
    pub value_before: i64,
    pub terms: Vec<String>,
    /// Tiêu đề hai cột ký: trái, phải.
    pub sign: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Lead {
    pub text: String,
    pub decrease: bool,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Defaults {
    pub draft: Draft,
    /// Căn cứ hay dùng (chọn nhanh).
    pub quick: Vec<String>,
    pub leads: Vec<Lead>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Contract {
    pub draft: Draft,
    pub quick: Vec<String>,
    pub name: String,
    pub path: Option<String>,
    /// Thông tin không tìm thấy: "no" (số HĐ), "parties", "value", "bases".
    pub missing: Vec<String>,
}

const QUICK: &[&str] = &[
    "Bộ luật Dân sự số 91/2015/QH13 được Quốc hội nước Cộng hòa xã hội chủ nghĩa Việt Nam thông qua ngày 24/11/2015",
    "Luật Thương mại số 36/2005/QH11 được Quốc hội nước Cộng hòa xã hội chủ nghĩa Việt Nam khóa XI, kỳ họp thứ 7 thông qua \
     ngày 14/06/2005",
    "Nghị quyết số 1656/NQ-UBTVQH15 về việc sắp xếp các đơn vị hành chính cấp xã của thành phố Hà Nội năm 2025 của Ủy ban \
     thường vụ Quốc hội ban hành ngày 16/06/2025",
    "Thông báo số 31/TB-HAN-QLDN3 về việc cập nhật thông tin địa chỉ của người nộp thuế theo địa bàn hành chính mới và cơ \
     quan thuế quản lý trực tiếp người nộp thuế của Cục Thuế Thành phố Hà Nội ban hành ngày 01/07/2025",
    "Nghị quyết số 204/2025/QH15 của Quốc hội nước Cộng hòa xã hội chủ nghĩa Việt Nam thông qua ngày 17/06/2025 về việc \
     giảm thuế giá trị gia tăng",
];

const TERMS: &[&str] = &[
    "Phụ lục là một phần không tách rời của hợp đồng chính và có hiệu lực kể từ ngày ký. Phụ lục hết hiệu lực sau khi \
     Bên B hoàn tất nghĩa vụ và Bên A thanh toán hết tiền cho Bên B.",
    "Ngoài những điều chỉnh tại Điều 1 và Điều 2 thì các điều khoản khác của hợp đồng không có gì thay đổi.",
    "Phụ lục này được lập thành 04 (bốn) bản, Bên B giữ 02 (hai) bản và Bên A giữ 02 (hai) bản có giá trị pháp lý \
     như nhau.",
];

fn leads() -> Vec<Lead> {
    vec![
        Lead { text: "Điều chỉnh tăng khối lượng của hàng hóa như sau:".into(), decrease: false },
        Lead { text: "Bổ sung hàng hóa, công việc như sau:".into(), decrease: false },
        Lead { text: "Điều chỉnh giảm khối lượng của hàng hóa như sau:".into(), decrease: true },
    ]
}

fn empty_draft() -> Draft {
    Draft {
        number: "01".into(),
        contract_kind: "Hợp đồng kinh tế".into(),
        date: "ngày …… tháng …… năm ……".into(),
        parties: vec![
            Party { head: "BÊN MUA (Bên A)".into(), ..Default::default() },
            Party { head: "BÊN BÁN (Bên B)".into(), ..Default::default() },
        ],
        lead: leads()[0].text.clone(),
        vat: 8.0,
        terms: TERMS.iter().map(|s| s.to_string()).collect(),
        sign: vec!["ĐẠI DIỆN BÊN A".into(), "ĐẠI DIỆN BÊN B".into()],
        ..Default::default()
    }
}

/* ───────────────────────── Số → chữ ───────────────────────── */

const DIGITS: [&str; 10] = ["không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín"];

/// Đọc nhóm 3 chữ số; `full` = đọc cả "không trăm", "linh" (nhóm không đứng đầu).
fn group_words(n: u64, full: bool) -> String {
    let (h, t, u) = ((n / 100) as usize, (n / 10 % 10) as usize, (n % 10) as usize);
    let mut w: Vec<&str> = vec![];
    if h > 0 || full {
        w.push(DIGITS[h]);
        w.push("trăm");
    }
    match t {
        0 => {
            if u > 0 && !w.is_empty() {
                w.push("linh");
            }
        }
        1 => w.push("mười"),
        _ => {
            w.push(DIGITS[t]);
            w.push("mươi");
        }
    }
    if u > 0 {
        w.push(match u {
            1 if t >= 2 => "mốt",
            5 if t >= 1 => "lăm",
            _ => DIGITS[u],
        });
    }
    w.join(" ")
}

/// Đọc số dưới 1 tỷ thành các cụm ("hai trăm bảy mươi hai triệu", "tám trăm …").
fn below_billion(n: u64, lead: bool, out: &mut Vec<String>) {
    let parts = [(n / 1_000_000, "triệu"), (n / 1_000 % 1_000, "nghìn"), (n % 1_000, "")];
    let mut first = lead;
    for (g, unit) in parts {
        if g == 0 {
            continue;
        }
        let mut s = group_words(g, !first);
        if !unit.is_empty() {
            s.push(' ');
            s.push_str(unit);
        }
        out.push(s);
        first = false;
    }
}

fn number_parts(n: u64, lead: bool, out: &mut Vec<String>) {
    let (b, rest) = (n / 1_000_000_000, n % 1_000_000_000);
    if b > 0 {
        let mut inner = vec![];
        number_parts(b, lead, &mut inner);
        out.push(format!("{} tỷ", inner.join(" ")));
    }
    below_billion(rest, lead && b == 0, out);
}

/// Số tiền bằng chữ: 292626000 → "Hai trăm chín mươi hai triệu, sáu trăm hai mươi sáu nghìn đồng".
pub fn money_words(n: i64) -> String {
    let mut parts = vec![];
    number_parts(n.unsigned_abs(), true, &mut parts);
    let mut s = if parts.is_empty() { "không".to_string() } else { parts.join(", ") };
    if n < 0 {
        s = format!("âm {s}");
    }
    s.push_str(" đồng");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}

/// 18277000 → "18.277.000".
pub fn vnd(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// Khối lượng: 1 → "1", 2.5 → "2,5".
fn qty_text(q: f64) -> String {
    if (q - q.round()).abs() < 1e-9 {
        return vnd(q.round() as i64);
    }
    let s = format!("{:.3}", q);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    let (i, d) = s.split_once('.').unwrap_or((s, ""));
    let int = vnd(i.parse::<i64>().unwrap_or(0));
    if d.is_empty() { int } else { format!("{int},{d}") }
}

fn pct_text(v: f64) -> String {
    qty_text(v)
}

pub fn amount(it: &Item) -> i64 {
    (it.qty * it.price).round() as i64
}

/// (cộng chưa thuế, tiền thuế, tổng có thuế)
pub fn totals(items: &[Item], vat: f64) -> (i64, i64, i64) {
    let sum: i64 = items.iter().map(amount).sum();
    let tax = (sum as f64 * vat / 100.0).round() as i64;
    (sum, tax, sum + tax)
}

/* ───────────────────────── Đọc hợp đồng ───────────────────────── */

/// Chữ của đoạn: `w:t`, Tab → '\t'; bỏ phần đã xoá (Track Changes), mã trường, hình vẽ.
fn ptext(e: &El, out: &mut String) {
    for c in &e.children {
        let Node::El(x) = c else { continue };
        match x.local() {
            "t" => out.push_str(&x.text()),
            "tab" | "ptab" => out.push('\t'),
            "br" | "cr" => out.push(' '),
            "del" | "delText" | "instrText" | "drawing" | "pict" | "AlternateContent" | "object" | "rPr" | "pPr" => {}
            _ => ptext(x, out),
        }
    }
}

/// Gom khoảng trắng: chuỗi có Tab → '\t', còn lại → ' '; bỏ khoảng trắng trước dấu ':'.
fn clean(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    // dựng sẵn dấu (NFC): "ê" + "◌̃" → "ễ"
    let cs: Vec<char> = s.nfc().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i].is_whitespace() {
            let mut tab = false;
            while i < cs.len() && cs[i].is_whitespace() {
                tab |= cs[i] == '\t';
                i += 1;
            }
            if out.is_empty() || i == cs.len() || cs[i] == ':' {
                continue;
            }
            out.push(if tab { '\t' } else { ' ' });
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    out
}

/// Ghép các ô của một dòng bảng: "Địa chỉ" + ": Số nhà 7" → "Địa chỉ: Số nhà 7"; ô khác cách bằng Tab.
fn join_cells(cells: &[String]) -> String {
    let mut s = String::new();
    for c in cells.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
        if let Some(rest) = c.strip_prefix(':') {
            s.push_str(": ");
            s.push_str(rest.trim());
        } else if s.is_empty() {
            s.push_str(c);
        } else if s.ends_with(':') {
            s.push(' ');
            s.push_str(c);
        } else {
            s.push('\t');
            s.push_str(c);
        }
    }
    s
}

/// Các dòng chữ của thân văn bản theo thứ tự: mỗi đoạn một dòng, mỗi dòng bảng một dòng.
fn body_lines(body: &El, out: &mut Vec<String>) {
    for e in body.elements() {
        match e.local() {
            "p" => {
                let mut s = String::new();
                ptext(e, &mut s);
                out.push(clean(&s));
            }
            "tbl" => {
                for tr in e.elements().filter(|x| x.local() == "tr") {
                    let cells: Vec<String> = tr
                        .elements()
                        .filter(|x| x.local() == "tc")
                        .map(|tc| {
                            let mut s = String::new();
                            for p in tc.elements().filter(|x| x.local() == "p") {
                                if !s.is_empty() {
                                    s.push(' ');
                                }
                                ptext(p, &mut s);
                            }
                            clean(&s)
                        })
                        .collect();
                    out.push(join_cells(&cells));
                }
            }
            "sdt" => {
                if let Some(c) = e.elements().find(|x| x.local() == "sdtContent") {
                    body_lines(c, out);
                }
            }
            _ => {}
        }
    }
}

fn upper(s: &str) -> String {
    s.to_uppercase()
}

fn sentence_case(s: &str) -> String {
    let low = s.to_lowercase();
    let mut c = low.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => low,
    }
}

/// "BÊN MUA (BÊN A): CÔNG TY …" → ("BÊN MUA (Bên A)", "CÔNG TY …").
fn party_head(line: &str) -> Option<(String, String)> {
    let (head, name) = line.split_once(':')?;
    let head = head.trim();
    let name = name.trim();
    let up = upper(head);
    if !up.starts_with("BÊN") || head.chars().count() > 40 || name.is_empty() {
        return None;
    }
    let head = head.replace("(BÊN ", "(Bên ");
    Some((head, name.to_string()))
}

fn is_article(line: &str) -> bool {
    let up = upper(line.trim_start());
    up.strip_prefix("ĐIỀU").map(|r| r.trim_start().starts_with(|c: char| c.is_ascii_digit())).unwrap_or(false)
}

/// Số đầu tiên có dạng tiền (≥ 4 chữ số) trong chuỗi.
fn first_money(s: &str) -> Option<i64> {
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i].is_ascii_digit() {
            let st = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || ((cs[i] == '.' || cs[i] == ',') && i + 1 < cs.len() && cs[i + 1].is_ascii_digit())) {
                i += 1;
            }
            let tok: String = cs[st..i].iter().collect();
            if tok.chars().filter(|c| c.is_ascii_digit()).count() >= 4 {
                if let Some(v) = xlsx::parse_num(&tok) {
                    return Some(v.round() as i64);
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

/// "Hôm nay, ngày 22 tháng 10 năm 2026, …" → "22/10/2026".
fn date_in(s: &str) -> Option<String> {
    let low = s.to_lowercase();
    let num_after = |key: &str| -> Option<u32> {
        let i = low.find(key)? + key.len();
        let d: String = low[i..].trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
        d.parse().ok()
    };
    let (d, m, y) = (num_after("ngày")?, num_after("tháng")?, num_after("năm")?);
    Some(format!("{d:02}/{m:02}/{y}"))
}

fn strip_base(s: &str) -> String {
    let t = s.trim().trim_start_matches(['-', '–', '•', '+', '*']).trim();
    let low = t.to_lowercase();
    let rest = if low.starts_with("căn cứ vào") {
        &t["căn cứ vào".len()..]
    } else if low.starts_with("căn cứ") {
        &t["căn cứ".len()..]
    } else {
        t
    };
    let rest = rest.trim().trim_start_matches(':').trim().trim_end_matches([';', '.', ',']).trim();
    let mut c = rest.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Đọc thông tin cần cho phụ lục từ thân hợp đồng.
fn read_contract(body: &El) -> (Draft, Vec<String>) {
    let mut lines = vec![];
    body_lines(body, &mut lines);
    let mut d = empty_draft();
    let mut missing = vec![];

    // phần đầu: tới điều 1
    let head_end = lines.iter().position(|l| is_article(l)).unwrap_or(lines.len());
    let head = &lines[..head_end];

    // số hợp đồng + tên loại hợp đồng (dòng chữ hoa "HỢP ĐỒNG …" ngay trước)
    let mut found_no = false;
    for (i, l) in head.iter().enumerate() {
        let t = l.trim();
        let low = t.to_lowercase();
        if low.starts_with("số:") || low.starts_with("số :") {
            let no = t.split_once(':').map(|x| x.1.trim().to_string()).unwrap_or_default();
            if !no.is_empty() && !found_no {
                d.contract_no = no.split('\t').next().unwrap_or("").trim().to_string();
                found_no = true;
                if let Some(title) = head[..i].iter().rev().map(|x| x.trim()).find(|x| !x.is_empty()) {
                    if upper(title).starts_with("HỢP ĐỒNG") && title.chars().count() <= 60 {
                        d.contract_kind = sentence_case(title);
                    }
                }
            }
        }
    }
    if !found_no {
        missing.push("no".into());
    }

    // ngày ký
    if let Some(l) = head.iter().find(|l| l.to_lowercase().contains("hôm nay")) {
        d.contract_date = date_in(l).unwrap_or_default();
    }

    // căn cứ
    d.bases = head
        .iter()
        .filter(|l| l.trim_start_matches(['-', '–', '•', ' ']).to_lowercase().starts_with("căn cứ"))
        .map(|l| strip_base(l))
        .filter(|s| !s.is_empty())
        .collect();
    if d.bases.is_empty() {
        missing.push("bases".into());
    }

    // hai bên
    let mut parties: Vec<Party> = vec![];
    let mut open = false;
    for l in head {
        let t = l.trim();
        if let Some((h, name)) = party_head(t) {
            parties.push(Party { head: h, name, lines: vec![] });
            open = true;
            continue;
        }
        if !open || t.is_empty() {
            continue;
        }
        let low = t.to_lowercase();
        if low == "và" || low == "và:" {
            open = false;
            continue;
        }
        if low.starts_with("hai bên") || low.starts_with("sau khi") || low.starts_with("cùng") || low.starts_with("các bên") {
            open = false;
            continue;
        }
        if let Some(p) = parties.last_mut() {
            if p.lines.len() < 12 {
                p.lines.push(t.to_string());
            }
        }
    }
    if parties.len() >= 2 {
        d.parties = parties;
    } else {
        missing.push("parties".into());
    }

    // giá trị hợp đồng
    let value = lines
        .iter()
        .find(|l| l.to_lowercase().contains("giá trị hợp đồng") && first_money(l).is_some())
        .and_then(|l| first_money(l))
        .or_else(|| {
            lines.iter().rev().find(|l| {
                let low = l.to_lowercase();
                low.starts_with("tổng cộng") && (low.contains("sau thuế") || low.contains("vat") || low.contains("gtgt"))
            })
            .and_then(|l| first_money(l))
        });
    match value {
        Some(v) => d.value_before = v,
        None => missing.push("value".into()),
    }

    // % VAT trong hợp đồng
    if let Some(v) = lines.iter().find_map(|l| {
        let low = l.to_lowercase();
        if (low.contains("vat") || low.contains("gtgt")) && low.contains('%') {
            let i = low.find('%')?;
            let digits: String =
                low[..i].chars().rev().take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.').collect();
            let digits: String = digits.chars().rev().collect();
            xlsx::parse_num(&digits)
        } else {
            None
        }
    }) {
        if v > 0.0 && v <= 20.0 {
            d.vat = v;
        }
    }

    // khối chữ ký: dòng có "ĐẠI DIỆN BÊN …" (thứ tự trái → phải)
    if let Some(l) = lines.iter().skip(head_end).find(|l| upper(l).matches("ĐẠI DIỆN").count() >= 2) {
        let cols: Vec<String> = l
            .split('\t')
            .filter_map(|c| {
                let up = upper(c.trim());
                let i = up.find("ĐẠI DIỆN")?;
                let rest = &up[i..];
                let end = rest.find(" (").or_else(|| rest.find(" ĐẠI DIỆN")).unwrap_or(rest.len());
                Some(rest[..end].trim().to_string())
            })
            .collect();
        if cols.len() == 2 {
            d.sign = cols;
        }
    }
    (d, missing)
}

fn quick_for(d: &Draft) -> Vec<String> {
    let mut q: Vec<String> = vec![];
    if !d.contract_no.is_empty() {
        let mut s = format!("{} số {}", d.contract_kind, d.contract_no);
        if !d.contract_date.is_empty() {
            s.push_str(&format!(" ký ngày {}", d.contract_date));
        }
        let names: Vec<&str> = d.parties.iter().map(|p| p.name.as_str()).filter(|n| !n.is_empty()).collect();
        if names.len() == 2 {
            s.push_str(&format!(" giữa {} và {}", names[0], names[1]));
        }
        q.push(s);
    }
    q.extend(QUICK.iter().map(|s| s.to_string()));
    q
}

/* ───────────────────────── Sinh .docx ───────────────────────── */

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
/// A4, lề trên 2 / phải 2 / dưới 2 / trái 3 cm.
const PAGE_W: u32 = 11906;
const PAGE_H: u32 = 16838;
const M_TOP: u32 = 1134;
const M_RIGHT: u32 = 1134;
const M_BOTTOM: u32 = 1134;
const M_LEFT: u32 = 1701;
const TEXT_W: u32 = PAGE_W - M_LEFT - M_RIGHT;
/// Cỡ chữ (nửa point): thân 13, tên phụ lục 16, bảng 12.
const SZ: u32 = 26;
const SZ_TITLE: u32 = 32;
const SZ_TBL: u32 = 24;

#[derive(Clone)]
struct Pp {
    jc: &'static str,
    before: u32,
    after: u32,
    keep: bool,
    /// (lề trái, treo) twip
    ind: (u32, u32),
    tab: Option<u32>,
    size: u32,
}

impl Default for Pp {
    fn default() -> Self {
        Pp { jc: "both", before: 0, after: 120, keep: false, ind: (0, 0), tab: None, size: SZ }
    }
}

/// Đoạn chữ thuần (b = đậm, i = nghiêng); '\t' trong chữ → Tab.
struct R<'a>(&'a str, bool, bool);

fn run_xml(r: &R, size: u32, out: &mut String) {
    let mut rpr = String::new();
    if r.1 {
        rpr.push_str("<w:b/><w:bCs/>");
    }
    if r.2 {
        rpr.push_str("<w:i/><w:iCs/>");
    }
    if size != SZ {
        rpr.push_str(&format!("<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>"));
    }
    let rpr = if rpr.is_empty() { String::new() } else { format!("<w:rPr>{rpr}</w:rPr>") };
    for (i, piece) in r.0.split('\t').enumerate() {
        if i > 0 {
            out.push_str(&format!("<w:r>{rpr}<w:tab/></w:r>"));
        }
        if !piece.is_empty() {
            out.push_str(&format!("<w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml::escape_text(piece)));
        }
    }
}

fn para(pp: &Pp, runs: &[R]) -> String {
    let mut s = String::from("<w:p><w:pPr>");
    if pp.keep {
        s.push_str("<w:keepNext/>");
    }
    if let Some(t) = pp.tab {
        s.push_str(&format!("<w:tabs><w:tab w:val=\"left\" w:pos=\"{t}\"/></w:tabs>"));
    }
    s.push_str(&format!("<w:spacing w:before=\"{}\" w:after=\"{}\" w:line=\"240\" w:lineRule=\"auto\"/>", pp.before, pp.after));
    if pp.ind != (0, 0) {
        s.push_str(&format!("<w:ind w:left=\"{}\" w:hanging=\"{}\"/>", pp.ind.0, pp.ind.1));
    }
    s.push_str(&format!("<w:jc w:val=\"{}\"/>", pp.jc));
    if pp.size != SZ {
        s.push_str(&format!("<w:rPr><w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/></w:rPr>", pp.size));
    }
    s.push_str("</w:pPr>");
    for r in runs {
        run_xml(r, pp.size, &mut s);
    }
    s.push_str("</w:p>");
    s
}

fn center(text: &str, bold: bool, before: u32, after: u32, size: u32, keep: bool) -> String {
    para(&Pp { jc: "center", before, after, size, keep, ..Default::default() }, &[R(text, bold, false)])
}

struct Cell {
    xml: String,
    width: u32,
    span: u32,
}

fn cell(text: &str, width: u32, span: u32, jc: &'static str, bold: bool) -> Cell {
    let pp = Pp { jc, before: 40, after: 40, size: SZ_TBL, ..Default::default() };
    Cell { xml: para(&pp, &[R(text, bold, false)]), width, span }
}

fn row_xml(cells: &[Cell], header: bool) -> String {
    let mut s = String::from("<w:tr><w:trPr><w:cantSplit/>");
    if header {
        s.push_str("<w:tblHeader/>");
    }
    s.push_str("</w:trPr>");
    for c in cells {
        s.push_str(&format!("<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/>", c.width));
        if c.span > 1 {
            s.push_str(&format!("<w:gridSpan w:val=\"{}\"/>", c.span));
        }
        s.push_str("<w:vAlign w:val=\"center\"/></w:tcPr>");
        s.push_str(&c.xml);
        s.push_str("</w:tc>");
    }
    s.push_str("</w:tr>");
    s
}

fn table_xml(widths: &[u32], rows: &[String], borders: bool) -> String {
    let total: u32 = widths.iter().sum();
    let b = if borders {
        let one = |n: &str| format!("<w:{n} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>");
        format!(
            "<w:tblBorders>{}{}{}{}{}{}</w:tblBorders>",
            one("top"),
            one("left"),
            one("bottom"),
            one("right"),
            one("insideH"),
            one("insideV")
        )
    } else {
        "<w:tblBorders><w:top w:val=\"nil\"/><w:left w:val=\"nil\"/><w:bottom w:val=\"nil\"/><w:right w:val=\"nil\"/>\
         <w:insideH w:val=\"nil\"/><w:insideV w:val=\"nil\"/></w:tblBorders>"
            .to_string()
    };
    let mut s = format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"{total}\" w:type=\"dxa\"/><w:jc w:val=\"center\"/>{b}<w:tblLayout w:type=\"fixed\"/>\
         <w:tblCellMar><w:left w:w=\"57\" w:type=\"dxa\"/><w:right w:w=\"57\" w:type=\"dxa\"/></w:tblCellMar>\
         <w:tblLook w:val=\"04A0\" w:firstRow=\"1\" w:lastRow=\"0\" w:firstColumn=\"1\" w:lastColumn=\"0\" w:noHBand=\"0\" \
         w:noVBand=\"1\"/></w:tblPr><w:tblGrid>"
    );
    for w in widths {
        s.push_str(&format!("<w:gridCol w:w=\"{w}\"/>"));
    }
    s.push_str("</w:tblGrid>");
    for r in rows {
        s.push_str(r);
    }
    s.push_str("</w:tbl>");
    s
}

#[derive(Clone, Copy, PartialEq)]
enum K {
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

/// Bảng hàng hoá Điều 1 (bỏ cột ký mã hiệu / hãng / xuất xứ nếu mọi dòng đều trống).
fn goods_table(d: &Draft) -> String {
    let all_empty = |f: fn(&Item) -> &str| d.items.iter().all(|it| f(it).trim().is_empty());
    let mut cols: Vec<(K, &str, u32)> = vec![
        (K::Tt, "TT", 454),
        (K::Name, "Nội dung công việc", 0),
        (K::Code, "Ký mã hiệu", 1080),
        (K::Maker, "Hãng sản xuất", 737),
        (K::Origin, "Xuất xứ", 794),
        (K::Unit, "ĐVT", 624),
        (K::Qty, "KL", 510),
        (K::Price, "Đơn giá", 1134),
        (K::Amount, "Thành tiền", 1320),
    ];
    if all_empty(|it| &it.code) {
        cols.retain(|c| c.0 != K::Code);
    }
    if all_empty(|it| &it.maker) {
        cols.retain(|c| c.0 != K::Maker);
    }
    if all_empty(|it| &it.origin) {
        cols.retain(|c| c.0 != K::Origin);
    }
    let used: u32 = cols.iter().map(|c| c.2).sum();
    for c in cols.iter_mut() {
        if c.0 == K::Name {
            c.2 = TEXT_W - used;
        }
    }
    let widths: Vec<u32> = cols.iter().map(|c| c.2).collect();
    let mut rows = vec![row_xml(&cols.iter().map(|c| cell(c.1, c.2, 1, "center", true)).collect::<Vec<_>>(), true)];
    for (i, it) in d.items.iter().enumerate() {
        let cells = cols
            .iter()
            .map(|(k, _, w)| match k {
                K::Tt => cell(&(i + 1).to_string(), *w, 1, "center", false),
                K::Name => cell(&it.name, *w, 1, "left", false),
                K::Code => cell(&it.code, *w, 1, "center", false),
                K::Maker => cell(&it.maker, *w, 1, "center", false),
                K::Origin => cell(&it.origin, *w, 1, "center", false),
                K::Unit => cell(&it.unit, *w, 1, "center", false),
                K::Qty => cell(&qty_text(it.qty), *w, 1, "center", false),
                K::Price => cell(&vnd(it.price.round() as i64), *w, 1, "right", false),
                K::Amount => cell(&vnd(amount(it)), *w, 1, "right", false),
            })
            .collect::<Vec<_>>();
        rows.push(row_xml(&cells, false));
    }
    let (sum, tax, grand) = totals(&d.items, d.vat);
    let label_w = TEXT_W - widths.last().copied().unwrap_or(0);
    let last_w = widths.last().copied().unwrap_or(0);
    let span = cols.len() as u32 - 1;
    for (label, v) in [
        ("TỔNG CỘNG".to_string(), sum),
        (format!("Thuế VAT {}%", pct_text(d.vat)), tax),
        ("TỔNG CỘNG ĐÃ GỒM THUẾ VAT".to_string(), grand),
    ] {
        rows.push(row_xml(&[cell(&label, label_w, span, "center", true), cell(&vnd(v), last_w, 1, "right", true)], false));
    }
    table_xml(&widths, &rows, true)
}

fn sign_table(d: &Draft) -> String {
    let half = TEXT_W / 2;
    let mk = |label: &str| {
        let mut xml = para(&Pp { jc: "center", after: 0, keep: true, ..Default::default() }, &[R(label, true, false)]);
        for _ in 0..5 {
            xml.push_str(&para(&Pp { jc: "center", after: 0, keep: true, ..Default::default() }, &[]));
        }
        Cell { xml, width: half, span: 1 }
    };
    let left = d.sign.first().map(|s| s.as_str()).unwrap_or("ĐẠI DIỆN BÊN A");
    let right = d.sign.get(1).map(|s| s.as_str()).unwrap_or("ĐẠI DIỆN BÊN B");
    table_xml(&[half, TEXT_W - half], &[row_xml(&[mk(left), mk(right)], false)], false)
}

fn or_dots(s: &str) -> &str {
    if s.trim().is_empty() { "……" } else { s.trim() }
}

fn document_xml(d: &Draft) -> String {
    let n = or_dots(&d.number);
    let kind = if d.contract_kind.trim().is_empty() { "Hợp đồng" } else { d.contract_kind.trim() };
    let no = or_dots(&d.contract_no);
    let body = Pp::default();
    let mut b = String::new();

    // quốc hiệu, tiêu ngữ
    b.push_str(&center("CỘNG HOÀ XÃ HỘI CHỦ NGHĨA VIỆT NAM", true, 0, 0, SZ, false));
    b.push_str(&center("Độc lập - Tự do - Hạnh phúc", true, 0, 0, SZ, false));
    b.push_str(&center("---------------------", true, 0, 240, SZ, false));
    // tên phụ lục
    b.push_str(&center(&format!("PHỤ LỤC {n}"), true, 240, 0, SZ_TITLE, true));
    b.push_str(&center(&format!("(Đính kèm {kind} số {no})"), true, 0, 240, SZ, false));

    // căn cứ
    let bases: Vec<&String> = d.bases.iter().filter(|s| !s.trim().is_empty()).collect();
    if !bases.is_empty() {
        b.push_str(&para(&Pp { jc: "left", keep: true, after: 60, ..body.clone() }, &[R("Căn cứ vào:", true, false)]));
        for (i, s) in bases.iter().enumerate() {
            let s = s.trim().trim_end_matches([';', '.', ',']);
            let end = if i + 1 == bases.len() { "." } else { ";" };
            b.push_str(&para(&Pp { ind: (284, 284), after: 60, ..body.clone() }, &[R(&format!("-\t{s}{end}"), false, false)]));
        }
    }
    let date = if d.date.trim().is_empty() { "ngày …… tháng …… năm ……" } else { d.date.trim() };
    b.push_str(&para(&Pp { before: 60, ..body.clone() }, &[R(&format!("Hôm nay, {date}, chúng tôi gồm có:"), false, false)]));

    // hai bên
    for (i, p) in d.parties.iter().enumerate() {
        if i > 0 {
            b.push_str(&para(&Pp { after: 60, keep: true, ..body.clone() }, &[R("Và", false, false)]));
        }
        b.push_str(&para(
            &Pp { keep: true, after: 60, ..body.clone() },
            &[R(&format!("{}: ", p.head.trim()), true, false), R(p.name.trim(), true, false)],
        ));
        let lines: Vec<&String> = p.lines.iter().filter(|l| !l.trim().is_empty()).collect();
        for (j, l) in lines.iter().enumerate() {
            let bold = l.trim_start().to_lowercase().starts_with("đại diện");
            let last = j + 1 == lines.len();
            b.push_str(&para(
                &Pp { after: if last { 120 } else { 40 }, keep: !last, tab: Some(5670), ..body.clone() },
                &[R(l.trim(), bold, false)],
            ));
        }
    }
    b.push_str(&para(
        &body,
        &[R(
            &format!("Hai bên thống nhất ký kết Phụ lục {n} để điều chỉnh nội dung trong {kind} số {no} với các điều khoản sau:"),
            false,
            false,
        )],
    ));

    // Điều 1
    let art = Pp { jc: "left", before: 120, after: 120, keep: true, ..body.clone() };
    b.push_str(&para(&art, &[R(&format!("Điều 1. {}", d.lead.trim()), true, false)]));
    b.push_str(&goods_table(d));

    // Điều 2
    let (_, _, grand) = totals(&d.items, d.vat);
    let after = if d.decrease { d.value_before - grand } else { d.value_before + grand };
    b.push_str(&para(&Pp { before: 240, ..art.clone() }, &[R("Điều 2. Điều chỉnh giá trị hợp đồng", true, false)]));
    for (when, v) in [("trước", d.value_before), ("sau", after)] {
        b.push_str(&para(
            &body,
            &[R(
                &format!("Giá trị Hợp đồng {when} khi ký Phụ lục {n}: {} VNĐ (Bằng chữ: {}./.)", vnd(v), money_words(v)),
                false,
                false,
            )],
        ));
    }

    // Điều 3
    let terms: Vec<&String> = d.terms.iter().filter(|s| !s.trim().is_empty()).collect();
    if !terms.is_empty() {
        b.push_str(&para(&art, &[R("Điều 3. Điều khoản chung", true, false)]));
        for (i, t) in terms.iter().enumerate() {
            let last = i + 1 == terms.len();
            b.push_str(&para(&Pp { keep: last, ..body.clone() }, &[R(&format!("3.{} {}", i + 1, t.trim()), false, false)]));
        }
    }
    b.push_str(&para(&Pp { after: 0, keep: true, ..body.clone() }, &[]));
    b.push_str(&sign_table(d));
    b.push_str(&para(&Pp { after: 0, ..body }, &[]));

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"{W_NS}\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
         <w:body>{b}<w:sectPr><w:pgSz w:w=\"{PAGE_W}\" w:h=\"{PAGE_H}\" w:code=\"9\"/>\
         <w:pgMar w:top=\"{M_TOP}\" w:right=\"{M_RIGHT}\" w:bottom=\"{M_BOTTOM}\" w:left=\"{M_LEFT}\" w:header=\"567\" \
         w:footer=\"567\" w:gutter=\"0\"/><w:cols w:space=\"720\"/><w:docGrid w:linePitch=\"360\"/></w:sectPr></w:body>\
         </w:document>"
    )
}

fn styles_xml() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:styles xmlns:w=\"{W_NS}\"><w:docDefaults><w:rPrDefault><w:rPr>\
         <w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:eastAsia=\"Times New Roman\" \
         w:cs=\"Times New Roman\"/><w:sz w:val=\"{SZ}\"/><w:szCs w:val=\"{SZ}\"/>\
         <w:lang w:val=\"vi-VN\" w:eastAsia=\"en-US\" w:bidi=\"ar-SA\"/></w:rPr></w:rPrDefault>\
         <w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault>\
         </w:docDefaults>\
         <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\
         <w:style w:type=\"character\" w:default=\"1\" w:styleId=\"DefaultParagraphFont\"><w:name w:val=\"Default Paragraph Font\"/>\
         <w:uiPriority w:val=\"1\"/><w:semiHidden/><w:unhideWhenUsed/></w:style>\
         <w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/>\
         <w:uiPriority w:val=\"99\"/><w:semiHidden/><w:unhideWhenUsed/><w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/>\
         <w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/>\
         <w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>\
         <w:style w:type=\"numbering\" w:default=\"1\" w:styleId=\"NoList\"><w:name w:val=\"No List\"/>\
         <w:uiPriority w:val=\"99\"/><w:semiHidden/><w:unhideWhenUsed/></w:style></w:styles>"
    )
}

/// Gói .docx hoàn chỉnh của phụ lục.
pub fn build(d: &Draft) -> Result<Vec<u8>, String> {
    let files: Vec<(&str, String)> = vec![
        (
            "[Content_Types].xml",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
             <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
             <Override PartName=\"/word/document.xml\" \
             ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
             <Override PartName=\"/word/styles.xml\" \
             ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
             <Override PartName=\"/word/settings.xml\" \
             ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/></Types>"
                .into(),
        ),
        (
            "_rels/.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Id=\"rId1\" \
             Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" \
             Target=\"word/document.xml\"/></Relationships>"
                .into(),
        ),
        (
            "word/_rels/document.xml.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" \
             Target=\"styles.xml\"/>\
             <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings\" \
             Target=\"settings.xml\"/></Relationships>"
                .into(),
        ),
        ("word/document.xml", document_xml(d)),
        ("word/styles.xml", styles_xml()),
        (
            "word/settings.xml",
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <w:settings xmlns:w=\"{W_NS}\"><w:defaultTabStop w:val=\"720\"/>\
                 <w:characterSpacingControl w:val=\"doNotCompress\"/><w:compat><w:compatSetting \
                 w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/>\
                 </w:compat></w:settings>"
            ),
        ),
    ];
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in files {
        w.start_file(name, opts).map_err(|e| e.to_string())?;
        w.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(w.finish().map_err(|e| e.to_string())?.into_inner())
}

/* ───────────────────────── Lệnh ───────────────────────── */

fn source_bytes(src: Source) -> Result<(Vec<u8>, Option<String>, String), String> {
    if let Some(p) = src.path {
        let b = std::fs::read(&p).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => "Không tìm thấy file — có thể đã bị xoá hoặc đổi tên.".to_string(),
            _ => format!("Không đọc được file: {e}"),
        })?;
        let n = base_name(&p);
        Ok((b, Some(p), n))
    } else if let Some(d) = src.data {
        use base64::Engine;
        let b = base64::engine::general_purpose::STANDARD.decode(d.as_bytes()).map_err(|e| e.to_string())?;
        Ok((b, None, src.name.unwrap_or_default()))
    } else {
        Err("Chưa chọn file.".into())
    }
}

fn contract_cmd(src: Source) -> Result<Contract, String> {
    let (bytes, path, name) = source_bytes(src)?;
    let pkg = Package::load(Arc::new(bytes))?;
    let doc = pkg.parts.get(&pkg.main).ok_or("File không phải văn bản Word (.docx) hoặc đã bị hỏng.")?;
    let body = doc.root.elements().find(|e| e.local() == "body").ok_or("Văn bản trống.")?;
    let (draft, missing) = read_contract(body);
    Ok(Contract { quick: quick_for(&draft), draft, name, path, missing })
}

/// Mẫu trống + căn cứ hay dùng + các câu dẫn Điều 1.
#[tauri::command]
pub fn appendix_defaults() -> Defaults {
    Defaults { draft: empty_draft(), quick: QUICK.iter().map(|s| s.to_string()).collect(), leads: leads() }
}

/// Đọc hợp đồng gốc → bản nháp phụ lục đã điền sẵn.
#[tauri::command]
pub async fn appendix_contract(source: Source) -> Result<Contract, String> {
    tauri::async_runtime::spawn_blocking(move || contract_cmd(source)).await.map_err(|e| e.to_string())?
}

/// Đọc bảng khối lượng từ file Excel.
#[tauri::command]
pub async fn appendix_sheet(source: Source) -> Result<Sheet, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (bytes, _, _) = source_bytes(source)?;
        xlsx::from_xlsx(&bytes)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Đọc bảng dán từ Excel (cột cách nhau bằng Tab).
#[tauri::command]
pub fn appendix_paste(text: String) -> Result<Sheet, String> {
    xlsx::from_text(&text)
}

/// Lưu phụ lục ra file mới (không bao giờ ghi lên hợp đồng gốc).
#[tauri::command]
pub async fn appendix_save(draft: Draft, out: String, contract: Option<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(c) = &contract {
            if Path::new(c) == Path::new(&out) || c.eq_ignore_ascii_case(&out) {
                return Err("Không được lưu đè lên hợp đồng gốc — hãy chọn tên khác.".into());
            }
        }
        if draft.items.is_empty() {
            return Err("Chưa có dòng hàng hoá nào.".into());
        }
        let bytes = build(&draft)?;
        std::fs::write(&out, bytes).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => {
                "Không ghi được file — có thể file đang mở trong Word. Hãy đóng file rồi thử lại.".to_string()
            }
            _ => format!("Không ghi được file: {e}"),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        assert_eq!(money_words(292_626_000), "Hai trăm chín mươi hai triệu, sáu trăm hai mươi sáu nghìn đồng");
        assert_eq!(
            money_words(272_886_840),
            "Hai trăm bảy mươi hai triệu, tám trăm tám mươi sáu nghìn, tám trăm bốn mươi đồng"
        );
        assert_eq!(money_words(0), "Không đồng");
        assert_eq!(money_words(15), "Mười lăm đồng");
        assert_eq!(money_words(21), "Hai mươi mốt đồng");
        assert_eq!(money_words(105), "Một trăm linh năm đồng");
        assert_eq!(money_words(1_005_000), "Một triệu, không trăm linh năm nghìn đồng");
        assert_eq!(money_words(1_000_000), "Một triệu đồng");
        assert_eq!(money_words(2_000_000_500), "Hai tỷ, năm trăm đồng");
        assert_eq!(money_words(1_250_000_000), "Một tỷ, hai trăm năm mươi triệu đồng");
        assert_eq!(money_words(5_000_000_000_000), "Năm nghìn tỷ đồng");
        assert_eq!(vnd(18_277_000), "18.277.000");
        assert_eq!(vnd(840), "840");
        assert_eq!(qty_text(2.5), "2,5");
        assert_eq!(qty_text(1200.0), "1.200");
    }

    fn items() -> Vec<Item> {
        let it = |name: &str, code: &str, unit: &str, qty: f64, price: f64| Item {
            name: name.into(),
            code: code.into(),
            maker: if code.is_empty() { String::new() } else { "Bosch".into() },
            origin: if code.is_empty() { String::new() } else { "Trung Quốc".into() },
            unit: unit.into(),
            qty,
            price,
        };
        vec![
            it("Cáp nối chuyên dụng 10m", "LBB4116/10", "Sợi", 1.0, 1_882_000.0),
            it("Cáp nối chuyên dụng 5m", "LBB4116/05", "Sợi", 5.0, 1_600_000.0),
            it("Vật tư phụ", "", "Gói", 1.0, 2_300_000.0),
            it("Kéo dây loa, khoét lỗ mới", "", "Gói", 1.0, 2_070_000.0),
            it("Đục sàn, đi ống âm để kéo dây micro.", "", "Gói", 1.0, 575_000.0),
            it("Khoét lỗ trên bàn", "", "Gói", 1.0, 1_380_000.0),
            it("Tháo dỡ thiết bị phòng họp cũ", "", "Gói", 1.0, 2_070_000.0),
        ]
    }

    #[test]
    fn pl01_numbers() {
        let (sum, tax, grand) = totals(&items(), 8.0);
        assert_eq!((sum, tax, grand), (18_277_000, 1_462_160, 19_739_160));
        assert_eq!(272_886_840 + grand, 292_626_000);
    }

    #[test]
    fn reads_contract_lines() {
        assert_eq!(join_cells(&["Địa chỉ".into(), ": Số nhà 7".into(), "".into()]), "Địa chỉ: Số nhà 7");
        assert_eq!(
            join_cells(&["Đại diện".into(), ": Ông A".into(), "Chức vụ: Giám đốc".into()]),
            "Đại diện: Ông A\tChức vụ: Giám đốc"
        );
        assert_eq!(clean("Địa chỉ  \t : Số   nhà "), "Địa chỉ: Số nhà");
        assert_eq!(clean("Nguye\u{302}\u{303}n"), "Nguyễn");
        assert_eq!(party_head("BÊN MUA (BÊN A): CÔNG TY X"), Some(("BÊN MUA (Bên A)".into(), "CÔNG TY X".into())));
        assert_eq!(party_head("Bên A chuyển khoản theo thông tin như sau:"), None);
        assert_eq!(date_in("Hôm nay, ngày 22 tháng 10 năm 2026, chúng tôi"), Some("22/10/2026".into()));
        assert_eq!(strip_base("Căn cứ vào Luật Thương mại số 36/2005/QH11;"), "Luật Thương mại số 36/2005/QH11");
        assert_eq!(first_money("- Giá trị hợp đồng: 272.886.840 VND (Bằng chữ"), Some(272_886_840));
        assert!(is_article("ĐIỀU 1: HÀNG HÓA"));
        assert!(!is_article("Điều chỉnh"));
    }

    #[test]
    fn builds_valid_docx() {
        let mut d = empty_draft();
        d.contract_no = "2026-2210/HĐKT".into();
        d.bases = vec!["Bộ luật Dân sự số 91/2015/QH13".into()];
        d.parties[0].name = "CÔNG TY A & B <test>".into();
        d.parties[0].lines = vec!["Địa chỉ: Hà Nội".into(), "Đại diện: Ông A\tChức vụ: Giám đốc".into()];
        d.parties[1].name = "CÔNG TY B".into();
        d.items = items();
        d.value_before = 272_886_840;
        let bytes = build(&d).unwrap();
        super::super::validate(&bytes).unwrap();
        let doc = {
            let mut z = zip::ZipArchive::new(Cursor::new(&bytes[..])).unwrap();
            let mut s = String::new();
            std::io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(), &mut s).unwrap();
            s
        };
        assert!(doc.contains("292.626.000 VNĐ (Bằng chữ: Hai trăm chín mươi hai triệu, sáu trăm hai mươi sáu nghìn đồng./.)"));
        assert!(doc.contains("19.739.160"));
        assert!(doc.contains("Thuế VAT 8%"));
        assert!(doc.contains("CÔNG TY A &amp; B &lt;test&gt;"));
        // đọc lại chính phụ lục như một hợp đồng: thấy số HĐ? (không — phụ lục không có dòng "Số:") nhưng thấy hai bên
        let pkg = Package::load(Arc::new(bytes)).unwrap();
        let body = pkg.parts[&pkg.main].root.elements().find(|e| e.local() == "body").unwrap().clone();
        let (r, _) = read_contract(&body);
        assert_eq!(r.parties[0].name, "CÔNG TY A & B <test>");
    }

    /// Hợp đồng thật: `VP_DOCX="…docx" [VP_XLSX="…xlsx"] [VP_OUT="…docx"] cargo test appendix_real -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn appendix_real() {
        let p = std::env::var("VP_DOCX").expect("VP_DOCX");
        let c = contract_cmd(Source { id: None, path: Some(p), data: None, name: None }).unwrap();
        println!("{:#?}\nmissing: {:?}\nquick[0]: {:?}", c.draft, c.missing, c.quick.first());
        if let Ok(x) = std::env::var("VP_XLSX") {
            let sh = xlsx::from_xlsx(&std::fs::read(x).unwrap()).unwrap();
            println!("{sh:#?}");
            let mut d = c.draft;
            d.items = sh.items;
            if let Some(v) = sh.vat {
                d.vat = v;
            }
            println!("totals: {:?}", totals(&d.items, d.vat));
            if let Ok(out) = std::env::var("VP_OUT") {
                std::fs::write(out, build(&d).unwrap()).unwrap();
            }
        }
    }
}
