//! Chuẩn hoá định dạng theo mẫu: khổ giấy, lề, font, cỡ chữ, căn đều, giãn dòng, bỏ màu chữ / tô nền.
//! KHÔNG đổi ký tự nào của nội dung — chỉ sửa `w:pPr`, `w:rPr`, `w:sectPr` và kiểu trong styles.xml.

use super::text::{self, skip_subtree};
use super::xml::{use_prefix_of, El, Node};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Mẫu định dạng (người dùng sửa được ở "Đổi mẫu").
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub name: String,
    /// Đổi khổ giấy sang A4 (giữ hướng ngang/dọc).
    pub paper_a4: bool,
    pub font: String,
    /// Cỡ chữ thân bài (pt).
    pub size: f32,
    /// Lề (mm). 0 hoặc âm = giữ nguyên lề đó.
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
    pub justify: bool,
    /// Giãn dòng (bội số); 0 = giữ nguyên.
    pub line_spacing: f32,
    pub remove_colors: bool,
    pub remove_highlight: bool,
    pub unify_fonts: bool,
    pub normalize_size: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            name: "Hợp đồng chung".into(),
            paper_a4: true,
            font: "Times New Roman".into(),
            size: 13.0,
            margin_top: 20.0,
            margin_bottom: 20.0,
            margin_left: 30.0,
            margin_right: 15.0,
            justify: true,
            line_spacing: 1.15,
            remove_colors: true,
            remove_highlight: true,
            unify_fonts: true,
            normalize_size: true,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Change {
    pub label: String,
    pub count: usize,
}

/* ── thứ tự phần tử con theo schema (Word báo "file hỏng" nếu sai thứ tự) ── */
pub const RPR_ORDER: &[&str] = &[
    "rStyle", "rFonts", "b", "bCs", "i", "iCs", "caps", "smallCaps", "strike", "dstrike", "outline", "shadow", "emboss",
    "imprint", "noProof", "snapToGrid", "vanish", "webHidden", "color", "spacing", "w", "kern", "position", "sz", "szCs",
    "highlight", "u", "effect", "bdr", "shd", "fitText", "vertAlign", "rtl", "cs", "em", "lang", "eastAsianLayout",
    "specVanish", "oMath", "rPrChange",
];
pub const PPR_ORDER: &[&str] = &[
    "pStyle", "keepNext", "keepLines", "pageBreakBefore", "framePr", "widowControl", "numPr", "suppressLineNumbers",
    "pBdr", "shd", "tabs", "suppressAutoHyphens", "kinsoku", "wordWrap", "overflowPunct", "topLinePunct", "autoSpaceDE",
    "autoSpaceDN", "bidi", "adjustRightInd", "snapToGrid", "spacing", "ind", "contextualSpacing", "mirrorIndents",
    "suppressOverlap", "jc", "textDirection", "textAlignment", "textboxTightWrap", "outlineLvl", "divId", "cnfStyle",
    "rPr", "sectPr", "pPrChange",
];
const SECT_ORDER: &[&str] = &[
    "headerReference", "footerReference", "footnotePr", "endnotePr", "type", "pgSz", "pgMar", "paperSrc", "pgBorders",
    "lnNumType", "pgNumType", "cols", "formProt", "vAlign", "noEndnote", "titlePg", "textDirection", "bidi", "rtlGutter",
    "docGrid", "printerSettings", "sectPrChange",
];

/* ── Kiểu (styles.xml) ── */

#[derive(Clone, Default, Debug)]
pub struct RProps {
    pub font: Option<String>,
    pub sz: Option<u32>,
    pub b: Option<bool>,
    pub i: Option<bool>,
    pub u: Option<bool>,
}

#[derive(Clone, Default, Debug)]
pub struct PProps {
    pub jc: Option<String>,
    pub line: Option<(i64, String)>,
    pub outline: bool,
}

#[derive(Default, Debug)]
struct StyleDef {
    based: Option<String>,
    name: String,
    r: RProps,
    p: PProps,
}

#[derive(Default, Debug)]
pub struct Styles {
    def_r: RProps,
    def_p: PProps,
    map: HashMap<String, StyleDef>,
    default_para: Option<String>,
    minor: String,
    major: String,
}

fn on(e: &El) -> bool {
    !matches!(e.attr("val").as_deref(), Some("0" | "false" | "off" | "none"))
}

impl Styles {
    pub fn new(styles: Option<&El>, theme: (String, String)) -> Styles {
        let mut s = Styles { minor: theme.0, major: theme.1, ..Default::default() };
        let Some(root) = styles else { return s };
        if let Some(dd) = root.child("docDefaults") {
            if let Some(r) = dd.child("rPrDefault").and_then(|x| x.child("rPr")) {
                s.def_r = s.read_r(r);
            }
            if let Some(p) = dd.child("pPrDefault").and_then(|x| x.child("pPr")) {
                s.def_p = read_p(p);
            }
        }
        for st in root.elements().filter(|e| e.is("style")) {
            let Some(id) = st.attr("styleId") else { continue };
            if st.attr("type").as_deref() == Some("paragraph") && st.attr("default").as_deref() == Some("1") {
                s.default_para = Some(id.clone());
            }
            let def = StyleDef {
                based: st.child("basedOn").and_then(|b| b.attr("val")),
                name: st.child("name").and_then(|n| n.attr("val")).unwrap_or_default(),
                r: st.child("rPr").map(|r| s.read_r(r)).unwrap_or_default(),
                p: st.child("pPr").map(read_p).unwrap_or_default(),
            };
            s.map.insert(id, def);
        }
        s
    }

    fn theme_font(&self, v: &str) -> String {
        if v.starts_with("major") { self.major.clone() } else { self.minor.clone() }
    }

    pub fn read_r(&self, r: &El) -> RProps {
        let mut p = RProps::default();
        if let Some(f) = r.child("rFonts") {
            p.font = f.attr("asciiTheme").map(|t| self.theme_font(&t)).or_else(|| f.attr("ascii")).or_else(|| {
                f.attr("hAnsiTheme").map(|t| self.theme_font(&t)).or_else(|| f.attr("hAnsi"))
            });
        }
        p.sz = r.child("sz").and_then(|e| e.attr("val")).and_then(|v| v.parse::<f32>().ok()).map(|v| v.round() as u32);
        p.b = r.child("b").map(on);
        p.i = r.child("i").map(on);
        p.u = r.child("u").map(on);
        p
    }

    fn chain(&self, id: Option<&str>) -> Vec<&StyleDef> {
        let mut v = vec![];
        let mut cur = id.map(|s| s.to_string());
        while let Some(c) = cur {
            if v.len() > 20 {
                break;
            }
            let Some(d) = self.map.get(&c) else { break };
            v.push(d);
            cur = d.based.clone();
        }
        v.reverse();
        v
    }

    fn pstyle_or_default<'a>(&'a self, id: Option<&'a str>) -> Option<&'a str> {
        id.or(self.default_para.as_deref())
    }

    pub fn run_props(&self, pstyle: Option<&str>, rpr: Option<&El>) -> RProps {
        let mut out = self.def_r.clone();
        for d in self.chain(self.pstyle_or_default(pstyle)) {
            merge_r(&mut out, &d.r);
        }
        if let Some(r) = rpr {
            let rs = r.child("rStyle").and_then(|x| x.attr("val"));
            for d in self.chain(rs.as_deref()) {
                merge_r(&mut out, &d.r);
            }
            merge_r(&mut out, &self.read_r(r));
        }
        out
    }

    pub fn para_props(&self, pstyle: Option<&str>, ppr: Option<&El>) -> PProps {
        let mut out = self.def_p.clone();
        for d in self.chain(self.pstyle_or_default(pstyle)) {
            merge_p(&mut out, &d.p);
        }
        if let Some(p) = ppr {
            merge_p(&mut out, &read_p(p));
        }
        out
    }

    pub fn is_heading(&self, pstyle: Option<&str>) -> bool {
        self.chain(self.pstyle_or_default(pstyle)).iter().any(|d| {
            let n = d.name.to_lowercase();
            n.starts_with("heading") || n == "title" || n.starts_with("tiêu đề") || n.starts_with("đầu đề")
        })
    }
}

fn merge_r(a: &mut RProps, b: &RProps) {
    if b.font.is_some() { a.font = b.font.clone(); }
    if b.sz.is_some() { a.sz = b.sz; }
    if b.b.is_some() { a.b = b.b; }
    if b.i.is_some() { a.i = b.i; }
    if b.u.is_some() { a.u = b.u; }
}

fn merge_p(a: &mut PProps, b: &PProps) {
    if b.jc.is_some() { a.jc = b.jc.clone(); }
    if b.line.is_some() { a.line = b.line.clone(); }
    if b.outline { a.outline = true; }
}

fn read_p(p: &El) -> PProps {
    PProps {
        jc: p.child("jc").and_then(|j| j.attr("val")),
        line: p.child("spacing").and_then(|s| {
            let line = s.attr("line")?.parse::<f64>().ok()?.round() as i64;
            Some((line, s.attr("lineRule").unwrap_or_else(|| "auto".into())))
        }),
        outline: p.child("outlineLvl").and_then(|o| o.attr("val")).and_then(|v| v.parse::<u8>().ok()).map(|v| v < 9).unwrap_or(false),
    }
}

/// Căn lề quy về left/center/right/both.
pub fn norm_jc(jc: Option<&str>) -> &'static str {
    match jc {
        Some("center") => "center",
        Some("right") | Some("end") => "right",
        Some("both") | Some("distribute") | Some("lowKashida") | Some("mediumKashida") | Some("highKashida")
        | Some("thaiDistribute") => "both",
        _ => "left",
    }
}

pub fn is_symbol_font(f: &str) -> bool {
    let f = f.to_lowercase();
    ["wingdings", "webdings", "symbol", "marlett", "mt extra", "zapf", "bookshelf"].iter().any(|s| f.contains(s))
}

/* ── Ghi nhận thay đổi ── */

#[derive(Default)]
pub struct Tally {
    paper: BTreeMap<String, usize>,
    margins: BTreeMap<u8, BTreeSet<String>>,
    fonts: BTreeMap<String, usize>,
    sizes: BTreeMap<u32, usize>,
    justify: usize,
    spacing: BTreeMap<String, usize>,
    colors: usize,
    highlight: usize,
    other_fonts: usize,
    pub tables: usize,
}

fn num(v: f64) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

pub fn twips_to_mm(v: i64) -> f64 {
    (v as f64 * 25.4 / 1440.0 * 10.0).round() / 10.0
}

pub fn mm_to_twips(mm: f32) -> i64 {
    (mm as f64 * 1440.0 / 25.4).round() as i64
}

fn line_label(line: i64, rule: &str) -> String {
    match rule {
        "exact" => format!("cố định {} pt", num(line as f64 / 20.0)),
        "atLeast" => format!("tối thiểu {} pt", num(line as f64 / 20.0)),
        _ => num(line as f64 / 240.0),
    }
}

impl Tally {
    pub fn list(&self, p: &Profile) -> Vec<Change> {
        let mut v = vec![];
        for (old, n) in &self.paper {
            let sfx = if *n > 1 { format!(" ({n} phần)") } else { String::new() };
            v.push(Change { label: format!("Khổ giấy {old} → A4{sfx}"), count: *n });
        }
        let names = ["Lề trên", "Lề dưới", "Lề trái", "Lề phải"];
        let target = [p.margin_top, p.margin_bottom, p.margin_left, p.margin_right];
        for (side, olds) in &self.margins {
            let olds: Vec<_> = olds.iter().map(|s| format!("{s} mm")).collect();
            v.push(Change {
                label: format!("{} {} → {} mm", names[*side as usize], olds.join(", "), num(target[*side as usize] as f64)),
                count: 1,
            });
        }
        for (f, n) in &self.fonts {
            v.push(Change { label: format!("Đổi font {f} → {} ({n} đoạn)", p.font), count: *n });
        }
        for (s, n) in &self.sizes {
            v.push(Change { label: format!("Cỡ chữ {} → {} ({n} đoạn)", num(*s as f64 / 2.0), num(p.size as f64)), count: *n });
        }
        if self.justify > 0 {
            v.push(Change { label: format!("Căn đều hai bên ({} đoạn)", self.justify), count: self.justify });
        }
        for (old, n) in &self.spacing {
            v.push(Change {
                label: format!("Giãn dòng {old} → {} ({n} đoạn)", num(p.line_spacing as f64)),
                count: *n,
            });
        }
        if self.colors > 0 {
            v.push(Change { label: format!("Bỏ màu chữ ({} chỗ)", self.colors), count: self.colors });
        }
        if self.highlight > 0 {
            v.push(Change { label: format!("Bỏ tô nền, tô sáng chữ ({} chỗ)", self.highlight), count: self.highlight });
        }
        if self.other_fonts > 0 {
            v.push(Change {
                label: format!("Đổi font ở đầu trang, chân trang, chú thích, đánh số ({} chỗ)", self.other_fonts),
                count: self.other_fonts,
            });
        }
        v
    }
}

/* ── Sửa rPr ── */

fn ensure_first<'a>(parent: &'a mut El, local: &str) -> &'a mut El {
    let at = match parent.children.iter().position(|c| matches!(c, Node::El(e) if e.is(local))) {
        Some(i) => i,
        None => {
            parent.children.insert(0, Node::El(El::w(local)));
            0
        }
    };
    match &mut parent.children[at] {
        Node::El(e) => e,
        _ => unreachable!(),
    }
}

/// Đặt font cho một rFonts có sẵn; trả về true nếu có đổi.
fn set_fonts(f: &mut El, font: &str) -> bool {
    let mut changed = false;
    for a in ["asciiTheme", "hAnsiTheme", "eastAsiaTheme", "cstheme"] {
        changed |= f.remove_attr(a);
    }
    for a in ["ascii", "hAnsi", "eastAsia", "cs"] {
        if f.attr(a).as_deref() != Some(font) {
            f.set_attr(a, font);
            changed = true;
        }
    }
    changed
}

/// Font trực tiếp là font ký hiệu (Wingdings, Symbol…) → không đụng.
fn direct_symbol(rpr: &El) -> bool {
    rpr.child("rFonts")
        .map(|f| ["ascii", "hAnsi", "cs", "eastAsia"].iter().any(|a| f.attr(a).map(|v| is_symbol_font(&v)).unwrap_or(false)))
        .unwrap_or(false)
}

/// Chỉ đổi font (đầu trang, chân trang, đánh số…): mọi rFonts có sẵn trong phần, trừ font ký hiệu.
fn fonts_everywhere(el: &mut El, font: &str, count: &mut usize) {
    for c in el.elements_mut() {
        if c.local().ends_with("Change") {
            continue;
        }
        if c.is("rPr") && !direct_symbol(c) {
            if let Some(f) = c.child_mut("rFonts") {
                if set_fonts(f, font) {
                    *count += 1;
                }
            }
        }
        fonts_everywhere(c, font, count);
    }
}

fn has_text(r: &El) -> bool {
    r.elements().any(|t| t.is("t") && !t.text().trim().is_empty())
}

fn for_runs(el: &mut El, f: &mut dyn FnMut(&mut El)) {
    for c in el.elements_mut() {
        if c.is("r") {
            f(c);
        } else if c.is("pPr") || skip_subtree(c) {
        } else {
            for_runs(c, f);
        }
    }
}

fn for_runs_ref<'a>(el: &'a El, out: &mut Vec<&'a El>) {
    for c in el.elements() {
        if c.is("r") {
            out.push(c);
        } else if c.is("pPr") || skip_subtree(c) {
        } else {
            for_runs_ref(c, out);
        }
    }
}

fn strip_color(rpr: &mut El, p: &Profile, t: &mut Tally, count: bool) {
    if p.remove_colors {
        let colored = rpr.child("color").map(|c| c.attr("val").as_deref() != Some("auto") || c.attr("themeColor").is_some());
        if colored == Some(true) {
            rpr.remove_children("color");
            if count {
                t.colors += 1;
            }
        }
    }
    if p.remove_highlight {
        let n = rpr.remove_children("highlight") + rpr.remove_children("shd");
        if count {
            t.highlight += n;
        }
    }
}

/* ── Áp dụng ── */

pub struct Parts<'a> {
    pub document: &'a mut El,
    pub styles: Option<&'a mut El>,
    /// Đầu trang, chân trang, chú thích, đánh số: chỉ đổi font.
    pub others: Vec<&'a mut El>,
}

/// Chuẩn hoá toàn bộ; trả về danh sách thay đổi (chữ dễ hiểu).
pub fn apply(parts: Parts, theme: (String, String), p: &Profile) -> (Vec<Change>, Tally) {
    let mut t = Tally::default();
    use_prefix_of(parts.styles.as_deref().unwrap_or(&*parts.document));
    let styles = Styles::new(parts.styles.as_deref(), theme);
    use_prefix_of(parts.document);
    document(parts.document, &styles, p, &mut t);
    if let Some(st) = parts.styles {
        use_prefix_of(st);
        styles_part(st, p, &mut t);
    }
    if p.unify_fonts {
        for o in parts.others {
            use_prefix_of(o);
            fonts_everywhere(o, &p.font, &mut t.other_fonts);
        }
    }
    (t.list(p), t)
}

fn document(doc: &mut El, st: &Styles, p: &Profile, t: &mut Tally) {
    sections(doc, p, t);
    let paras = text::paragraphs(doc);
    let target_sz = (p.size * 2.0).round() as u32;
    let target_line = (p.line_spacing as f64 * 240.0).round() as i64;
    let mut tables = BTreeSet::new();
    for pr in &paras {
        if let Some(tb) = &pr.tbl {
            tables.insert(tb.tbl.clone());
        }
        let para = text::get_mut(doc, &pr.path);
        let ppr = para.child("pPr");
        let pstyle = ppr.and_then(|x| x.child("pStyle")).and_then(|x| x.attr("val"));
        let pprops = st.para_props(pstyle.as_deref(), ppr);
        let heading = pprops.outline || st.is_heading(pstyle.as_deref());
        let jc = norm_jc(pprops.jc.as_deref());

        // đọc trước: có chữ không, toàn chữ đậm và ngắn (tiêu đề)?
        let (texty, all_bold, len) = {
            let mut runs = vec![];
            for_runs_ref(para, &mut runs);
            let mut texty = false;
            let mut all_bold = true;
            let mut len = 0;
            for r in runs {
                if has_text(r) {
                    texty = true;
                    len += r.elements().filter(|x| x.is("t")).map(|x| x.text().chars().count()).sum::<usize>();
                    if st.run_props(pstyle.as_deref(), r.child("rPr")).b != Some(true) {
                        all_bold = false;
                    }
                }
            }
            (texty, all_bold && texty, len)
        };
        let title = heading || jc == "center" || jc == "right" || (all_bold && len <= 150);
        let body = !pr.in_tbl;

        // căn đều
        if p.justify && body && !heading && texty && jc == "left" {
            let ppr = ensure_first(para, "pPr");
            ppr.ensure_child("jc", PPR_ORDER).set_attr("val", "both");
            t.justify += 1;
        }
        // giãn dòng
        if p.line_spacing > 0.0 && body {
            let (line, rule) = pprops.line.clone().unwrap_or((240, "auto".into()));
            if !(rule == "auto" && line == target_line) {
                let ppr = ensure_first(para, "pPr");
                let sp = ppr.ensure_child("spacing", PPR_ORDER);
                sp.set_attr("line", &target_line.to_string());
                sp.set_attr("lineRule", "auto");
                if texty {
                    *t.spacing.entry(line_label(line, &rule)).or_default() += 1;
                }
            }
        }
        // tô nền đoạn
        if p.remove_highlight && body {
            if let Some(ppr) = para.child_mut("pPr") {
                t.highlight += ppr.remove_children("shd");
            }
        }

        // từng run
        let mut old_fonts = BTreeSet::new();
        let mut old_sizes = BTreeSet::new();
        let resize = p.normalize_size && body && !title;
        for_runs(para, &mut |r: &mut El| {
            let eff = st.run_props(pstyle.as_deref(), r.child("rPr"));
            let font = eff.font.clone().unwrap_or_else(|| "Times New Roman".into());
            let texty = has_text(r);
            let symbol = is_symbol_font(&font) || r.child("rPr").map(direct_symbol).unwrap_or(false);
            if p.unify_fonts && !symbol {
                if texty && font != p.font {
                    old_fonts.insert(font.clone());
                }
                if let Some(f) = r.child_mut("rPr").and_then(|x| x.child_mut("rFonts")) {
                    set_fonts(f, &p.font);
                }
            }
            let sz = eff.sz.unwrap_or(20);
            if resize && texty && sz != target_sz {
                old_sizes.insert(sz);
                let rpr = ensure_first(r, "rPr");
                rpr.ensure_child("sz", RPR_ORDER).set_attr("val", &target_sz.to_string());
                rpr.ensure_child("szCs", RPR_ORDER).set_attr("val", &target_sz.to_string());
            }
            if let Some(rpr) = r.child_mut("rPr") {
                strip_color(rpr, p, t, true);
            }
        });
        for f in old_fonts {
            *t.fonts.entry(f).or_default() += 1;
        }
        for s in old_sizes {
            *t.sizes.entry(s).or_default() += 1;
        }
        // dấu đoạn (pPr/rPr): đổi theo, không đếm
        if let Some(mark) = para.child_mut("pPr").and_then(|x| x.child_mut("rPr")) {
            if p.unify_fonts && !direct_symbol(mark) {
                if let Some(f) = mark.child_mut("rFonts") {
                    set_fonts(f, &p.font);
                }
            }
            if resize && mark.child("sz").is_some() {
                mark.ensure_child("sz", RPR_ORDER).set_attr("val", &target_sz.to_string());
                if mark.child("szCs").is_some() {
                    mark.ensure_child("szCs", RPR_ORDER).set_attr("val", &target_sz.to_string());
                }
            }
            strip_color(mark, p, t, false);
        }
    }
    t.tables = tables.len();
}

fn paper_name(w: i64, h: i64) -> String {
    let (a, b) = if w <= h { (w, h) } else { (h, w) };
    let near = |x: i64, y: i64| (a - x).abs() <= 40 && (b - y).abs() <= 40;
    if near(11906, 16838) {
        "A4".into()
    } else if near(12240, 15840) {
        "Letter".into()
    } else if near(12240, 20160) {
        "Legal".into()
    } else if near(8391, 11906) {
        "A5".into()
    } else {
        format!("{}×{} mm", num(twips_to_mm(w)), num(twips_to_mm(h)))
    }
}

fn sections(el: &mut El, p: &Profile, t: &mut Tally) {
    for c in el.elements_mut() {
        if c.local().ends_with("Change") || matches!(c.local(), "drawing" | "pict" | "AlternateContent") {
            continue;
        }
        if c.is("sectPr") {
            section(c, p, t);
        } else {
            sections(c, p, t);
        }
    }
}

fn int(e: &El, a: &str) -> Option<i64> {
    e.attr(a).and_then(|v| v.parse::<f64>().ok()).map(|v| v.round() as i64)
}

fn section(s: &mut El, p: &Profile, t: &mut Tally) {
    if p.paper_a4 {
        let missing = s.child("pgSz").is_none();
        let sz = s.ensure_child("pgSz", SECT_ORDER);
        let w = int(sz, "w").unwrap_or(12240);
        let h = int(sz, "h").unwrap_or(15840);
        let land = sz.attr("orient").as_deref() == Some("landscape") || w > h;
        let name = paper_name(w, h);
        if name != "A4" || missing {
            let (nw, nh) = if land { (16838, 11906) } else { (11906, 16838) };
            sz.set_attr("w", &nw.to_string());
            sz.set_attr("h", &nh.to_string());
            *t.paper.entry(if missing { "mặc định".into() } else { name }).or_default() += 1;
        }
    }
    let targets = [p.margin_top, p.margin_bottom, p.margin_left, p.margin_right];
    if targets.iter().all(|m| *m <= 0.0) {
        return;
    }
    let had = s.child("pgMar").is_some();
    let m = s.ensure_child("pgMar", SECT_ORDER);
    if !had {
        for (a, v) in [("header", "720"), ("footer", "720"), ("gutter", "0")] {
            m.set_attr(a, v);
        }
    }
    for (i, side) in ["top", "bottom", "left", "right"].iter().enumerate() {
        if targets[i] <= 0.0 {
            continue;
        }
        let tw = mm_to_twips(targets[i]);
        let old = int(m, side);
        if old.map(|o| (o.abs() - tw).abs() > 3).unwrap_or(true) {
            m.set_attr(side, &tw.to_string());
            let label = old.map(|o| num(twips_to_mm(o.abs()))).unwrap_or_else(|| "mặc định".into());
            t.margins.entry(i as u8).or_default().insert(label);
        }
    }
}

fn styles_part(root: &mut El, p: &Profile, t: &mut Tally) {
    if p.unify_fonts {
        // font mặc định của văn bản
        let dd = ensure_first(root, "docDefaults");
        let rd = ensure_first(dd, "rPrDefault");
        let rpr = ensure_first(rd, "rPr");
        let f = rpr.ensure_child("rFonts", RPR_ORDER);
        set_fonts(f, &p.font);
    }
    if let Some(rpr) = root.child_mut("docDefaults").and_then(|d| d.child_mut("rPrDefault")).and_then(|d| d.child_mut("rPr")) {
        strip_color(rpr, p, t, false);
    }
    for st in root.elements_mut().filter(|e| e.is("style")) {
        let id = st.attr("styleId").unwrap_or_default().to_lowercase();
        let hyperlink = id.contains("hyperlink");
        let Some(rpr) = st.child_mut("rPr") else { continue };
        if p.unify_fonts && !direct_symbol(rpr) {
            if let Some(f) = rpr.child_mut("rFonts") {
                set_fonts(f, &p.font);
            }
        }
        if !hyperlink {
            strip_color(rpr, p, t, false);
        }
    }
}
