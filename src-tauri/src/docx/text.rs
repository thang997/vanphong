//! Duyệt đoạn văn trong document.xml và dựng "bản đồ ký tự": mỗi ký tự nhìn thấy của đoạn nằm ở run nào, phần tử
//! `w:t` nào, vị trí bao nhiêu, có được sửa không. Dùng chung cho xem trước, soát chính tả và ghi Track Changes —
//! cùng một hàm duyệt nên số thứ tự đoạn luôn khớp giữa lúc phân tích và lúc lưu.

use super::xml::{El, Node};

/// Ký tự thay cho hình, trường, ghi chú… (không sửa, không hiện ở xem trước).
pub const OBJ: char = '\u{fffc}';

#[derive(Clone, Debug)]
pub struct TblPos {
    /// Đường dẫn tới bảng ngoài cùng.
    pub tbl: Vec<usize>,
    pub row: usize,
    pub cell: usize,
}

#[derive(Clone, Debug)]
pub struct ParaRef {
    /// Chỉ số con (tính cả nút không phải phần tử) từ phần tử gốc tới `w:p`.
    pub path: Vec<usize>,
    pub in_tbl: bool,
    pub tbl: Option<TblPos>,
}

/// Phần tử không đi vào khi tìm đoạn / run (hình vẽ, hộp chữ, công thức, dữ liệu cũ của Track Changes…).
pub fn skip_subtree(e: &El) -> bool {
    let l = e.local();
    matches!(l, "drawing" | "pict" | "object" | "AlternateContent" | "txbxContent" | "sectPr")
        || l.ends_with("Change")
}

pub fn get<'a>(root: &'a El, path: &[usize]) -> &'a El {
    let mut e = root;
    for &i in path {
        e = match &e.children[i] {
            Node::El(x) => x,
            _ => panic!("đường dẫn hỏng"),
        };
    }
    e
}

pub fn get_mut<'a>(root: &'a mut El, path: &[usize]) -> &'a mut El {
    let mut e = root;
    for &i in path {
        e = match &mut e.children[i] {
            Node::El(x) => x,
            _ => panic!("đường dẫn hỏng"),
        };
    }
    e
}

/// Mọi đoạn văn theo thứ tự trong văn bản (kể cả trong bảng).
pub fn paragraphs(root: &El) -> Vec<ParaRef> {
    let mut out = vec![];
    let mut path = vec![];
    walk(root, &mut path, false, None, &mut out);
    out
}

fn walk(el: &El, path: &mut Vec<usize>, in_tbl: bool, tbl: Option<&TblPos>, out: &mut Vec<ParaRef>) {
    for (i, c) in el.children.iter().enumerate() {
        let Node::El(c) = c else { continue };
        path.push(i);
        if c.is("p") {
            out.push(ParaRef { path: path.clone(), in_tbl, tbl: tbl.cloned() });
        } else if skip_subtree(c) {
        } else if c.is("tbl") && tbl.is_none() {
            let tpath = path.clone();
            let mut row = 0;
            for (ri, r) in c.children.iter().enumerate() {
                let Node::El(r) = r else { continue };
                if !r.is("tr") {
                    continue;
                }
                path.push(ri);
                let mut cell = 0;
                for (ci, tc) in r.children.iter().enumerate() {
                    let Node::El(tc) = tc else { continue };
                    if !tc.is("tc") {
                        continue;
                    }
                    path.push(ci);
                    let pos = TblPos { tbl: tpath.clone(), row, cell };
                    walk(tc, path, true, Some(&pos), out);
                    path.pop();
                    cell += 1;
                }
                path.pop();
                row += 1;
            }
        } else {
            walk(c, path, in_tbl || c.is("tbl"), tbl, out);
        }
        path.pop();
    }
}

#[derive(Clone, Debug)]
pub struct CharLoc {
    /// Đường dẫn từ `w:p` tới `w:r` chứa ký tự (hoặc tới phần tử lạ, khi ký tự là OBJ).
    pub run: Vec<usize>,
    /// Chỉ số con trong run (`usize::MAX` nếu không thuộc run nào).
    pub item: usize,
    /// Vị trí ký tự trong `w:t`.
    pub off: usize,
    pub edit: bool,
    /// Ngay trước ký tự này có phần tử chặn (đoạn đã xoá theo dõi…) → không sửa vắt qua.
    pub barrier: bool,
}

impl CharLoc {
    pub fn container(&self) -> &[usize] {
        &self.run[..self.run.len().saturating_sub(1)]
    }
}

#[derive(Default, Debug)]
pub struct PText {
    pub chars: Vec<char>,
    pub locs: Vec<CharLoc>,
}

impl PText {
    fn push(&mut self, c: char, run: &[usize], item: usize, off: usize, edit: bool, barrier: &mut bool) {
        self.chars.push(c);
        self.locs.push(CharLoc { run: run.to_vec(), item, off, edit, barrier: *barrier });
        *barrier = false;
    }

    /// Sửa được đoạn [s, e) (hoặc chèn tại s khi s == e) mà không vắt qua chỗ cấm.
    pub fn can_edit(&self, s: usize, e: usize) -> bool {
        if s == e {
            return s > 0 && self.locs[s - 1].edit;
        }
        if e > self.locs.len() {
            return false;
        }
        let c0 = self.locs[s].container();
        (s..e).all(|i| self.locs[i].edit && self.locs[i].container() == c0 && (i == s || !self.locs[i].barrier))
    }
}

/// Dựng bản đồ ký tự của một đoạn. `depth` = độ sâu trường (field) phức hợp lúc vào đoạn; trả về độ sâu lúc ra.
pub fn para_text(p: &El, depth: i32) -> (PText, i32) {
    let mut pt = PText::default();
    let mut d = depth;
    let mut barrier = false;
    let mut path = vec![];
    inline(p, &mut path, true, &mut d, &mut barrier, &mut pt);
    (pt, d)
}

fn inline(el: &El, path: &mut Vec<usize>, edit: bool, d: &mut i32, barrier: &mut bool, pt: &mut PText) {
    for (i, c) in el.children.iter().enumerate() {
        let Node::El(c) = c else { continue };
        path.push(i);
        match c.local() {
            "r" if c.is("r") => run(c, path, edit, d, barrier, pt),
            "hyperlink" | "dir" | "bdo" => {
                *barrier = true;
                inline(c, path, edit, d, barrier, pt);
                *barrier = true;
            }
            "ins" | "moveTo" | "smartTag" | "customXml" | "fldSimple" | "sdtContent" => {
                *barrier = true;
                inline(c, path, false, d, barrier, pt);
                *barrier = true;
            }
            "sdt" => {
                *barrier = true;
                if let Some(ci) = c.children.iter().position(|n| matches!(n, Node::El(x) if x.is("sdtContent"))) {
                    path.push(ci);
                    if let Node::El(sc) = &c.children[ci] {
                        inline(sc, path, false, d, barrier, pt);
                    }
                    path.pop();
                }
                *barrier = true;
            }
            "del" | "moveFrom" => *barrier = true,
            "pPr" | "bookmarkStart" | "bookmarkEnd" | "proofErr" | "commentRangeStart" | "commentRangeEnd"
            | "permStart" | "permEnd" => {}
            _ => {
                // công thức, nội dung lạ: một ký tự chặn
                let p = path.clone();
                pt.push(OBJ, &p, usize::MAX, 0, false, barrier);
                *barrier = true;
            }
        }
        path.pop();
    }
}

fn on(e: &El) -> bool {
    !matches!(e.attr("val").as_deref(), Some("0" | "false" | "off"))
}

fn run(r: &El, path: &[usize], edit: bool, d: &mut i32, barrier: &mut bool, pt: &mut PText) {
    let hidden = r.child("rPr").and_then(|p| p.child("vanish")).map(on).unwrap_or(false);
    for (j, c) in r.children.iter().enumerate() {
        let Node::El(c) = c else { continue };
        if hidden {
            if !c.is("rPr") {
                pt.push(OBJ, path, j, 0, false, barrier);
            }
            continue;
        }
        match c.local() {
            "rPr" | "lastRenderedPageBreak" | "delText" | "delInstrText" => {}
            "t" => {
                let ok = edit && *d == 0;
                for (k, ch) in c.text().chars().enumerate() {
                    pt.push(ch, path, j, k, ok, barrier);
                }
            }
            "tab" | "ptab" => pt.push('\t', path, j, 0, false, barrier),
            "br" | "cr" => pt.push('\n', path, j, 0, false, barrier),
            "noBreakHyphen" => pt.push('-', path, j, 0, false, barrier),
            "fldChar" => {
                match c.attr("fldCharType").as_deref() {
                    Some("begin") => *d += 1,
                    Some("end") => *d = (*d - 1).max(0),
                    _ => {}
                }
                pt.push(OBJ, path, j, 0, false, barrier);
            }
            _ => pt.push(OBJ, path, j, 0, false, barrier),
        }
    }
}

/// Độ sâu trường lúc vào từng đoạn (trường như mục lục trải qua nhiều đoạn).
pub fn field_depths(root: &El, paras: &[ParaRef]) -> Vec<i32> {
    let mut d = 0;
    paras
        .iter()
        .map(|p| {
            let start = d;
            d = para_text(get(root, &p.path), start).1;
            start
        })
        .collect()
}
