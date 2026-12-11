//! Soát văn bản Word (.docx): chuẩn hoá định dạng theo mẫu + soát chính tả; lỗi người dùng duyệt được ghi vào bản
//! sao dưới dạng Track Changes. Không bao giờ ghi đè file gốc.
//!
//! - `xml`    — cây XML giữ nguyên văn bản gốc
//! - `text`   — duyệt đoạn + bản đồ ký tự (đoạn nào, run nào, sửa được không)
//! - `format` — mẫu định dạng và chuẩn hoá (không đổi ký tự nào)
//! - `spell`  — luật chính tả tiếng Việt
//! - `track`  — ghi chỗ sửa dạng `w:del` / `w:ins`

pub mod appendix;
mod format;
mod layout;
mod spell;
mod text;
mod track;
mod xml;
mod xlsx;

pub use format::Profile;
use format::{Change, Styles};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use text::{PText, ParaRef};
use xml::{El, XmlDoc};

/* ───────────────────────── Gói .docx ───────────────────────── */

struct Package {
    bytes: Arc<Vec<u8>>,
    main: String,
    styles: Option<String>,
    /// Đầu trang, chân trang, chú thích, đánh số.
    others: Vec<String>,
    parts: BTreeMap<String, XmlDoc>,
    original: HashMap<String, String>,
    theme: (String, String),
    /// Quan hệ của phần chính: (tên mục trong zip, nội dung gốc nếu có).
    rels: (String, Option<String>),
    /// Chân trang: (rId, tên mục).
    footers: Vec<(String, String)>,
    /// Tên mọi mục trong zip.
    names: HashSet<String>,
    /// Mục ghi thẳng (thêm mới hoặc thay nguyên): quan hệ, [Content_Types].xml, chân trang mới.
    extra: BTreeMap<String, String>,
}

const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn dir_of(p: &str) -> &str {
    p.rfind('/').map(|i| &p[..=i]).unwrap_or("")
}

/// Ghép đường dẫn đích của quan hệ (tương đối với thư mục `base`) thành tên mục trong zip.
fn resolve(base: &str, target: &str) -> String {
    let joined = if let Some(abs) = target.strip_prefix('/') { abs.to_string() } else { format!("{base}{target}") };
    let mut out: Vec<&str> = vec![];
    for seg in joined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            s => out.push(s),
        }
    }
    out.join("/")
}

fn find_local<'a>(e: &'a El, local: &str) -> Option<&'a El> {
    if e.local() == local {
        return Some(e);
    }
    e.elements().find_map(|c| find_local(c, local))
}

fn theme_fonts(src: &str) -> (String, String) {
    let font = |doc: &XmlDoc, which: &str| {
        find_local(&doc.root, which)
            .and_then(|f| f.elements().find(|c| c.local() == "latin"))
            .and_then(|l| l.raw_attr("typeface").map(xml::unescape))
            .filter(|s| !s.is_empty())
    };
    match xml::parse(src) {
        Ok(d) => (
            font(&d, "minorFont").unwrap_or_else(|| "Calibri".into()),
            font(&d, "majorFont").unwrap_or_else(|| "Calibri Light".into()),
        ),
        Err(_) => ("Calibri".into(), "Calibri Light".into()),
    }
}

/// Tên phần đầu trang / chân trang ("word/header1.xml", "word/footer2.xml").
fn is_header_footer(name: &str) -> bool {
    let f = name.rsplit('/').next().unwrap_or(name);
    f.starts_with("header") || f.starts_with("footer")
}

impl Package {
    fn load(bytes: Arc<Vec<u8>>) -> Result<Package, String> {
        if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
            return Err("File này đang được đặt mật khẩu hoặc là định dạng Word cũ (.doc). Hãy mở bằng Word, \
                        bỏ mật khẩu hoặc lưu lại dạng .docx rồi thử lại."
                .into());
        }
        let bad = || "File không phải văn bản Word (.docx) hoặc đã bị hỏng.".to_string();
        let mut zip = zip::ZipArchive::new(Cursor::new(&bytes[..])).map_err(|_| bad())?;
        let mut read = |name: &str| -> Option<String> {
            let mut f = zip.by_name(name).ok()?;
            let mut s = String::new();
            f.read_to_string(&mut s).ok()?;
            Some(s)
        };
        let rels = xml::parse(&read("_rels/.rels").ok_or_else(bad)?).map_err(|_| bad())?;
        let main = rels
            .root
            .elements()
            .find(|r| r.raw_attr("Type").map(|t| t.ends_with("/officeDocument")).unwrap_or(false))
            .and_then(|r| r.raw_attr("Target").map(xml::unescape))
            .map(|t| resolve("", &t))
            .ok_or_else(bad)?;
        let base = dir_of(&main).to_string();
        let file = main[base.len()..].to_string();
        let mut styles = None;
        let mut others = vec![];
        let mut theme = None;
        let mut footers = vec![];
        let rels_name = format!("{base}_rels/{file}.rels");
        let rels_src = read(&rels_name);
        if let Some(r) = &rels_src {
            let r = xml::parse(r).map_err(|_| bad())?;
            for rel in r.root.elements() {
                if rel.raw_attr("TargetMode") == Some("External") {
                    continue;
                }
                let (Some(ty), Some(target)) = (rel.raw_attr("Type"), rel.raw_attr("Target")) else { continue };
                let path = resolve(&base, &xml::unescape(target));
                let kind = ty.rsplit('/').next().unwrap_or("");
                if kind == "footer" {
                    footers.push((xml::unescape(rel.raw_attr("Id").unwrap_or("")), path.clone()));
                }
                match kind {
                    "styles" => styles = Some(path),
                    "header" | "footer" | "footnotes" | "endnotes" | "numbering" => others.push(path),
                    "theme" => theme = Some(path),
                    _ => {}
                }
            }
        }
        let mut parts = BTreeMap::new();
        let mut original = HashMap::new();
        let mut names = vec![main.clone()];
        names.extend(styles.iter().cloned());
        names.extend(others.iter().cloned());
        for n in &names {
            let Some(src) = read(n) else { continue };
            let doc = xml::parse(&src).map_err(|e| format!("Phần {n} của file bị hỏng: {e}"))?;
            parts.insert(n.clone(), doc);
            original.insert(n.clone(), src);
        }
        let theme = theme
            .and_then(|t| read(&t))
            .map(|s| theme_fonts(&s))
            .unwrap_or_else(|| ("Calibri".into(), "Calibri Light".into()));
        let docroot = &parts.get(&main).ok_or_else(bad)?.root;
        if docroot.attrs.iter().any(|(_, v)| v.contains("purl.oclc.org/ooxml/wordprocessingml")) {
            return Err("File lưu theo chuẩn \"Strict Open XML\" — chưa hỗ trợ. Hãy mở bằng Word và lưu lại kiểu \
                        \"Word Document (.docx)\" thông thường."
                .into());
        }
        let styles = styles.filter(|s| parts.contains_key(s));
        others.retain(|o| parts.contains_key(o));
        footers.retain(|(_, p)| parts.contains_key(p));
        let names = zip.file_names().map(|s| s.to_string()).collect();
        Ok(Package {
            bytes,
            main,
            styles,
            others,
            parts,
            original,
            theme,
            rels: (rels_name, rels_src),
            footers,
            names,
            extra: BTreeMap::new(),
        })
    }

    fn doc(&self) -> &El {
        &self.parts[&self.main].root
    }

    fn doc_mut(&mut self) -> &mut El {
        &mut self.parts.get_mut(&self.main).unwrap().root
    }

    /// Số trang tự động ở chân trang. Trả về nhãn thay đổi (nếu có).
    fn page_numbers(&mut self, p: &Profile) -> Option<String> {
        if !p.page_numbers {
            return None;
        }
        let (mut has, mut filled) = (false, false);
        for (_, path) in &self.footers {
            let Some(d) = self.parts.get_mut(path) else { continue };
            xml::use_prefix_of(&d.root);
            if layout::has_page_field(&d.root) {
                has = true;
            } else if layout::fill_page_placeholder(&mut d.root) {
                filled = true;
                has = true;
            }
        }
        if filled {
            return Some("Chân trang: thay chỗ \"Trang ???\" bằng số trang tự động".into());
        }
        if has {
            return None;
        }
        let sz = ((p.size - 1.0).max(10.0) * 2.0).round() as u32;
        let main = self.main.clone();
        // chân trang mặc định các phần đang dùng
        let mut used: Vec<String> = vec![];
        let mut n_sect = 0;
        {
            let doc = &mut self.parts.get_mut(&main)?.root;
            xml::use_prefix_of(doc);
            let w = xml::wn("");
            each_sect(doc, &mut |s| {
                n_sect += 1;
                let rid = s
                    .elements()
                    .filter(|r| r.is("footerReference") && r.attr("type").as_deref().unwrap_or("default") == "default")
                    .find_map(|r| r.attrs.iter().find(|(k, _)| k.ends_with(":id") && !k.starts_with(&w)).map(|(_, v)| xml::unescape(v)));
                if let Some(r) = rid {
                    used.push(r);
                }
            });
        }
        if n_sect == 0 {
            return None;
        }
        if !used.is_empty() {
            // đã có chân trang nhưng chưa có số trang → thêm một dòng số trang
            let mut done = false;
            for (rid, path) in self.footers.clone() {
                if !used.contains(&rid) {
                    continue;
                }
                let Some(d) = self.parts.get_mut(&path) else { continue };
                xml::use_prefix_of(&d.root);
                d.root.children.push(xml::Node::El(layout::page_para(&p.font, sz)));
                done = true;
            }
            return done.then(|| "Thêm số trang tự động vào chân trang".into());
        }
        // chưa có chân trang → tạo mới
        let base = dir_of(&main).to_string();
        let rels_src = self.rels.1.clone().unwrap_or_else(|| {
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>".into()
        });
        let ct_src = self.raw_entry("[Content_Types].xml")?;
        let k = (1..).find(|k| !self.names.contains(&format!("{base}footer{k}.xml"))).unwrap();
        let file = format!("footer{k}.xml");
        let rid = (1..).map(|k| format!("rIdVp{k}")).find(|r| !rels_src.contains(&format!("\"{r}\""))).unwrap();
        let rel = format!("<Relationship Id=\"{rid}\" Type=\"{REL_NS}/footer\" Target=\"{file}\"/>");
        let ct = format!("<Override PartName=\"/{base}{file}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>");
        let (Some(ri), Some(ci)) = (rels_src.rfind("</Relationships>"), ct_src.rfind("</Types>")) else { return None };
        let doc = &mut self.parts.get_mut(&main)?.root;
        xml::use_prefix_of(doc);
        let rel_prefix = doc
            .attrs
            .iter()
            .find(|(k, v)| k.starts_with("xmlns:") && v == REL_NS)
            .map(|(k, _)| k[6..].to_string());
        // phần tử footerReference trong mọi sectPr
        let rp = match rel_prefix {
            Some(x) => x,
            None => {
                let x = if doc.attrs.iter().any(|(k, _)| k == "xmlns:r") { "vpr" } else { "r" };
                doc.attrs.push((format!("xmlns:{x}"), REL_NS.into()));
                x.to_string()
            }
        };
        each_sect(doc, &mut |s| {
            let mut fr = El::w("footerReference");
            fr.set_attr("type", "default");
            fr.set_raw_attr(&format!("{rp}:id"), &rid);
            let at = s
                .children
                .iter()
                .rposition(|c| matches!(c, xml::Node::El(e) if e.is("headerReference") || e.is("footerReference")))
                .map(|i| i + 1)
                .unwrap_or(0);
            s.children.insert(at, xml::Node::El(fr));
        });
        let probe = El::new("w:ftr".into());
        xml::use_prefix_of(&probe);
        let para = layout::page_para(&p.font, sz);
        let body = xml::write(&XmlDoc { bom: false, prolog: vec![], root: para, epilog: vec![] });
        let footer = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<w:ftr xmlns:w=\"{}\" xmlns:r=\"{REL_NS}\">{body}</w:ftr>",
            xml::W_NS
        );
        self.extra.insert(format!("{base}{file}"), footer);
        self.extra.insert(self.rels.0.clone(), format!("{}{rel}{}", &rels_src[..ri], &rels_src[ri..]));
        self.extra.insert("[Content_Types].xml".into(), format!("{}{ct}{}", &ct_src[..ci], &ct_src[ci..]));
        Some("Thêm chân trang có số trang tự động (căn giữa)".into())
    }

    fn raw_entry(&self, name: &str) -> Option<String> {
        let mut zip = zip::ZipArchive::new(Cursor::new(&self.bytes[..])).ok()?;
        let mut f = zip.by_name(name).ok()?;
        let mut s = String::new();
        f.read_to_string(&mut s).ok()?;
        Some(s)
    }

    fn format(&mut self, p: &Profile) -> (Vec<Change>, format::Tally) {
        let footer = self.page_numbers(p);
        let mut document = None;
        let mut styles = None;
        let mut others = vec![];
        for (name, d) in self.parts.iter_mut() {
            if *name == self.main {
                document = Some(&mut d.root);
            } else if Some(name) == self.styles.as_ref() {
                styles = Some(&mut d.root);
            } else if self.others.contains(name) && !is_header_footer(name) {
                // đầu trang, chân trang (logo, số trang): giữ nguyên
                others.push(&mut d.root);
            }
        }
        format::apply(format::Parts { document: document.unwrap(), styles, others, footer }, self.theme.clone(), p)
    }

    fn write_zip(&self) -> Result<Vec<u8>, String> {
        let err = |e: zip::result::ZipError| format!("Không ghi được file: {e}");
        let mut src = zip::ZipArchive::new(Cursor::new(&self.bytes[..])).map_err(err)?;
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for i in 0..src.len() {
            let f = src.by_index_raw(i).map_err(err)?;
            let name = f.name().to_string();
            if let Some(s) = self.extra.get(&name) {
                drop(f);
                w.start_file(name, opts).map_err(err)?;
                w.write_all(s.as_bytes()).map_err(|e| e.to_string())?;
                continue;
            }
            if let Some(doc) = self.parts.get(&name) {
                let s = xml::write(doc);
                if self.original.get(&name) != Some(&s) {
                    drop(f);
                    w.start_file(name, opts).map_err(err)?;
                    w.write_all(s.as_bytes()).map_err(|e| e.to_string())?;
                    continue;
                }
            }
            w.raw_copy_file(f).map_err(err)?;
        }
        for (name, s) in &self.extra {
            if !self.names.contains(name) {
                w.start_file(name.as_str(), opts).map_err(err)?;
                w.write_all(s.as_bytes()).map_err(|e| e.to_string())?;
            }
        }
        Ok(w.finish().map_err(err)?.into_inner())
    }
}

/// Mọi `w:sectPr` của văn bản (cuối thân bài và trong dấu đoạn).
fn each_sect(e: &mut El, f: &mut dyn FnMut(&mut El)) {
    for c in e.elements_mut() {
        if c.is("sectPr") {
            f(c);
        } else if c.is("body") || c.is("p") || c.is("pPr") || c.is("sdt") || c.is("sdtContent") {
            each_sect(c, f);
        }
    }
}

/// Đọc lại file vừa ghi: zip mở được, mọi phần XML đọc trọn vẹn, phân tích lại được.
fn validate(bytes: &[u8]) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().to_string();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let mut s = String::new();
            f.read_to_string(&mut s).map_err(|e| format!("{name}: {e}"))?;
            xml::well_formed(&s).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Package::load(Arc::new(bytes.to_vec())).map(|_| ())
}

/* ───────────────────────── Phân tích ───────────────────────── */

#[derive(Clone, Debug)]
struct Issue {
    id: String,
    para: usize,
    start: usize,
    end: usize,
    wrong: String,
    sugg: Option<String>,
    kind: &'static str,
    reason: String,
    fixable: bool,
    /// Chỗ sửa gọn nhất: thay ký tự [.0, .1) của đoạn bằng chuỗi .2.
    edit: (usize, usize, String),
}

struct Analysis {
    pkg: Package,
    changes: Vec<Change>,
    tally: format::Tally,
    paras: Vec<ParaRef>,
    depths: Vec<i32>,
    texts: Vec<PText>,
    issues: Vec<Issue>,
}

fn analyze_pkg(mut pkg: Package, profile: &Profile) -> Analysis {
    let (changes, tally) = pkg.format(profile);
    let root = pkg.doc();
    xml::use_prefix_of(root);
    let paras = text::paragraphs(root);
    let depths = text::field_depths(root, &paras);
    let mut texts = vec![];
    let mut issues = vec![];
    let mut numbered = vec![];
    for (i, pr) in paras.iter().enumerate() {
        let p = text::get(root, &pr.path);
        numbered.push(p.child("pPr").and_then(|x| x.child("numPr")).is_some());
        let pt = text::para_text(p, depths[i]).0;
        for f in spell::check(&pt.chars) {
            if let Some(is) = make_issue(i, &pt, f) {
                issues.push(is);
            }
        }
        texts.push(pt);
    }
    if profile.contract_layout {
        for (i, f) in layout::numbering(&paras, &texts, &numbered) {
            if let Some(is) = make_issue(i, &texts[i], f) {
                issues.push(is);
            }
        }
        issues.sort_by(|a, b| a.para.cmp(&b.para).then(a.start.cmp(&b.start)));
    }
    Analysis { pkg, changes, tally, paras, depths, texts, issues }
}

fn make_issue(i: usize, pt: &PText, f: spell::Found) -> Option<Issue> {
    if !(f.start..f.end).all(|k| pt.locs[k].edit) {
        return None; // trong trường tự động, chỗ đang theo dõi thay đổi… → không báo
    }
    let (edit, fixable) = match &f.sugg {
        Some(s) => {
            let w: Vec<char> = f.wrong.chars().collect();
            let s: Vec<char> = s.chars().collect();
            let (p, we, se) = track::minimal_edit(&w, &s);
            let e = (f.start + p, f.start + we, s[p..se].iter().collect::<String>());
            let ok = pt.can_edit(e.0, e.1);
            (e, ok)
        }
        None => ((f.start, f.start, String::new()), false),
    };
    Some(Issue {
        id: format!("{}-{}-{}", i, f.start, f.kind),
        para: i,
        start: f.start,
        end: f.end,
        wrong: f.wrong,
        sugg: f.sugg,
        kind: f.kind,
        reason: f.reason,
        fixable,
        edit,
    })
}

#[derive(Serialize, Debug)]
pub struct PRun {
    t: String,
    b: bool,
    i: bool,
    u: bool,
    /// Hiện chữ hoa (`w:caps`).
    c: bool,
    sz: f32,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PPara {
    i: usize,
    align: &'static str,
    heading: bool,
    list: bool,
    runs: Vec<PRun>,
}

#[derive(Serialize, Debug)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Block {
    P(PPara),
    Table {
        rows: Vec<Vec<Vec<PPara>>>,
        /// Bảng có kẻ viền (bảng ẩn viền dùng để dàn trang thì không).
        borders: bool,
        /// Độ rộng cột (tỉ lệ %, theo `w:tblGrid`).
        cols: Vec<f32>,
        /// Thông tin từng ô (theo dòng / ô): gộp, màu nền, canh dọc.
        cells: Vec<Vec<CellInfo>>,
    },
    /// Bắt đầu một phần trang (khổ, hướng, lề — mm); các khối sau thuộc phần này.
    Section { width: f32, landscape: bool, margins: [f32; 4] },
}

/// Bảng có viền không: `w:tblBorders` của bảng, không có thì của kiểu bảng (styles.xml).
fn table_borders(tbl: &El, styles: Option<&El>) -> bool {
    let visible = |b: &El| b.elements().any(|x| !matches!(x.attr("val").as_deref(), Some("none" | "nil") | None));
    // viền kẻ trên từng ô (bảng chép từ Excel)
    let cell_borders = tbl
        .elements()
        .filter(|r| r.is("tr"))
        .flat_map(|r| r.elements().filter(|c| c.is("tc")))
        .any(|tc| tc.child("tcPr").and_then(|p| p.child("tcBorders")).map(|b| visible(b)).unwrap_or(false));
    if cell_borders {
        return true;
    }
    let pr = tbl.child("tblPr");
    if let Some(b) = pr.and_then(|p| p.child("tblBorders")) {
        return visible(b);
    }
    let Some(id) = pr.and_then(|p| p.child("tblStyle")).and_then(|x| x.attr("val")) else { return false };
    let mut cur = Some(id);
    for _ in 0..10 {
        let Some(c) = cur else { break };
        let st = styles.and_then(|r| r.elements().find(|e| e.is("style") && e.attr("styleId").as_deref() == Some(c.as_str())));
        let Some(st) = st else { return c == "TableGrid" };
        if let Some(b) = st.child("tblPr").and_then(|p| p.child("tblBorders")) {
            return visible(b);
        }
        cur = st.child("basedOn").and_then(|b| b.attr("val"));
    }
    false
}

#[derive(Serialize, Debug, PartialEq)]
pub struct CellInfo {
    /// Số cột gộp ngang.
    span: u32,
    /// Số dòng gộp dọc; 0 = ô bị gộp vào ô phía trên (không vẽ).
    rows: u32,
    /// Màu nền ("E2EFDA"); None = không tô.
    fill: Option<String>,
    /// Canh dọc: "center" | "bottom"; None = trên.
    valign: Option<String>,
}

/// Phần trang của sectPr: (bề rộng mm, ngang?, lề trên / phải / dưới / trái mm).
fn section_info(s: Option<&El>) -> (f32, bool, [f32; 4]) {
    let n = |e: Option<&El>, a: &str| e.and_then(|x| x.attr(a)).and_then(|v| v.parse::<f64>().ok());
    let sz = s.and_then(|s| s.child("pgSz"));
    let (w, h) = (n(sz, "w").unwrap_or(11906.0), n(sz, "h").unwrap_or(16838.0));
    let land = sz.and_then(|z| z.attr("orient")).as_deref() == Some("landscape") || w > h;
    let m = s.and_then(|s| s.child("pgMar"));
    let mm = |v: f64| (v.abs() * 25.4 / 1440.0) as f32;
    let side = |a: &str| mm(n(m, a).unwrap_or(1440.0));
    let gutter = mm(n(m, "gutter").unwrap_or(0.0));
    (mm(w), land, [side("top"), side("right"), side("bottom"), side("left") + gutter])
}

/// Ô của bảng: gộp (`w:gridSpan`, `w:vMerge`), màu nền, canh dọc. Xem `Block::Table::cells`.
fn table_cells(tbl: &El) -> Vec<Vec<CellInfo>> {
    let spans = table_spans(tbl);
    tbl.elements()
        .filter(|e| e.is("tr"))
        .zip(spans)
        .map(|(tr, sp)| {
            tr.elements()
                .filter(|e| e.is("tc"))
                .zip(sp)
                .map(|(tc, [span, rows])| {
                    let pr = tc.child("tcPr");
                    let fill = pr
                        .and_then(|p| p.child("shd"))
                        .and_then(|s| s.attr("fill"))
                        .filter(|f| f.len() == 6 && f.chars().all(|c| c.is_ascii_hexdigit()) && !f.eq_ignore_ascii_case("ffffff"));
                    let valign = pr.and_then(|p| p.child("vAlign")).and_then(|v| v.attr("val")).filter(|v| v == "center" || v == "bottom");
                    CellInfo { span, rows, fill, valign }
                })
                .collect()
        })
        .collect()
}

/// Ô gộp của bảng: `w:gridSpan` (ngang), `w:vMerge` (dọc) → [số cột, số dòng].
fn table_spans(tbl: &El) -> Vec<Vec<[u32; 2]>> {
    let rows: Vec<&El> = tbl.elements().filter(|e| e.is("tr")).collect();
    // (cột bắt đầu, số cột, kiểu gộp dọc: 0 không, 1 bắt đầu, 2 nối tiếp)
    let grid: Vec<Vec<(usize, usize, u8)>> = rows
        .iter()
        .map(|tr| {
            let mut col = tr
                .child("trPr")
                .and_then(|p| p.child("gridBefore"))
                .and_then(|g| g.attr("val"))
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            tr.elements()
                .filter(|e| e.is("tc"))
                .map(|tc| {
                    let pr = tc.child("tcPr");
                    let span = pr.and_then(|p| p.child("gridSpan")).and_then(|g| g.attr("val")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).max(1);
                    let vm = match pr.and_then(|p| p.child("vMerge")) {
                        None => 0,
                        Some(v) if v.attr("val").as_deref() == Some("restart") => 1,
                        Some(_) => 2,
                    };
                    let c = (col, span, vm);
                    col += span;
                    c
                })
                .collect()
        })
        .collect();
    grid.iter()
        .enumerate()
        .map(|(ri, row)| {
            row.iter()
                .map(|&(col, span, vm)| {
                    let down = match vm {
                        2 => 0,
                        1 => 1 + grid[ri + 1..]
                            .iter()
                            .take_while(|r| r.iter().any(|&(c, _, v)| c == col && v == 2))
                            .count() as u32,
                        _ => 1,
                    };
                    [span as u32, down]
                })
                .collect()
        })
        .collect()
}

fn table_cols(tbl: &El) -> Vec<f32> {
    let ws: Vec<f32> = tbl
        .child("tblGrid")
        .map(|g| g.elements().filter(|c| c.is("gridCol")).filter_map(|c| c.attr("w")?.parse::<f32>().ok()).collect())
        .unwrap_or_default();
    let sum: f32 = ws.iter().sum();
    if sum <= 0.0 || ws.iter().any(|w| *w <= 0.0) {
        return vec![];
    }
    ws.iter().map(|w| w / sum * 100.0).collect()
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IssueOut {
    id: String,
    para: usize,
    /// Vị trí theo đơn vị UTF-16 trong chữ của đoạn (ghép `runs[].t`).
    start: usize,
    end: usize,
    wrong: String,
    suggestion: Option<String>,
    kind: &'static str,
    reason: String,
    fixable: bool,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    id: String,
    name: String,
    path: Option<String>,
    blocks: Vec<Block>,
    changes: Vec<Change>,
    format_total: usize,
    issues: Vec<IssueOut>,
    notes: Vec<String>,
}

fn preview(a: &Analysis) -> Vec<Block> {
    let styles_root = a.pkg.styles.as_ref().map(|s| &a.pkg.parts[s].root);
    if let Some(s) = styles_root {
        xml::use_prefix_of(s);
    }
    let st = Styles::new(styles_root, a.pkg.theme.clone());
    let root = a.pkg.doc();
    xml::use_prefix_of(root);
    let mut blocks: Vec<Block> = vec![];
    let mut cur_tbl: Option<Vec<usize>> = None;
    // phần trang: (vị trí trong thân bài của đoạn mang dấu ngắt phần) — đổi thì mở trang mới
    let body = root.child("body");
    let mut cur_sect: Option<Option<usize>> = None;
    for (i, pr) in a.paras.iter().enumerate() {
        if let (Some(body), Some(&bi)) = (body, pr.path.get(1)) {
            let at = layout::sect_at(body, bi);
            if cur_sect != Some(at) {
                cur_sect = Some(at);
                cur_tbl = None;
                let (width, landscape, margins) = section_info(layout::sect_by(body, at));
                blocks.push(Block::Section { width, landscape, margins });
            }
        }
        let p = text::get(root, &pr.path);
        let ppr = p.child("pPr");
        let pstyle = ppr.and_then(|x| x.child("pStyle")).and_then(|x| x.attr("val"));
        let pp = st.para_props(pstyle.as_deref(), ppr);
        let pt = &a.texts[i];
        let mut runs: Vec<PRun> = vec![];
        let mut last: Option<&[usize]> = None;
        for (k, c) in pt.chars.iter().enumerate() {
            let loc = &pt.locs[k];
            if last == Some(&loc.run[..]) {
                runs.last_mut().unwrap().t.push(*c);
                continue;
            }
            last = Some(&loc.run[..]);
            let rpr = if loc.item == usize::MAX { None } else { text::get(p, &loc.run).child("rPr") };
            let rp = st.run_props(pstyle.as_deref(), rpr);
            runs.push(PRun {
                t: c.to_string(),
                b: rp.b == Some(true),
                i: rp.i == Some(true),
                u: rp.u == Some(true),
                c: rp.caps == Some(true),
                sz: rp.sz.unwrap_or(20) as f32 / 2.0,
            });
        }
        let para = PPara {
            i,
            align: format::norm_jc(pp.jc.as_deref()),
            heading: pp.outline || st.is_heading(pstyle.as_deref()),
            list: ppr.and_then(|x| x.child("numPr")).is_some(),
            runs,
        };
        match &pr.tbl {
            Some(tp) => {
                if cur_tbl.as_ref() != Some(&tp.tbl) {
                    let el = text::get(root, &tp.tbl);
                    xml::use_prefix_of(root);
                    blocks.push(Block::Table { rows: vec![], borders: table_borders(el, styles_root), cols: table_cols(el), cells: table_cells(el) });
                    cur_tbl = Some(tp.tbl.clone());
                }
                if let Some(Block::Table { rows, .. }) = blocks.last_mut() {
                    while rows.len() <= tp.row {
                        rows.push(vec![]);
                    }
                    let row = &mut rows[tp.row];
                    while row.len() <= tp.cell {
                        row.push(vec![]);
                    }
                    row[tp.cell].push(para);
                }
            }
            None => {
                cur_tbl = None;
                blocks.push(Block::P(para));
            }
        }
    }
    blocks
}

fn has_rev(e: &El) -> bool {
    e.is("ins") || e.is("del") || e.elements().any(has_rev)
}

fn report(a: &Analysis, id: String, name: String, path: Option<String>, p: &Profile) -> Report {
    let issues = a
        .issues
        .iter()
        .map(|x| {
            let chars = &a.texts[x.para].chars;
            let u16 = |n: usize| chars[..n].iter().map(|c| c.len_utf16()).sum::<usize>();
            IssueOut {
                id: x.id.clone(),
                para: x.para,
                start: u16(x.start),
                end: u16(x.end),
                wrong: x.wrong.clone(),
                suggestion: x.sugg.clone(),
                kind: x.kind,
                reason: x.reason.clone(),
                fixable: x.fixable,
            }
        })
        .collect();
    let mut notes = vec![];
    xml::use_prefix_of(a.pkg.doc());
    if has_rev(a.pkg.doc()) {
        notes.push("Văn bản đang có chỗ sửa theo dõi (Track Changes) chưa duyệt — những chỗ đó không được soát chính tả.".into());
    }
    if a.tally.tables > 0 && (p.normalize_size || p.justify || p.line_spacing > 0.0) {
        notes.push(format!(
            "Chữ trong {} bảng giữ nguyên cỡ chữ, căn lề và giãn dòng (chỉ đổi font) để bảng không bị vỡ.",
            a.tally.tables
        ));
    }
    if a.tally.kept_landscape > 0 {
        notes.push("Trang xoay ngang (phụ lục, bảng kê) giữ nguyên lề gốc để bảng không bị bóp hẹp.".into());
    }
    if !a.pkg.others.iter().all(|o| !o.contains("header") && !o.contains("footer")) {
        notes.push("Bản xem trước chỉ hiện phần thân văn bản — đầu trang, chân trang, logo chìm vẫn giữ nguyên trong file lưu ra.".into());
    }
    Report {
        id,
        name,
        path,
        blocks: preview(a),
        format_total: a.changes.iter().map(|c| c.count).sum(),
        changes: a.changes.clone(),
        issues,
        notes,
    }
}

/* ───────────────────────── Lưu ───────────────────────── */

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    path: String,
    fixed: usize,
    failed: usize,
    format_total: usize,
}

fn same_file(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| -> PathBuf {
        if let Ok(c) = std::fs::canonicalize(p) {
            return c;
        }
        match (p.parent(), p.file_name()) {
            (Some(d), Some(f)) => std::fs::canonicalize(if d.as_os_str().is_empty() { Path::new(".") } else { d })
                .map(|d| d.join(f))
                .unwrap_or_else(|_| p.to_path_buf()),
            _ => p.to_path_buf(),
        }
    };
    let (a, b) = (norm(a), norm(b));
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

fn io_msg(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) {
        "Không ghi được: file đích đang mở trong Word hoặc thư mục không cho ghi. Hãy đóng file rồi lưu lại.".into()
    } else {
        format!("Không ghi được file: {e}")
    }
}

fn save_impl(bytes: Arc<Vec<u8>>, source: Option<&str>, out: &Path, p: &Profile, accept: &[String]) -> Result<SaveResult, String> {
    if !out.extension().map(|e| e.eq_ignore_ascii_case("docx")).unwrap_or(false) {
        return Err("Tên file lưu phải có đuôi .docx".into());
    }
    if let Some(src) = source {
        if same_file(Path::new(src), out) {
            return Err("Không lưu đè lên file gốc — hãy chọn tên file khác.".into());
        }
    }
    let mut a = analyze_pkg(Package::load(bytes)?, p);
    let accept: HashSet<&str> = accept.iter().map(|s| s.as_str()).collect();
    let date = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    xml::use_prefix_of(a.pkg.doc());
    let mut rev = track::Rev { next_id: track::max_id(a.pkg.doc()) + 1, date };
    let (mut fixed, mut failed) = (0, 0);
    let mut chosen: Vec<Issue> = a.issues.iter().filter(|i| accept.contains(i.id.as_str())).cloned().collect();
    // sửa từ cuối văn bản lên: chỗ sửa sau không làm lệch vị trí chỗ sửa trước
    chosen.sort_by(|x, y| y.para.cmp(&x.para).then(y.edit.0.cmp(&x.edit.0)));
    let paras = std::mem::take(&mut a.paras);
    let root = a.pkg.doc_mut();
    for is in &chosen {
        if !is.fixable {
            failed += 1;
            continue;
        }
        let p = text::get_mut(root, &paras[is.para].path);
        match track::apply(p, a.depths[is.para], is.edit.0, is.edit.1, &is.edit.2, &mut rev) {
            Ok(()) => fixed += 1,
            Err(_) => failed += 1,
        }
    }
    let data = a.pkg.write_zip()?;
    validate(&data).map_err(|e| format!("File kết quả bị lỗi nên chưa lưu ({e})."))?;
    let tmp = out.with_extension("docx.vp-tmp");
    std::fs::write(&tmp, &data).map_err(io_msg)?;
    if let Err(e) = std::fs::rename(&tmp, out) {
        let _ = std::fs::remove_file(&tmp);
        return Err(io_msg(e));
    }
    Ok(SaveResult {
        path: out.to_string_lossy().into_owned(),
        fixed,
        failed,
        format_total: a.changes.iter().map(|c| c.count).sum(),
    })
}

/* ───────────────────────── Lệnh Tauri ───────────────────────── */

struct Cached {
    bytes: Arc<Vec<u8>>,
    path: Option<String>,
    name: String,
}

fn cache() -> &'static Mutex<HashMap<String, Cached>> {
    static C: OnceLock<Mutex<HashMap<String, Cached>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Nguồn văn bản: `id` (đã mở trước đó), `path` (mở từ ổ đĩa) hoặc `data` (base64 — file kéo-thả, không có đường dẫn).
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    id: Option<String>,
    path: Option<String>,
    data: Option<String>,
    name: Option<String>,
}

fn base_name(p: &str) -> String {
    p.rsplit(['\\', '/']).next().unwrap_or(p).to_string()
}

fn analyze_cmd(src: Source, profile: Profile) -> Result<Report, String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let cached = src.id.as_ref().and_then(|id| {
        cache().lock().unwrap().get(id).map(|x| (id.clone(), x.bytes.clone(), x.path.clone(), x.name.clone()))
    });
    let (id, bytes, path, name) = match cached {
        Some(c) => c,
        None => {
            let (bytes, path, name) = if let Some(p) = src.path {
                let b = std::fs::read(&p).map_err(|e| match e.kind() {
                    std::io::ErrorKind::NotFound => "Không tìm thấy file — có thể đã bị xoá hoặc đổi tên.".to_string(),
                    _ => format!("Không đọc được file: {e}"),
                })?;
                let n = base_name(&p);
                (b, Some(p), n)
            } else if let Some(d) = src.data {
                use base64::Engine;
                let b = base64::engine::general_purpose::STANDARD.decode(d.as_bytes()).map_err(|e| e.to_string())?;
                (b, None, src.name.unwrap_or_else(|| "van-ban.docx".into()))
            } else {
                return Err("Văn bản đã đóng — hãy mở lại file.".into());
            };
            let id = format!("d{}", NEXT.fetch_add(1, Ordering::Relaxed));
            (id, Arc::new(bytes), path, name)
        }
    };
    let a = analyze_pkg(Package::load(bytes.clone())?, &profile);
    let r = report(&a, id.clone(), name.clone(), path.clone(), &profile);
    cache().lock().unwrap().insert(id, Cached { bytes, path, name });
    Ok(r)
}

/// Phân tích văn bản theo mẫu: xem trước, danh sách chỉnh định dạng, lỗi chính tả.
#[tauri::command]
pub async fn docx_analyze(source: Source, profile: Option<Profile>) -> Result<Report, String> {
    tauri::async_runtime::spawn_blocking(move || analyze_cmd(source, profile.unwrap_or_default()))
        .await
        .map_err(|e| e.to_string())?
}

/// Lưu bản đã soát ra file MỚI `out` (không được trùng file gốc). `accept` = id các lỗi người dùng chọn "Sửa".
#[tauri::command]
pub async fn docx_save(id: String, out: String, profile: Profile, accept: Vec<String>) -> Result<SaveResult, String> {
    let (bytes, path) = {
        let c = cache().lock().unwrap();
        let x = c.get(&id).ok_or("Văn bản đã đóng — hãy mở lại file.")?;
        (x.bytes.clone(), x.path.clone())
    };
    tauri::async_runtime::spawn_blocking(move || save_impl(bytes, path.as_deref(), Path::new(&out), &profile, &accept))
        .await
        .map_err(|e| e.to_string())?
}

/// Đóng văn bản (giải phóng bộ nhớ đệm).
#[tauri::command]
pub fn docx_close(id: String) {
    cache().lock().unwrap().remove(&id);
}

/// Mẫu "Hợp đồng chung" mặc định.
#[tauri::command]
pub fn docx_default_profile() -> Profile {
    Profile::default()
}

/// Mở file bằng chương trình mặc định (`reveal` = mở thư mục chứa và chọn sẵn file).
#[tauri::command]
pub fn docx_open_path(path: String, reveal: bool) -> Result<(), String> {
    if !Path::new(&path).exists() {
        return Err("Không tìm thấy file.".into());
    }
    open_path(&path, reveal)
}

#[cfg(windows)]
fn open_path(path: &str, reveal: bool) -> Result<(), String> {
    if reveal {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", path.replace('/', "\\")))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    } else {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (op, file) = (wide("open"), wide(path));
        let r = unsafe {
            ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
        };
        if r as isize > 32 {
            Ok(())
        } else {
            Err("Không mở được file — máy chưa có chương trình mở file Word?".into())
        }
    }
}

#[cfg(not(windows))]
fn open_path(path: &str, reveal: bool) -> Result<(), String> {
    let target = if reveal {
        Path::new(path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
    } else {
        path.to_string()
    };
    let cmd = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(cmd).arg(target).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/* ───────────────────────── Kiểm thử ───────────────────────── */

#[cfg(test)]
mod tests {
    use super::*;

    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

    /// Mẫu "Áp theo mẫu" (các thông số của mẫu mặc định) + bật số trang để thử phần chân trang.
    fn tpl() -> Profile {
        Profile { mode: format::Mode::Template, page_numbers: true, ..Profile::default() }
    }

    fn make_docx(body: &str, styles: Option<&str>) -> Vec<u8> {
        make_docx_with(body, styles, &[])
    }

    /// `extra` = (tên mục, nội dung, quan hệ "Type" ngắn như "footer" — rỗng nếu không cần quan hệ).
    fn make_docx_with(body: &str, styles: Option<&str>, extra: &[(&str, &str, &str)]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut put = |n: &str, s: &str| {
            w.start_file(n, o).unwrap();
            w.write_all(s.as_bytes()).unwrap();
        };
        put("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#);
        put("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#);
        let st_rel = if styles.is_some() {
            r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#
        } else {
            ""
        };
        let mut more = String::new();
        for (k, (name, _, ty)) in extra.iter().enumerate() {
            if !ty.is_empty() {
                let target = name.strip_prefix("word/").unwrap_or(name);
                more.push_str(&format!(r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{ty}" Target="{target}"/>"#, k + 5));
            }
        }
        put("word/_rels/document.xml.rels", &format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{st_rel}{more}</Relationships>"#));
        for (name, src, _) in extra {
            put(name, src);
        }
        put("word/document.xml", &format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{W}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>{body}</w:body></w:document>"#));
        if let Some(s) = styles {
            put("word/styles.xml", &format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="{W}">{s}</w:styles>"#));
        }
        put("word/media/image1.png", "PNGDATA");
        w.finish().unwrap().into_inner()
    }

    fn r(text: &str) -> String {
        format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
    }

    fn part(bytes: &[u8], name: &str) -> String {
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut s = String::new();
        z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
        s
    }

    /// Chữ của văn bản khi chấp nhận (accept = true) hoặc từ chối mọi chỗ sửa; đoạn kết thúc bằng "|".
    fn view(docxml: &str, accept: bool) -> String {
        let d = xml::parse(docxml).unwrap();
        xml::use_prefix_of(&d.root);
        fn go(e: &El, accept: bool, out: &mut String) {
            if (e.is("del") && accept) || (e.is("ins") && !accept) {
                return;
            }
            if e.is("t") || e.is("delText") {
                out.push_str(&e.text());
            }
            for c in e.elements() {
                go(c, accept, out);
            }
            if e.is("p") {
                out.push('|');
            }
        }
        let mut s = String::new();
        go(&d.root, accept, &mut s);
        s
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vanphong-test-{}-{}", std::process::id(), name));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn analyze(bytes: &[u8]) -> Analysis {
        analyze_pkg(Package::load(Arc::new(bytes.to_vec())).unwrap(), &tpl())
    }

    fn save(bytes: &[u8], ids: &[String], tag: &str) -> Vec<u8> {
        let d = tmp(tag);
        let out = d.join("out.docx");
        let res = save_impl(Arc::new(bytes.to_vec()), None, &out, &tpl(), ids).unwrap();
        assert_eq!(res.failed, 0);
        assert_eq!(res.fixed, ids.len());
        std::fs::read(&out).unwrap()
    }

    const STYLES: &str = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi" w:eastAsiaTheme="minorHAnsi" w:cstheme="minorBidi"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:rPr><w:rFonts w:asciiTheme="majorHAnsi" w:hAnsiTheme="majorHAnsi"/><w:color w:val="2F5496" w:themeColor="accent1"/><w:sz w:val="32"/></w:rPr></w:style>"#;

    #[test]
    fn format_normalization() {
        let body = format!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:b/><w:sz w:val="32"/></w:rPr><w:t>HỢP ĐỒNG LAO ĐỘNG</w:t></w:r></w:p><w:p><w:pPr><w:spacing w:line="360" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:color w:val="FF0000"/><w:sz w:val="24"/><w:highlight w:val="yellow"/></w:rPr><w:t xml:space="preserve">Bên A đồng ý thuê Bên B làm việc. </w:t></w:r><w:r><w:rPr><w:rFonts w:ascii="Wingdings" w:hAnsi="Wingdings"/></w:rPr><w:t>x</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>Ô trong bảng</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr>{}</w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#,
            r("Điều 1. Công việc")
        );
        let src = make_docx(&body, Some(STYLES));
        let a = analyze(&src);
        let labels: Vec<String> = a.changes.iter().map(|c| c.label.clone()).collect();
        let has = |s: &str| labels.iter().any(|l| l.contains(s));
        assert!(has("Khổ giấy Letter → A4"), "{labels:?}");
        assert!(has("Lề trái 25,4 mm → 30 mm"), "{labels:?}");
        assert!(has("Lề phải 25,4 mm → 20 mm"), "{labels:?}");
        assert!(has("Đổi font Arial → Times New Roman"), "{labels:?}");
        assert!(has("Cỡ chữ 12 → 13 (1 đoạn)"), "{labels:?}");
        assert!(has("Căn đều hai bên (1 đoạn)"), "{labels:?}");
        assert!(has("Giãn dòng 1,5 → 1 "), "{labels:?}");
        assert!(has("Khoảng cách đoạn: trước 0 pt, sau 6 pt"), "{labels:?}");
        assert!(has("Thêm chân trang có số trang tự động"), "{labels:?}");
        assert!(has("Bỏ màu chữ (1 chỗ)"), "{labels:?}");
        assert!(has("Bỏ tô nền"), "{labels:?}");

        let out = save(&src, &[], "fmt");
        let doc = part(&out, "word/document.xml");
        assert!(doc.contains(r#"<w:pgSz w:w="11906" w:h="16838"/>"#), "{doc}");
        assert!(doc.contains(r#"w:left="1701""#) && doc.contains(r#"w:right="1134""#) && doc.contains(r#"w:top="1134""#));
        assert!(!doc.contains("FF0000") && !doc.contains("w:highlight"));
        assert!(doc.contains(r#"<w:jc w:val="both"/>"#));
        assert!(doc.contains(r#"<w:spacing w:line="240" w:lineRule="auto" w:after="120"/>"#), "{doc}");
        // chân trang mới có số trang tự động, được gắn vào phần văn bản
        let ft = part(&out, "word/footer1.xml");
        assert!(ft.contains(" PAGE ") && ft.contains(r#"<w:jc w:val="center"/>"#), "{ft}");
        assert!(doc.contains(r#"<w:footerReference w:type="default" r:id="rIdVp1"/>"#), "{doc}");
        assert!(part(&out, "word/_rels/document.xml.rels").contains("footer1.xml"));
        assert!(part(&out, "[Content_Types].xml").contains("/word/footer1.xml"));
        // tiêu đề giữ cỡ 16 và căn giữa; ô bảng thường cũng về 13; font ký hiệu giữ nguyên
        assert!(doc.contains(r#"<w:jc w:val="center"/>"#) && doc.contains(r#"<w:sz w:val="32"/>"#));
        assert!(!doc.contains(r#"<w:sz w:val="20"/>"#), "{doc}");
        assert!(doc.contains(r#"w:ascii="Wingdings""#));
        assert!(doc.contains(r#"<w:sz w:val="26"/><w:szCs w:val="26"/>"#), "{doc}");
        assert!(!doc.contains("Arial"));
        // thứ tự con trong rPr đúng schema: rFonts trước sz
        let body_run = &doc[doc.find("Bên A").unwrap() - 400..doc.find("Bên A").unwrap()];
        assert!(body_run.find("w:rFonts").unwrap() < body_run.find(r#"<w:sz w:val="26""#).unwrap(), "{body_run}");
        // chữ không đổi
        assert_eq!(view(&doc, true), view(&part(&src, "word/document.xml"), true));
        let st = part(&out, "word/styles.xml");
        assert!(!st.contains("Theme=") && !st.contains("cstheme") && !st.contains("2F5496"), "{st}");
        assert!(st.contains(r#"w:ascii="Times New Roman""#));
        // tệp khác chép nguyên
        assert_eq!(part(&out, "word/media/image1.png"), "PNGDATA");
    }

    /// Bố cục hợp đồng theo file mẫu "Hop_dong_mau_loi_format.docx": quốc hiệu, tiêu ngữ, tên hợp đồng, số – ngày,
    /// các bên, điều khoản, mục đánh số lẫn lộn, bảng chữ ký lệch cột, chân trang "Trang ???".
    #[test]
    fn contract_layout() {
        let p = |ppr: &str, rpr: &str, t: &str| format!(r#"<w:p><w:pPr>{ppr}</w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t xml:space="preserve">{t}</w:t></w:r></w:p>"#);
        let cell = |w: u32, inner: &str| format!(r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/></w:tcPr><w:p>{inner}</w:p></w:tc>"#);
        let br = "<w:r><w:br/></w:r>";
        let body = [
            p("", r#"<w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:b/><w:color w:val="1F4E79"/>"#, "CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM"),
            p(r#"<w:jc w:val="right"/>"#, r#"<w:i/><w:sz w:val="32"/>"#, "Độc lập - Tự do - Hạnh phúc"),
            p(r#"<w:jc w:val="center"/>"#, r#"<w:b/><w:color w:val="FF0000"/><w:sz w:val="44"/>"#, "Hợp đồng dịch vụ tư vấn"),
            p("", r#"<w:sz w:val="18"/>"#, "Số:  07/2026/HĐDV     Ngày ký: 11/12/2026"),
            p("", "", "Căn cứ Bộ luật Dân sự năm 2015;"),
            p(r#"<w:ind w:left="576"/>"#, "", "BÊN A: CÔNG TY TNHH MINH AN"),
            p(r#"<w:ind w:left="576"/>"#, "", "Địa chỉ: 12 Lê Lợi, Hà Nội"),
            p(r#"<w:ind w:right="1152"/>"#, r#"<w:sz w:val="20"/>"#, "BÊN B: NGUYỄN VĂN B"),
            p("", "", "Điện thoại: 09xx xxx xxx"),
            p("", "", "ĐIỀU 1. NỘI DUNG DỊCH VỤ"),
            format!(r#"<w:p><w:pPr><w:spacing w:after="360" w:line="432" w:lineRule="auto"/></w:pPr>{}<w:r><w:t>1.1 Bên B tư vấn hồ sơ.</w:t><w:br/><w:t>1.2 Bên A cung cấp tài liệu.</w:t></w:r></w:p>"#, ""),
            p("", r#"<w:rFonts w:ascii="Comic Sans MS" w:hAnsi="Comic Sans MS"/>"#, "Điều 2: PHÍ DỊCH VỤ VÀ THANH TOÁN"),
            p("", "", "Phí dịch vụ là 10.000.000 đồng."),
            p(r#"<w:jc w:val="right"/>"#, "", "ĐIỀU 3. QUYỀN VÀ NGHĨA VỤ"),
            p("", "", "a) Bên A cung cấp hồ sơ đúng hạn."),
            p("", "", "• Bên B bảo mật thông tin."),
            p("", "", "3- Hai bên cùng phối hợp."),
            p("", "", "ĐIỀU 5. ĐIỀU KHOẢN CHUNG"),
            p("", "", "Hợp đồng có hiệu lực từ ngày ký."),
            format!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="1872"/><w:gridCol w:w="6912"/></w:tblGrid><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>"#,
                cell(4716, &r("BÊN A")),
                cell(4716, &r("Bên B")),
                cell(4716, &format!("{br}{br}{}{br}{br}{}", r("(Ký, ghi rõ họ tên)"), r("Nguyễn Văn A"))),
                cell(4716, &format!("{}{br}{br}{br}{}", r("Ký tên: __________"), r("Nguyễn Văn B"))),
            ),
            r#"<w:sectPr><w:footerReference w:type="default" r:id="rId5"/><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="504" w:right="2016" w:bottom="1728" w:left="792" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#.to_string(),
        ]
        .concat();
        let footer = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr xmlns:w="{W}"><w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Tahoma" w:hAnsi="Tahoma"/><w:i/><w:sz w:val="16"/></w:rPr><w:t xml:space="preserve">Trang ??? | TÀI LIỆU MẪU</w:t></w:r></w:p></w:ftr>"#
        );
        let src = make_docx_with(&body, Some(STYLES), &[("word/footer1.xml", &footer, "footer")]);
        let a = analyze(&src);
        let labels: Vec<String> = a.changes.iter().map(|c| c.label.clone()).collect();
        let has = |s: &str| labels.iter().any(|l| l.contains(s));
        for l in [
            "Quốc hiệu, tiêu ngữ",
            "Tên văn bản: căn giữa, in đậm, chữ hoa, cỡ 16",
            "Số văn bản, ngày ký: căn giữa",
            "Tên các bên: căn đều hai bên, bỏ tô nền trắng trên chữ (2 bên)",
            "Tiêu đề điều: căn trái, in đậm, chữ hoa, không nghiêng, trước / sau 6 pt, liền đoạn sau (4 điều)",
            "Khối chữ ký: không tách sang trang sau",
            "Chân trang: thay chỗ \"Trang ???\"",
        ] {
            assert!(has(l), "thiếu \"{l}\" trong {labels:?}");
        }
        // lỗi đánh số
        let num: Vec<&Issue> = a.issues.iter().filter(|i| i.kind == "num").collect();
        let pairs: Vec<(String, Option<String>)> = num.iter().map(|i| (i.wrong.clone(), i.sugg.clone())).collect();
        assert_eq!(
            pairs,
            vec![
                ("Điều 2:".to_string(), Some("Điều 2.".to_string())),
                ("a)".into(), Some("3.1".into())),
                ("•".into(), Some("3.2".into())),
                ("3-".into(), Some("3.3".into())),
                ("ĐIỀU 5".into(), None),
            ],
            "{num:?}"
        );
        assert!(num[..4].iter().all(|i| i.fixable) && !num[4].fixable);

        let ids: Vec<String> = num.iter().filter(|i| i.fixable).map(|i| i.id.clone()).collect();
        let out = save(&src, &ids, "contract");
        let doc = part(&out, "word/document.xml");
        let before = view(&part(&src, "word/document.xml"), true);
        let after = view(&doc, true);
        // không tách / gộp đoạn: dòng ngắt (Shift+Enter) giữ nguyên
        assert!(after.contains("|1.1 Bên B tư vấn hồ sơ.1.2 Bên A cung cấp tài liệu.|"), "{after}");
        assert!(after.contains("|Điều 2. PHÍ DỊCH VỤ VÀ THANH TOÁN|"), "{after}");
        assert!(after.contains("|3.1 Bên A cung cấp hồ sơ đúng hạn.|3.2 Bên B bảo mật thông tin.|3.3 Hai bên cùng phối hợp.|"), "{after}");
        assert_eq!(doc.matches("<w:br/>").count(), part(&src, "word/document.xml").matches("<w:br/>").count());
        // từ chối mọi chỗ sửa → chữ y như gốc
        assert_eq!(view(&doc, false), before);
        // quốc hiệu, tên hợp đồng: căn giữa, đậm, chữ hoa hiển thị; cỡ tên hợp đồng 16
        let title = &doc[..doc.find("Hợp đồng dịch vụ").unwrap()];
        let title = &title[title.rfind("<w:p>").unwrap()..];
        assert!(title.contains(r#"<w:jc w:val="center"/>"#) && title.contains("<w:caps/>") && title.contains(r#"<w:sz w:val="32"/>"#), "{title}");
        // thụt lề vốn có giữ nguyên
        assert!(doc.contains(r#"<w:ind w:left="576"/>"#) && doc.contains(r#"<w:ind w:right="1152"/>"#), "{doc}");
        // bảng chữ ký: thiết kế (độ rộng cột) giữ nguyên, không tách sang trang sau, không chèn khoảng trống
        assert!(doc.contains(r#"<w:gridCol w:w="1872"/><w:gridCol w:w="6912"/>"#) && doc.contains(r#"<w:tblW w:w="0" w:type="auto"/>"#), "{doc}");
        assert!(doc.contains("<w:cantSplit/>") && !doc.contains(r#"w:before="1800""#) && !doc.contains("tblLayout"));
        // chân trang: số trang tự động, căn giữa, chữ còn lại giữ nguyên
        let ft = part(&out, "word/footer1.xml");
        assert!(ft.contains(" PAGE ") && ft.contains(r#"<w:jc w:val="center"/>"#) && ft.contains(" | TÀI LIỆU MẪU") && !ft.contains("???"), "{ft}");
        assert!(ft.contains(">Trang </w:t>"), "{ft}");
        // bản xem trước hiện chữ hoa
        let rep = report(&a, "x".into(), "x.docx".into(), None, &tpl());
        let Some(Block::P(first)) = rep.blocks.iter().find(|b| matches!(b, Block::P(_))) else { panic!() };
        assert!(first.runs[0].c);
        // tắt nhận dạng bố cục → không báo lỗi đánh số; số đoạn luôn như gốc
        let off = Profile { contract_layout: false, page_numbers: false, ..tpl() };
        let b = analyze_pkg(Package::load(Arc::new(src.clone())).unwrap(), &off);
        assert!(b.issues.iter().all(|i| i.kind != "num"));
        assert_eq!(a.paras.len(), b.paras.len());
    }

    /// File "HDKT EV-Info": bảng chữ ký ẩn viền, đã cân hai cột, có dòng trống làm chỗ ký → giữ nguyên thiết kế;
    /// phần phụ lục xoay ngang ở cuối → bảng chữ ký (trang dọc) không lấy bề rộng trang ngang, lề trang ngang giữ nguyên.
    #[test]
    fn keeps_designed_sign_table_and_landscape_margins() {
        let empty = r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr></w:p>"#;
        let head = |t: &str| format!(r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>{t}</w:t></w:r></w:p>"#);
        let cell = |t: &str| format!(r#"<w:tc><w:tcPr><w:tcW w:w="4484" w:type="dxa"/><w:vAlign w:val="bottom"/></w:tcPr>{empty}{}{empty}{empty}{empty}</w:tc>"#, head(t));
        let body = format!(
            r#"<w:p><w:r><w:t>ĐIỀU 1: CHUNG</w:t></w:r></w:p><w:p><w:r><w:t>Hợp đồng lập thành 04 bộ.</w:t></w:r></w:p><w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="0" w:type="auto"/><w:tblBorders><w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/><w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="4484"/><w:gridCol w:w="4485"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl><w:p><w:pPr><w:sectPr><w:pgSz w:w="11907" w:h="16840"/><w:pgMar w:top="1021" w:right="1021" w:bottom="1021" w:left="1304" w:header="374" w:footer="215" w:gutter="0"/></w:sectPr></w:pPr></w:p><w:p><w:r><w:t>PHỤ LỤC: BẢNG GIÁ</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="16840" w:h="11907" w:orient="landscape"/><w:pgMar w:top="1304" w:right="1021" w:bottom="1021" w:left="1021" w:header="374" w:footer="215" w:gutter="0"/></w:sectPr>"#,
            cell("ĐẠI DIỆN BÊN A"),
            cell("ĐẠI DIỆN BÊN B")
        );
        let src = make_docx(&body, Some(STYLES));
        let a = analyze(&src);
        let before = a.paras.len();
        let out = save(&src, &[], "designed");
        let doc = part(&out, "word/document.xml");
        // đủ 10 đoạn trong bảng (dòng trống chỗ ký còn nguyên), độ rộng & canh ô giữ nguyên
        assert_eq!(doc.matches("<w:tc>").count(), 2);
        assert_eq!(before, 2 + 10 + 2, "{doc}");
        assert!(doc.contains(r#"<w:gridCol w:w="4484"/><w:gridCol w:w="4485"/>"#) && doc.contains(r#"<w:tblW w:w="0" w:type="auto"/>"#), "{doc}");
        assert!(doc.contains(r#"<w:vAlign w:val="bottom"/>"#) && !doc.contains(r#"w:before="1800""#));
        assert!(doc.contains("<w:cantSplit/>"));
        // lề: trang dọc theo mẫu, trang ngang giữ nguyên
        assert!(doc.contains(r#"<w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1701""#), "{doc}");
        assert!(doc.contains(r#"<w:pgMar w:top="1304" w:right="1021" w:bottom="1021" w:left="1021""#), "{doc}");
        // xem trước: bảng ẩn viền, cột chia đều
        let rep = report(&a, "x".into(), "x.docx".into(), None, &tpl());
        let t = rep.blocks.iter().find_map(|b| if let Block::Table { borders, cols, .. } = b { Some((*borders, cols.clone())) } else { None }).unwrap();
        assert!(!t.0 && t.1.len() == 2 && (t.1[0] - 50.0).abs() < 0.1);
        assert!(rep.notes.iter().any(|n| n.contains("xoay ngang")));
    }

    /// Chữ to lên 13 pt: cột nhãn bảng thông tin nới cho vừa "Tài khoản số"; "Ngân hàng\t\t:" thẳng cột với các dòng 1 Tab.
    #[test]
    fn label_columns_fit_new_size() {
        let cell = |w: u32, span: u32, t: &str| {
            let gs = if span > 1 { format!(r#"<w:gridSpan w:val="{span}"/>"#) } else { String::new() };
            format!(r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/>{gs}</w:tcPr><w:p><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t xml:space="preserve">{t}</w:t></w:r></w:p></w:tc>"#)
        };
        let row = |c: &str| format!("<w:tr>{c}</w:tr>");
        let line = |t: &str| {
            let t = t.replace('\t', r#"</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:tab/></w:r><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">"#);
            format!(r#"<w:p><w:pPr><w:ind w:left="360"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">{t}</w:t></w:r></w:p>"#)
        };
        let body = [
            r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>BÊN BÁN (BÊN B): CÔNG TY CỔ PHẦN EV GROUP</w:t></w:r></w:p>"#.to_string(),
            format!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="9011" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="1508"/><w:gridCol w:w="4184"/><w:gridCol w:w="3319"/></w:tblGrid>{}{}{}{}</w:tbl>"#,
                row(&format!("{}{}", cell(1508, 1, "Địa chỉ"), cell(7503, 2, ": BT28 La Casa"))),
                row(&format!("{}{}", cell(1508, 1, "Tài khoản số"), cell(7503, 2, ": 058 112 168 8886"))),
                row(&format!("{}{}{}", cell(1508, 1, "Đại diện"), cell(4184, 1, ": Ông Nguyễn Minh Dũng"), cell(3319, 1, "Chức vụ: Phó Giám đốc"))),
                row(&cell(9011, 3, "(Theo Giấy ủy quyền số 1910-2026/UQ-EVG)")),
            ),
            r#"<w:p><w:r><w:t>Bên A chuyển khoản theo thông tin như sau:</w:t></w:r></w:p>"#.to_string(),
            line("Tên tài khoản\t: CÔNG TY CỔ PHẦN EV GROUP"),
            line("Số tài khoản\t: 058 112 168 8886"),
            line("Ngân hàng\t\t: Ngân hàng TMCP Quân đội – CN Thăng Long – Hà Nội"),
            r#"<w:p><w:r><w:t>ĐIỀU 1: HÀNG HÓA</w:t></w:r></w:p>"#.to_string(),
        ]
        .concat();
        let src = make_docx(&body, None);
        let out = tmp("labels").join("out.docx");
        let res = save_impl(Arc::new(src.clone()), None, &out, &Profile::default(), &[]).unwrap();
        let _ = res;
        let out = std::fs::read(&out).unwrap();
        let doc = part(&out, "word/document.xml");
        assert_eq!(view(&doc, true), view(&part(&src, "word/document.xml"), true), "chữ giữ nguyên");
        // cột nhãn rộng ra, cột kế hẹp lại đúng bằng ấy, tổng giữ nguyên; ô gộp cả dòng không đổi
        let grid: Vec<i64> = doc
            .split(r#"<w:gridCol w:w=""#)
            .skip(1)
            .map(|s| s[..s.find('"').unwrap()].parse().unwrap())
            .collect();
        assert!(grid[0] > 1508, "{grid:?}");
        assert_eq!(grid.iter().sum::<i64>(), 9011);
        assert_eq!(grid[2], 3319);
        assert!(doc.contains(&format!(r#"<w:tcW w:w="{}" w:type="dxa"/>"#, grid[0])));
        assert!(doc.contains(&format!(r#"<w:tcW w:w="{}" w:type="dxa"/>"#, 7503 - (grid[0] - 1508))));
        assert!(doc.contains(r#"<w:tcW w:w="9011" w:type="dxa"/>"#));
        // dấu ':' thẳng cột: dòng 2 Tab có 2 điểm dừng, điểm cuối trùng điểm dừng của dòng 1 Tab
        let tabs: Vec<&str> = doc.split("<w:tabs>").skip(1).map(|s| &s[..s.find("</w:tabs>").unwrap()]).collect();
        assert_eq!(tabs.len(), 3, "{tabs:?}");
        let pos = |s: &str| -> Vec<i64> { s.split(r#"w:pos=""#).skip(1).map(|x| x[..x.find('"').unwrap()].parse().unwrap()).collect() };
        assert_eq!(pos(tabs[0]).len(), 1);
        assert_eq!(pos(tabs[2]).len(), 2);
        assert_eq!(pos(tabs[0])[0], *pos(tabs[2]).last().unwrap());
        assert_eq!(pos(tabs[0]), pos(tabs[1]));
        validate(&out).unwrap();
    }

    /// Quy chuẩn trình bày hợp đồng (mặc định "Áp theo mẫu"), dựng theo file "HDKT EV-Info": chữ, số đoạn, bảng, đầu
    /// trang giữ nguyên; tiêu ngữ + dòng gạch; tên bên căn đều, bỏ nền trắng; bảng thông tin về 13 pt, dòng đơn;
    /// khối chữ ký 0/0, liền nhau; bảng phụ lục (trang ngang) giữ nguyên cỡ chữ, giãn dòng.
    #[test]
    fn contract_standard_spec() {
        // (ppr: thẻ đứng sau spacing theo thứ tự schema — ind, jc)
        let p = |ppr: &str, rpr: &str, t: &str| format!(r#"<w:p><w:pPr><w:spacing w:line="276" w:lineRule="auto"/>{ppr}</w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t xml:space="preserve">{t}</w:t></w:r></w:p>"#);
        let tc = |t: &str| format!(r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{}</w:tc>"#, p("", r#"<w:sz w:val="24"/>"#, t));
        let sign = |t: &str| format!(r#"<w:tc><w:tcPr><w:tcW w:w="4484" w:type="dxa"/></w:tcPr>{}<w:p/><w:p/></w:tc>"#, p(r#"<w:jc w:val="center"/>"#, "<w:b/><w:i/>", t));
        let body = [
            p(r#"<w:jc w:val="center"/>"#, "<w:b/>", "CỘNG HOÀ XÃ HỘI CHỦ NGHĨA VIỆT NAM"),
            p(r#"<w:jc w:val="center"/>"#, "<w:b/>", "Độc lập -Tự do - Hạnh phúc"),
            p(r#"<w:jc w:val="center"/>"#, "<w:b/>", "---------------------"),
            r#"<w:p><w:pPr><w:rPr><w:sz w:val="16"/></w:rPr></w:pPr></w:p>"#.to_string(),
            p(r#"<w:jc w:val="center"/>"#, r#"<w:b/><w:sz w:val="36"/>"#, "HỢP ĐỒNG KINH TẾ"),
            p(r#"<w:jc w:val="center"/>"#, "<w:b/>", "Số: 2026-2210/HĐKT"),
            p(r#"<w:jc w:val="both"/>"#, "", "Căn cứ vào nhu cầu và khả năng của các bên."),
            p(r#"<w:ind w:right="-522"/>"#, r#"<w:b/><w:shd w:val="clear" w:color="auto" w:fill="FFFFFF"/>"#, "BÊN MUA (BÊN A): CÔNG TY TNHH INFONOVA"),
            format!(r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>"#, tc("Địa chỉ"), tc(": Số 7, Đông Anh, Hà Nội")),
            p(r#"<w:jc w:val="both"/>"#, "<w:b/>", "ĐIỀU 1: HÀNG HÓA, SỐ LƯỢNG, GIÁ"),
            p(r#"<w:jc w:val="both"/><w:ind w:firstLine="720"/>"#, "", "Bên B đồng ý cung cấp cho Bên A hàng hóa theo phụ lục đính kèm."),
            p(r#"<w:jc w:val="both"/>"#, "", "Hợp đồng này được lập thành 04 (bốn) bộ, có giá trị pháp lý như nhau."),
            format!(r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/><w:tblBorders><w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="4484"/><w:gridCol w:w="4485"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>"#, sign("ĐẠI DIỆN BÊN A"), sign("ĐẠI DIỆN BÊN B")),
            r#"<w:p><w:pPr><w:sectPr><w:headerReference w:type="default" r:id="rId5"/><w:pgSz w:w="11907" w:h="16840"/><w:pgMar w:top="1021" w:right="1021" w:bottom="1021" w:left="1304" w:header="374" w:footer="215" w:gutter="0"/></w:sectPr></w:pPr></w:p>"#.to_string(),
            p(r#"<w:jc w:val="center"/>"#, "<w:b/>", "PHỤ LỤC: BẢNG GIÁ HỢP ĐỒNG"),
            format!(r#"<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="4500"/><w:gridCol w:w="4500"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>"#, tc("Loa âm trần 30W"), tc("4.247.000")),
            r#"<w:sectPr><w:pgSz w:w="16840" w:h="11907" w:orient="landscape"/><w:pgMar w:top="1304" w:right="1021" w:bottom="1021" w:left="1021" w:header="374" w:footer="215" w:gutter="0"/></w:sectPr>"#.to_string(),
        ]
        .concat();
        let header = format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr xmlns:w="{W}"><w:p><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/></w:rPr><w:t>EV GROUP</w:t></w:r></w:p></w:hdr>"#);
        let numbering = format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="o"/><w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New" w:cs="Courier New"/></w:rPr></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="bullet"/><w:lvlText w:val=""/><w:rPr><w:rFonts w:ascii="Wingdings" w:hAnsi="Wingdings"/></w:rPr></w:lvl></w:abstractNum></w:numbering>"#);
        let st = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:eastAsiaTheme="minorEastAsia" w:cs="Times New Roman"/><w:sz w:val="24"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Balloon"><w:name w:val="Balloon Text"/><w:rPr><w:rFonts w:ascii="Tahoma" w:hAnsi="Tahoma"/></w:rPr></w:style>"#;
        let src = make_docx_with(&body, Some(st), &[("word/header1.xml", &header, "header"), ("word/numbering.xml", &numbering, "numbering")]);
        let prof = Profile::default();
        assert_eq!(prof.mode, format::Mode::Template);
        let out = tmp("spec").join("out.docx");
        save_impl(Arc::new(src.clone()), None, &out, &prof, &[]).unwrap();
        let out = std::fs::read(&out).unwrap();
        let doc = part(&out, "word/document.xml");
        let src_doc = part(&src, "word/document.xml");
        let para = |t: &str| {
            let i = doc.find(t).unwrap_or_else(|| panic!("thiếu {t}"));
            let a = doc[..i].rfind("<w:p>").unwrap();
            doc[a..i].to_string()
        };
        // chữ, số đoạn, số bảng, đầu trang, đánh số giữ nguyên
        assert_eq!(view(&doc, true), view(&src_doc, true));
        assert_eq!(doc.matches("<w:p>").count() + doc.matches("<w:p/>").count(), src_doc.matches("<w:p>").count() + src_doc.matches("<w:p/>").count());
        assert_eq!(part(&out, "word/header1.xml"), header);
        // lề trang dọc 2/2/3/2 cm, khoảng cách đầu / chân trang giữ; trang ngang giữ nguyên
        assert!(doc.contains(r#"<w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1701" w:header="374" w:footer="215""#), "{doc}");
        assert!(doc.contains(r#"<w:pgMar w:top="1304" w:right="1021" w:bottom="1021" w:left="1021""#));
        // font: kiểu chữ, ký hiệu đầu dòng (trừ font ký hiệu), mọi bộ ký tự
        let st_out = part(&out, "word/styles.xml");
        assert!(!st_out.contains("Tahoma") && !st_out.contains("Theme=") && st_out.contains(r#"w:eastAsia="Times New Roman""#), "{st_out}");
        let nb = part(&out, "word/numbering.xml");
        assert!(!nb.contains("Courier New") && nb.contains("Wingdings"), "{nb}");
        // tiêu ngữ: sau 0; dòng gạch dưới: sau 12 pt; quốc hiệu chữ hoa
        assert!(para("Độc lập").contains(r#"w:before="0" w:after="0""#), "{}", para("Độc lập"));
        assert!(para("-----").contains(r#"w:before="0" w:after="240""#), "{}", para("-----"));
        assert!(para("CỘNG HOÀ").contains("<w:caps/>"));
        // tên hợp đồng 16 pt, đậm, trước 12 sau 6, liền đoạn sau; số: sau 6
        let t = para("HỢP ĐỒNG KINH TẾ");
        assert!(t.contains("<w:keepNext/>") && t.contains(r#"w:before="240" w:after="120""#) && t.contains(r#"<w:sz w:val="32"/>"#), "{t}");
        assert!(para("Số: 2026").contains(r#"w:before="0" w:after="120""#));
        // tên bên: căn đều, bỏ nền trắng, giữ thụt lề
        let b = para("BÊN MUA");
        assert!(b.contains(r#"<w:jc w:val="both"/>"#) && !b.contains("w:shd") && b.contains(r#"<w:ind w:right="-522"/>"#), "{b}");
        // bảng thông tin: 13 pt, dòng đơn
        let info = para(": Số 7");
        assert!(info.contains(r#"<w:sz w:val="26"/>"#) && info.contains(r#"w:line="240""#), "{info}");
        // điều: căn trái, đậm, hoa, không nghiêng, trước / sau 6, liền đoạn sau; nội dung: sau 6, giữ thụt dòng đầu
        let d = para("ĐIỀU 1");
        assert!(d.contains(r#"<w:jc w:val="left"/>"#) && d.contains("<w:keepNext/>") && d.contains(r#"w:before="120" w:after="120""#) && d.contains("<w:caps/>"), "{d}");
        let c = para("Bên B đồng ý");
        assert!(c.contains(r#"w:after="120""#) && c.contains(r#"<w:ind w:firstLine="720"/>"#) && c.contains(r#"<w:sz w:val="26"/>"#), "{c}");
        // đoạn "lập thành … bộ" liền khối chữ ký; "ĐẠI DIỆN": 0/0, hoa, không nghiêng, liền đoạn sau
        assert!(para("Hợp đồng này được lập").contains("<w:keepNext/>"));
        let s = para("ĐẠI DIỆN BÊN A");
        assert!(s.contains(r#"w:before="0" w:after="0""#) && s.contains("<w:keepNext/>") && s.contains(r#"<w:i w:val="0"/>"#) && s.contains("<w:caps/>"), "{s}");
        assert!(doc.contains(r#"<w:gridCol w:w="4484"/><w:gridCol w:w="4485"/>"#) && doc.contains("<w:cantSplit/>"));
        // phụ lục: tiêu đề 13 pt; bảng giữ nguyên cỡ 12, giãn dòng gốc
        assert!(para("PHỤ LỤC").contains(r#"<w:sz w:val="26"/>"#));
        let ap = para("Loa âm trần");
        assert!(ap.contains(r#"<w:sz w:val="24"/>"#) && ap.contains(r#"w:line="276""#), "{ap}");
        // bản xem trước: 2 phần trang (dọc lề mới 20/20/20/30 mm, ngang giữ lề cũ)
        let a2 = analyze_pkg(Package::load(Arc::new(src.clone())).unwrap(), &prof);
        let rep = report(&a2, "x".into(), "x.docx".into(), None, &prof);
        let secs: Vec<(bool, i32)> = rep.blocks.iter().filter_map(|b| if let Block::Section { landscape, margins, .. } = b { Some((*landscape, margins[3].round() as i32)) } else { None }).collect();
        assert_eq!(secs, vec![(false, 30), (true, 18)]);
        // đoạn trống 8 pt dưới tiêu ngữ: không thêm khoảng cách
        assert!(doc.contains(r#"<w:p><w:pPr><w:spacing w:line="240" w:lineRule="auto"/><w:rPr><w:sz w:val="26"/></w:rPr></w:pPr></w:p>"#) || !doc.contains(r#"<w:sz w:val="16"/>"#), "{doc}");
    }

    /// Bản xem trước: ô gộp ngang (bảng thông tin các bên: nhãn | ô nội dung gộp 2 cột; dòng ủy quyền gộp 3 cột)
    /// và gộp dọc.
    #[test]
    fn preview_merged_cells() {
        let tc = |pr: &str, t: &str| format!(r#"<w:tc><w:tcPr>{pr}</w:tcPr>{}</w:tc>"#, format!("<w:p>{}</w:p>", r(t)));
        let body = format!(
            r#"<w:tbl><w:tblGrid><w:gridCol w:w="1500"/><w:gridCol w:w="4000"/><w:gridCol w:w="3500"/></w:tblGrid><w:tr>{}{}</w:tr><w:tr>{}{}{}</w:tr><w:tr>{}</w:tr><w:tr>{}{}{}</w:tr><w:tr>{}{}{}</w:tr></w:tbl>"#,
            tc(r#"<w:tcBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:left w:val="nil"/></w:tcBorders><w:shd w:val="clear" w:color="000000" w:fill="E2EFDA"/><w:vAlign w:val="center"/>"#, "Địa chỉ"),
            tc(r#"<w:gridSpan w:val="2"/><w:shd w:val="clear" w:color="auto" w:fill="FFFFFF"/>"#, ": Số 7, Hà Nội"),
            tc("", "Đại diện"), tc("", ": Ông A"), tc("", "Chức vụ: Giám đốc"),
            tc(r#"<w:gridSpan w:val="3"/>"#, "(Theo Giấy ủy quyền số 1910)"),
            tc(r#"<w:vMerge w:val="restart"/>"#, "Gộp dọc"), tc("", "x"), tc("", "y"),
            tc("<w:vMerge/>", ""), tc("", "z"), tc("", "w"),
        );
        let a = analyze(&make_docx(&body, None));
        let rep = report(&a, "x".into(), "x.docx".into(), None, &tpl());
        let Some(Block::Table { cells, .. }) = rep.blocks.iter().find(|b| matches!(b, Block::Table { .. })) else { panic!() };
        // viền kẻ trên từng ô → bảng có viền; nền xanh, canh giữa dọc; nền trắng = không tô
        let Some(Block::Table { borders, .. }) = rep.blocks.iter().find(|b| matches!(b, Block::Table { .. })) else { panic!() };
        assert!(*borders);
        assert_eq!(cells[0][0], CellInfo { span: 1, rows: 1, fill: Some("E2EFDA".into()), valign: Some("center".into()) });
        assert_eq!(cells[0][1].fill, None);
        let spans: Vec<Vec<[u32; 2]>> = cells.iter().map(|r| r.iter().map(|c| [c.span, c.rows]).collect()).collect();
        assert_eq!(spans, vec![vec![[1, 1], [2, 1]], vec![[1, 1], [1, 1], [1, 1]], vec![[3, 1]], vec![[1, 2], [1, 1], [1, 1]], vec![[1, 0], [1, 1], [1, 1]]]);
    }

    /// "Giữ kiểu": văn bản gần chuẩn → lề, giãn dòng, cỡ chữ, font Đông Á, style giữ nguyên;
    /// chỉ sửa chỗ lệch (một đoạn Arial, một đoạn 12,5pt, tiêu đề chưa căn giữa).
    #[test]
    fn conform_keeps_document_style() {
        let st = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:eastAsia="MS Mincho" w:cs="Times New Roman"/><w:sz w:val="24"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="60" w:line="276" w:lineRule="auto"/><w:jc w:val="both"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Balloon"><w:name w:val="Balloon Text"/><w:rPr><w:rFonts w:ascii="Tahoma" w:hAnsi="Tahoma"/><w:sz w:val="16"/></w:rPr></w:style>"#;
        let long = "Bên B đồng ý cung cấp cho Bên A thiết bị theo đúng chủng loại, số lượng, chất lượng và thời hạn đã nêu trong phụ lục đính kèm.";
        let body = format!(
            r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>HỢP ĐỒNG KINH TẾ</w:t></w:r></w:p><w:p>{0}</w:p><w:p>{0}</w:p><w:p>{0}</w:p><w:p><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/></w:rPr><w:t>{1}</w:t></w:r></w:p><w:p><w:r><w:rPr><w:sz w:val="25"/></w:rPr><w:t>{1}</w:t></w:r></w:p><w:p><w:r><w:rPr><w:i/><w:sz w:val="16"/></w:rPr><w:t>Ghi chú nhỏ cuối trang</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11907" w:h="16840"/><w:pgMar w:top="1021" w:right="1021" w:bottom="1021" w:left="1304" w:header="374" w:footer="215" w:gutter="0"/></w:sectPr>"#,
            r(long),
            long
        );
        let src = make_docx(&body, Some(st));
        let p = Profile { mode: format::Mode::Conform, ..Profile::default() };
        let out = tmp("conform").join("out.docx");
        save_impl(Arc::new(src.clone()), None, &out, &p, &[]).unwrap();
        let out = std::fs::read(&out).unwrap();
        let doc = part(&out, "word/document.xml");
        let styles = part(&out, "word/styles.xml");
        // style, font Đông Á, lề, giãn dòng giữ nguyên
        assert!(styles.contains(r#"w:eastAsia="MS Mincho""#) && styles.contains(r#"w:ascii="Tahoma""#), "{styles}");
        assert!(doc.contains(r#"<w:pgMar w:top="1021" w:right="1021" w:bottom="1021" w:left="1304""#), "{doc}");
        assert!(!doc.contains("w:line=") && !doc.contains("MS Mincho") && !doc.contains(r#"w:eastAsia="Times"#), "{doc}");
        // ghi chú cỡ 8 giữ nguyên; đoạn 12,5pt → 12pt; đoạn Arial → Times New Roman
        assert!(doc.contains(r#"<w:sz w:val="16"/>"#) && !doc.contains(r#"w:val="25""#), "{doc}");
        assert!(!doc.contains("Arial") && doc.contains(r#"w:ascii="Times New Roman""#), "{doc}");
        // tên văn bản: căn giữa (đã đậm sẵn)
        assert!(doc.contains(r#"<w:jc w:val="center"/>"#), "{doc}");
    }

    #[test]
    fn tracked_change_across_split_runs() {
        let body = r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Công việc </w:t></w:r><w:r><w:t>s</w:t></w:r><w:bookmarkStart w:id="7" w:name="x"/><w:r><w:t xml:space="preserve">ử lý hồ sơ, lương được trả</w:t></w:r><w:r><w:t xml:space="preserve"> trả vào ngày 05.</w:t></w:r><w:bookmarkEnd w:id="7"/></w:p>"#;
        let src = make_docx(body, None);
        let a = analyze(&src);
        let ids: Vec<String> = a.issues.iter().map(|i| i.id.clone()).collect();
        assert_eq!(a.issues.len(), 2, "{:?}", a.issues);
        assert!(a.issues.iter().all(|i| i.fixable));
        let out = save(&src, &ids, "track");
        let doc = part(&out, "word/document.xml");
        let before = view(&part(&src, "word/document.xml"), true);
        assert_eq!(view(&doc, true), "Công việc xử lý hồ sơ, lương được trả vào ngày 05.|");
        assert_eq!(view(&doc, false), before);
        assert!(doc.contains(r#"w:author="Văn Phòng""#));
        assert!(doc.contains("<w:delText"));
        assert!(doc.contains(r#"<w:bookmarkStart w:id="7" w:name="x"/>"#));
        // id chỗ sửa không trùng bookmark
        assert!(!doc.contains(r#"<w:del w:id="7""#) && !doc.contains(r#"<w:ins w:id="7""#));
        // bỏ qua mọi lỗi → chữ y nguyên
        let only_fmt = save(&src, &[], "track0");
        assert_eq!(view(&part(&only_fmt, "word/document.xml"), true), before);
    }

    #[test]
    fn insertion_and_hyperlink() {
        let body = r#"<w:p><w:r><w:t xml:space="preserve">Hà Nội,ngày 05 tháng 3 năm 2026, xem </w:t></w:r><w:hyperlink r:id="rId9"><w:r><w:t>www.congty.vn</w:t></w:r></w:hyperlink></w:p>"#;
        let src = make_docx(body, None);
        let a = analyze(&src);
        assert_eq!(a.issues.len(), 1, "{:?}", a.issues);
        let out = save(&src, &[a.issues[0].id.clone()], "ins");
        let doc = part(&out, "word/document.xml");
        assert_eq!(view(&doc, true), "Hà Nội, ngày 05 tháng 3 năm 2026, xem www.congty.vn|");
        assert!(doc.contains("<w:hyperlink r:id=\"rId9\">"));
    }

    #[test]
    fn fields_and_tracked_text_are_not_touched() {
        let body = format!(
            r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> DOCPROPERTY x </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p><w:p><w:ins w:id="1" w:author="A" w:date="2026-01-01T00:00:00Z">{}</w:ins></w:p>"#,
            r("sử lý hồ sơ công việc"),
            r("sử lý hồ sơ công việc")
        );
        let a = analyze(&make_docx(&body, None));
        assert!(a.issues.is_empty(), "{:?}", a.issues);
    }

    #[test]
    fn source_untouched_and_no_overwrite() {
        let d = tmp("src");
        let src = d.join("hop-dong.docx");
        let bytes = make_docx(&format!("<w:p>{}</w:p>", r("Bên A sử lý hồ sơ.")), Some(STYLES));
        std::fs::write(&src, &bytes).unwrap();
        let rep = analyze_cmd(Source { id: None, path: Some(src.to_string_lossy().into()), data: None, name: None }, tpl()).unwrap();
        assert_eq!(rep.issues.len(), 1);
        let ids = vec![rep.issues[0].id.clone()];
        let e = save_impl(Arc::new(bytes.clone()), src.to_str(), &src, &tpl(), &ids).unwrap_err();
        assert!(e.contains("file gốc"), "{e}");
        if cfg!(windows) {
            let upper = PathBuf::from(src.to_string_lossy().to_uppercase());
            assert!(save_impl(Arc::new(bytes.clone()), src.to_str(), &upper, &tpl(), &ids).is_err());
        }
        let out = d.join("hop-dong-da-soat.docx");
        let res = save_impl(Arc::new(bytes.clone()), src.to_str(), &out, &tpl(), &ids).unwrap();
        assert_eq!(res.fixed, 1);
        assert_eq!(std::fs::read(&src).unwrap(), bytes, "file gốc phải giữ nguyên");
        validate(&std::fs::read(&out).unwrap()).unwrap();
        // mở lại theo id đã nhớ
        let again = analyze_cmd(Source { id: Some(rep.id.clone()), path: None, data: None, name: None }, tpl()).unwrap();
        assert_eq!(again.id, rep.id);
        docx_close(rep.id);
    }

    #[test]
    fn rejects_non_docx() {
        assert!(Package::load(Arc::new(b"not a zip".to_vec())).is_err());
        let mut cfb = vec![0xD0, 0xCF, 0x11, 0xE0];
        cfb.extend_from_slice(&[0; 100]);
        assert!(Package::load(Arc::new(cfb)).err().unwrap().contains(".doc"));
    }

    #[test]
    fn report_offsets_are_utf16() {
        let src = make_docx(&format!("<w:p>{}{}</w:p>", r("Mức lương 😀 "), r("trả trả hằng tháng")), None);
        let a = analyze(&src);
        let rep = report(&a, "x".into(), "x.docx".into(), None, &tpl());
        assert_eq!(rep.issues.len(), 1, "{:?}", rep.issues);
        let Some(Block::P(p)) = rep.blocks.iter().find(|b| matches!(b, Block::P(_))) else { panic!() };
        let full: String = p.runs.iter().map(|r| r.t.as_str()).collect();
        let u: Vec<u16> = full.encode_utf16().collect();
        let i = &rep.issues[0];
        assert_eq!(String::from_utf16(&u[i.start..i.end]).unwrap(), "trả trả");
        serde_json::to_string(&rep).unwrap();
    }

    /// Chạy tay trên file thật: `VP_DOCX="a.docx;b.docx" cargo test real_files -- --ignored --nocapture`.
    /// Chỉ đọc file nguồn; bản đã soát (nhận mọi lỗi sửa được) ghi vào thư mục tạm rồi đọc lại.
    #[test]
    #[ignore]
    fn real_files() {
        let list = std::env::var("VP_DOCX").unwrap_or_default();
        let d = tmp("real");
        for (n, f) in list.split(';').filter(|s| !s.is_empty()).enumerate() {
            let bytes = std::fs::read(f).unwrap();
            let a = match Package::load(Arc::new(bytes.clone())) {
                Ok(p) => analyze_pkg(p, &Profile::default()),
                Err(e) => {
                    println!("== {f}: {e}");
                    continue;
                }
            };
            println!("== {f}: {} đoạn, {} lỗi", a.paras.len(), a.issues.len());
            for c in &a.changes {
                println!("   [định dạng] {}", c.label);
            }
            for i in &a.issues {
                println!("   [{}] {:?} → {:?} ({}){}", i.kind, i.wrong, i.sugg, i.reason, if i.fixable { "" } else { " [không tự sửa]" });
            }
            let ids: Vec<String> = a.issues.iter().filter(|i| i.fixable).map(|i| i.id.clone()).collect();
            let out = d.join(format!("real-{n}.docx"));
            let res = save_impl(Arc::new(bytes), Some(f), &out, &Profile::default(), &ids).unwrap();
            println!("   lưu: sửa {} / lỗi {} → {}", res.fixed, res.failed, out.display());
        }
    }

    /// Mở thử file kết quả bằng LibreOffice nếu máy có (không bắt buộc).
    #[test]
    fn libreoffice_opens_output_if_installed() {
        let soffice = ["C:\\Program Files\\LibreOffice\\program\\soffice.exe", "/usr/bin/soffice"]
            .into_iter()
            .find(|p| Path::new(p).exists());
        let Some(soffice) = soffice else { return };
        let body = format!("<w:p>{}{}</w:p>", r("Công việc s"), r("ử lý hồ sơ."));
        let src = make_docx(&body, Some(STYLES));
        let a = analyze(&src);
        let ids: Vec<String> = a.issues.iter().map(|i| i.id.clone()).collect();
        let d = tmp("lo");
        let out = d.join("lo.docx");
        save_impl(Arc::new(src), None, &out, &tpl(), &ids).unwrap();
        let st = std::process::Command::new(soffice)
            .args(["--headless", "--convert-to", "pdf", "--outdir"])
            .arg(&d)
            .arg(&out)
            .status()
            .unwrap();
        assert!(st.success() && d.join("lo.pdf").exists());
    }
}
