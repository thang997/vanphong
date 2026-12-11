//! Bố cục hợp đồng / văn bản hành chính:
//! - nhận ra quốc hiệu, tiêu ngữ, tên văn bản, dòng số – ngày ký, tiêu đề điều, tên các bên, bảng chữ ký rồi định dạng
//!   cho thống nhất (căn lề, in đậm, chữ hoa hiển thị, cỡ chữ, khoảng cách);
//! - tách dòng ngắt (Shift+Enter) đứng trước một mục đánh số thành đoạn riêng;
//! - chân trang: thay chỗ giữ chỗ "Trang ???" bằng số trang tự động;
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
    /// Bảng chữ ký: dòng tiêu đề cột, chữ trong ô, họ tên người ký.
    SignHead,
    Sign,
    SignName,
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

/// "BÊN A:", "Bên B (Bên thuê):"
fn is_party(f: &str) -> bool {
    let Some(r) = f.strip_prefix("bên ") else { return false };
    let mut cs = r.chars();
    let (Some(l), rest) = (cs.next(), cs.as_str()) else { return false };
    if !l.is_alphabetic() || f.chars().count() > 200 {
        return false;
    }
    let rest = rest.trim_start();
    rest.starts_with(':') || (rest.starts_with('(') && rest.find("):").map(|i| i < 60).unwrap_or(false))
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

/* ───────────────────────── Tách dòng ngắt ───────────────────────── */

fn is_line_br(e: &El) -> bool {
    (e.is("br") && matches!(e.attr("type").as_deref(), None | Some("textWrapping"))) || e.is("cr")
}

fn gather(e: &El, out: &mut String) {
    for c in e.elements() {
        if c.is("t") {
            out.push_str(&c.text());
        } else if c.is("tab") {
            out.push('\t');
        } else if !c.is("pPr") && !c.is("rPr") && !text::skip_subtree(c) {
            gather(c, out);
        }
    }
}

/// Không tách đoạn có trường tự động, chỗ sửa đang theo dõi, đánh số tự động.
fn splittable(p: &El) -> bool {
    !(deep_has(p, "fldChar") || deep_has(p, "fldSimple") || deep_has(p, "ins") || deep_has(p, "del")
        || deep_has(p, "moveFrom") || deep_has(p, "moveTo")
        || p.child("pPr").map(|x| x.child("numPr").is_some()).unwrap_or(false))
}

/// Tách đoạn tại các dòng ngắt nằm trực tiếp trong run của đoạn. `pick(trước, sau)` quyết định tách ở dòng ngắt
/// nào (chữ của đoạn đứng trước và sau dòng ngắt). None = không tách chỗ nào.
fn split_para(p: &El, pick: &dyn Fn(&str, &str) -> bool) -> Option<Vec<El>> {
    // lượt 1: chữ giữa các dòng ngắt
    let mut segs = vec![String::new()];
    for c in p.elements() {
        if c.is("pPr") {
            continue;
        }
        if c.is("r") {
            for x in c.elements() {
                if is_line_br(x) {
                    segs.push(String::new());
                } else if x.is("t") {
                    segs.last_mut().unwrap().push_str(&x.text());
                } else if x.is("tab") {
                    segs.last_mut().unwrap().push('\t');
                }
            }
        } else {
            gather(c, segs.last_mut().unwrap());
        }
    }
    let picks: Vec<bool> = (1..segs.len()).map(|k| pick(&segs[k - 1], &segs[k])).collect();
    if !picks.iter().any(|x| *x) {
        return None;
    }
    // lượt 2: dựng các đoạn mới (đoạn sau chép pPr; sectPr chỉ ở đoạn cuối; bỏ mã định danh đoạn ở bản chép)
    let ppr = p.child("pPr").cloned();
    let mut ppr_head = ppr.clone();
    if let Some(x) = ppr_head.as_mut() {
        x.remove_children("sectPr");
    }
    let mk = |first: bool| {
        let attrs = if first {
            p.attrs.clone()
        } else {
            p.attrs.iter().filter(|(k, _)| !k.ends_with("paraId") && !k.ends_with("textId")).cloned().collect()
        };
        let mut e = El { name: p.name.clone(), attrs, children: vec![] };
        if let Some(x) = &ppr_head {
            e.children.push(Node::El(x.clone()));
        }
        e
    };
    let content = |r: &El| r.elements().any(|x| !x.is("rPr")) || r.children.iter().any(|n| matches!(n, Node::Text(s) if !s.trim().is_empty()));
    let mut pieces = vec![];
    let mut cur = mk(true);
    let mut k = 0;
    for c in &p.children {
        match c {
            Node::El(e) if e.is("pPr") => {}
            Node::El(r) if r.is("r") && r.elements().any(is_line_br) => {
                let rpr = r.child("rPr").cloned();
                let fresh = || {
                    let mut x = El { name: r.name.clone(), attrs: r.attrs.clone(), children: vec![] };
                    if let Some(rp) = &rpr {
                        x.children.push(Node::El(rp.clone()));
                    }
                    x
                };
                let mut piece = fresh();
                for rc in &r.children {
                    if let Node::El(x) = rc {
                        if x.is("rPr") {
                            continue;
                        }
                        if is_line_br(x) {
                            k += 1;
                            if picks[k - 1] {
                                if content(&piece) {
                                    cur.children.push(Node::El(piece));
                                }
                                pieces.push(cur);
                                cur = mk(false);
                                piece = fresh();
                                continue;
                            }
                        }
                    }
                    piece.children.push(rc.clone());
                }
                if content(&piece) {
                    cur.children.push(Node::El(piece));
                }
            }
            other => cur.children.push(other.clone()),
        }
    }
    pieces.push(cur);
    // đoạn cuối giữ nguyên pPr gốc (kể cả sectPr)
    if let (Some(orig), Some(last)) = (ppr, pieces.last_mut()) {
        if let Some(Node::El(x)) = last.children.iter_mut().find(|n| matches!(n, Node::El(e) if e.is("pPr"))) {
            *x = orig;
        }
    }
    Some(pieces)
}

fn starts_item(s: &str) -> bool {
    let t: Vec<char> = s.chars().collect();
    marker(&t).is_some() || article(&t).is_some()
}

/// Thân văn bản: "1.1 …↵1.2 …" (Shift+Enter) → mỗi mục một đoạn. Trả về số chỗ đã tách.
pub fn split_breaks(body: &mut El) -> usize {
    let mut n = 0;
    let mut out = Vec::with_capacity(body.children.len());
    for c in std::mem::take(&mut body.children) {
        if let Node::El(p) = &c {
            if p.is("p") && splittable(p) {
                if let Some(ps) = split_para(p, &|before, after| !before.trim().is_empty() && starts_item(after)) {
                    n += ps.len() - 1;
                    out.extend(ps.into_iter().map(Node::El));
                    continue;
                }
            }
        }
        out.push(c);
    }
    body.children = out;
    n
}

fn blank(p: &El) -> bool {
    let pt = text::para_text(p, 0).0;
    pt.chars.iter().all(|c| c.is_whitespace()) && !deep_has(p, "bookmarkStart") && !deep_has(p, "drawing") && !deep_has(p, "pict")
}

/// Bảng chữ ký: tách các dòng ngắt trong ô thành đoạn, bỏ dòng trống (khoảng ký tên đặt lại bằng giãn đoạn).
pub fn split_sign_cells(body: &mut El) -> usize {
    let mut n = 0;
    for tbl in body.elements_mut().filter(|e| e.is("tbl")) {
        if !is_sign_table(tbl) {
            continue;
        }
        n += 1;
        for tr in tbl.elements_mut().filter(|e| e.is("tr")) {
            for tc in tr.elements_mut().filter(|e| e.is("tc")) {
                // Chỉ bỏ dòng trống SINH RA do tách dòng ngắt; đoạn trống người soạn đặt sẵn (chỗ ký) giữ nguyên.
                let mut out = vec![];
                for c in std::mem::take(&mut tc.children) {
                    if let Node::El(p) = &c {
                        if p.is("p") && splittable(p) {
                            if let Some(ps) = split_para(p, &|_, _| true) {
                                let filled: Vec<El> = ps.iter().filter(|x| !blank(x)).cloned().collect();
                                let ps = if filled.is_empty() { vec![ps.into_iter().last().unwrap()] } else { filled };
                                out.extend(ps.into_iter().map(Node::El));
                                continue;
                            }
                        }
                    }
                    out.push(c);
                }
                tc.children = out;
            }
        }
    }
    n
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
                if one_row || row > 0 {
                    if let Some(&l) = filled.last() {
                        let short = folds[l].chars().count() <= 60 && !folds[l].starts_with('(');
                        // đã có dòng trống làm chỗ ký ngay trên họ tên → không chèn thêm khoảng
                        let spaced = l > k && folds[l - 1].is_empty();
                        if short && !spaced && roles[l] != Role::SignHead {
                            roles[l] = Role::SignName;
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
        .find(|&i| free(i) && (article(&chars[i]).is_some() || is_party(&folds[i]) || folds[i].starts_with("căn cứ")))
        .unwrap_or(n);
    let mut official = false;
    let mut title = false;
    let mut seen = 0;
    for i in 0..first_main {
        if !free(i) || folds[i].is_empty() {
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
        } else if is_party(f) {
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
    let body = prof.normalize_size.then(|| (prof.size * 2.0).round() as u32);
    let after = (prof.space_after >= 0.0).then(|| (prof.space_after * 20.0).round() as i64);
    match role {
        Role::Body => {}
        Role::Motto => {
            set_jc(p, "center");
            clear_ind(p);
            set_spacing(p, Some(0), Some(0));
            look(p, Look { bold: true, caps: true, no_italic: true, sz: body });
        }
        Role::Slogan => {
            set_jc(p, "center");
            clear_ind(p);
            set_spacing(p, Some(0), Some(240));
            look(p, Look { bold: true, caps: false, no_italic: true, sz: body });
        }
        Role::Title => {
            set_jc(p, "center");
            clear_ind(p);
            keep_next(p);
            set_spacing(p, Some(240), Some(120));
            let sz = if prof.title_size > 0.0 { Some((prof.title_size * 2.0).round() as u32) } else { None };
            look(p, Look { bold: true, caps: true, no_italic: true, sz });
        }
        Role::DocNo => {
            set_jc(p, "center");
            clear_ind(p);
            set_spacing(p, Some(0), after);
            look(p, Look { sz: body, ..Default::default() });
        }
        Role::Article => {
            set_jc(p, "left");
            clear_ind(p);
            keep_next(p);
            set_spacing(p, Some(120), after);
            look(p, Look { bold: true, caps: true, no_italic: true, sz: body });
        }
        Role::Party => {
            set_jc(p, "left");
            clear_ind(p);
            keep_next(p);
            set_spacing(p, Some(120), after);
            look(p, Look { bold: true, caps: false, no_italic: false, sz: body });
        }
        Role::PartyInfo => clear_ind(p),
        Role::SignHead => {
            set_jc(p, "center");
            clear_ind(p);
            keep_next(p);
            set_spacing(p, Some(0), Some(0));
            look(p, Look { bold: true, caps: true, no_italic: true, sz: body });
        }
        Role::Sign => {
            set_jc(p, "center");
            clear_ind(p);
            keep_next(p);
            set_spacing(p, Some(0), Some(0));
            look(p, Look { sz: body, ..Default::default() });
        }
        Role::SignName => {
            set_jc(p, "center");
            clear_ind(p);
            // chừa chỗ ký: khoảng 4 dòng
            set_spacing(p, Some(1800), Some(0));
            look(p, Look { bold: true, sz: body, ..Default::default() });
        }
    }
    *p != before
}

/* ───────────────────────── Thuộc tính bảng chữ ký ───────────────────────── */

const TBLPR_ORDER: &[&str] = &[
    "tblStyle", "tblpPr", "tblOverlap", "bidiVisual", "tblStyleRowBandSize", "tblStyleColBandSize", "tblW", "jc",
    "tblCellSpacing", "tblInd", "tblBorders", "shd", "tblLayout", "tblCellMar", "tblLook", "tblCaption", "tblDescription",
    "tblPrChange",
];
const TRPR_ORDER: &[&str] = &[
    "cnfStyle", "divId", "gridBefore", "gridAfter", "wBefore", "wAfter", "cantSplit", "trHeight", "tblHeader",
    "tblCellSpacing", "jc", "hidden", "ins", "del", "trPrChange",
];
const TCPR_ORDER: &[&str] = &[
    "cnfStyle", "tcW", "gridSpan", "hMerge", "vMerge", "tcBorders", "shd", "noWrap", "tcMar", "textDirection", "tcFitText",
    "vAlign", "hideMark", "headers", "cellIns", "cellDel", "cellMerge", "tcPrChange",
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

/// Bề rộng vùng chữ (twip) của một `w:sectPr`.
pub fn sect_width(s: Option<&El>) -> i64 {
    let int = |e: Option<&El>, a: &str| e.and_then(|x| x.attr(a)).and_then(|v| v.parse::<f64>().ok()).map(|v| v.round() as i64);
    let w = int(s.and_then(|s| s.child("pgSz")), "w").unwrap_or(11906);
    let m = s.and_then(|s| s.child("pgMar"));
    (w - int(m, "left").unwrap_or(1440).abs() - int(m, "right").unwrap_or(1440).abs()).max(2880)
}

/// `w:sectPr` quy định phần chứa phần tử thứ `i` của thân bài: dấu ngắt phần ở đoạn đầu tiên phía sau, không có thì
/// sectPr cuối thân bài.
fn sect_of(body: &El, i: usize) -> Option<&El> {
    body.children[i..]
        .iter()
        .find_map(|c| match c {
            Node::El(p) if p.is("p") => p.child("pPr").and_then(|x| x.child("sectPr")),
            _ => None,
        })
        .or_else(|| body.child("sectPr"))
}

/// Bảng chữ ký: dòng không bị tách sang trang sau, đoạn có chữ ngay trước bảng giữ cùng trang với bảng. Chỉ khi bảng
/// lệch (hai cột chênh nhau nhiều) hoặc tràn ra ngoài vùng chữ mới dàn lại: rộng bằng vùng chữ, hai cột bằng nhau,
/// căn giữa. Bảng đã cân đối thì giữ nguyên thiết kế (viền, độ rộng, canh ô). Trả về số bảng đã chỉnh.
pub fn sign_tables(body: &mut El) -> usize {
    let mut n = 0;
    let idx: Vec<usize> = body
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, Node::El(e) if e.is("tbl") && is_sign_table(e)))
        .map(|(i, _)| i)
        .collect();
    for &ti in &idx {
        let text_width = sect_width(sect_of(body, ti));
        let half = text_width / 2;
        let before = body.children[ti].clone();
        let Node::El(tbl) = &mut body.children[ti] else { continue };
        let num = |e: Option<&El>, a: &str| e.and_then(|x| x.attr(a)).and_then(|v| v.parse::<f64>().ok()).map(|v| v.round() as i64);
        let cols: Vec<i64> = tbl
            .child("tblGrid")
            .map(|g| g.elements().filter(|c| c.is("gridCol")).map(|c| num(Some(c), "w").unwrap_or(0)).collect())
            .unwrap_or_default();
        let tw = tbl.child("tblPr").and_then(|p| p.child("tblW"));
        let tbl_w = if tw.and_then(|x| x.attr("type")).as_deref() == Some("dxa") { num(tw, "w").unwrap_or(0) } else { 0 };
        let (lo, hi) = (cols.iter().copied().min().unwrap_or(0), cols.iter().copied().max().unwrap_or(0));
        let rebalance = cols.len() != 2
            || lo <= 0
            || hi * 2 > lo * 3
            || cols.iter().sum::<i64>() > text_width + 30
            || tbl_w > text_width + 30;
        if rebalance {
            {
                let pr = ensure_first(tbl, "tblPr");
                let w = pr.ensure_child("tblW", TBLPR_ORDER);
                w.set_attr("w", &text_width.to_string());
                w.set_attr("type", "dxa");
                pr.ensure_child("jc", TBLPR_ORDER).set_attr("val", "center");
                pr.remove_children("tblInd");
                pr.ensure_child("tblLayout", TBLPR_ORDER).set_attr("type", "fixed");
            }
            {
                let grid = ensure_after(tbl, "tblGrid", &["tblPr"]);
                grid.children.retain(|c| !matches!(c, Node::El(e) if e.is("gridCol")));
                for w in [half, text_width - half] {
                    let mut g = El::w("gridCol");
                    g.set_attr("w", &w.to_string());
                    grid.children.push(Node::El(g));
                }
            }
        }
        for tr in tbl.elements_mut().filter(|e| e.is("tr")) {
            ensure_after(tr, "trPr", &["tblPrEx"]).ensure_child("cantSplit", TRPR_ORDER);
            if !rebalance {
                continue;
            }
            for (ci, tc) in tr.elements_mut().filter(|e| e.is("tc")).enumerate() {
                let pr = ensure_first(tc, "tcPr");
                let w = pr.ensure_child("tcW", TCPR_ORDER);
                w.set_attr("w", &(if ci == 0 { half } else { text_width - half }).to_string());
                w.set_attr("type", "dxa");
            }
        }
        if rebalance && body.children[ti] != before {
            n += 1;
        }
        // đoạn có chữ ngay trước bảng: đi cùng trang với bảng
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
    n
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
