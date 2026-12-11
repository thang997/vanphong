//! Bố cục hợp đồng / văn bản hành chính:
//! - nhận ra quốc hiệu, tiêu ngữ, tên văn bản, dòng số – ngày ký, tiêu đề điều, tên các bên, bảng chữ ký rồi định dạng
//!   cho thống nhất (căn lề, in đậm, chữ hoa hiển thị, cỡ chữ, khoảng cách);
//! - không đổi cấu trúc: không tách / gộp đoạn, không đổi bảng (bảng phụ lục giữ nguyên cả cỡ chữ, định dạng);
//! - chân trang: thay chỗ giữ chỗ "Trang ???" bằng số trang tự động (khi bật "Số trang");
//! - soát cách đánh số điều / mục → thành lỗi để người dùng duyệt (không tự đổi chữ).
//!
//! Chữ hoa dùng thuộc tính hiển thị `w:caps` — ký tự trong văn bản giữ nguyên.

use super::format::{ensure_first, for_runs, Mode, Profile, PPR_ORDER, RPR_ORDER};
use super::spell::Found;
use super::text::{self, PText, ParaRef, OBJ};
use super::xml::{El, Node};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Body,
    /// Quốc hiệu "CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM".
    Motto,
    /// Tiêu ngữ "Độc lập - Tự do - Hạnh phúc".
    Slogan,
    /// Tên văn bản ("HỢP ĐỒNG DỊCH VỤ…").
    Title,
    /// Dòng số hợp đồng / ngày ký.
    DocNo,
    /// "Điều 3. …"
    Article,
    /// "BÊN A: …"
    Party,
    /// Dòng thông tin của một bên ("Địa chỉ: …").
    PartyInfo,
    /// Tiêu ngữ có dòng gạch trang trí ngay dưới (khoảng cách sau đặt ở dòng gạch).
    SloganRuled,
    /// Dòng gạch dưới tiêu ngữ.
    Rule,
    /// Bảng chữ ký: dòng tiêu đề cột ("ĐẠI DIỆN BÊN A"), chữ khác trong ô.
    SignHead,
    Sign,
}

/* ───────────────────────── Đọc chữ ───────────────────────── */

pub fn plain(p: &El) -> String {
    text::para_text(p, 0).0.chars.into_iter().filter(|c| *c != OBJ).collect()
}

fn fold(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn is_sp(c: char) -> bool {
    c == ' ' || c == '\t' || c == '\u{a0}'
}

fn lead(t: &[char]) -> usize {
    t.iter().position(|c| !c.is_whitespace()).unwrap_or(t.len())
}

/// Tiêu đề điều: "Điều 3. …", "ĐIỀU 3: …", "Điều 3 – …".
pub struct Art {
    pub num: u32,
    pub start: usize,
    pub num_end: usize,
    /// Dấu ngăn sau số ('.' hoặc ':') và vị trí.
    pub sep: Option<(usize, char)>,
}

pub fn article(t: &[char]) -> Option<Art> {
    let start = lead(t);
    let w: String = t.get(start..start + 4)?.iter().collect::<String>().to_lowercase();
    if w != "điều" {
        return None;
    }
    let mut i = start + 4;
    let ws = i;
    while i < t.len() && is_sp(t[i]) {
        i += 1;
    }
    let ds = i;
    while i < t.len() && t[i].is_ascii_digit() {
        i += 1;
    }
    if i == ws || i == ds || i - ds > 3 {
        return None;
    }
    let num: u32 = t[ds..i].iter().collect::<String>().parse().ok()?;
    let num_end = i;
    let mut j = i;
    while j < t.len() && is_sp(t[j]) {
        j += 1;
    }
    let sep = match t.get(j) {
        Some(&c) if c == '.' || c == ':' => Some((j, c)),
        None => None,
        Some(&c) if j > i || c == '-' || c == '–' => None,
        Some(_) => return None,
    };
    // phần tên điều: ngắn, không kết thúc như một câu (tránh nhận nhầm đoạn văn bắt đầu bằng "Điều 3 của …")
    let rest: String = t[sep.map(|s| s.0 + 1).unwrap_or(j)..].iter().collect();
    let rest = rest.trim();
    let words = rest.split_whitespace().count();
    if words > 16 || rest.ends_with(['.', ';', ',']) {
        return None;
    }
    if sep.is_none() && rest.chars().any(|c| c.is_lowercase()) {
        return None;
    }
    Some(Art { num, start, num_end, sep })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MarkKind {
    /// "1.2", "1.2."
    Sub,
    /// "a)"
    Letter,
    /// "•", "-", "+"
    Bullet,
    /// "3-", "3)"
    NumDash,
}

pub struct Mark {
    pub kind: MarkKind,
    pub start: usize,
    pub end: usize,
    /// "1.2." (có dấu chấm cuối).
    pub dot: bool,
}

/// Dấu đánh số ở đầu đoạn.
pub fn marker(t: &[char]) -> Option<Mark> {
    let s = lead(t);
    let space_at = |k: usize| t.get(k).map(|c| is_sp(*c)).unwrap_or(false);
    let digits = |mut k: usize| {
        let a = k;
        while k < t.len() && t[k].is_ascii_digit() {
            k += 1;
        }
        (k > a && k - a <= 3).then_some(k)
    };
    if let Some(a) = digits(s) {
        if t.get(a) == Some(&'.') {
            if let Some(b) = digits(a + 1) {
                let mut e = b;
                // cấp sâu hơn: "1.2.3"
                while t.get(e) == Some(&'.') {
                    match digits(e + 1) {
                        Some(x) => e = x,
                        None => break,
                    }
                }
                let dot = t.get(e) == Some(&'.');
                let end = if dot { e + 1 } else { e };
                if space_at(end) {
                    return Some(Mark { kind: MarkKind::Sub, start: s, end, dot });
                }
            }
            return None;
        }
        if matches!(t.get(a), Some('-' | ')')) && space_at(a + 1) {
            return Some(Mark { kind: MarkKind::NumDash, start: s, end: a + 1, dot: false });
        }
        return None;
    }
    let c = *t.get(s)?;
    if c.is_alphabetic() && c.is_lowercase() && t.get(s + 1) == Some(&')') && space_at(s + 2) {
        return Some(Mark { kind: MarkKind::Letter, start: s, end: s + 2, dot: false });
    }
    if "•●▪◦-–+*".contains(c) && space_at(s + 1) {
        return Some(Mark { kind: MarkKind::Bullet, start: s, end: s + 1, dot: false });
    }
    None
}

fn is_motto(f: &str) -> bool {
    (f.contains("cộng hòa") || f.contains("cộng hoà")) && f.contains("xã hội chủ nghĩa việt nam")
}

fn is_slogan(f: &str) -> bool {
    f.contains("độc lập") && f.contains("tự do") && f.contains("hạnh phúc")
}

fn is_title(t: &str, f: &str, official: bool) -> bool {
    if f.chars().count() > 120 || f.is_empty() {
        return false;
    }
    const START: &[&str] = &["hợp đồng", "biên bản", "thỏa thuận", "thoả thuận", "phụ lục", "bản cam kết", "giấy ủy quyền", "giấy uỷ quyền"];
    if START.iter().any(|s| f.starts_with(s)) {
        return true;
    }
    // sau quốc hiệu / tiêu ngữ: dòng viết hoa toàn bộ
    official && t.chars().any(|c| c.is_alphabetic()) && !t.chars().any(|c| c.is_lowercase())
}

fn is_docno(f: &str) -> bool {
    if f.chars().count() > 120 {
        return false;
    }
    let after_so = f.strip_prefix("số").map(|r| r.trim_start());
    after_so.map(|r| r.starts_with(':') || r.starts_with(|c: char| c.is_ascii_digit())).unwrap_or(false)
        || f.contains("ngày ký")
        || (f.starts_with("ngày") && f.contains("tháng") && f.contains("năm"))
}

/// "BÊN A:", "Bên B (Bên thuê):", "BÊN MUA (BÊN A):", "BÊN BÁN:" (`t` = chữ gốc, `f` = chữ thường gọn).
fn is_party(t: &str, f: &str) -> bool {
    let Some(r) = f.strip_prefix("bên ") else { return false };
    if f.chars().count() > 200 {
        return false;
    }
    let mut cs = r.chars();
    let (Some(l), rest) = (cs.next(), cs.as_str()) else { return false };
    let rest_t = rest.trim_start();
    if l.is_alphabetic() && (rest_t.starts_with(':') || (rest_t.starts_with('(') && rest_t.find("):").map(|i| i < 60).unwrap_or(false))) {
        return true;
    }
    // "BÊN MUA (BÊN A): …" / "BÊN BÁN: …": tên bên ngắn trước dấu ":", viết hoa hoặc kèm "(bên …)"
    let Some(colon) = r.find(':') else { return false };
    let head = &r[..colon];
    let words = head.split_whitespace().count();
    let upper = t.trim_start().chars().take_while(|c| *c != ':').filter(|c| c.is_alphabetic()).all(|c| !c.is_lowercase());
    words >= 1 && words <= 4 && head.chars().count() <= 40 && (head.contains("(bên ") || (upper && words <= 2))
}

/// "Địa chỉ: …", "Mã số thuế: …"
fn is_info(f: &str) -> bool {
    f.chars().count() <= 200 && f.chars().take(40).any(|c| c == ':')
}

/* ───────────────────────── Bảng chữ ký ───────────────────────── */

fn rows(tbl: &El) -> Vec<&El> {
    tbl.elements().filter(|e| e.is("tr")).collect()
}

fn cells(tr: &El) -> Vec<&El> {
    tr.elements().filter(|e| e.is("tc")).collect()
}

fn deep_has(e: &El, local: &str) -> bool {
    e.elements().any(|c| c.is(local) || deep_has(c, local))
}

fn cell_text(tc: &El) -> String {
    tc.elements().filter(|p| p.is("p")).map(plain).collect::<Vec<_>>().join("\n")
}

/// Bảng 2 cột, ≤ 4 dòng, ô đầu mỗi cột ghi "BÊN A" / "ĐẠI DIỆN BÊN B"…
pub fn is_sign_table(tbl: &El) -> bool {
    let rs = rows(tbl);
    if rs.is_empty() || rs.len() > 4 || rs.iter().any(|r| cells(r).len() != 2) {
        return false;
    }
    if deep_has(tbl, "gridSpan") || deep_has(tbl, "vMerge") || rs.iter().any(|r| cells(r).iter().any(|c| deep_has(c, "tbl"))) {
        return false;
    }
    let head: Vec<String> = cells(rs[0]).iter().map(|c| fold(&cell_text(c))).collect();
    head.iter().all(|s| s.contains("bên ") || s.starts_with("bên") || s.contains("đại diện")) && head[0] != head[1]
}

fn blank(p: &El) -> bool {
    let pt = text::para_text(p, 0).0;
    pt.chars.iter().all(|c| c.is_whitespace()) && !deep_has(p, "bookmarkStart") && !deep_has(p, "drawing") && !deep_has(p, "pict")
}

/// Dòng gạch trang trí dưới tiêu ngữ ("-------", "_____").
fn is_rule(t: &str) -> bool {
    let t = t.trim();
    t.chars().count() >= 3 && t.chars().all(|c| matches!(c, '-' | '_' | '=' | '~' | '─' | '—' | '–' | '.' | '*' | ' '))
}

/* ───────────────────────── Bảng phụ lục ───────────────────────── */

/// Bảng thuộc phần phụ lục (nằm ở trang xoay ngang, hoặc sau tiêu đề "PHỤ LỤC …"): giữ nguyên cỡ chữ và định dạng.
/// Trả về đường dẫn (từ gốc văn bản) của các bảng đó.
pub fn appendix_tables(doc: &El) -> Vec<Vec<usize>> {
    let Some(bi) = doc.children.iter().position(|c| matches!(c, Node::El(e) if e.is("body"))) else { return vec![] };
    let Node::El(body) = &doc.children[bi] else { return vec![] };
    let mut out = vec![];
    let mut after_title = false;
    for (i, c) in body.children.iter().enumerate() {
        let Node::El(e) = c else { continue };
        if e.is("p") {
            if fold(&plain(e)).starts_with("phụ lục") {
                after_title = true;
            }
        } else if e.is("tbl") {
            let s = sect_of(body, i);
            let land = s
                .and_then(|s| s.child("pgSz"))
                .map(|z| {
                    let n = |a: &str| z.attr(a).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
                    z.attr("orient").as_deref() == Some("landscape") || n("w") > n("h")
                })
                .unwrap_or(false);
            if land || after_title {
                out.push(vec![bi, i]);
            }
        }
    }
    out
}

/* ───────────────────────── Nhận vai trò từng đoạn ───────────────────────── */

pub fn roles(doc: &El, paras: &[ParaRef]) -> Vec<Role> {
    let n = paras.len();
    let mut roles = vec![Role::Body; n];
    let texts: Vec<String> = paras.iter().map(|p| plain(text::get(doc, &p.path))).collect();
    let folds: Vec<String> = texts.iter().map(|t| fold(t)).collect();
    let chars: Vec<Vec<char>> = texts.iter().map(|t| t.chars().collect()).collect();

    // bảng chữ ký
    let mut i = 0;
    while i < n {
        let Some(tp) = &paras[i].tbl else {
            i += 1;
            continue;
        };
        let mut j = i;
        while j < n && paras[j].tbl.as_ref().map(|x| x.tbl == tp.tbl).unwrap_or(false) {
            j += 1;
        }
        if is_sign_table(text::get(doc, &tp.tbl)) {
            let one_row = paras[i..j].iter().all(|p| p.tbl.as_ref().unwrap().row == 0);
            // gom theo ô
            let mut k = i;
            while k < j {
                let (row, cell) = { let t = paras[k].tbl.as_ref().unwrap(); (t.row, t.cell) };
                let mut e = k;
                while e < j && paras[e].tbl.as_ref().map(|t| (t.row, t.cell) == (row, cell)).unwrap_or(false) {
                    e += 1;
                }
                let filled: Vec<usize> = (k..e).filter(|&x| !folds[x].is_empty()).collect();
                // dòng trống (chỗ ký người soạn đặt sẵn) giữ nguyên
                for &x in &filled {
                    roles[x] = Role::Sign;
                }
                if one_row || row == 0 {
                    if one_row {
                        if let Some(&h) = filled.first() {
                            roles[h] = Role::SignHead;
                        }
                    } else {
                        for &x in &filled {
                            roles[x] = Role::SignHead;
                        }
                    }
                }
                k = e;
            }
        }
        i = j;
    }

    let free = |i: usize| !paras[i].in_tbl;
    // phần đầu: tới dòng "Căn cứ", tên một bên hoặc điều đầu tiên (tối đa 10 đoạn có chữ)
    let first_main = (0..n)
        .find(|&i| free(i) && (article(&chars[i]).is_some() || is_party(&texts[i], &folds[i]) || folds[i].starts_with("căn cứ")))
        .unwrap_or(n);
    let mut official = false;
    let mut title = false;
    let mut seen = 0;
    for i in 0..first_main {
        if !free(i) || folds[i].is_empty() || roles[i] == Role::Rule {
            continue;
        }
        seen += 1;
        if seen > 10 {
            break;
        }
        let f = &folds[i];
        if is_motto(f) {
            roles[i] = Role::Motto;
            official = true;
        } else if is_slogan(f) {
            roles[i] = Role::Slogan;
            official = true;
            if let Some(r) = (i + 1..first_main).find(|&r| free(r) && !folds[r].is_empty()) {
                if is_rule(&texts[r]) {
                    roles[i] = Role::SloganRuled;
                    roles[r] = Role::Rule;
                }
            }
        } else if !title && is_title(&texts[i], f, official) {
            roles[i] = Role::Title;
            title = true;
        } else if (official || title) && is_docno(f) {
            roles[i] = Role::DocNo;
        }
    }
    // điều khoản, các bên
    let mut in_party = false;
    for i in first_main..n {
        if !free(i) {
            continue;
        }
        let f = &folds[i];
        if article(&chars[i]).is_some() {
            roles[i] = Role::Article;
            in_party = false;
        } else if is_party(&texts[i], f) {
            roles[i] = Role::Party;
            in_party = true;
        } else if in_party && is_info(f) {
            roles[i] = Role::PartyInfo;
        } else if !f.is_empty() {
            in_party = false;
        }
    }
    roles
}

/* ───────────────────────── Định dạng theo vai trò ───────────────────────── */

fn set_jc(p: &mut El, v: &str) {
    ensure_first(p, "pPr").ensure_child("jc", PPR_ORDER).set_attr("val", v);
}

fn clear_ind(p: &mut El) {
    if let Some(x) = p.child_mut("pPr") {
        x.remove_children("ind");
    }
}

fn keep_next(p: &mut El) {
    ensure_first(p, "pPr").ensure_child("keepNext", PPR_ORDER);
}

/// Khoảng cách trước / sau đoạn (twip). None = giữ nguyên.
pub fn set_spacing(p: &mut El, before: Option<i64>, after: Option<i64>) {
    let sp = ensure_first(p, "pPr").ensure_child("spacing", PPR_ORDER);
    if let Some(b) = before {
        sp.set_attr("before", &b.to_string());
        sp.remove_attr("beforeLines");
        sp.remove_attr("beforeAutospacing");
    }
    if let Some(a) = after {
        sp.set_attr("after", &a.to_string());
        sp.remove_attr("afterLines");
        sp.remove_attr("afterAutospacing");
    }
}

fn on_flag(rpr: &mut El, name: &str) {
    rpr.ensure_child(name, RPR_ORDER).remove_attr("val");
}

fn off_flag(rpr: &mut El, name: &str) {
    rpr.ensure_child(name, RPR_ORDER).set_attr("val", "0");
}

#[derive(Default, Clone, Copy)]
struct Look {
    bold: bool,
    caps: bool,
    no_italic: bool,
    sz: Option<u32>,
}

fn look(p: &mut El, l: Look) {
    let f = &mut |r: &mut El| {
        if !r.elements().any(|x| x.is("t")) {
            return;
        }
        let rpr = ensure_first(r, "rPr");
        if l.bold {
            on_flag(rpr, "b");
            on_flag(rpr, "bCs");
        }
        if l.no_italic && rpr.child("i").map(|i| !matches!(i.attr("val").as_deref(), Some("0" | "false" | "off"))).unwrap_or(true) {
            off_flag(rpr, "i");
            off_flag(rpr, "iCs");
        }
        if l.caps {
            on_flag(rpr, "caps");
        }
        if let Some(sz) = l.sz {
            rpr.ensure_child("sz", RPR_ORDER).set_attr("val", &sz.to_string());
            rpr.ensure_child("szCs", RPR_ORDER).set_attr("val", &sz.to_string());
        }
    };
    for_runs(p, f);
}

/// Định dạng một đoạn theo vai trò. Trả về true nếu đoạn có thay đổi.
pub fn apply_role(p: &mut El, role: Role, prof: &Profile) -> bool {
    if role == Role::Body {
        return false;
    }
    let before = p.clone();
    if prof.mode == Mode::Conform {
        // giữ kiểu văn bản: chỉ sửa chỗ sai rõ ràng (căn lề, đậm); cỡ chữ, khoảng cách, thụt lề, bảng chữ ký giữ nguyên
        let bold = Look { bold: true, ..Default::default() };
        match role {
            Role::Motto | Role::Slogan | Role::Title => {
                set_jc(p, "center");
                look(p, bold);
            }
            Role::DocNo => set_jc(p, "center"),
            Role::Article | Role::Party => {
                keep_next(p);
                look(p, bold);
            }
            _ => {}
        }
        return *p != before;
    }
    // áp theo mẫu (quy chuẩn trình bày hợp đồng): chỉ căn lề, khoảng cách, đậm / hoa / bỏ nghiêng ở các dòng đặc biệt;
    // thụt lề, tab, đậm, nghiêng, gạch chân của từng cụm chữ giữ nguyên.
    let body = prof.normalize_size.then(|| (prof.size * 2.0).round() as u32);
    let after = (prof.space_after >= 0.0).then(|| (prof.space_after * 20.0).round() as i64);
    let before_body = (prof.space_before >= 0.0).then(|| (prof.space_before * 20.0).round() as i64);
    match role {
        Role::Body => {}
        Role::Motto => {
            set_jc(p, "center");
            clear_ind(p);
            set_spacing(p, Some(0), Some(0));
            look(p, Look { bold: true, caps: true, no_italic: true, sz: body });
        }
        Role::Slogan | Role::SloganRuled => {
            set_jc(p, "center");
            clear_ind(p);
            set_spacing(p, Some(0), Some(if role == Role::Slogan { 240 } else { 0 }));
            look(p, Look { bold: true, sz: body, ..Default::default() });
        }
        Role::Rule => set_spacing(p, Some(0), Some(240)),
        Role::Title => {
            set_jc(p, "center");
            clear_ind(p);
            keep_next(p);
            set_spacing(p, Some(240), Some(120));
            let sz = if prof.title_size > 0.0 { Some((prof.title_size * 2.0).round() as u32) } else { body };
            look(p, Look { bold: true, caps: true, no_italic: true, sz });
        }
        Role::DocNo => {
            set_jc(p, "center");
            clear_ind(p);
            set_spacing(p, Some(0), after);
        }
        Role::Article => {
            set_jc(p, "left");
            keep_next(p);
            set_spacing(p, Some(120), Some(120));
            look(p, Look { bold: true, caps: true, no_italic: true, sz: body });
        }
        Role::Party => {
            set_jc(p, "both");
            keep_next(p);
            set_spacing(p, before_body, after);
            for_runs(p, &mut |r: &mut El| {
                if let Some(rpr) = r.child_mut("rPr") {
                    remove_white_shd(rpr);
                }
            });
        }
        Role::PartyInfo => {}
        Role::SignHead => {
            keep_next(p);
            set_spacing(p, Some(0), Some(0));
            look(p, Look { caps: true, no_italic: true, sz: body, ..Default::default() });
        }
        Role::Sign => {
            keep_next(p);
            set_spacing(p, Some(0), Some(0));
        }
    }
    *p != before
}

/// Bỏ tô nền trắng / tự động thừa trên chữ.
fn remove_white_shd(rpr: &mut El) {
    rpr.children.retain(|c| match c {
        Node::El(x) if x.is("shd") => {
            let fill = x.attr("fill").unwrap_or_default().to_ascii_lowercase();
            !matches!(fill.as_str(), "" | "auto" | "ffffff")
        }
        _ => true,
    });
}

/* ───────────────────────── Thuộc tính bảng chữ ký ───────────────────────── */

const TRPR_ORDER: &[&str] = &[
    "cnfStyle", "divId", "gridBefore", "gridAfter", "wBefore", "wAfter", "cantSplit", "trHeight", "tblHeader",
    "tblCellSpacing", "jc", "hidden", "ins", "del", "trPrChange",
];

/// Con `local` của `parent`, chèn ngay sau các con đứng trước nó (`before`) nếu chưa có.
fn ensure_after<'a>(parent: &'a mut El, local: &str, before: &[&str]) -> &'a mut El {
    let at = match parent.children.iter().position(|c| matches!(c, Node::El(e) if e.is(local))) {
        Some(i) => i,
        None => {
            let at = parent
                .children
                .iter()
                .rposition(|c| matches!(c, Node::El(e) if before.iter().any(|b| e.is(b))))
                .map(|i| i + 1)
                .unwrap_or(0);
            parent.children.insert(at, Node::El(El::w(local)));
            at
        }
    };
    match &mut parent.children[at] {
        Node::El(e) => e,
        _ => unreachable!(),
    }
}

/// `w:sectPr` quy định phần chứa phần tử thứ `i` của thân bài: dấu ngắt phần ở đoạn đầu tiên phía sau, không có thì
/// sectPr cuối thân bài.
fn sect_of(body: &El, i: usize) -> Option<&El> {
    match sect_at(body, i) {
        Some(k) => match &body.children[k] {
            Node::El(p) => p.child("pPr").and_then(|x| x.child("sectPr")),
            _ => None,
        },
        None => body.child("sectPr"),
    }
}

/// Vị trí (trong thân bài) của đoạn mang dấu ngắt phần quy định phần tử thứ `i`; None = phần cuối (sectPr của thân bài).
pub fn sect_at(body: &El, i: usize) -> Option<usize> {
    (i..body.children.len()).find(|&k| matches!(&body.children[k], Node::El(p) if p.is("p") && p.child("pPr").and_then(|x| x.child("sectPr")).is_some()))
}

/// sectPr theo kết quả của `sect_at`.
pub fn sect_by(body: &El, at: Option<usize>) -> Option<&El> {
    match at {
        Some(k) => match &body.children[k] {
            Node::El(p) => p.child("pPr").and_then(|x| x.child("sectPr")),
            _ => None,
        },
        None => body.child("sectPr"),
    }
}

/// Bảng chữ ký: dòng không bị tách sang trang sau, đoạn có chữ ngay trước bảng giữ cùng trang với bảng. Thiết kế bảng
/// (số cột, độ rộng, viền, canh ô) giữ nguyên. Trả về số bảng chữ ký.
pub fn sign_tables(body: &mut El) -> usize {
    let idx: Vec<usize> = body
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, Node::El(e) if e.is("tbl") && is_sign_table(e)))
        .map(|(i, _)| i)
        .collect();
    for &ti in &idx {
        if let Node::El(tbl) = &mut body.children[ti] {
            for tr in tbl.elements_mut().filter(|e| e.is("tr")) {
                ensure_after(tr, "trPr", &["tblPrEx"]).ensure_child("cantSplit", TRPR_ORDER);
            }
        }
        // đoạn có chữ ngay trước bảng (thường là "Hợp đồng được lập thành … bộ"): đi cùng trang với bảng
        if let Some(Node::El(p)) = body.children[..ti]
            .iter_mut()
            .rev()
            .find(|c| matches!(c, Node::El(e) if (e.is("p") && !blank(e)) || e.is("tbl")))
        {
            if p.is("p") {
                keep_next(p);
            }
        }
    }
    idx.len()
}

/* ───────────────────── Nhãn "Địa chỉ : …" vừa cỡ chữ mới ───────────────────── */

/// Bề rộng ước lượng (twip) của chữ Times New Roman ở cỡ `half_pt` (nửa point) — đủ để biết nhãn có vừa ô không.
pub fn text_twips(s: &str, half_pt: u32, bold: bool) -> i64 {
    let em: f64 = s
        .chars()
        .map(|c| match c {
            ' ' | '\u{a0}' => 0.25,
            '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.28,
            'i' | 'l' | 'j' | 't' | 'f' | 'r' | 'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' | 'I' | '(' | ')' | '-' => 0.34,
            'm' | 'w' | 'M' | 'W' => 0.78,
            c if c.is_uppercase() => 0.72,
            _ => 0.5,
        })
        .sum();
    // 1 em = cỡ chữ (pt) = half_pt / 2 × 20 twip
    (em * half_pt as f64 * 10.0 * if bold { 1.07 } else { 1.0 }).ceil() as i64
}

fn has_bold(e: &El) -> bool {
    e.elements().any(|c| {
        (c.is("b") && !matches!(c.attr("val").as_deref(), Some("0") | Some("false") | Some("off"))) || has_bold(c)
    })
}

fn twip(e: Option<&El>, attr: &str) -> Option<i64> {
    e.and_then(|x| x.attr(attr)).and_then(|v| v.parse::<f64>().ok()).map(|v| v.round() as i64)
}

/// Ô nhãn của bảng thông tin ("Địa chỉ" | ": Số nhà 7…"): chữ nhãn nếu dòng có dạng đó.
fn label_of(tr: &El) -> Option<(String, bool)> {
    let cs = cells(tr);
    if cs.len() < 2 || twip(cs[0].child("tcPr").and_then(|p| p.child("gridSpan")), "val").unwrap_or(1) != 1 {
        return None;
    }
    let label = cell_text(cs[0]).trim().to_string();
    let value = cell_text(cs[1]);
    let n = label.chars().count();
    let ok = n > 0
        && n <= 30
        && !label.contains('\n')
        && (value.trim_start().starts_with(':') || (label.ends_with(':') && !label[..label.len() - 1].contains(':')));
    ok.then(|| (label, has_bold(cs[0])))
}

/// Bảng thông tin các bên (cột nhãn + cột giá trị): cỡ chữ lớn lên làm nhãn dài ("Tài khoản số") xuống dòng →
/// nới cột nhãn cho vừa nhãn dài nhất, lấy bớt từ cột kế bên; tổng bề rộng, số cột, ô gộp giữ nguyên. Các bảng
/// thông tin dùng chung một độ rộng cột nhãn (dấu ':' của hai bên thẳng hàng) nếu cột kế bên đủ chỗ.
/// `skip`: đường dẫn bảng không đụng tới (bảng phụ lục). Trả về số bảng đã nới.
pub fn fit_label_tables(doc: &mut El, half_pt: u32, skip: &[Vec<usize>]) -> usize {
    let Some(bi) = doc.children.iter().position(|c| matches!(c, Node::El(e) if e.is("body"))) else { return 0 };
    let Node::El(body) = &mut doc.children[bi] else { return 0 };
    // lượt 1: bề rộng cần cho từng bảng; lượt 2: nới tới mức chung
    let mut plan: Vec<(usize, Vec<i64>, i64)> = vec![];
    for (i, c) in body.children.iter().enumerate() {
        let Node::El(tbl) = c else { continue };
        if !tbl.is("tbl") || skip.contains(&vec![bi, i]) || is_sign_table(tbl) {
            continue;
        }
        // lưới bảng và lề ô
        let grid: Vec<i64> = tbl
            .child("tblGrid")
            .map(|g| g.elements().filter(|e| e.is("gridCol")).map(|e| twip(Some(e), "w").unwrap_or(0)).collect())
            .unwrap_or_default();
        if grid.len() < 2 || grid.iter().any(|w| *w <= 0) {
            continue;
        }
        let rs = rows(tbl);
        if rs.iter().any(|r| r.child("trPr").map(|p| p.child("gridBefore").is_some()).unwrap_or(false)) {
            continue;
        }
        let labels: Vec<(String, bool)> = rs.iter().filter_map(|r| label_of(r)).collect();
        let multi = rs.iter().filter(|r| cells(r).len() >= 2).count();
        if labels.len() < 2 || labels.len() * 2 < multi {
            continue;
        }
        let mar = tbl.child("tblPr").and_then(|p| p.child("tblCellMar"));
        let side = |a: &str, b: &str| {
            mar.and_then(|m| m.child(a).or_else(|| m.child(b))).and_then(|x| twip(Some(x), "w")).unwrap_or(108)
        };
        let pad = side("left", "start") + side("right", "end") + 60;
        let need = labels.iter().map(|(l, b)| text_twips(l.trim_end_matches(':').trim(), half_pt, *b)).max().unwrap_or(0) + pad;
        plan.push((i, grid, (need + 9) / 10 * 10));
    }
    let common = plan.iter().map(|p| p.2.max(p.1[0])).max().unwrap_or(0);
    let mut done = 0;
    for (i, grid, need) in plan {
        // cột giá trị còn ít nhất 1500 twip (~2,6 cm); không đủ chỗ cho mức chung thì chỉ nới vừa bảng này
        let room = grid[1] - 1500;
        let delta = if common - grid[0] <= room { common - grid[0] } else { need - grid[0] };
        if delta <= 0 || delta > room {
            continue;
        }
        let Node::El(tbl) = &mut body.children[i] else { continue };
        // lưới
        if let Some(g) = tbl.child_mut("tblGrid") {
            let mut k = 0;
            for e in g.elements_mut().filter(|e| e.is("gridCol")) {
                let w = grid[k] + if k == 0 { delta } else if k == 1 { -delta } else { 0 };
                e.set_attr("w", &w.to_string());
                k += 1;
            }
        }
        // độ rộng từng ô: ô ở cột 0 (không gộp) rộng thêm, ô bắt đầu ở cột 1 hẹp lại
        for tr in tbl.elements_mut().filter(|e| e.is("tr")) {
            let mut col = 0;
            for tc in tr.elements_mut().filter(|e| e.is("tc")) {
                let span = twip(tc.child("tcPr").and_then(|p| p.child("gridSpan")), "val").unwrap_or(1).max(1);
                let d = match (col, span) {
                    (0, 1) => delta,
                    (1, _) => -delta,
                    _ => 0,
                };
                if d != 0 {
                    if let Some(w) = tc.child_mut("tcPr").and_then(|p| p.child_mut("tcW")) {
                        let dxa = matches!(w.attr("type").as_deref(), None | Some("dxa"));
                        if let (true, Some(v)) = (dxa, w.attr("w").and_then(|v| v.parse::<i64>().ok())) {
                            w.set_attr("w", &(v + d).to_string());
                        }
                    }
                }
                col += span;
            }
        }
        done += 1;
    }
    done
}

/// "Ngân hàng\t\t: …" → (nhãn, số Tab trước dấu ':'). Phần sau dấu ':' không được có Tab.
fn tab_label(t: &str) -> Option<(String, usize)> {
    let colon = t.find(':')?;
    let (head, rest) = (&t[..colon], &t[colon + 1..]);
    let label = head.trim_end();
    let gap = &head[label.len()..];
    let tabs = gap.matches('\t').count();
    let n = label.chars().count();
    (tabs > 0 && n > 0 && n <= 30 && !label.contains('\t') && !rest.contains('\t')).then(|| (label.to_string(), tabs))
}

/// Nhóm dòng "Tên tài khoản\t: …", "Ngân hàng\t\t: …" liền nhau ở thân bài: Tab mặc định nhảy khác nhau khi cỡ chữ đổi
/// (dòng bị đẩy dài, xuống dòng, dấu ':' lệch nhau) → đặt điểm dừng Tab riêng cho từng dòng để mọi dấu ':' thẳng một
/// cột ngay sau nhãn dài nhất. Không đổi chữ, không thêm / bớt Tab. Trả về số dòng đã chỉnh.
pub fn align_label_tabs(body: &mut El, half_pt: u32) -> usize {
    // (vị trí trong body, nhãn, số tab, bắt đầu chữ, đậm)
    let mut found: Vec<(usize, String, usize, i64, bool)> = vec![];
    for (i, c) in body.children.iter().enumerate() {
        let Node::El(p) = c else { continue };
        if !p.is("p") {
            continue;
        }
        let ppr = p.child("pPr");
        if ppr.map(|x| x.child("numPr").is_some()).unwrap_or(false) {
            continue;
        }
        let Some((label, tabs)) = tab_label(&plain(p)) else { continue };
        let ind = ppr.and_then(|x| x.child("ind"));
        let left = twip(ind, "left").or_else(|| twip(ind, "start")).unwrap_or(0);
        let start = left + twip(ind, "firstLine").unwrap_or(0) - twip(ind, "hanging").unwrap_or(0);
        found.push((i, label, tabs, start, has_bold(p)));
    }
    // nhóm các dòng liền nhau (không xen đoạn nào khác)
    let mut groups: Vec<Vec<usize>> = vec![];
    for (k, f) in found.iter().enumerate() {
        match groups.last_mut() {
            Some(g) if found[*g.last().unwrap()].0 + 1 == f.0 => g.push(k),
            _ => groups.push(vec![k]),
        }
    }
    let mut done = 0;
    for g in groups.into_iter().filter(|g| g.len() >= 2) {
        let stop = g
            .iter()
            .map(|&k| found[k].3 + text_twips(&found[k].1, half_pt, found[k].4))
            .max()
            .unwrap_or(0)
            + 200;
        let stop = (stop + 49) / 50 * 50;
        for &k in &g {
            let (i, _, tabs, _, _) = &found[k];
            let Node::El(p) = &mut body.children[*i] else { continue };
            let ppr = ensure_first(p, "pPr");
            ppr.remove_children("tabs");
            let mut list = El::w("tabs");
            // n Tab → n điểm dừng sát nhau, điểm cuối đúng cột dấu ':'
            for j in 0..*tabs {
                let mut t = El::w("tab");
                t.set_attr("val", "left");
                t.set_attr("pos", &(stop - ((*tabs - 1 - j) as i64) * 20).to_string());
                list.children.push(Node::El(t));
            }
            let ppr_tabs = ppr.ensure_child("tabs", PPR_ORDER);
            *ppr_tabs = list;
            done += 1;
        }
    }
    done
}

/* ───────────────────────── Số trang ở chân trang ───────────────────────── */

fn instr_is_page(s: &str) -> bool {
    s.split_whitespace().next().map(|w| w.eq_ignore_ascii_case("PAGE")).unwrap_or(false)
}

/// Chân trang / đầu trang đã có trường số trang (PAGE)?
pub fn has_page_field(e: &El) -> bool {
    e.elements().any(|c| {
        (c.is("instrText") && instr_is_page(&c.text()))
            || (c.is("fldSimple") && c.attr("instr").map(|s| instr_is_page(&s)).unwrap_or(false))
            || has_page_field(c)
    })
}

fn field_runs(rpr: Option<&El>, instr: &str, shown: &str) -> Vec<Node> {
    let mk = |child: El| {
        let mut r = El::w("r");
        if let Some(x) = rpr {
            r.children.push(Node::El(x.clone()));
        }
        r.children.push(Node::El(child));
        Node::El(r)
    };
    let fc = |ty: &str| {
        let mut e = El::w("fldChar");
        e.set_attr("fldCharType", ty);
        e
    };
    let mut it = El::w("instrText");
    it.set_raw_attr("xml:space", "preserve");
    it.set_text(&format!(" {instr} "));
    let mut t = El::w("t");
    t.set_text(shown);
    vec![mk(fc("begin")), mk(it), mk(fc("separate")), mk(t), mk(fc("end"))]
}

/// Chỗ giữ chỗ số trang trong chữ: "Trang ???", "Page ##", "Trang xx".
fn placeholder(t: &[char]) -> Option<(usize, usize)> {
    let low: Vec<char> = t.iter().flat_map(|c| c.to_lowercase()).collect();
    if low.len() != t.len() {
        return None;
    }
    for k in 0..t.len() {
        let word = ["trang", "page"].iter().find(|w| {
            let w: Vec<char> = w.chars().collect();
            low.get(k..k + w.len()) == Some(&w[..])
        });
        let Some(w) = word else { continue };
        let mut i = k + w.chars().count();
        while i < t.len() && is_sp(t[i]) {
            i += 1;
        }
        let s = i;
        while i < t.len() && "?#_…xX".contains(t[i]) {
            i += 1;
        }
        let ph: String = t[s..i].iter().collect();
        let ok = !ph.is_empty() && (ph.contains(['?', '#', '…', '_']) || ph.chars().count() >= 2);
        let end_ok = t.get(i).map(|c| !c.is_alphanumeric()).unwrap_or(true);
        if ok && end_ok && i > s {
            return Some((s, i));
        }
    }
    None
}

/// Thay "Trang ???" bằng "Trang <số trang tự động>" và căn giữa dòng đó. Trả về true nếu có thay.
pub fn fill_page_placeholder(part: &mut El) -> bool {
    let paras = text::paragraphs(part);
    let mut done = false;
    for pr in paras.iter().rev() {
        let p = text::get_mut(part, &pr.path);
        let pt: PText = text::para_text(p, 0).0;
        let Some((s, e)) = placeholder(&pt.chars) else { continue };
        let (a, b) = (&pt.locs[s], &pt.locs[e - 1]);
        if !(s..e).all(|k| pt.locs[k].edit) || a.run != b.run || a.item != b.item {
            continue;
        }
        let (run_path, item, off_s, off_e) = (a.run.clone(), a.item, a.off, b.off + 1);
        let (parent_path, ri) = run_path.split_at(run_path.len() - 1);
        let parent = text::get_mut(p, parent_path);
        let Node::El(run) = parent.children[ri[0]].clone() else { continue };
        let rpr = run.child("rPr").cloned();
        let Node::El(tel) = &run.children[item] else { continue };
        let chars: Vec<char> = tel.text().chars().collect();
        let head: String = chars[..off_s].iter().collect();
        let tail: String = chars[off_e..].iter().collect();
        let t_with = |s: &str| {
            let mut t = tel.clone();
            t.set_text(s);
            t.set_raw_attr("xml:space", "preserve");
            Node::El(t)
        };
        let mut first = El { name: run.name.clone(), attrs: run.attrs.clone(), children: run.children[..item].to_vec() };
        if !head.is_empty() {
            first.children.push(t_with(&head));
        }
        let mut last = El { name: run.name.clone(), attrs: run.attrs.clone(), children: vec![] };
        if let Some(x) = &rpr {
            last.children.push(Node::El(x.clone()));
        }
        if !tail.is_empty() {
            last.children.push(t_with(&tail));
        }
        last.children.extend(run.children[item + 1..].iter().cloned());
        let mut repl = vec![];
        if first.elements().any(|x| !x.is("rPr")) {
            repl.push(Node::El(first));
        }
        repl.extend(field_runs(rpr.as_ref(), "PAGE", "1"));
        if last.elements().any(|x| !x.is("rPr")) {
            repl.push(Node::El(last));
        }
        parent.children.splice(ri[0]..ri[0] + 1, repl);
        set_jc(p, "center");
        clear_ind(p);
        done = true;
    }
    done
}

/// Đoạn chân trang căn giữa chỉ có số trang tự động.
pub fn page_para(font: &str, half_pt: u32) -> El {
    let mut rpr = El::w("rPr");
    let f = rpr.ensure_child("rFonts", RPR_ORDER);
    for a in ["ascii", "hAnsi", "cs", "eastAsia"] {
        f.set_attr(a, font);
    }
    rpr.ensure_child("sz", RPR_ORDER).set_attr("val", &half_pt.to_string());
    rpr.ensure_child("szCs", RPR_ORDER).set_attr("val", &half_pt.to_string());
    let mut p = El::w("p");
    set_jc(&mut p, "center");
    p.children.extend(field_runs(Some(&rpr), "PAGE", "1"));
    p
}

/* ───────────────────────── Soát đánh số ───────────────────────── */

/// Lỗi đánh số: dấu sau số điều không thống nhất, số điều không liên tục, ký hiệu mục trong một điều lẫn lộn
/// ("a)", "•", "3-" → "3.1", "3.2", "3.3"). `numbered[i]` = đoạn i dùng đánh số tự động của Word (bỏ qua).
pub fn numbering(paras: &[ParaRef], texts: &[PText], numbered: &[bool]) -> Vec<(usize, Found)> {
    let mut out = vec![];
    let free = |i: usize| !paras[i].in_tbl && !numbered[i];
    let arts: Vec<(usize, Art)> = (0..paras.len()).filter(|&i| free(i)).filter_map(|i| article(&texts[i].chars).map(|a| (i, a))).collect();
    if arts.is_empty() {
        return out;
    }
    // 1) dấu sau số điều
    let dots = arts.iter().filter(|(_, a)| matches!(a.sep, Some((_, '.')))).count();
    let colons = arts.iter().filter(|(_, a)| matches!(a.sep, Some((_, ':')))).count();
    if dots > 0 && colons > 0 {
        let dom = if colons > dots { ':' } else { '.' };
        for (i, a) in &arts {
            let Some((at, c)) = a.sep else { continue };
            if c == dom {
                continue;
            }
            let t = &texts[*i].chars;
            let wrong: String = t[a.start..=at].iter().collect();
            let mut sugg: String = t[a.start..at].iter().collect();
            sugg.push(dom);
            out.push((*i, Found {
                start: a.start,
                end: at + 1,
                wrong,
                sugg: Some(sugg),
                kind: "num",
                reason: format!("Dấu sau số điều chưa thống nhất — đa số các điều dùng \"{dom}\""),
            }));
        }
    }
    // 2) số điều liên tục
    for w in arts.windows(2) {
        let (prev, (i, a)) = (&w[0].1, &w[1]);
        if a.num != prev.num + 1 && a.num != prev.num {
            let t = &texts[*i].chars;
            out.push((*i, Found {
                start: a.start,
                end: a.num_end,
                wrong: t[a.start..a.num_end].iter().collect(),
                sugg: None,
                kind: "num",
                reason: format!("Số điều không liên tục: sau Điều {} là Điều {}", prev.num, a.num),
            }));
        }
    }
    // 3) ký hiệu mục trong từng điều
    let marks: Vec<Option<Mark>> = (0..paras.len()).map(|i| if free(i) { marker(&texts[i].chars) } else { None }).collect();
    let dot = marks.iter().flatten().find(|m| m.kind == MarkKind::Sub).map(|m| m.dot).unwrap_or(false);
    for (k, (ai, a)) in arts.iter().enumerate() {
        let end = arts.get(k + 1).map(|x| x.0).unwrap_or(paras.len());
        let items: Vec<(usize, &Mark)> = (ai + 1..end).filter_map(|i| marks[i].as_ref().map(|m| (i, m))).collect();
        let mut kinds: Vec<MarkKind> = items.iter().map(|(_, m)| m.kind).collect();
        kinds.sort_by_key(|k| *k as u8);
        kinds.dedup();
        // điều đã dùng "n.k" (ký hiệu khác có thể là mục con) hoặc chỉ một kiểu → không đụng
        if kinds.len() < 2 || kinds.contains(&MarkKind::Sub) {
            continue;
        }
        for (n, (i, m)) in items.iter().enumerate() {
            let t = &texts[*i].chars;
            let new = format!("{}.{}{}", a.num, n + 1, if dot { "." } else { "" });
            out.push((*i, Found {
                start: m.start,
                end: m.end,
                wrong: t[m.start..m.end].iter().collect(),
                sugg: Some(new.clone()),
                kind: "num",
                reason: format!("Ký hiệu mục trong Điều {} chưa thống nhất — đánh lại thành {new}", a.num),
            }));
        }
    }
    out
}
