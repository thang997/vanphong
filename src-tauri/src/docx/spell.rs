//! Soát chính tả tiếng Việt theo luật cố định, chạy offline. Ưu tiên ĐỘ CHÍNH XÁC hơn độ phủ: chỗ nào không chắc thì
//! không báo (báo nhầm làm người dùng khó chịu hơn bỏ sót).
//!
//! Một số luật và danh mục mượn (có chỉnh) từ nd30fmt — https://github.com/TrungXibia/nd30fmt (giấy phép MIT):
//! bảng vần / phụ âm đầu và quy tắc đặt dấu thanh (`vphon.py`), giải mã Telex sót (`telex.py`), danh sách từ chức năng
//! hay bị gõ lặp, các cặp sai → đúng chắc chắn và các mẫu khoảng trắng / dấu câu (`vspell.py`).

use std::collections::HashSet;
use std::sync::OnceLock;

/// Một lỗi tìm thấy trong đoạn văn (vị trí tính theo ký tự của đoạn).
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub wrong: String,
    pub sugg: Option<String>,
    pub kind: &'static str,
    pub reason: String,
}

/* ───────────────────────── Âm tiết tiếng Việt ───────────────────────── */

/// Nguyên âm và 5 dấu thanh: [không, sắc, huyền, hỏi, ngã, nặng].
const TONED: [[char; 6]; 12] = [
    ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
    ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
    ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
    ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
    ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
    ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
    ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
    ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
    ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
    ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
    ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
    ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
];

/// (nguyên âm gốc, thanh) của một ký tự thường; None nếu không phải nguyên âm.
fn vowel_tone(c: char) -> Option<(char, usize)> {
    for row in TONED.iter() {
        if let Some(t) = row.iter().position(|&x| x == c) {
            return Some((row[0], t));
        }
    }
    None
}

fn with_tone(base: char, tone: usize) -> char {
    TONED.iter().find(|r| r[0] == base).map(|r| r[tone]).unwrap_or(base)
}

const VOWELS: &str = "aăâeêioôơuưy";

fn is_vowel(c: char) -> bool {
    VOWELS.contains(c)
}

/// Chữ cái tiếng Việt (thường), có thể mang dấu thanh. Không có f j w z.
fn is_vi_letter(c: char) -> bool {
    "abcdđeghiklmnopqrstuvx".contains(c) || vowel_tone(c).is_some()
}

/// Chữ có dấu riêng của tiếng Việt (không phải ASCII).
fn is_vi_marked(c: char) -> bool {
    let l = lower(c);
    l == 'đ' || vowel_tone(l).map(|(b, t)| t > 0 || b != l || "ăâêôơư".contains(b)).unwrap_or(false)
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Bỏ dấu thanh: (chữ gốc giữ mũ/móc/trăng, thanh, vị trí các ký tự mang thanh).
fn split_tone(word: &str) -> (String, usize, Vec<usize>) {
    let mut base = String::new();
    let mut tone = 0;
    let mut pos = vec![];
    for (i, c) in word.chars().enumerate() {
        match vowel_tone(c) {
            Some((b, t)) => {
                if t > 0 {
                    tone = t;
                    pos.push(i);
                }
                base.push(b);
            }
            None => base.push(c),
        }
    }
    (base, tone, pos)
}

const ONSETS: [&str; 25] = [
    "ngh", "ng", "nh", "ph", "th", "tr", "ch", "gh", "kh", "b", "c", "d", "đ", "g", "h", "k", "l", "m", "n", "p",
    "r", "s", "t", "v", "x",
];

const RIMES_TXT: &str = "
a ac ach ai am an ang anh ao ap at au ay
ăc ăm ăn ăng ăp ăt
âc âm ân âng âp ât âu ây
e ec em en eng eo ep et
ê êch êm ên ênh êp êt êu
i ia ich im in inh ip it iu
iêc iêm iên iêng iêp iêt iêu
yêm yên yêng yêt yêu
o oc oi om on ong op ot ooc oong
oa oac oach oai oam oan oang oanh oao oap oat oay
oăc oăm oăn oăng oăt
oe oen oeo oet
ô ôc ôi ôm ôn ông ôp ôt
ơ ơi ơm ơn ơp ơt
u uc ui um un ung up ut
ua uôc uôi uôm uôn uông uôt
uâ uân uât uâng uây
uê uêch uênh uêu
uy uya uych uyn uynh uyp uyt uyu uyên uyêt uyêu
uơ
ư ưa ưc ưi ưm ưn ưng ưt ưu
ươc ươi ươm ươn ương ươp ươt ươu
y
";

fn rimes() -> &'static HashSet<&'static str> {
    static R: OnceLock<HashSet<&'static str>> = OnceLock::new();
    R.get_or_init(|| RIMES_TXT.split_whitespace().collect())
}

/// Tách (âm đầu, vần) từ chữ đã bỏ thanh. "gi"/"qu" xử lý riêng.
fn parse(base: &str) -> Option<(&str, String)> {
    let ch: Vec<char> = base.chars().collect();
    if ch.is_empty() {
        return None;
    }
    if ch.len() > 2 && ch[0] == 'q' && ch[1] == 'u' && is_vowel(ch[2]) {
        return Some(("qu", ch[2..].iter().collect()));
    }
    if ch.len() > 2 && ch[0] == 'g' && ch[1] == 'i' && is_vowel(ch[2]) {
        return Some(("gi", ch[2..].iter().collect()));
    }
    for o in ONSETS {
        if let Some(rest) = base.strip_prefix(o) {
            if rest.chars().next().map(is_vowel).unwrap_or(false) {
                return Some((o, rest.to_string()));
            }
        }
    }
    if is_vowel(ch[0]) {
        return Some(("", base.to_string()));
    }
    None
}

/// c/k, g/gh, ng/ngh tuỳ nguyên âm đứng sau (i e ê y là "nguyên âm trước").
fn onset_vowel_ok(onset: &str, rime: &str) -> bool {
    let first = rime.chars().next().unwrap_or('a');
    let front = "ieêy".contains(first);
    match onset {
        "k" | "gh" | "ngh" => front,
        "g" => !"eêy".contains(first),
        "c" | "ng" => !front,
        _ => true,
    }
}

const STOP_CODAS: [&str; 4] = ["c", "ch", "p", "t"];

/// Âm tiết (chữ thường) có hợp quy tắc chính tả tiếng Việt không (không xét vị trí dấu thanh).
pub fn valid_syllable(word: &str) -> bool {
    let (base, tone, pos) = split_tone(word);
    if pos.len() > 1 {
        return false;
    }
    let Some((onset, rime)) = parse(&base) else { return false };
    // "giếng" = gi + iêng (chữ i của "gi" nuốt mất), "giết" = gi + iêt
    let rime_ok = rimes().contains(rime.as_str())
        || (onset == "gi" && rime.starts_with('ê') && rimes().contains(format!("i{rime}").as_str()));
    if !rime_ok || !onset_vowel_ok(onset, &rime) {
        return false;
    }
    if STOP_CODAS.iter().any(|c| rime.ends_with(c)) && !(tone == 1 || tone == 5) {
        return false;
    }
    true
}

fn nucleus_indices(base: &[char]) -> Vec<usize> {
    let mut idx: Vec<usize> = base.iter().enumerate().filter(|(_, c)| is_vowel(**c)).map(|(i, _)| i).collect();
    let starts = |a: char, b: char| base.len() > 2 && base[0] == a && base[1] == b;
    if (starts('q', 'u') || starts('g', 'i')) && idx.len() > 1 && idx[0] == 1 {
        idx.remove(0);
    }
    idx
}

/// Vị trí đặt dấu thanh. `new_style`: hoà, thuỷ (khác kiểu cũ hòa, thủy chỉ ở vần oa oe uy không âm cuối).
fn tone_index(base: &[char], new_style: bool) -> Option<usize> {
    let idx = nucleus_indices(base);
    if idx.is_empty() {
        return None;
    }
    if let Some(&i) = idx.iter().rev().find(|&&i| "êơâăô".contains(base[i])) {
        return Some(i);
    }
    if let Some(&i) = idx.iter().find(|&&i| base[i] == 'ư') {
        return Some(i);
    }
    let last = *idx.last().unwrap();
    if last < base.len() - 1 || idx.len() == 1 {
        return Some(last);
    }
    if new_style && idx.len() == 2 {
        let pair: String = [base[idx[0]], base[idx[1]]].iter().collect();
        if pair == "oa" || pair == "oe" || pair == "uy" {
            return Some(idx[1]);
        }
    }
    Some(if idx.len() >= 3 { idx[1] } else { idx[0] })
}

fn place_tone(base: &str, tone: usize) -> String {
    let mut ch: Vec<char> = base.chars().collect();
    if tone == 0 {
        return base.to_string();
    }
    if let Some(i) = tone_index(&ch, false) {
        ch[i] = with_tone(ch[i], tone);
    }
    ch.into_iter().collect()
}

/// Dấu thanh đặt sai nguyên âm ("nghiã" → "nghĩa"); cả "hoà" lẫn "hòa" đều được coi là đúng.
fn misplaced_tone(word: &str) -> Option<String> {
    let (base, tone, pos) = split_tone(word);
    if tone == 0 || pos.len() != 1 {
        return None;
    }
    let bc: Vec<char> = base.chars().collect();
    let old = tone_index(&bc, false)?;
    let new = tone_index(&bc, true)?;
    if pos[0] == old || pos[0] == new {
        return None;
    }
    Some(place_tone(&base, tone))
}

/// Gợi ý chắc chắn cho âm tiết sai chỉ vì chọn nhầm phụ âm đầu c/k, g/gh, ng/ngh ("nghành" → "ngành").
fn onset_fix(word: &str) -> Option<String> {
    let swaps: [(&str, &str); 6] = [("ngh", "ng"), ("ng", "ngh"), ("gh", "g"), ("g", "gh"), ("k", "c"), ("c", "k")];
    for (from, to) in swaps {
        if let Some(rest) = word.strip_prefix(from) {
            if from == "ng" && rest.starts_with('h') || from == "g" && rest.starts_with(['h', 'i']) {
                continue;
            }
            if from == "c" && rest.starts_with('h') {
                continue;
            }
            let cand = format!("{to}{rest}");
            if valid_syllable(&cand) {
                return Some(cand);
            }
        }
    }
    None
}

/* ───────────────────────── Telex còn sót ───────────────────────── */

fn telex_core(s: &[char]) -> Option<(String, usize)> {
    let mut out = String::new();
    let mut sig = 0;
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let n = s.get(i + 1).copied().unwrap_or('\0');
        let n2 = s.get(i + 2).copied().unwrap_or('\0');
        if c == 'u' && n == 'o' && n2 == 'w' {
            out.push_str("ươ");
            i += 3;
            sig += 1;
            continue;
        }
        if c == 'd' && n == 'd' {
            out.push('đ');
            i += 2;
            sig += 1;
            continue;
        }
        if "aeo".contains(c) && n == c {
            out.push(match c { 'a' => 'â', 'e' => 'ê', _ => 'ô' });
            i += 2;
            sig += 1;
            continue;
        }
        if "aou".contains(c) && n == 'w' {
            out.push(match c { 'a' => 'ă', 'o' => 'ơ', _ => 'ư' });
            i += 2;
            sig += 1;
            continue;
        }
        if "wfjz".contains(c) {
            return None;
        }
        out.push(c);
        i += 1;
    }
    Some((out, sig))
}

/// Giải mã âm tiết gõ Telex chưa chuyển ("vieejt" → "việt", "dduowcj" → "được"): (chữ, số dấu hiệu Telex).
pub fn telex_decode(w: &str) -> Option<(String, usize)> {
    if !w.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let s: Vec<char> = w.to_lowercase().chars().collect();
    let codas = ["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];
    let mut cands: Vec<(Vec<char>, usize, usize)> = vec![];
    for (p, &ch) in s.iter().enumerate() {
        let tone = match ch { 's' => 1, 'f' => 2, 'r' => 3, 'x' => 4, 'j' => 5, _ => 0 };
        if tone > 0 && p > 0 {
            let tail: String = s[p + 1..].iter().collect();
            // phím dấu gõ ngay sau nguyên âm ("vieejt") hoặc ở cuối chữ ("dduowcj")
            if ("aeiouyw".contains(s[p - 1]) && codas.contains(&tail.as_str())) || tail.is_empty() {
                let mut body = s[..p].to_vec();
                body.extend_from_slice(&s[p + 1..]);
                cands.push((body, tone, 1));
            }
        }
    }
    cands.push((s.clone(), 0, 0));
    for (body, tone, bonus) in cands {
        let Some((out, sig)) = telex_core(&body) else { continue };
        let sig = sig + bonus;
        if sig == 0 {
            continue;
        }
        let word = place_tone(&out, tone);
        if valid_syllable(&word) {
            return Some((word, sig));
        }
    }
    None
}

/* ───────────────────────── Danh mục ───────────────────────── */

/// Cặp sai → đúng chắc chắn (so khớp nguyên từ/cụm, không phân biệt hoa thường). Chỉ cặp KHÔNG có nghĩa khác.
const PAIRS: &[(&str, &str)] = &[
    // từ nd30fmt
    ("sử lý", "xử lý"), ("sử lí", "xử lí"), ("xử dụng", "sử dụng"), ("xữ dụng", "sử dụng"), ("sữ dụng", "sử dụng"),
    ("sát nhập", "sáp nhập"), ("ngề nghiệp", "nghề nghiệp"), ("bổ xung", "bổ sung"), ("bỏ sung", "bổ sung"),
    ("chính xát", "chính xác"), ("chặc chẽ", "chặt chẽ"), ("trao dồi", "trau dồi"), ("xuất xắc", "xuất sắc"),
    ("sơ xuất", "sơ suất"), ("suất xứ", "xuất xứ"), ("xuất sứ", "xuất xứ"), ("dỏ ràng", "rõ ràng"), ("rỏ ràng", "rõ ràng"),
    ("lảng phí", "lãng phí"), ("giám xát", "giám sát"), ("vướn mắc", "vướng mắc"), ("vướng mắt", "vướng mắc"),
    ("trương trình", "chương trình"), ("kế hoặc", "kế hoạch"), ("quy hoặch", "quy hoạch"), ("triễn khai", "triển khai"),
    ("phát triễn", "phát triển"),
    // bổ sung, hay gặp trong hợp đồng
    ("chuẩn đoán", "chẩn đoán"), ("tranh dành", "tranh giành"), ("giành dụm", "dành dụm"), ("dành giật", "giành giật"),
    ("chách nhiệm", "trách nhiệm"), ("trách nghiệm", "trách nhiệm"), ("chanh chấp", "tranh chấp"),
    ("bồi thườn", "bồi thường"), ("sữa chữa", "sửa chữa"), ("sửa chửa", "sửa chữa"), ("sữa đổi", "sửa đổi"),
    ("chỉnh sữa", "chỉnh sửa"), ("xem sét", "xem xét"), ("sắp sếp", "sắp xếp"), ("sản suất", "sản xuất"),
    ("năng xuất", "năng suất"), ("lãi xuất", "lãi suất"), ("công xuất", "công suất"), ("giữ liệu", "dữ liệu"),
    ("dữ gìn", "giữ gìn"), ("dao dịch", "giao dịch"), ("chi tiếc", "chi tiết"), ("nghĩa vũ", "nghĩa vụ"),
    ("thời hạng", "thời hạn"), ("kiểm xoát", "kiểm soát"), ("sác nhận", "xác nhận"), ("sác định", "xác định"),
    ("sung đột", "xung đột"), ("chuyễn khoản", "chuyển khoản"), ("sử phạt", "xử phạt"), ("xét sử", "xét xử"),
    ("giải quyếc", "giải quyết"), ("thanh lí hợp đồng", "thanh lý hợp đồng"), ("đính kém", "đính kèm"),
    ("bảo lãng", "bảo lãnh"), ("cam kếc", "cam kết"), ("hiệu lựt", "hiệu lực"), ("bất khả kháng cự", "bất khả kháng"),
];

/// Từ hay bị gõ lặp mà không bao giờ lặp hợp lệ (nd30fmt, bỏ "tại", "theo" vì "hiện tại tại…", "tiếp theo theo…").
/// Không thêm chữ có thể là ranh giới hai từ ghép: "đảm bảo | bảo mật", "quy định | định kỳ", "hợp đồng | đồng thời".
const DUP_WORDS: &str = "của và các những để với trong được cho có này đó thì mà bởi đã sẽ đang nên cũng hoặc nhưng là
không trả nộp";

/// Từ láy / lặp hợp lệ — không báo dù đứng sát nhau.
const REDUP_OK: &str = "từ đi xa dần lâu thường đâu ai mỗi chầm rất nhiều ngày người năm tháng đêm hàng nhà vừa cùng
mau thật luôn sớm hôm ngay tuần chiều sáng tối khắp nơi đời kiếp phút giây chốc ầm ào lắm quá cứ đều mãi hoài
riêng dài";

/// Chữ Anh (hoặc viết tắt) mà bộ giải Telex hiểu nhầm là chữ Việt.
const TELEX_STOP: &str = "door doors poor moor boor deer beer peer seer veer cheer sheer steer queer sees ddos booms";

/// Địa danh / tên riêng hợp lệ nhưng không theo vần chuẩn.
const NAME_OK: &str = "đắk lắk búk";

fn set(s: &'static str) -> HashSet<&'static str> {
    s.split_whitespace().collect()
}

fn dup_words() -> &'static HashSet<&'static str> {
    static S: OnceLock<HashSet<&'static str>> = OnceLock::new();
    S.get_or_init(|| set(DUP_WORDS))
}
fn redup_ok() -> &'static HashSet<&'static str> {
    static S: OnceLock<HashSet<&'static str>> = OnceLock::new();
    S.get_or_init(|| set(REDUP_OK))
}
fn telex_stop() -> &'static HashSet<&'static str> {
    static S: OnceLock<HashSet<&'static str>> = OnceLock::new();
    S.get_or_init(|| set(TELEX_STOP))
}
fn name_ok() -> &'static HashSet<&'static str> {
    static S: OnceLock<HashSet<&'static str>> = OnceLock::new();
    S.get_or_init(|| set(NAME_OK))
}

/* ───────────────────────── Tách từ ───────────────────────── */

#[derive(Debug)]
struct Tok {
    s: usize,
    e: usize,
    text: String,
    lower: String,
    /// Nằm trong cụm "kỹ thuật" (email, đường dẫn, số hiệu 30/2020/NĐ-CP, chữ dính số…) → không soát.
    tech: bool,
}

fn is_word_char(c: char) -> bool {
    c.is_alphabetic() || ('\u{300}'..='\u{36f}').contains(&c)
}

fn is_space(c: char) -> bool {
    c == ' ' || c == '\u{a0}'
}

fn tokenize(t: &[char]) -> Vec<Tok> {
    // cụm = chuỗi ký tự không phải khoảng trắng
    let mut tech = vec![false; t.len()];
    let mut i = 0;
    while i < t.len() {
        if t[i].is_whitespace() || t[i] == '\u{fffc}' {
            i += 1;
            continue;
        }
        let s = i;
        while i < t.len() && !t[i].is_whitespace() && t[i] != '\u{fffc}' {
            i += 1;
        }
        let chunk = &t[s..i];
        let has = |c: char| chunk.contains(&c);
        let between = |p: char| {
            (1..chunk.len().saturating_sub(1)).any(|k| chunk[k] == p && chunk[k - 1].is_alphanumeric() && chunk[k + 1].is_alphanumeric())
        };
        let is_tech = "@/\\_#=&%+*<>|~^$".chars().any(has)
            || (chunk.iter().any(|c| c.is_ascii_digit()) && chunk.iter().any(|c| c.is_alphabetic()))
            || between('.')
            || between('-')
            || between('\'')
            || between('’');
        if is_tech {
            for x in &mut tech[s..i] {
                *x = true;
            }
        }
    }
    let mut out = vec![];
    let mut i = 0;
    while i < t.len() {
        if !is_word_char(t[i]) {
            i += 1;
            continue;
        }
        let s = i;
        while i < t.len() && (is_word_char(t[i]) || t[i].is_ascii_digit()) {
            i += 1;
        }
        let text: String = t[s..i].iter().collect();
        out.push(Tok { s, e: i, lower: text.to_lowercase(), text, tech: tech[s] });
    }
    out
}

fn only_spaces(t: &[char], a: usize, b: usize) -> bool {
    b > a && t[a..b].iter().all(|&c| is_space(c))
}

/// Giữ kiểu viết hoa của chữ gốc cho chữ gợi ý.
fn apply_case(orig: &str, sugg: &str) -> String {
    let letters: Vec<char> = orig.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() >= 2 && letters.iter().all(|c| c.is_uppercase()) {
        return sugg.to_uppercase();
    }
    if orig.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
        let mut cs = sugg.chars();
        if let Some(f) = cs.next() {
            return f.to_uppercase().chain(cs).collect();
        }
    }
    sugg.to_string()
}

fn all_upper(s: &str) -> bool {
    s.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase())
}

/// Chữ hoa nằm giữa chữ ("ĐIều", "iPhone", "DDoS") → tên riêng/chữ đặc biệt, bỏ qua.
fn mixed_case(s: &str) -> bool {
    !all_upper(s) && s.chars().skip(1).any(|c| c.is_uppercase())
}

/* ───────────────────────── Các luật ───────────────────────── */

fn sl(t: &[char], a: usize, b: usize) -> String {
    t[a..b].iter().collect()
}

fn found(t: &[char], s: usize, e: usize, sugg: Option<String>, kind: &'static str, reason: &str) -> Found {
    Found { start: s, end: e, wrong: sl(t, s, e), sugg, kind, reason: reason.to_string() }
}

fn pair_rule(t: &[char], toks: &[Tok], out: &mut Vec<Found>) {
    let max_words = PAIRS.iter().map(|(k, _)| k.split(' ').count()).max().unwrap_or(1);
    let mut i = 0;
    while i < toks.len() {
        let mut hit = false;
        for n in (1..=max_words.min(toks.len() - i)).rev() {
            let group = &toks[i..i + n];
            if group.iter().any(|g| g.tech) {
                continue;
            }
            if (1..n).any(|k| !only_spaces(t, group[k - 1].e, group[k].s)) {
                continue;
            }
            let key = group.iter().map(|g| g.lower.as_str()).collect::<Vec<_>>().join(" ");
            if let Some((_, right)) = PAIRS.iter().find(|(k, _)| *k == key) {
                let (s, e) = (group[0].s, group[n - 1].e);
                let wrong = sl(t, s, e);
                let sugg = apply_case(&wrong, right);
                out.push(Found { start: s, end: e, wrong, sugg: Some(sugg), kind: "pair", reason: "Viết sai chính tả".into() });
                i += n;
                hit = true;
                break;
            }
        }
        if !hit {
            i += 1;
        }
    }
}

fn dup_rule(t: &[char], toks: &[Tok], out: &mut Vec<Found>) {
    for w in toks.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if a.tech || b.tech || a.lower != b.lower || a.text.chars().count() < 2 || !only_spaces(t, a.e, b.s) {
            continue;
        }
        if redup_ok().contains(a.lower.as_str()) {
            continue;
        }
        if !dup_words().contains(a.lower.as_str()) {
            continue;
        }
        // "chi trả | trả trước", "hoàn trả | trả lại": chữ thứ hai mở đầu từ ghép
        if a.lower == "trả" {
            let after = toks.iter().find(|x| x.s >= b.e).map(|x| x.lower.as_str()).unwrap_or("");
            if ["trước", "sau", "lại", "góp", "tiền", "nợ", "lương", "phí", "chậm", "dần", "đủ", "hết", "thưởng"].contains(&after) {
                continue;
            }
        }
        out.push(Found {
            start: a.s,
            end: b.e,
            wrong: sl(t, a.s, b.e),
            sugg: Some(a.text.clone()),
            kind: "dup",
            reason: format!("Lặp từ \"{}\"", a.text),
        });
    }
}

/// Đầu cụm không phải khoảng trắng chứa vị trí `i` (lùi tối đa tới đầu đoạn).
fn chunk_start(t: &[char], mut i: usize) -> usize {
    while i > 0 && !t[i - 1].is_whitespace() && t[i - 1] != '\u{fffc}' {
        i -= 1;
    }
    i
}

fn word_end(t: &[char], mut i: usize) -> usize {
    while i < t.len() && (is_word_char(t[i]) || t[i].is_ascii_digit()) {
        i += 1;
    }
    i
}

fn near_tech(t: &[char], a: usize, b: usize) -> bool {
    let s: String = t[a.saturating_sub(12)..(b + 12).min(t.len())].iter().collect::<String>().to_lowercase();
    s.contains(['/', '@', '\\']) || s.contains("www") || s.contains("http")
        || [".com", ".vn", ".gov", ".org", ".net", ".edu"].iter().any(|d| s.contains(d))
}

/// Hai chữ dính quanh dấu câu ([ws, k) và (k, we)) là văn xuôi tiếng Việt, không phải mã/định danh
/// ("hh:mm", "App.ChamCong", "Spec.Labels" → bỏ qua): ít nhất một chữ có dấu tiếng Việt, không chữ nào viết hoa giữa chữ.
fn prose_pair(t: &[char], ws: usize, k: usize, we: usize) -> bool {
    let (a, b) = (sl(t, ws, k), sl(t, k + 1, we));
    (a.chars().any(is_vi_marked) || b.chars().any(is_vi_marked)) && !mixed_case(&a) && !mixed_case(&b)
}

fn space_rules(t: &[char], tech_at: &dyn Fn(usize) -> bool, out: &mut Vec<Found>) {
    let n = t.len();
    // dấu cách để căn cột (chữ ký, số hiệu…): đoạn có ≥ 3 dấu cách liền → không gộp dấu cách
    let has3 = t.windows(3).any(|w| w.iter().all(|&c| is_space(c)));
    let mut i = 0;
    while i < n {
        if !is_space(t[i]) {
            i += 1;
            continue;
        }
        let s = i;
        while i < n && is_space(t[i]) {
            i += 1;
        }
        let e = i; // [s, e) là dãy dấu cách
        if s == 0 || e >= n {
            continue;
        }
        let prev = t[s - 1];
        let next = t[e];
        // 1) dấu cách trước dấu câu: "tháng ," → "tháng,"
        if (prev.is_alphanumeric() || prev == ')' || prev == '"' || prev == '”') && ",;:!?.".contains(next) && t[s..e].iter().all(|&c| c == ' ') {
            let after = t.get(e + 1).copied();
            let closes = after.map(|c| c.is_whitespace() || ")\"”’»".contains(c)).unwrap_or(true);
            let ellipsis = next == '.' && after == Some('.');
            let cs = chunk_start(t, s - 1);
            if closes && !ellipsis && !tech_at(s - 1) && !(next == ':' && prev.is_ascii_digit()) {
                let wrong = sl(t, cs, e + 1);
                let sugg = format!("{}{}", sl(t, cs, s), next);
                out.push(Found { start: cs, end: e + 1, wrong, sugg: Some(sugg), kind: "space", reason: "Thừa dấu cách trước dấu câu".into() });
                continue;
            }
            // "tháng ,kể" → "tháng, kể": dấu cách đặt nhầm phía trước dấu phẩy
            if ",;".contains(next)
                && prev.is_alphabetic()
                && after.map(|c| c.is_alphabetic()).unwrap_or(false)
                && !tech_at(s - 1)
                && !near_tech(t, e, e + 1)
            {
                let we = word_end(t, e + 1);
                let sugg = format!("{}{} {}", sl(t, cs, s), next, sl(t, e + 1, we));
                out.push(Found { start: cs, end: we, wrong: sl(t, cs, we), sugg: Some(sugg), kind: "space", reason: "Dấu cách đặt sai chỗ quanh dấu câu".into() });
                continue;
            }
        }
        // 2) hai dấu cách liền giữa chữ
        if e - s >= 2 && !has3 && (prev.is_alphabetic() || ",;:)".contains(prev)) && next.is_alphabetic() {
            let cs = chunk_start(t, s - 1);
            let we = word_end(t, e);
            if !tech_at(s - 1) && !tech_at(e) {
                let wrong = sl(t, cs, we);
                let sugg = format!("{} {}", sl(t, cs, s), sl(t, e, we));
                out.push(Found { start: cs, end: we, wrong, sugg: Some(sugg), kind: "space", reason: "Thừa dấu cách".into() });
            }
        }
    }
    // 3) thiếu dấu cách sau , ; :  ("Hà Nội,ngày" → "Hà Nội, ngày")
    for k in 2..n.saturating_sub(2) {
        let p = t[k];
        if !",;:".contains(p) {
            continue;
        }
        let before_ok = t[k - 1].is_alphabetic() && t[k - 2].is_alphabetic();
        let after_ok = t[k + 1].is_alphabetic() && t[k + 2].is_alphabetic();
        if !before_ok || !after_ok || near_tech(t, k, k + 1) {
            continue;
        }
        let mut ws = k;
        while ws > 0 && is_word_char(t[ws - 1]) {
            ws -= 1;
        }
        let we = word_end(t, k + 1);
        if !prose_pair(t, ws, k, we) {
            continue;
        }
        let sugg = format!("{}{} {}", sl(t, ws, k), p, sl(t, k + 1, we));
        out.push(Found { start: ws, end: we, wrong: sl(t, ws, we), sugg: Some(sugg), kind: "space", reason: "Thiếu dấu cách sau dấu câu".into() });
    }
    // 4) thiếu dấu cách sau dấu chấm hết câu: "ký.Bên" → "ký. Bên" (chữ thường ≥ 2 trước, Hoa + thường sau)
    for k in 2..n.saturating_sub(2) {
        if t[k] != '.' {
            continue;
        }
        let low = |c: char| c.is_alphabetic() && c.is_lowercase();
        if !(low(t[k - 1]) && low(t[k - 2]) && t[k + 1].is_uppercase() && low(t[k + 2])) || near_tech(t, k, k + 1) {
            continue;
        }
        let mut ws = k;
        while ws > 0 && is_word_char(t[ws - 1]) {
            ws -= 1;
        }
        let we = word_end(t, k + 1);
        if !prose_pair(t, ws, k, we) {
            continue;
        }
        let sugg = format!("{}. {}", sl(t, ws, k), sl(t, k + 1, we));
        out.push(Found { start: ws, end: we, wrong: sl(t, ws, we), sugg: Some(sugg), kind: "space", reason: "Thiếu dấu cách sau dấu chấm".into() });
    }
    // 5) dấu gạch ngăn cách hai cụm chữ chỉ có dấu cách một bên: "Độc lập -Tự do", "Độc lập- Tự do" → "Độc lập - Tự do".
    //    Chữ ghép / mã (e-mail, CCSD-DL-EU: không cách bên nào), số âm, gạch đầu dòng, mục "3- …" không bị bắt.
    for k in 1..n.saturating_sub(1) {
        if !"-–—".contains(t[k]) {
            continue;
        }
        let (sp_before, sp_after) = (t[k - 1] == ' ', t[k + 1] == ' ');
        if sp_before == sp_after {
            continue;
        }
        // chữ liền trước (bỏ dấu cách) và chữ liền sau phải là chữ cái, trên cùng một dòng
        let lb = if sp_before { k.checked_sub(2) } else { Some(k - 1) };
        let ra = if sp_after { k + 2 } else { k + 1 };
        let (Some(lb), Some(&rc)) = (lb, t.get(ra)) else { continue };
        if !t[lb].is_alphabetic() || !rc.is_alphabetic() || tech_at(lb) || tech_at(ra) || near_tech(t, k, k + 1) {
            continue;
        }
        if sp_before && k >= 2 && t[k - 2] == ' ' {
            continue; // nhiều dấu cách → căn cột, bỏ qua
        }
        let mut ws = lb;
        while ws > 0 && is_word_char(t[ws - 1]) {
            ws -= 1;
        }
        let we = word_end(t, ra);
        let sugg = format!("{} {} {}", sl(t, ws, lb + 1), t[k], sl(t, ra, we));
        out.push(Found { start: ws, end: we, wrong: sl(t, ws, we), sugg: Some(sugg), kind: "space", reason: "Dấu gạch thiếu dấu cách một bên".into() });
    }
}

fn word_rules(t: &[char], toks: &[Tok], out: &mut Vec<Found>) {
    let marked = toks.iter().filter(|x| x.text.chars().any(is_vi_marked)).count();
    let vietnamese = marked >= 2 && marked * 4 >= toks.len();
    for tk in toks {
        if tk.tech || tk.text.chars().any(|c| ('\u{300}'..='\u{36f}').contains(&c)) {
            continue;
        }
        // không soát chữ đứng sát dấu nháy (M'Nông) hoặc ngay sau chữ số
        let prev = if tk.s > 0 { t[tk.s - 1] } else { ' ' };
        let next = t.get(tk.e).copied().unwrap_or(' ');
        if "'’".contains(prev) || "'’".contains(next) || prev.is_ascii_digit() {
            continue;
        }
        let low = &tk.lower;
        let has_mark = tk.text.chars().any(is_vi_marked);
        if mixed_case(&tk.text) {
            continue;
        }
        if has_mark {
            if !low.chars().all(is_vi_letter) || name_ok().contains(low.as_str()) {
                continue; // chữ nước ngoài có dấu (é, ü…) hoặc địa danh đặc biệt
            }
            let n = low.chars().count();
            if !low.chars().any(|c| vowel_tone(c).is_some()) || (all_upper(&tk.text) && n <= 2) {
                continue; // viết tắt: NĐ, ĐKKD, HĐQT…
            }
            if !valid_syllable(low) {
                // chữ viết hoa chữ đầu, không đứng đầu câu → nhiều khả năng là tên riêng (Niê, Kpă…): bỏ qua
                let capital = tk.text.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) && !all_upper(&tk.text);
                if capital && !sentence_start(t, tk.s) {
                    continue;
                }
                let sugg = onset_fix(low).map(|s| apply_case(&tk.text, &s));
                let reason = if sugg.is_some() { "Viết sai chính tả" } else { "Chữ không đúng chính tả tiếng Việt — kiểm tra lại" };
                out.push(found(t, tk.s, tk.e, sugg, "syllable", reason));
                continue;
            }
            if let Some(fix) = misplaced_tone(low) {
                out.push(found(t, tk.s, tk.e, Some(apply_case(&tk.text, &fix)), "tone", "Đặt dấu thanh sai chỗ"));
            }
            continue;
        }
        // Telex còn sót: chỉ trong đoạn tiếng Việt, chữ ASCII 3–9 ký tự, không viết hoa toàn bộ
        let n = tk.text.chars().count();
        if !vietnamese || !(3..=9).contains(&n) || all_upper(&tk.text) || telex_stop().contains(low.as_str()) {
            continue;
        }
        if valid_syllable(low) {
            continue;
        }
        if let Some((word, sig)) = telex_decode(low) {
            if sig >= 2 {
                out.push(found(t, tk.s, tk.e, Some(apply_case(&tk.text, &word)), "telex", "Còn sót phím gõ Telex"));
            }
        }
    }
}

fn sentence_start(t: &[char], mut i: usize) -> bool {
    while i > 0 && is_space(t[i - 1]) {
        i -= 1;
    }
    i == 0 || ".!?:;\"“(…-–\n\t\u{fffc}".contains(t[i - 1])
}

/// Soát một đoạn văn (chữ thuần; ký tự U+FFFC = hình/trường/đối tượng, coi như ngăn cách).
pub fn check(t: &[char]) -> Vec<Found> {
    let toks = tokenize(t);
    let tech_pos: Vec<bool> = {
        let mut v = vec![false; t.len()];
        for tk in &toks {
            if tk.tech {
                for x in &mut v[tk.s..tk.e] {
                    *x = true;
                }
            }
        }
        v
    };
    let tech_at = |i: usize| tech_pos.get(i).copied().unwrap_or(false);
    let mut all = vec![];
    pair_rule(t, &toks, &mut all);
    word_rules(t, &toks, &mut all);
    dup_rule(t, &toks, &mut all);
    space_rules(t, &tech_at, &mut all);
    // ưu tiên: cặp sai > telex > dấu thanh > âm tiết > lặp từ > khoảng trắng; bỏ lỗi chồng lên lỗi đã nhận
    let prio = |k: &str| match k {
        "pair" => 0,
        "telex" => 1,
        "tone" => 2,
        "syllable" => 3,
        "dup" => 4,
        _ => 5,
    };
    all.sort_by_key(|f| (prio(f.kind), f.start));
    let mut kept: Vec<Found> = vec![];
    for f in all {
        if kept.iter().all(|k| f.end <= k.start || f.start >= k.end) {
            kept.push(f);
        }
    }
    kept.sort_by_key(|f| f.start);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &str) -> Vec<(String, Option<String>, &'static str)> {
        let t: Vec<char> = s.chars().collect();
        check(&t).into_iter().map(|f| (f.wrong, f.sugg, f.kind)).collect()
    }

    fn one(s: &str, wrong: &str, sugg: &str) {
        let r = run(s);
        assert!(
            r.iter().any(|(w, g, _)| w == wrong && g.as_deref() == Some(sugg)),
            "{s:?}: mong {wrong:?} → {sugg:?}, được {r:?}"
        );
    }

    fn none(s: &str) {
        let r = run(s);
        assert!(r.is_empty(), "{s:?}: không mong lỗi, được {r:?}");
    }

    #[test]
    fn dash_spacing() {
        one("Độc lập -Tự do - Hạnh phúc", "lập -Tự", "lập - Tự");
        one("Độc lập- Tự do - Hạnh phúc", "lập- Tự", "lập - Tự");
        none("Độc lập - Tự do - Hạnh phúc");
        none("Gửi qua e-mail cho Bên B, mã hàng CCSD-DL-EU.");
        none("- Giá trị hợp đồng đã bao gồm thuế.");
        none("3- Hai bên cùng phối hợp.");
        none("Nhiệt độ -5 độ, giao hàng từ 1-2 tuần.");
    }

    #[test]
    fn syllables() {
        for w in ["hoà", "hòa", "thuỷ", "thủy", "nguyễn", "quyết", "giếng", "giữa", "người", "được", "khuya", "xoong", "gì", "kỹ", "quý", "khuấy", "ngoài", "tiếng", "việt", "đồng"] {
            assert!(valid_syllable(w), "{w} phải hợp lệ");
        }
        for w in ["đươc", "kêt", "nghành", "hơp", "ngiệm", "kái", "thànhh"] {
            assert!(!valid_syllable(w), "{w} phải sai");
        }
    }

    #[test]
    fn telex() {
        assert_eq!(telex_decode("vieejt").map(|x| x.0), Some("việt".into()));
        assert_eq!(telex_decode("dduowcj").map(|x| x.0), Some("được".into()));
        assert_eq!(telex_decode("nhaanj").map(|x| x.0), Some("nhận".into()));
    }

    #[test]
    fn positives() {
        one("Người lao động thực hiện công việc sử lý hồ sơ.", "sử lý", "xử lý");
        one("Sử lý hồ sơ tại văn phòng công ty.", "Sử lý", "Xử lý");
        one("Mức lương được trả trả vào ngày 05 hằng tháng.", "trả trả", "trả");
        one("Hợp đồng có thời hạn 12 tháng ,kể từ ngày ký.", "tháng ,kể", "tháng, kể");
        one("Hợp đồng có thời hạn 12 tháng , kể từ ngày ký.", "tháng ,", "tháng,");
        one("Hợp đồng có thời hạn 12 tháng,kể từ ngày ký.", "tháng,kể", "tháng, kể");
        one("Hai bên  cùng thống nhất ký kết hợp đồng.", "bên  cùng", "bên cùng");
        one("Công ty cổ phần Vieejt Nam cam kết thực hiện.", "Vieejt", "Việt");
        one("Bên B có nghiã vụ thanh toán đúng hạn.", "nghiã", "nghĩa");
        one("Bên B hoạt động trong nghành xây dựng.", "nghành", "ngành");
        one("Bên A đã ký.Bên B chưa ký hợp đồng.", "ký.Bên", "ký. Bên");
        one("Hai bên cam kết thực hiện đúng chuẩn đoán của bác sĩ.", "chuẩn đoán", "chẩn đoán");
        let r = run("Hai bên thống nhất đươc các điều khoản.");
        assert!(r.iter().any(|(w, g, k)| w == "đươc" && g.is_none() && *k == "syllable"), "{r:?}");
    }

    #[test]
    fn negatives() {
        none("Cộng hoà xã hội chủ nghĩa Việt Nam, hòa bình và thuỷ lợi, thủy sản.");
        none("Ông Nguyễn Văn A, sinh năm 1980, quê ở Đắk Lắk.");
        none("Căn cứ Nghị định số 30/2020/NĐ-CP ngày 05/3/2020 của Chính phủ.");
        none("Liên hệ email nguyenvana@congty.com.vn hoặc www.congty.vn để biết thêm.");
        none("Từ từ rồi tính, ngày ngày đi làm, người người vui vẻ.");
        none("Mức phí là 1,5% mỗi tháng, thanh toán lúc 10:30 sáng.");
        none("Theo Giấy chứng nhận ĐKKD và quyết định của HĐQT, NĐ số 10.");
        none("Tên sản phẩm: iPhone, Microsoft Word, door, the meeting room.");
        none("ĐẠI DIỆN BÊN A                    ĐẠI DIỆN BÊN B");
        none("Điều 1. Công việc và địa điểm làm việc");
        none("Bên A (sau đây gọi là “Bên thuê”) đồng ý.");
        none("Tp.HCM, v.v. và các tỉnh Bà Rịa-Vũng Tàu.");
        none("Ông M'Nông và bà H'Hen Niê đã đến.");
        none("Số Sđt của bên A là\u{a0}: 0912; Họ tên\u{a0}: Nguyễn Văn A.");
        none("Hai bên đảm bảo bảo mật thông tin theo quy định định kỳ; hợp đồng đồng thời có hiệu lực.");
        none("Bên A chi trả trả trước 30% giá trị, hiện tại tại công ty, bước tiếp theo theo quy trình.");
        none("Thời gian ghi theo định dạng hh:mm, lưu ở App.ChamCong và Spec.Labels của hệ thống.");
    }
}
