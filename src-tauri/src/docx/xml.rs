//! Cây XML tối giản cho các phần của .docx: giữ nguyên văn bản gốc (giá trị thuộc tính và text giữ dạng đã escape,
//! comment / PI / CDATA chép nguyên) → ghi lại chỉ khác ở chỗ ta sửa.
//!
//! Tên phần tử so khớp theo tiền tố của namespace WordprocessingML trong từng phần (thường là `w`).

use quick_xml::events::Event;
use quick_xml::Reader;
use std::cell::RefCell;

pub const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    El(El),
    /// Text đã escape, đúng như trong file.
    Text(String),
    /// Comment, PI, CDATA… chép nguyên.
    Raw(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct El {
    pub name: String,
    /// Giá trị thuộc tính dạng đã escape.
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

pub struct XmlDoc {
    pub bom: bool,
    pub prolog: Vec<Node>,
    pub root: El,
    pub epilog: Vec<Node>,
}

thread_local! {
    static W: RefCell<String> = RefCell::new("w".to_string());
}

/// Đặt tiền tố `w` dùng cho phần đang xử lý (lấy từ khai báo xmlns của phần tử gốc).
pub fn use_prefix_of(root: &El) {
    let p = root
        .attrs
        .iter()
        .find(|(k, v)| k.starts_with("xmlns:") && v == W_NS)
        .map(|(k, _)| k[6..].to_string())
        .unwrap_or_else(|| "w".to_string());
    W.with(|w| *w.borrow_mut() = p);
}

/// Tên đầy đủ `w:<local>` theo tiền tố hiện hành.
pub fn wn(local: &str) -> String {
    W.with(|w| format!("{}:{}", w.borrow(), local))
}

fn is_w_name(name: &str, local: &str) -> bool {
    W.with(|w| {
        let w = w.borrow();
        name.len() == w.len() + 1 + local.len()
            && name.starts_with(w.as_str())
            && name.as_bytes()[w.len()] == b':'
            && name.ends_with(local)
    })
}

/// Phần sau dấu `:` của tên.
pub fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

impl El {
    pub fn new(name: String) -> El {
        El { name, attrs: vec![], children: vec![] }
    }
    pub fn w(local: &str) -> El {
        El::new(wn(local))
    }
    pub fn is(&self, local: &str) -> bool {
        is_w_name(&self.name, local)
    }
    pub fn local(&self) -> &str {
        local(&self.name)
    }
    /// Thuộc tính `w:<local>` (đã bỏ escape).
    pub fn attr(&self, local: &str) -> Option<String> {
        self.attrs.iter().find(|(k, _)| is_w_name(k, local)).map(|(_, v)| unescape(v))
    }
    pub fn raw_attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    /// Đặt thuộc tính theo tên đầy đủ (giá trị chưa escape).
    pub fn set_raw_attr(&mut self, name: &str, value: &str) {
        let v = escape_attr(value);
        if let Some(a) = self.attrs.iter_mut().find(|(k, _)| k == name) {
            a.1 = v;
        } else {
            self.attrs.push((name.to_string(), v));
        }
    }
    pub fn set_attr(&mut self, local: &str, value: &str) {
        let name = self
            .attrs
            .iter()
            .find(|(k, _)| is_w_name(k, local))
            .map(|(k, _)| k.clone())
            .unwrap_or_else(|| wn(local));
        self.set_raw_attr(&name, value);
    }
    pub fn remove_attr(&mut self, local: &str) -> bool {
        let n = self.attrs.len();
        self.attrs.retain(|(k, _)| !is_w_name(k, local));
        n != self.attrs.len()
    }
    pub fn elements(&self) -> impl Iterator<Item = &El> {
        self.children.iter().filter_map(|n| if let Node::El(e) = n { Some(e) } else { None })
    }
    pub fn elements_mut(&mut self) -> impl Iterator<Item = &mut El> {
        self.children.iter_mut().filter_map(|n| if let Node::El(e) = n { Some(e) } else { None })
    }
    pub fn child(&self, local: &str) -> Option<&El> {
        self.elements().find(|e| e.is(local))
    }
    pub fn child_mut(&mut self, local: &str) -> Option<&mut El> {
        self.elements_mut().find(|e| e.is(local))
    }
    /// Xoá mọi con `w:<local>`; trả về số phần tử đã xoá.
    pub fn remove_children(&mut self, local: &str) -> usize {
        let n = self.children.len();
        self.children.retain(|c| !matches!(c, Node::El(e) if e.is(local)));
        n - self.children.len()
    }
    /// Lấy con `w:<local>`; chưa có thì tạo, chèn đúng thứ tự theo schema (`order` = danh sách tên local theo thứ tự).
    pub fn ensure_child(&mut self, local: &str, order: &[&str]) -> &mut El {
        let at = match self.children.iter().position(|c| matches!(c, Node::El(e) if e.is(local))) {
            Some(i) => i,
            None => {
                let rank = order.iter().position(|o| *o == local).unwrap_or(order.len());
                let mut at = self.children.len();
                for (i, c) in self.children.iter().enumerate() {
                    if let Node::El(e) = c {
                        if let Some(r) = order.iter().position(|o| e.is(o)) {
                            if r > rank {
                                at = i;
                                break;
                            }
                        }
                    }
                }
                self.children.insert(at, Node::El(El::w(local)));
                at
            }
        };
        match &mut self.children[at] {
            Node::El(e) => e,
            _ => unreachable!(),
        }
    }
    /// Text thuần (đã bỏ escape) của các nút Text con trực tiếp.
    pub fn text(&self) -> String {
        let mut s = String::new();
        for c in &self.children {
            if let Node::Text(t) = c {
                s.push_str(&unescape(t));
            }
        }
        s
    }
    pub fn set_text(&mut self, s: &str) {
        self.children = vec![Node::Text(escape_text(s))];
    }
}

/// Đọc một phần XML thành cây.
pub fn parse(src: &str) -> Result<XmlDoc, String> {
    let (bom, src) = match src.strip_prefix('\u{feff}') {
        Some(s) => (true, s),
        None => (false, src),
    };
    let mut r = Reader::from_str(src);
    r.config_mut().trim_text(false);
    r.config_mut().check_end_names = true;
    let mut stack: Vec<El> = vec![];
    let mut prolog = vec![];
    let mut epilog = vec![];
    let mut root: Option<El> = None;
    let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    loop {
        let ev = r.read_event().map_err(|e| format!("XML hỏng ở vị trí {}: {e}", r.buffer_position()))?;
        let node = match ev {
            Event::Start(e) => {
                stack.push(el_from(&e)?);
                continue;
            }
            Event::Empty(e) => Node::El(el_from(&e)?),
            Event::End(_) => Node::El(stack.pop().ok_or("XML hỏng: thẻ đóng thừa")?),
            Event::Text(t) => Node::Text(s(&t)),
            Event::CData(t) => Node::Raw(format!("<![CDATA[{}]]>", s(&t))),
            Event::Comment(t) => Node::Raw(format!("<!--{}-->", s(&t))),
            Event::Decl(d) => Node::Raw(format!("<?{}?>", s(&d))),
            Event::PI(p) => Node::Raw(format!("<?{}?>", s(&p))),
            Event::DocType(t) => Node::Raw(format!("<!DOCTYPE {}>", s(&t))),
            Event::Eof => break,
        };
        if let Some(top) = stack.last_mut() {
            top.children.push(node);
        } else if root.is_none() {
            match node {
                Node::El(e) => root = Some(e),
                n => prolog.push(n),
            }
        } else {
            epilog.push(node);
        }
    }
    if !stack.is_empty() {
        return Err("XML hỏng: thiếu thẻ đóng".into());
    }
    let root = root.ok_or("XML rỗng")?;
    Ok(XmlDoc { bom, prolog, root, epilog })
}

fn el_from(e: &quick_xml::events::BytesStart) -> Result<El, String> {
    let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
    let mut attrs = vec![];
    for a in e.attributes().with_checks(false) {
        let a = a.map_err(|e| format!("XML hỏng (thuộc tính): {e}"))?;
        attrs.push((
            String::from_utf8_lossy(a.key.as_ref()).into_owned(),
            String::from_utf8_lossy(&a.value).into_owned(),
        ));
    }
    Ok(El { name, attrs, children: vec![] })
}

pub fn write(doc: &XmlDoc) -> String {
    let mut out = String::with_capacity(1 << 16);
    if doc.bom {
        out.push('\u{feff}');
    }
    for n in &doc.prolog {
        write_node(&mut out, n);
    }
    write_el(&mut out, &doc.root);
    for n in &doc.epilog {
        write_node(&mut out, n);
    }
    out
}

fn write_node(out: &mut String, n: &Node) {
    match n {
        Node::El(e) => write_el(out, e),
        Node::Text(t) | Node::Raw(t) => out.push_str(t),
    }
}

fn write_el(out: &mut String, e: &El) {
    out.push('<');
    out.push_str(&e.name);
    for (k, v) in &e.attrs {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        if v.contains('"') {
            out.push_str(&v.replace('"', "&quot;"));
        } else {
            out.push_str(v);
        }
        out.push('"');
    }
    if e.children.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for c in &e.children {
        write_node(out, c);
    }
    out.push_str("</");
    out.push_str(&e.name);
    out.push('>');
}

pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if let Some(j) = tail.find(';') {
            let ent = &tail[1..j];
            let ch = match ent {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(c) = ch {
                out.push(c);
                rest = &tail[j + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
}

pub fn escape_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn escape_attr(s: &str) -> String {
    escape_text(s).replace('"', "&quot;")
}

/// Kiểm tra một phần XML đọc trọn vẹn được (dùng để soát file vừa ghi).
pub fn well_formed(src: &str) -> Result<(), String> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut r = Reader::from_str(src);
    r.config_mut().check_end_names = true;
    let mut depth = 0i64;
    let mut roots = 0;
    loop {
        match r.read_event().map_err(|e| format!("vị trí {}: {e}", r.buffer_position()))? {
            Event::Start(_) => {
                if depth == 0 {
                    roots += 1;
                }
                depth += 1
            }
            Event::End(_) => depth -= 1,
            Event::Empty(_) if depth == 0 => roots += 1,
            Event::Eof => break,
            _ => {}
        }
    }
    if depth != 0 || roots != 1 {
        return Err("cấu trúc thẻ không cân".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_keeps_everything() {
        let src = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:mc="x"><!-- c --><w:body><w:p><w:r><w:t xml:space="preserve"> a &amp; b &lt;c&gt; </w:t></w:r><w:bookmarkStart w:id="0" w:name="x"/></w:p></w:body></w:document>"#;
        let d = parse(src).unwrap();
        assert_eq!(write(&d), src);
    }

    #[test]
    fn unescape_entities() {
        assert_eq!(unescape("a&amp;b&#65;&#x42;&lt;&bogus;"), "a&bAB<&bogus;");
    }
}
