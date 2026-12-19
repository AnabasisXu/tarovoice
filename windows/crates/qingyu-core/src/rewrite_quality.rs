use std::collections::BTreeSet;
use std::sync::OnceLock;

use fancy_regex::Regex;

use crate::formatter::{applying_aliases, collect_alias_edits, ChineseFormatter};
use crate::i18n::ui_text;
use crate::models::{AppSettings, EditRisk, LexiconEntry};
use crate::pinyin::PinyinHelper;

const NEGATION_IDIOMS: &[&str] = &[
    "不然的话", "要不然", "不然", "不过", "可不可以", "要不要", "是不是", "能不能", "会不会",
    "好不好", "对不对", "行不行", "有没有", "不仅如此", "不仅", "不但", "不只", "不光",
    "不管", "不论", "不好意思", "不客气", "不错", "差不多吧", "差不多", "不可思议", "不得不",
    "免不了", "不至于", "一不小心", "不妨", "不禁", "不时",
    "非得", "除非", "非但",
    "特别", "别的", "区别", "分别", "级别", "个别", "告别", "识别", "辨别", "差别", "性别", "类别",
    "未知", "无论", "无所谓", "无聊", "无缝", "无奈", "无敌",
];

fn compile_once<'a>(slot: &'a OnceLock<Regex>, pattern: &str) -> &'a Regex {
    slot.get_or_init(|| Regex::new(pattern).expect("valid static regex"))
}

fn push_unique_term(terms: &mut Vec<String>, seen: &mut BTreeSet<String>, term: &str, max_terms: usize) {
    let t = term.trim();
    if t.is_empty() || terms.len() >= max_terms {
        return;
    }
    if seen.insert(t.to_lowercase()) {
        terms.push(t.to_string());
    }
}

impl ChineseFormatter {
    /// Counts non-whitespace, non-punctuation characters (Unicode letters & numbers).
    pub fn effective_char_count(text: &str) -> usize {
        text.chars()
            .filter(|c| c.is_alphabetic() || c.is_numeric())
            .count()
    }

    /// Runs only safe alias replacement and collects up to `max_terms` relevant lexicon entries.
    pub fn prepare_for_llm(
        raw_text: &str,
        entries: &[LexiconEntry],
        settings: &AppSettings,
        max_terms: usize,
    ) -> (String, Vec<String>) {
        let trimmed = raw_text.trim();
        if trimmed.is_empty() {
            return (String::new(), Vec::new());
        }

        let alias_plan = collect_alias_edits(trimmed, entries);
        let applied_aliases: Vec<_> = alias_plan
            .iter()
            .cloned()
            .map(|mut item| {
                item.applied = !(item.risk == EditRisk::High && !settings.auto_apply_high_risk_edits);
                item
            })
            .collect();
        let prepared = applying_aliases(&applied_aliases, trimmed);

        let mut terms: Vec<String> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();

        for edit in &alias_plan {
            push_unique_term(&mut terms, &mut seen, &edit.replacement, max_terms);
        }
        if terms.len() >= max_terms {
            return (prepared, terms);
        }

        let lower_raw = trimmed.to_lowercase();
        let lower_prep = prepared.to_lowercase();
        for entry in entries {
            if terms.len() >= max_terms {
                break;
            }
            let term = entry.term.trim();
            if term.chars().count() < 2 {
                continue;
            }
            let lt = term.to_lowercase();
            if lower_raw.contains(&lt) || lower_prep.contains(&lt) {
                push_unique_term(&mut terms, &mut seen, term, max_terms);
            }
        }
        if terms.len() >= max_terms {
            return (prepared, terms);
        }

        let text_sylls = PinyinHelper::analyze(&prepared).syllables;
        let joined_text = format!(" {} ", text_sylls.join(" "));
        let fuzzy_joined = if settings.enable_fuzzy_pinyin {
            let f: Vec<String> = text_sylls
                .iter()
                .map(|s| PinyinHelper::fuzzy_normalize(s))
                .collect();
            format!(" {} ", f.join(" "))
        } else {
            String::new()
        };

        for entry in entries {
            if terms.len() >= max_terms {
                break;
            }
            let term = entry.term.trim();
            if term.chars().count() < 2 || !term.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)) {
                continue;
            }
            let sylls = PinyinHelper::analyze(term).syllables;
            if sylls.len() < 2 {
                continue;
            }
            let needle = format!(" {} ", sylls.join(" "));
            if joined_text.contains(&needle) {
                push_unique_term(&mut terms, &mut seen, term, max_terms);
                continue;
            }
            if settings.enable_fuzzy_pinyin {
                let f: Vec<String> = sylls.iter().map(|s| PinyinHelper::fuzzy_normalize(s)).collect();
                let f_needle = format!(" {} ", f.join(" "));
                if fuzzy_joined.contains(&f_needle) {
                    push_unique_term(&mut terms, &mut seen, term, max_terms);
                }
            }
        }

        (prepared, terms)
    }

    /// Relaxed accuracy guard strictly for LLM rewrite outputs.
    pub fn llm_rewrite_quality_note(original: &str, replacement: &str) -> Option<String> {
        let orig_trim = original.trim();
        let rep_trim = replacement.trim();
        if rep_trim.is_empty() {
            return Some(ui_text("润色结果为空"));
        }

        let orig_len = Self::effective_char_count(orig_trim);
        let rep_len = Self::effective_char_count(rep_trim);
        if rep_len == 0 {
            return Some(ui_text("润色结果为空"));
        }
        if orig_len >= 10 {
            let ratio = rep_len as f64 / orig_len as f64;
            if !(0.35..=1.25).contains(&ratio) {
                return Some(ui_text("字数变化过大，请核对是否遗漏或扩写"));
            }
        } else if orig_len > 0 {
            let ratio = rep_len as f64 / orig_len as f64;
            if ratio < 0.2 || rep_len > orig_len + 8 {
                return Some(ui_text("字数变化过大，请核对是否遗漏或扩写"));
            }
        }

        if extract_negation_categories(orig_trim) != extract_negation_categories(rep_trim) {
            return Some(ui_text("涉及否定含义变化，请核对原意"));
        }

        if extract_normalized_number_set(orig_trim) != extract_normalized_number_set(rep_trim) {
            return Some(ui_text("涉及数字或时间变化，请核对原意"));
        }

        None
    }
}

fn replace_all(slot: &OnceLock<Regex>, pattern: &str, text: &str, rep: &str) -> String {
    let re = compile_once(slot, pattern);
    re.replace_all(text, rep).into_owned()
}

fn extract_negation_categories(text: &str) -> BTreeSet<&'static str> {
    static LEADING_BUSHI: OnceLock<Regex> = OnceLock::new();
    static BOUNDED_NON_NEG: OnceLock<Regex> = OnceLock::new();
    static NEG_TOKENS: OnceLock<Regex> = OnceLock::new();

    let mut s = replace_all(
        &LEADING_BUSHI,
        r"(?:^|[。！？!?\n；;，,])\s*不是(?:[，,、：:\s]|说)",
        text,
        " ",
    );
    for idiom in NEGATION_IDIOMS {
        s = s.replace(idiom, " ");
    }
    s = replace_all(
        &BOUNDED_NON_NEG,
        r"(?<!并)非常|别人(?!工)|(?<!并)未来(?!得及|过)|无线(?!索)|无疑(?!问)|无限(?!制)|无数(?!据)",
        &s,
        " ",
    );

    let re = compile_once(
        &NEG_TOKENS,
        r"千万别|不可以|不需要|切勿|请勿|不要|尚未|从未|没有|不能|不可|无法|禁止|不用|不必|无需|无须|并非|不是|不会|别|勿|没|未|无|不|非",
    );
    let mut cats = BTreeSet::new();
    for m in re.find_iter(&s).flatten() {
        let cat = match m.as_str() {
            "不要" | "千万别" | "别" | "勿" | "切勿" | "请勿" => "prohibit",
            "没有" | "没" | "未" | "尚未" | "从未" | "无" => "absent",
            "不能" | "不可" | "不可以" | "无法" | "禁止" => "forbid",
            "不用" | "不必" | "无需" | "无须" | "不需要" => "unneeded",
            _ => "negate",
        };
        cats.insert(cat);
    }
    cats
}

fn extract_normalized_number_set(text: &str) -> BTreeSet<String> {
    static LIST_PREFIX: OnceLock<Regex> = OnceLock::new();
    static ORDINAL: OnceLock<Regex> = OnceLock::new();
    static YI_IDIOMS: OnceLock<Regex> = OnceLock::new();
    static YI_GE: OnceLock<Regex> = OnceLock::new();
    static YOU_YIDIAN: OnceLock<Regex> = OnceLock::new();
    static NUM_IDIOMS: OnceLock<Regex> = OnceLock::new();
    static COMP_YIDIAN: OnceLock<Regex> = OnceLock::new();
    static CLOCK_00: OnceLock<Regex> = OnceLock::new();
    static CLOCK_HHMM: OnceLock<Regex> = OnceLock::new();
    static DIAN_YIKE: OnceLock<Regex> = OnceLock::new();
    static DIAN_SANKE: OnceLock<Regex> = OnceLock::new();
    static DIAN_BAN: OnceLock<Regex> = OnceLock::new();
    static DIAN_FEN: OnceLock<Regex> = OnceLock::new();
    static DIAN_SHI: OnceLock<Regex> = OnceLock::new();
    static PERCENT_ZH: OnceLock<Regex> = OnceLock::new();
    static ZH_DOT: OnceLock<Regex> = OnceLock::new();
    static TOKENS: OnceLock<Regex> = OnceLock::new();

    let mut s = replace_all(&LIST_PREFIX, r"(?m)^\s*\d{1,2}\s*[.、)）]\s+", text, " ");
    s = replace_all(&ORDINAL, r"第[一二三四五六七八九十]", &s, " ");
    s = replace_all(
        &YI_IDIOMS,
        r"(?<![0-9零〇一二两三四五六七八九十百千万亿点])一(?:不小心|方面|会儿|会|下|些|般|直|起|样|边|种|位|处|版|次|点儿|共|定|致|旦|切|遍|下子|件事)",
        &s,
        " ",
    );
    s = replace_all(
        &YI_GE,
        r"(?<![0-9零〇一二两三四五六七八九十百千万亿点])一个(?![月年天小时分钟秒块元万亿])",
        &s,
        " ",
    );
    s = replace_all(
        &YOU_YIDIAN,
        r"有一点(?![0-9零〇一二三四五六七八九十百千万亿半钟分])",
        &s,
        " ",
    );
    s = replace_all(
        &NUM_IDIOMS,
        r"(?<![0-9零〇一二两三四五六七八九十百千万亿点])(?:另一方面|千方百计|千万|万一|万分|十足|百忙|一再|再三|一时|一度|一律|一概|一向|一贯|一味|一举|一目|一齐|一并|一早|一连|一通|一番|一阵)|(?<![0-9零〇一二两三四五六七八九十百千万亿点])十分(?!钟|之)",
        &s,
        " ",
    );
    s = replace_all(&COMP_YIDIAN, r"[好快慢多少小大早晚轻重长短高低远近]一点", &s, " ");
    s = replace_all(&CLOCK_00, r"(?<!:)\b(\d{1,2}):00\b(?!:)", &s, " $1 ");
    s = replace_all(&CLOCK_HHMM, r"(?<!:)\b(\d{1,2}):([0-5]\d)\b(?!:)", &s, " $1 $2 ");
    s = replace_all(&DIAN_YIKE, r"([0-9零〇一二两三四五六七八九十]+)\s*点\s*一刻", &s, " $1 15 ");
    s = replace_all(&DIAN_SANKE, r"([0-9零〇一二两三四五六七八九十]+)\s*点\s*三刻", &s, " $1 45 ");
    s = replace_all(&DIAN_BAN, r"([0-9零〇一二两三四五六七八九十]+)\s*点\s*半", &s, " $1 30 ");
    s = replace_all(
        &DIAN_FEN,
        r"([0-9零〇一二两三四五六七八九十]+)\s*点\s*([零〇][一二三四五六七八九]|[二三四五]?十[一二三四五六七八九]?|[0-5][0-9])\s*分(?!之|钟)",
        &s,
        " $1 $2 ",
    );
    s = replace_all(
        &DIAN_SHI,
        r"([零〇一二两三四五六七八九十]+)点([二三四五]十[一二三四五六七八九]?|十[一二三四五六七八九]?)(?!点)",
        &s,
        " $1 $2 ",
    );
    s = replace_all(
        &PERCENT_ZH,
        r"百分之([0-9]+(?:\.[0-9]+)?|[零〇一二两三四五六七八九十百千万]+(?:点[零〇一二三四五六七八九]+)?)",
        &s,
        "$1%",
    );

    let zh_dot_re = compile_once(
        &ZH_DOT,
        r"[零〇一二两三四五六七八九十百千万]+(?:点[零〇一二两三四五六七八九]+)+",
    );
    let mut converted = String::with_capacity(s.len());
    let mut last = 0;
    for m in zh_dot_re.find_iter(&s).flatten() {
        converted.push_str(&s[last..m.start()]);
        let raw = m.as_str();
        let parts: Vec<&str> = raw.split('点').collect();
        let mut out_parts = Vec::with_capacity(parts.len());
        let mut ok = true;
        for (idx, part) in parts.iter().enumerate() {
            if idx == 0 {
                if let Some(v) = parse_relaxed_chinese_int(part) {
                    out_parts.push(v.to_string());
                } else {
                    ok = false;
                    break;
                }
            } else if let Some(digits) = parse_chinese_digit_run(part) {
                out_parts.push(digits);
            } else {
                ok = false;
                break;
            }
        }
        if ok {
            converted.push_str(&out_parts.join("."));
        } else {
            converted.push_str(raw);
        }
        last = m.end();
    }
    converted.push_str(&s[last..]);

    let tok_re = compile_once(
        &TOKENS,
        r"(?<![A-Za-z0-9])(-?\d+(?:\.\d+){2,})|((?:(?<![A-Za-z0-9])-)?\d+(?:\.\d+)?)\s*([十百千万亿]?)(%?)|(?:一半|半个|半天|半小时|半年|半月|半分钟|(?<![\u{4E00}-\u{9FFF}])半)|([零〇一二两三四五六七八九十百千万亿]+)(%?)",
    );
    let mut result = BTreeSet::new();
    for caps in tok_re.captures_iter(&converted).flatten() {
        if let Some(ver) = caps.get(1) {
            result.insert(ver.as_str().to_string());
        } else if let Some(num_m) = caps.get(2) {
            let unit = caps.get(3).map(|m| m.as_str()).unwrap_or("");
            let pct = caps.get(4).map(|m| m.as_str()).unwrap_or("");
            if let Ok(base) = num_m.as_str().parse::<f64>() {
                let mult = match unit {
                    "十" => 10.0,
                    "百" => 100.0,
                    "千" => 1_000.0,
                    "万" => 10_000.0,
                    "亿" => 100_000_000.0,
                    _ => 1.0,
                };
                result.insert(format!("{}{pct}", format_canonical_number(base * mult)));
            }
        } else if let Some(zh_m) = caps.get(5) {
            let pct = caps.get(6).map(|m| m.as_str()).unwrap_or("");
            if let Some(val) = parse_relaxed_chinese_int(zh_m.as_str()) {
                result.insert(format!("{val}{pct}"));
            }
        } else {
            result.insert("0.5".to_string());
        }
    }
    result
}

fn format_canonical_number(value: f64) -> String {
    if value.round() == value && value.abs() < 1e15 {
        if value == 0.0 {
            return "0".to_string();
        }
        return (value as i64).to_string();
    }
    let mut s = format!("{value:.6}");
    while s.contains('.') && (s.ends_with('0') || s.ends_with('.')) {
        s.pop();
    }
    if s == "-0" {
        "0".to_string()
    } else {
        s
    }
}

fn chinese_digit(ch: char) -> Option<i64> {
    match ch {
        '零' | '〇' => Some(0),
        '一' => Some(1),
        '二' | '两' => Some(2),
        '三' => Some(3),
        '四' => Some(4),
        '五' => Some(5),
        '六' => Some(6),
        '七' => Some(7),
        '八' => Some(8),
        '九' => Some(9),
        _ => None,
    }
}

fn parse_chinese_digit_run(s: &str) -> Option<String> {
    if s.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        out.push_str(&chinese_digit(ch)?.to_string());
    }
    Some(out)
}

fn parse_relaxed_chinese_int(s: &str) -> Option<i64> {
    if s.is_empty() {
        return None;
    }
    let mut total: i64 = 0;
    let mut section: i64 = 0;
    let mut number: i64 = 0;
    let mut has_digit = false;
    let mut has_unit = false;
    let mut last_unit: i64 = 0;
    let mut saw_zero_since_last_unit = false;
    for ch in s.chars() {
        if let Some(d) = chinese_digit(ch) {
            if has_digit && !has_unit {
                return parse_chinese_digit_run(s)?.parse::<i64>().ok();
            }
            if d == 0 && has_unit {
                saw_zero_since_last_unit = true;
                has_digit = false;
                number = 0;
            } else {
                number = d;
                has_digit = true;
            }
        } else {
            match ch {
                '十' => {
                    section = section.checked_add((if has_digit { number } else { 1 }) * 10)?;
                    number = 0;
                    has_digit = false;
                    has_unit = true;
                    last_unit = 10;
                    saw_zero_since_last_unit = false;
                }
                '百' => {
                    section = section.checked_add((if has_digit { number } else { 1 }) * 100)?;
                    number = 0;
                    has_digit = false;
                    has_unit = true;
                    last_unit = 100;
                    saw_zero_since_last_unit = false;
                }
                '千' => {
                    section = section.checked_add((if has_digit { number } else { 1 }) * 1_000)?;
                    number = 0;
                    has_digit = false;
                    has_unit = true;
                    last_unit = 1_000;
                    saw_zero_since_last_unit = false;
                }
                '万' => {
                    let add = if has_digit {
                        number
                    } else if section == 0 {
                        1
                    } else {
                        0
                    };
                    section = section.checked_add(add)?;
                    total = total.checked_add(section.checked_mul(10_000)?)?;
                    section = 0;
                    number = 0;
                    has_digit = false;
                    has_unit = true;
                    last_unit = 10_000;
                    saw_zero_since_last_unit = false;
                }
                '亿' => {
                    let add = if has_digit {
                        number
                    } else if section == 0 && total == 0 {
                        1
                    } else {
                        0
                    };
                    section = section.checked_add(add)?;
                    total = total.checked_add(section)?.checked_mul(100_000_000)?;
                    section = 0;
                    number = 0;
                    has_digit = false;
                    has_unit = true;
                    last_unit = 100_000_000;
                    saw_zero_since_last_unit = false;
                }
                _ => return None,
            }
        }
    }
    if has_digit {
        let tail = if !saw_zero_since_last_unit && last_unit >= 100 && number > 0 && number < 10 {
            number.checked_mul(last_unit / 10)?
        } else {
            number
        };
        section = section.checked_add(tail)?;
    }
    let value = total.checked_add(section)?;
    if value == 0 && !s.contains('零') && !s.contains('〇') {
        return None;
    }
    Some(value)
}
