//! Ghi lỗi chính tả người dùng đã duyệt vào văn bản dưới dạng Track Changes của Word (`w:del` + `w:ins`), để người
//! dùng còn Accept / Reject trong Word. Xử lý được chỗ sửa vắt qua nhiều `w:r` (Word hay cắt chữ thành nhiều run).

use super::text::{get, get_mut, para_text, PText};
use super::xml::{El, Node};

pub const AUTHOR: &str = "Văn Phòng";

pub struct Rev {
    pub next_id: u64,
    pub date: String,
}

impl Rev {
    fn mark(&mut self, local: &str) -> El {
        let mut e = El::w(local);
        e.set_attr("id", &self.next_id.to_string());
        e.set_attr("author", AUTHOR);
        e.set_attr("date", &self.date);
        self.next_id += 1;
        e
    }
}

/// Số `w:id` lớn nhất trong phần (để id của chỗ sửa không trùng).
pub fn max_id(el: &El) -> u64 {
    let mut m = el.attr("id").and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    for c in el.elements() {
        m = m.max(max_id(c));
    }
    m
}

/// Đoạn [ps, pe) của `wrong` cần thay bằng đoạn [ps, se) của `sugg` — gọn nhất có thể, nhưng sửa trong một chữ thì
/// lấy trọn chữ đó ("sử" → "xử", không phải "s" → "x").
pub fn minimal_edit(wrong: &[char], sugg: &[char]) -> (usize, usize, usize) {
    let min = wrong.len().min(sugg.len());
    let mut p = 0;
    while p < min && wrong[p] == sugg[p] {
        p += 1;
    }
    let mut q = 0;
    while q < min - p && wrong[wrong.len() - 1 - q] == sugg[sugg.len() - 1 - q] {
        q += 1;
    }
    let word = |c: char| c.is_alphanumeric();
    // mở rộng trái tới đầu chữ nếu chỗ đổi nằm giữa chữ
    let first_changed = if wrong.len() - q > p { Some(wrong[p]) } else { sugg.get(p).copied() };
    while p > 0 && word(wrong[p - 1]) && first_changed.map(word).unwrap_or(false) {
        p -= 1;
    }
    // mở rộng phải tới cuối chữ
    let last_changed = if wrong.len() - q > p { Some(wrong[wrong.len() - q - 1]) } else if sugg.len() - q > p { Some(sugg[sugg.len() - q - 1]) } else { None };
    while q > 0 && word(wrong[wrong.len() - q]) && last_changed.map(word).unwrap_or(false) {
        q -= 1;
    }
    (p, wrong.len() - q, sugg.len() - q)
}

fn content_children(run: &El) -> impl Iterator<Item = (usize, &El)> {
    run.children.iter().enumerate().filter_map(|(i, n)| match n {
        Node::El(e) if !e.is("rPr") => Some((i, e)),
        _ => None,
    })
}

fn make_t(src: Option<&El>, s: &str) -> El {
    let mut t = src.cloned().unwrap_or_else(|| El::w("t"));
    t.set_text(s);
    t.set_raw_attr("xml:space", "preserve");
    t
}

/// Cắt run (đường dẫn `run` tính từ đoạn `p`) tại ký tự `off` của con thứ `item` (một `w:t`).
fn split_run(p: &mut El, run: &[usize], item: usize, off: usize) {
    let (cpath, idx) = run.split_at(run.len() - 1);
    let idx = idx[0];
    let container = get_mut(p, cpath);
    let Node::El(orig) = std::mem::replace(&mut container.children[idx], Node::Text(String::new())) else {
        unreachable!()
    };
    let rpr = orig.child("rPr").cloned();
    let mut a = El { name: orig.name.clone(), attrs: orig.attrs.clone(), children: vec![] };
    let mut b = a.clone();
    if let Some(r) = &rpr {
        a.children.push(Node::El(r.clone()));
        b.children.push(Node::El(r.clone()));
    }
    let (mut a_has, mut b_has) = (false, false);
    for (j, n) in orig.children.into_iter().enumerate() {
        if matches!(&n, Node::El(e) if e.is("rPr")) {
            continue;
        }
        if j == item {
            if let Node::El(t) = &n {
                let chars: Vec<char> = t.text().chars().collect();
                let (l, r) = chars.split_at(off.min(chars.len()));
                if !l.is_empty() {
                    a.children.push(Node::El(make_t(Some(t), &l.iter().collect::<String>())));
                    a_has = true;
                }
                if !r.is_empty() {
                    b.children.push(Node::El(make_t(Some(t), &r.iter().collect::<String>())));
                    b_has = true;
                }
            }
        } else if j < item {
            a_has |= matches!(n, Node::El(_));
            a.children.push(n);
        } else {
            b_has |= matches!(n, Node::El(_));
            b.children.push(n);
        }
    }
    match (a_has, b_has) {
        (true, true) => {
            container.children[idx] = Node::El(a);
            container.children.insert(idx + 1, Node::El(b));
        }
        (true, false) => container.children[idx] = Node::El(a),
        _ => container.children[idx] = Node::El(b),
    }
}

/// Bảo đảm có ranh giới run ngay TRƯỚC ký tự i.
fn boundary_before(p: &mut El, pt: &PText, i: usize) {
    let loc = &pt.locs[i];
    let run = get(p, &loc.run);
    let first = content_children(run).next().map(|(j, _)| j);
    if loc.off == 0 && first == Some(loc.item) {
        return;
    }
    let (r, item, off) = (loc.run.clone(), loc.item, loc.off);
    split_run(p, &r, item, off);
}

/// Bảo đảm có ranh giới run ngay SAU ký tự i.
fn boundary_after(p: &mut El, pt: &PText, i: usize) {
    let loc = &pt.locs[i];
    let run = get(p, &loc.run);
    let last = content_children(run).last().map(|(j, _)| j);
    let len = match &run.children[loc.item] {
        Node::El(t) => t.text().chars().count(),
        _ => 0,
    };
    if loc.off + 1 == len && last == Some(loc.item) {
        return;
    }
    let (r, item, off) = (loc.run.clone(), loc.item, loc.off + 1);
    split_run(p, &r, item, off);
}

fn ins_run(rpr: Option<&El>, s: &str) -> El {
    let mut r = El::w("r");
    if let Some(rp) = rpr {
        let mut rp = rp.clone();
        rp.remove_children("rPrChange");
        r.children.push(Node::El(rp));
    }
    r.children.push(Node::El(make_t(None, s)));
    r
}

const MARKERS: &[&str] = &["bookmarkStart", "bookmarkEnd", "proofErr", "commentRangeStart", "commentRangeEnd", "permStart", "permEnd"];

/// Thay ký tự [es, ee) của đoạn bằng `ins`, ghi dạng Track Changes.
pub fn apply(p: &mut El, depth: i32, es: usize, ee: usize, ins: &str, rev: &mut Rev) -> Result<(), String> {
    let pt = para_text(p, depth).0;
    if !pt.can_edit(es, ee) {
        return Err("chỗ này không sửa tự động được".into());
    }
    if es == ee {
        if ins.is_empty() {
            return Ok(());
        }
        boundary_after(p, &pt, es - 1);
        let pt = para_text(p, depth).0;
        let loc = &pt.locs[es - 1];
        let (cpath, idx) = loc.run.split_at(loc.run.len() - 1);
        let rpr = get(p, &loc.run).child("rPr").cloned();
        let mut w = rev.mark("ins");
        w.children.push(Node::El(ins_run(rpr.as_ref(), ins)));
        get_mut(p, cpath).children.insert(idx[0] + 1, Node::El(w));
        return Ok(());
    }
    boundary_after(p, &pt, ee - 1);
    let pt = para_text(p, depth).0;
    boundary_before(p, &pt, es);
    let pt = para_text(p, depth).0;
    let first = pt.locs[es].run.clone();
    let last = pt.locs[ee - 1].run.clone();
    let cpath = first[..first.len() - 1].to_vec();
    let (a, b) = (first[first.len() - 1], last[last.len() - 1]);
    let container = get_mut(p, &cpath);
    // chỉ được có run và các mốc (bookmark, comment…) trong khoảng
    for n in &container.children[a..=b] {
        if let Node::El(e) = n {
            if !e.is("r") && !MARKERS.iter().any(|m| e.is(m)) {
                return Err("chỗ sửa vắt qua phần tử đặc biệt".into());
            }
        }
    }
    let rpr = match &container.children[a] {
        Node::El(r) => r.child("rPr").cloned(),
        _ => None,
    };
    let old: Vec<Node> = container.children.drain(a..=b).collect();
    let mut out: Vec<Node> = vec![];
    let mut group: Option<El> = None;
    for n in old {
        match n {
            Node::El(mut r) if r.is("r") => {
                for c in r.elements_mut() {
                    if c.is("t") {
                        c.name = super::xml::wn("delText");
                        c.set_raw_attr("xml:space", "preserve");
                    } else if c.is("instrText") {
                        c.name = super::xml::wn("delInstrText");
                    }
                }
                group.get_or_insert_with(|| rev.mark("del")).children.push(Node::El(r));
            }
            other => {
                if let Some(g) = group.take() {
                    out.push(Node::El(g));
                }
                out.push(other);
            }
        }
    }
    if let Some(g) = group.take() {
        out.push(Node::El(g));
    }
    // chèn chữ mới ngay sau phần đã xoá cuối cùng
    if !ins.is_empty() {
        let at = out.iter().rposition(|n| matches!(n, Node::El(e) if e.is("del"))).map(|i| i + 1).unwrap_or(out.len());
        let mut w = rev.mark("ins");
        w.children.push(Node::El(ins_run(rpr.as_ref(), ins)));
        out.insert(at, Node::El(w));
    }
    for (k, n) in out.into_iter().enumerate() {
        container.children.insert(a + k, n);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me(w: &str, s: &str) -> (String, String) {
        let w: Vec<char> = w.chars().collect();
        let s: Vec<char> = s.chars().collect();
        let (p, we, se) = minimal_edit(&w, &s);
        (w[p..we].iter().collect(), s[p..se].iter().collect())
    }

    #[test]
    fn minimal() {
        assert_eq!(me("sử lý", "xử lý"), ("sử".into(), "xử".into()));
        assert_eq!(me("trả trả", "trả"), (" trả".into(), "".into()));
        assert_eq!(me("bên  cùng", "bên cùng"), (" ".into(), "".into()));
        assert_eq!(me("tháng,kể", "tháng, kể"), ("".into(), " ".into()));
        assert_eq!(me("nghiã", "nghĩa"), ("nghiã".into(), "nghĩa".into()));
    }
}
