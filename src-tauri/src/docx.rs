//! Soát văn bản Word (.docx): chuẩn hoá định dạng theo mẫu + soát chính tả; lỗi người dùng duyệt được ghi vào bản
//! sao dưới dạng Track Changes. Không bao giờ ghi đè file gốc.
//!
//! - `xml`    — cây XML giữ nguyên văn bản gốc
//! - `text`   — duyệt đoạn + bản đồ ký tự (đoạn nào, run nào, sửa được không)
//! - `format` — mẫu định dạng và chuẩn hoá (không đổi ký tự nào)
//! - `spell`  — luật chính tả tiếng Việt
//! - `track`  — ghi chỗ sửa dạng `w:del` / `w:ins`

mod format;
mod spell;
mod text;
mod track;
mod xml;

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
}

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
        if let Some(r) = read(&format!("{base}_rels/{file}.rels")) {
            let r = xml::parse(&r).map_err(|_| bad())?;
            for rel in r.root.elements() {
                if rel.raw_attr("TargetMode") == Some("External") {
                    continue;
                }
                let (Some(ty), Some(target)) = (rel.raw_attr("Type"), rel.raw_attr("Target")) else { continue };
                let path = resolve(&base, &xml::unescape(target));
                match ty.rsplit('/').next().unwrap_or("") {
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
        Ok(Package { bytes, main, styles, others, parts, original, theme })
    }

    fn doc(&self) -> &El {
        &self.parts[&self.main].root
    }

    fn doc_mut(&mut self) -> &mut El {
        &mut self.parts.get_mut(&self.main).unwrap().root
    }

    fn format(&mut self, p: &Profile) -> (Vec<Change>, format::Tally) {
        let mut document = None;
        let mut styles = None;
        let mut others = vec![];
        for (name, d) in self.parts.iter_mut() {
            if *name == self.main {
                document = Some(&mut d.root);
            } else if Some(name) == self.styles.as_ref() {
                styles = Some(&mut d.root);
            } else if self.others.contains(name) {
                others.push(&mut d.root);
            }
        }
        format::apply(format::Parts { document: document.unwrap(), styles, others }, self.theme.clone(), p)
    }

    fn write_zip(&self) -> Result<Vec<u8>, String> {
        let err = |e: zip::result::ZipError| format!("Không ghi được file: {e}");
        let mut src = zip::ZipArchive::new(Cursor::new(&self.bytes[..])).map_err(err)?;
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for i in 0..src.len() {
            let f = src.by_index_raw(i).map_err(err)?;
            let name = f.name().to_string();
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
        Ok(w.finish().map_err(err)?.into_inner())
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
    for (i, pr) in paras.iter().enumerate() {
        let pt = text::para_text(text::get(root, &pr.path), depths[i]).0;
        for f in spell::check(&pt.chars) {
            if !(f.start..f.end).all(|k| pt.locs[k].edit) {
                continue; // trong trường tự động, chỗ đang theo dõi thay đổi… → không báo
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
            issues.push(Issue {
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
            });
        }
        texts.push(pt);
    }
    Analysis { pkg, changes, tally, paras, depths, texts, issues }
}

#[derive(Serialize, Debug)]
pub struct PRun {
    t: String,
    b: bool,
    i: bool,
    u: bool,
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
    Table { rows: Vec<Vec<Vec<PPara>>> },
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
    for (i, pr) in a.paras.iter().enumerate() {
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
                    blocks.push(Block::Table { rows: vec![] });
                    cur_tbl = Some(tp.tbl.clone());
                }
                if let Some(Block::Table { rows }) = blocks.last_mut() {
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

    fn make_docx(body: &str, styles: Option<&str>) -> Vec<u8> {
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
        put("word/_rels/document.xml.rels", &format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{st_rel}</Relationships>"#));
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
        analyze_pkg(Package::load(Arc::new(bytes.to_vec())).unwrap(), &Profile::default())
    }

    fn save(bytes: &[u8], ids: &[String], tag: &str) -> Vec<u8> {
        let d = tmp(tag);
        let out = d.join("out.docx");
        let res = save_impl(Arc::new(bytes.to_vec()), None, &out, &Profile::default(), ids).unwrap();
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
        assert!(has("Lề phải 25,4 mm → 15 mm"), "{labels:?}");
        assert!(has("Đổi font Arial → Times New Roman"), "{labels:?}");
        assert!(has("Cỡ chữ 12 → 13 (1 đoạn)"), "{labels:?}");
        assert!(has("Căn đều hai bên (1 đoạn)"), "{labels:?}");
        assert!(has("Giãn dòng 1,5 → 1,15"), "{labels:?}");
        assert!(has("Bỏ màu chữ (1 chỗ)"), "{labels:?}");
        assert!(has("Bỏ tô nền"), "{labels:?}");

        let out = save(&src, &[], "fmt");
        let doc = part(&out, "word/document.xml");
        assert!(doc.contains(r#"<w:pgSz w:w="11906" w:h="16838"/>"#), "{doc}");
        assert!(doc.contains(r#"w:left="1701""#) && doc.contains(r#"w:right="850""#) && doc.contains(r#"w:top="1134""#));
        assert!(!doc.contains("FF0000") && !doc.contains("w:highlight"));
        assert!(doc.contains(r#"<w:jc w:val="both"/>"#));
        assert!(doc.contains(r#"<w:spacing w:line="276" w:lineRule="auto"/>"#));
        // tiêu đề giữ cỡ 16 và căn giữa; ô bảng giữ cỡ 10; font ký hiệu giữ nguyên
        assert!(doc.contains(r#"<w:jc w:val="center"/>"#) && doc.contains(r#"<w:sz w:val="32"/>"#));
        assert!(doc.contains(r#"<w:sz w:val="20"/>"#));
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
        let rep = analyze_cmd(Source { id: None, path: Some(src.to_string_lossy().into()), data: None, name: None }, Profile::default()).unwrap();
        assert_eq!(rep.issues.len(), 1);
        let ids = vec![rep.issues[0].id.clone()];
        let e = save_impl(Arc::new(bytes.clone()), src.to_str(), &src, &Profile::default(), &ids).unwrap_err();
        assert!(e.contains("file gốc"), "{e}");
        if cfg!(windows) {
            let upper = PathBuf::from(src.to_string_lossy().to_uppercase());
            assert!(save_impl(Arc::new(bytes.clone()), src.to_str(), &upper, &Profile::default(), &ids).is_err());
        }
        let out = d.join("hop-dong-da-soat.docx");
        let res = save_impl(Arc::new(bytes.clone()), src.to_str(), &out, &Profile::default(), &ids).unwrap();
        assert_eq!(res.fixed, 1);
        assert_eq!(std::fs::read(&src).unwrap(), bytes, "file gốc phải giữ nguyên");
        validate(&std::fs::read(&out).unwrap()).unwrap();
        // mở lại theo id đã nhớ
        let again = analyze_cmd(Source { id: Some(rep.id.clone()), path: None, data: None, name: None }, Profile::default()).unwrap();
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
        let rep = report(&a, "x".into(), "x.docx".into(), None, &Profile::default());
        assert_eq!(rep.issues.len(), 1, "{:?}", rep.issues);
        let Block::P(p) = &rep.blocks[0] else { panic!() };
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
        save_impl(Arc::new(src), None, &out, &Profile::default(), &ids).unwrap();
        let st = std::process::Command::new(soffice)
            .args(["--headless", "--convert-to", "pdf", "--outdir"])
            .arg(&d)
            .arg(&out)
            .status()
            .unwrap();
        assert!(st.success() && d.join("lo.pdf").exists());
    }
}
