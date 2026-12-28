//! Reads corrections out of "what was typed" and "what the owner left in the field".
//! Rewording, numbers, negations and grammar are not misheard words and are ignored.

use std::ops::Range;
use std::sync::OnceLock;

use regex::Regex;

use crate::common_words::{CommonWords, WordKind};
use crate::diff::{DiffSegment, DiffSegmentKind, TextDiff};
use crate::formatter::ChineseFormatter;
use crate::models::LexiconEntry;
use crate::pinyin::PinyinHelper;
use crate::sound_alike::{distance, is_camel, letters, plausible, same};

/// One word the owner replaced after it was typed for them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditPair {
    pub from: String,
    pub to: String,
    /// False when `from` is an ordinary word or phrase. Then a second, equal correction is needed.
    pub certain: bool,
    /// The owner changed a lexicon word back: `from` is the term, `to` what they had really said.
    pub reverts: bool,
    /// `from` is a word of its own, so it can only be corrected where the sentence calls for it.
    pub ordinary: bool,
    /// The model saw nothing worth remembering.
    pub declined: bool,
    /// The user corrected a previous learned substitution of this very source.
    pub replacing: Option<String>,
    /// 的, 在 or 看 changed, or a single character. That is this sentence's grammar, and a rule for every other
    /// sentence would do harm. However often it is repeated, only the model can say that it is a name.
    pub grammar: bool,
}

impl EditPair {
    pub fn new(from: impl Into<String>, to: impl Into<String>, certain: bool) -> Self {
        Self { from: from.into(), to: to.into(), certain, reverts: false, ordinary: false, declined: false, replacing: None, grammar: false }
    }

    fn back(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self { reverts: true, ..Self::new(from, to, true) }
    }
}

#[derive(Debug)]
struct Hunk {
    old: String,
    new: String,
    left: String,
    right: String,
    /// Nothing stands before it, or the end of a sentence.
    opens: bool,
}

/// `with_model`: a polish model reads every sentence, so ordinary words that were meant as a name are worth knowing.
pub fn edit_pairs(
    before: &str, after: &str, raw: &str, entries: &[LexiconEntry], words: &CommonWords, with_model: bool,
) -> Vec<EditPair> {
    if let Some(pair) = repair(before, after, raw, entries) { return vec![pair]; }
    let mut found = extract(before, after, entries, words);
    found.retain(|p| {
        with_model || !p.grammar
            && (!p.ordinary || !PinyinHelper::is_pure_cjk(&p.from) || entries.iter().any(|e| e.term == p.to))
    });
    // The same field may be corrected again after an earlier settle.
    if raw == before && found.len() == 1 && !found[0].reverts && !found[0].ordinary {
        if let Some(old) = entries.iter().find(|e| e.enabled && e.history_aliases.contains(&found[0].from)) {
            if !same(&old.term, &found[0].to) && plausible(&old.term, &found[0].to, false) {
                found[0].replacing = Some(old.term.clone());
            }
        }
    }
    if raw.is_empty() || raw == before || found.is_empty() {
        return found;
    }
    // Polishing may have respelled the same mistake. Remember what recognition itself wrote, too.
    for pair in extract(raw, after, entries, words) {
        if !pair.reverts
            && found.iter().any(|p| !p.reverts && p.to == pair.to)
            && !found.iter().any(|p| same(&p.from, &pair.from))
        {
            found.push(pair);
        }
    }
    found
}

/// Heard A, inserted B, owner kept C. Correct A → B at its source.
pub(crate) fn repair(before: &str, after: &str, raw: &str, entries: &[LexiconEntry]) -> Option<EditPair> {
    if before == after || raw.is_empty() { return None; }
    fn trim(s: &str) -> &str { s.trim_matches(|c: char| c.is_whitespace() || ".,!?。，！？".contains(c)) }
    fn compact(s: &str) -> String { s.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect() }
    let (typed, kept, original) = (trim(before), trim(after), trim(raw));
    for e in entries.iter().filter(|e| e.enabled && !e.history_aliases.is_empty()) {
        let Some((left, right)) = typed.split_once(&e.term) else { continue };
        if e.term.chars().count() < 2 || !crate::formatter::find_alias_matches(
            typed, &e.term, &crate::formatter::protected_ranges(typed)
        ).contains(&(left.len(), left.len() + e.term.len())) { continue; }
        let Some(new) = kept.strip_prefix(left).and_then(|s| s.strip_suffix(right)) else { continue };
        if !(2..=32).contains(&new.chars().count()) || same(new, &e.term)
            || !new.chars().all(|c| c.is_alphabetic() || c == ' ') || new.trim() != new
            || risky(&e.term, new) { continue; }
        let mut aliases = e.history_aliases.iter().filter(|a| e.aliases.contains(*a)
            && compact(&format!("{left}{a}{right}")) == compact(original));
        let Some(alias) = aliases.next() else { continue };
        if aliases.next().is_some() { continue; }
        if same(alias, new) { return Some(EditPair::back(&e.term, alias.clone())); }
        if !new.starts_with(&e.term) && !new.ends_with(&e.term) && !risky(alias, new)
            && (plausible(&e.term, new, false) || plausible(alias, new, false)) {
            return Some(EditPair { replacing: Some(e.term.clone()), ..EditPair::new(alias, new, true) });
        }
    }
    None
}

/// Spaces between scripts are typography. They would only confuse the comparison.
fn without_script_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(' ') {
        out.push_str(&rest[..at]);
        let after = rest[at..].trim_start_matches(' ');
        let cjk = |c: Option<char>| c.is_some_and(|c| ('\u{3400}'..='\u{9fff}').contains(&c));
        if !cjk(out.chars().next_back()) && !cjk(after.chars().next()) {
            out.push_str(&rest[at..rest.len() - after.len()]);
        }
        rest = after;
    }
    out + rest
}

fn extract(typed: &str, kept: &str, entries: &[LexiconEntry], words: &CommonWords) -> Vec<EditPair> {
    let (before, after) = (without_script_spaces(typed), without_script_spaces(kept));
    if before == after || after.is_empty() {
        return Vec::new();
    }
    let hunks = split(&before, &after, words);
    let changed: usize = hunks.iter().map(|h| TextDiff::tokenize(&h.old).len()).sum();
    let total = TextDiff::tokenize(&before).len();
    // A rewritten sentence says nothing about single words.
    if total > 5 && changed * 5 > total * 3 {
        return Vec::new();
    }
    let mut out: Vec<EditPair> = Vec::new();
    for pair in hunks.iter().filter_map(|h| judge(h, entries, words)) {
        if !out.iter().any(|p| p.from == pair.from) {
            out.push(pair);
        }
    }
    if out.len() <= 4 { out } else { Vec::new() }
}

fn is_abbreviation(text: &str) -> bool {
    (2..=5).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_uppercase())
}

/// Real words, and abbreviations: GUI and MVP mean something even though no dictionary lists them.
pub(crate) fn ordinary(text: &str, words: &CommonWords) -> bool {
    const GLUE: [&str; 18] = [
        "a", "an", "the", "or", "and", "to", "of", "in", "on", "up", "at", "is", "it", "i", "my", "we", "for", "with",
    ];
    let parts: Vec<&str> = text.split(' ').filter(|p| !p.is_empty()).collect();
    words.contains(text)
        || is_abbreviation(text)
        || parts.len() > 1
            && parts.iter().all(|p| p.is_ascii() && words.contains(p))
            && parts.iter().any(|p| GLUE.contains(&p.to_lowercase().as_str()))
}

/// 在深圳 to 来深圳, 哪里看 to 哪里开, 去 to G: true of one sentence, wrong in the next.
/// 王以安 to 王亦安 and 将寻 to 江寻 are people, so a surname in front makes the difference.
pub(crate) fn is_grammar(from: &str, to: &str, words: &CommonWords) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (from.chars().collect(), to.chars().collect());
    if a.len() == 1 || b.len() == 1 {
        return true;
    }
    if !PinyinHelper::is_pure_cjk(from) || !PinyinHelper::is_pure_cjk(to) || a.len() != b.len() {
        return false;
    }
    if b.len() <= 3 && crate::formatter::common_surnames().contains(&b[0])
        && !PARTICLES.contains(b[0]) && !words.contains(from) && !words.contains(to)
    {
        return false;
    }
    let small = |c: char| PARTICLES.contains(c) || c == '地' || c == '得';
    // 商会 to 尚绘 changes more than its 会.
    a.iter().zip(&b).all(|(&a, &b)| a == b || small(a) || small(b))
}

/// Whether a rule from earlier would not be learned like this today: 际测试之 was cut out of the middle of a sentence,
/// 大球不错 took a remark along, and GUI means something else to most people.
pub(crate) fn looks_odd(alias: &str, term: &str, words: &CommonWords) -> bool {
    if is_grammar(alias, term, words) {
        return true;
    }
    let size = alias.chars().count();
    let sounds = || plausible(alias, term, false);
    if !PinyinHelper::is_pure_cjk(alias) || !PinyinHelper::is_pure_cjk(term) || size != term.chars().count() {
        return is_abbreviation(alias) || words.contains(alias) && !sounds();
    }
    if words.contains(alias) {
        return !sounds();
    }
    size > 2 && !extract(alias, term, &[], words).iter().any(|p| p.from == alias)
}

/// The whole words around a change that the owner made in the history. None when it is no misheard word.
pub(crate) fn whole_words(old: &str, new: &str, left: &str, right: &str) -> Option<(String, String)> {
    let words = CommonWords::shared()?;
    // A following word such as 负责 does not belong to the corrected name.
    if old.chars().count() == 1 && new.chars().count() == 1
        && new.starts_with(|c| crate::formatter::common_surnames().contains(&c))
        && (left.chars().next_back().is_none_or(|c| c.is_whitespace() || "。，！？、,.!?给请让找由是叫问和跟".contains(c))
            || left.ends_with("联系") || left.ends_with("通知")) {
        let suffix: String = right.chars().take(2).collect();
        let following: String = right.chars().skip(2).take(2).collect();
        let from = format!("{old}{suffix}");
        let to = format!("{new}{suffix}");
        if suffix.chars().count() == 2 && PinyinHelper::is_pure_cjk(&suffix) && !words.contains(&suffix)
            && !crate::formatter::PERSON_TITLES.contains(&suffix.as_str()) && !words.contains(&from)
            && !words.contains(&to) && words.contains(&following) && !risky(&from, &to) { return Some((from, to)); }
    }
    let pair = chinese_pair(old, new, left, right, &[], words).filter(|p| !p.ordinary)?;
    Some((pair.from, pair.to))
}

fn is_latin_word(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Counts 三 and 百 as well, which `char::is_numeric` does not.
fn is_number(c: char) -> bool {
    c.is_numeric() || "〇零一二两三四五六七八九十百千万亿壹贰叁肆伍陆柒捌玖拾佰仟".contains(c)
}

fn has_number(s: &str) -> bool {
    s.chars().any(is_number)
}

fn starts_upper(s: &str) -> bool {
    s.starts_with(char::is_uppercase)
}

fn split(before: &str, after: &str, words: &CommonWords) -> Vec<Hunk> {
    let parts = TextDiff::diff(before, after);
    let mut hunks = Vec::new();
    let (mut old, mut new, mut left, mut seen) = (String::new(), String::new(), "", String::new());
    for (i, part) in parts.iter().enumerate() {
        match part.kind {
            DiffSegmentKind::Deleted => old += &part.text,
            DiffSegmentKind::Inserted => new += &part.text,
            DiffSegmentKind::Unchanged => {
                let changed = !old.is_empty() || !new.is_empty();
                // "tro bird" became "Taro Bird": one name, not two words.
                if changed && part.text == " " && joins(&old, &new, &parts[i + 1..], words) {
                    old.push(' ');
                    new.push(' ');
                    continue;
                }
                // 时光级 became 拾光集: one name, though its middle was heard right.
                if changed && single_name(&old, &new, &part.text, &parts[i + 1..], false) {
                    old += &part.text;
                    new += &part.text;
                    continue;
                }
                let opens = starts_sentence(&seen);
                seen = format!("{seen}{new}{}", part.text);
                if changed {
                    hunks.push(Hunk {
                        old: std::mem::take(&mut old),
                        new: std::mem::take(&mut new),
                        left: left.into(),
                        right: part.text.clone(),
                        opens,
                    });
                }
                left = &part.text;
            }
        }
    }
    if !old.is_empty() || !new.is_empty() {
        hunks.push(Hunk { old, new, left: left.into(), right: String::new(), opens: starts_sentence(&seen) });
    }
    hunks
}

/// What the next change removed and what it put there.
fn next_change(rest: &[DiffSegment]) -> (String, String) {
    let next = |kind: DiffSegmentKind| -> String {
        rest.iter()
            .take_while(|p| p.kind != DiffSegmentKind::Unchanged)
            .filter(|p| p.kind == kind)
            .map(|p| p.text.as_str())
            .collect()
    };
    (next(DiffSegmentKind::Deleted), next(DiffSegmentKind::Inserted))
}

pub(crate) fn single_name(old: &str, new: &str, middle: &str, rest: &[DiffSegment], history: bool) -> bool {
    let size = |s: &str| s.chars().count();
    let even = |a: &str, b: &str| size(a) == size(b) && PinyinHelper::is_pure_cjk(a) && PinyinHelper::is_pure_cjk(b);
    if size(middle) != 1 || !PinyinHelper::is_pure_cjk(middle) || PARTICLES.contains(middle)
        || !even(old, new) { return false; }
    let (next_old, next_new) = next_change(rest);
    if !even(&next_old, &next_new) || size(old) + size(&next_old) >= 6 { return false; }
    if !history { return true; }
    // Keep independent phrase edits separate in the history editor.
    if size(old) != 1 || size(&next_old) != 1 { return false; }
    let from = format!("{old}{middle}{next_old}");
    let to = format!("{new}{middle}{next_new}");
    !risky(&from, &to) && plausible(&from, &to, false)
}

fn joins(old: &str, new: &str, rest: &[DiffSegment], words: &CommonWords) -> bool {
    let (next_old, next_new) = next_change(rest);
    let latin = |s: &str| s.chars().next_back().is_none_or(|c| c.is_ascii_alphanumeric());
    if !latin(old) || !latin(new) || !next_old.chars().chain(next_new.chars()).any(|c| c.is_ascii_alphanumeric()) {
        return false;
    }
    // A mistake that was corrected on its own.
    let complete = |a: &str, b: &str| is_latin_word(a) && is_latin_word(b) && !words.contains(a) && plausible(a, b, false);
    !(complete(old, new) && complete(&next_old, &next_new))
}

fn latin_runs(s: &str) -> Vec<&str> {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[A-Za-z0-9]+(?:[ .'-][A-Za-z0-9]+)*").expect("valid latin run"))
        .find_iter(s)
        .take(8)
        .map(|m| m.as_str())
        .collect()
}

fn judge(hunk: &Hunk, entries: &[LexiconEntry], words: &CommonWords) -> Option<EditPair> {
    let trim = |s| str::trim_matches(s, |c: char| !c.is_alphanumeric());
    let (mut old, mut new) = (trim(&hunk.old), trim(&hunk.new));
    if old.is_empty() || new.is_empty() || old == new {
        return None;
    }
    let pure = old.chars().chain(new.chars()).all(|c| c.is_alphanumeric() || " -.'".contains(c));
    let size = |s: &str| s.chars().count();
    if !pure || size(old).max(size(new)) > 32 || !PinyinHelper::is_pure_cjk(old) && !plausible(old, new, false) {
        // The owner corrected a name and went on typing. Compare the names alone.
        let far = |p: &(&str, &str)| distance(&letters(p.0), &letters(p.1));
        let best = latin_runs(old)
            .into_iter()
            .flat_map(|a| latin_runs(new).into_iter().map(move |b| (a, b)))
            .min_by(|x, y| far(x).total_cmp(&far(y)));
        match best {
            Some(best) if best.0 != best.1 && best != (old, new) => (old, new) = best,
            _ if !pure => return None,
            _ => {}
        }
    }
    if size(old) > 32 || size(new) > 32 {
        return None;
    }
    if !PinyinHelper::is_pure_cjk(old) || !PinyinHelper::is_pure_cjk(new) {
        return latin_pair(old, new, hunk, entries, words);
    }
    // Punctuation next to a Chinese change separates it from the neighbouring words.
    let left = if hunk.old.starts_with(old) && hunk.new.starts_with(new) { hunk.left.as_str() } else { "" };
    let right = if hunk.old.ends_with(old) && hunk.new.ends_with(new) { hunk.right.as_str() } else { "" };
    chinese_pair(old, new, left, right, entries, words)
}

// MARK: - Names written with Latin letters, and changes between scripts

fn latin_pair(old: &str, new: &str, hunk: &Hunk, entries: &[LexiconEntry], words: &CommonWords) -> Option<EditPair> {
    let (mut old, mut new) = (old.to_owned(), new.to_owned());
    if let Some(entry) = entries.iter().find(|e| same(&e.term, &old)) {
        let (a, b) = (letters(&old), letters(&new));
        if a != b || PinyinHelper::contains_cjk(&new) {
            // The old word is one we know, so it was not misheard letters. Did we put it there?
            let ours = entry.aliases.iter().any(|a| same(a, &new)) || distance(&a, &b) <= 0.3;
            let other = entries.iter().any(|e| same(&e.term, &new));
            return (ours && !other).then(|| EditPair::back(&entry.term, new));
        }
    }
    // "Taro Bird" is a name wherever it stands.
    let before_name = hunk.right.strip_prefix(' ').is_some_and(starts_upper);
    let starts = hunk.opens && hunk.old.starts_with(&old) && !before_name;
    new = usual_spelling(&new, &old, starts, entries, words)?;
    // "Taro Bert" to "Taro Bird": the changed half alone would rewrite every Bert.
    if words.contains(&old) && starts_upper(&new) && !new.contains(' ') && !old.contains(' ') {
        let name = |w: &&str| is_latin_word(w) && starts_upper(w);
        if let Some(word) = hunk.left.strip_suffix(' ').and_then(|s| s.rsplit(' ').next()).filter(name) {
            (old, new) = (format!("{word} {old}"), format!("{word} {new}"));
        } else if let Some(word) = hunk.right.strip_prefix(' ').and_then(|s| s.split(' ').next()).filter(name) {
            (old, new) = (format!("{old} {word}"), format!("{new} {word}"));
        }
    }
    let (a, b) = (letters(&old), letters(&new));
    let old_parts: Vec<&str> = old.split(' ').filter(|p| !p.is_empty()).collect();
    let new_parts: Vec<&str> = new.split(' ').filter(|p| !p.is_empty()).collect();
    let has_letter = |s: &str| s.chars().any(char::is_alphabetic);
    if old_parts.len() > 4 || new_parts.len() > 3 || !has_letter(&old) || !has_letter(&new) || only_digits_differ(&old, &new) {
        return None;
    }
    let crosses = PinyinHelper::contains_cjk(&old) || PinyinHelper::contains_cjk(&new);
    if !crosses && a.len().min(b.len()) < 3 {
        return None;
    }
    // Digits inside a name were misheard letters ("xas2"). Everything else about numbers is off limits.
    let numeral = |s: &str| s.chars().all(|c| is_number(c) || c == '.' || c == ' ');
    if !has_number(&old) && !has_number(&new) && risky(&old, &new) || numeral(&old) || numeral(&new) {
        return None;
    }

    let all_words = |parts: &[&str]| parts.iter().all(|p| words.kind(p) == Some(WordKind::Word));
    let familiar = old_parts.iter().all(|part| {
        if PinyinHelper::is_pure_cjk(part) {
            words.segments(&part.chars().collect::<Vec<_>>()).iter().all(|s| s.len() > 1)
        } else {
            !has_number(part) && words.contains(part)
        }
    });
    let named = new.chars().any(char::is_uppercase)
        || PinyinHelper::contains_cjk(&new)
        || !all_words(&new_parts)
        || entries.iter().any(|e| same(&e.term, &new));
    if !crosses && a == b {
        // Only the spelling changed. A capital at the start of a sentence is not a name.
        // We had learned rust or RUSt, and the owner writes it another way now. That settles it.
        let camel = is_camel(&new);
        let settled = camel || (!starts || new.starts_with(char::is_lowercase)) && entries.iter().any(|e| e.term == old && (was_taught(e) || e.aliases.contains(&new)));
        return (settled || !all_words(&new_parts)).then(|| EditPair::new(old.as_str(), new.as_str(), settled));
    }
    if !plausible(&old, &new, named && !crosses && !familiar) {
        return None;
    }
    if !familiar {
        let short = PinyinHelper::contains_cjk(&old) && old.chars().count() < 3;
        let ordinary = !short && ordinary(&old, words);
        let grammar = short && is_grammar(&old, &new, words);
        return Some(EditPair { ordinary, grammar, ..EditPair::new(old.as_str(), new.as_str(), named && !short && !ordinary) });
    }
    // "skills" and "skill", "Linux" and "LinuxDo": longer, not misheard.
    if !named || a.starts_with(&b) || b.starts_with(&a) {
        return None;
    }
    if old_parts.len() == 1 && all_words(&new_parts) && !is_camel(&new) && !crosses {
        return None;
    }
    let ordinary = ordinary(&old, words);
    let certain = old_parts.len() > 1 && !ordinary && !crosses;
    let grammar = is_grammar(&old, &new, words);
    Some(EditPair { ordinary, grammar, ..EditPair::new(old.as_str(), new.as_str(), certain) })
}

/// The owner has corrected something into this word. It may also have been added by hand before that.
pub(crate) fn was_taught(entry: &LexiconEntry) -> bool {
    !entry.history_aliases.is_empty() || !entry.heard_as.is_empty()
}

/// RUS became RUSt, RUSK became RUSt: the owner typed small letters, or only took some away, and the capitals
/// are left from what was heard. None when the owner typed a capital, or when only the first letter has one.
/// Otherwise how many capitals are left, and how many small letters there are.
pub(crate) fn kept_capitals(old: &str, new: &str) -> Option<(usize, usize)> {
    if !is_latin_word(old) || !is_latin_word(new) || old.eq_ignore_ascii_case(new) {
        return None;
    }
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let head = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    let kept = b.iter().filter(|c| c.is_ascii_uppercase()).count();
    let shouted = !a.iter().any(u8::is_ascii_lowercase) || head == a.len() && a[head.saturating_sub(2)..].iter().all(u8::is_ascii_uppercase);
    let typed_capital = b[head..b.len() - tail].iter().any(u8::is_ascii_uppercase);
    (kept > 1 && shouted && !typed_capital).then(|| (kept, b.iter().filter(|c| c.is_ascii_lowercase()).count()))
}

#[derive(PartialEq)]
enum Capitals {
    None,
    First,
    All,
    Mixed(String),
}

fn capitals(s: &str) -> Capitals {
    let upper: String = s.chars().filter(|c| c.is_uppercase()).collect();
    if upper.is_empty() {
        Capitals::None
    } else if upper.chars().count() == 1 && starts_upper(s) {
        Capitals::First
    } else if s.chars().any(char::is_lowercase) {
        Capitals::Mixed(upper)
    } else {
        Capitals::All
    }
}

/// Only capitals the owner typed say how a word is written. Those left from what was heard (RUS and RUSt,
/// Githu and Github), and the one at the start of a sentence, do not: then it is written as in the lexicon,
/// or else as it usually is: rust, London, GitHub.
/// None for a word that was heard correctly: API and APIs, LLM and vLLM.
pub(crate) fn usual_spelling(new: &str, old: &str, starts: bool, entries: &[LexiconEntry], words: &CommonWords) -> Option<String> {
    let split = |s: &'_ str| s.split(' ').filter(|p| !p.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let (heard, typed) = (split(old), split(new));
    let whole = heard.concat();
    let parts: Vec<(&str, &str)> = typed.iter().enumerate()
        .map(|(i, b)| (if heard.len() == typed.len() { heard[i].as_str() } else { whole.as_str() }, b.as_str()))
        .collect();
    let opening = starts && parts.len() == 1;
    let chosen = |a: &str, b: &str| {
        if !is_latin_word(b) || a.eq_ignore_ascii_case(b) {
            return true;
        }
        if kept_capitals(a, b).is_some() || capitals(a) == capitals(b) {
            return false;
        }
        !(opening && capitals(b) == Capitals::First && words.kind(b) == Some(WordKind::Word))
    };
    // A spelling with small letters and leftover capitals that we learned ourselves proves nothing.
    let doubtful = |e: &LexiconEntry, text: &str| {
        e.term == text && was_taught(e) && is_camel(text) && text.chars().any(char::is_lowercase)
    };
    let known = |text: &str| entries.iter().find(|e| same(&e.term, text) && !doubtful(e, text)).map(|e| e.term.clone());
    let usual = |a: &str, b: &str| {
        if let Some(term) = known(b) {
            return Some(term);
        }
        let listed = words.spelling(b);
        if let Some((kept, small)) = kept_capitals(a, b).filter(|&(_, small)| small > 0) {
            // LLM was heard correctly, and vLLM is something else.
            if b.ends_with(a) && words.contains(a) {
                return None;
            }
            if let Some(listed) = listed {
                return Some(listed.to_owned());
            }
            if small >= kept || b.ends_with(a) {
                return Some(b.to_owned());
            }
            if words.contains(a) || b.strip_prefix(a).is_some_and(|end| ["s", "es", "ed", "er", "ing"].contains(&end)) {
                return None;
            }
            return Some(b[..1].to_owned() + &b[1..].to_lowercase());
        }
        let Some(listed) = listed else { return Some(b.to_owned()) };
        // RAG and SAM are abbreviations, whatever else they are. A name may stand anywhere,
        // but an ordinary word has its capital from the start of the sentence.
        let typed = match (capitals(b), capitals(listed)) {
            (Capitals::All, Capitals::None | Capitals::First) => b.len() <= 3,
            (Capitals::First, Capitals::None) => !opening,
            _ => false,
        };
        Some(if typed { b } else { listed }.to_owned())
    };
    if let [(a, b)] = parts[..] {
        if b.strip_suffix('s') == Some(a) && capitals(a) == Capitals::All && words.contains(a) {
            return None;
        }
    }
    let changed = || parts.iter().filter(|(a, b)| a != b);
    let open = changed().filter(|(a, b)| !chosen(a, b)).count();
    if open == 0 {
        return Some(new.to_owned());
    }
    if open == changed().count() {
        if let Some(term) = known(new) {
            return Some(term);
        }
    }
    let one = |&(a, b): &(&str, &str)| if a == b || chosen(a, b) { Some(b.to_owned()) } else { usual(a, b) };
    Some(parts.iter().map(one).collect::<Option<Vec<_>>>()?.join(" "))
}

/// "Rust", not "rust", "RUST" or "GitHub".
pub(crate) fn capitalized(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(char::is_uppercase) && chars.all(char::is_lowercase)
}

/// Whether what comes after this text begins a sentence, and has its capital for that alone.
pub(crate) fn starts_sentence(before: &str) -> bool {
    before.trim_end_matches([' ', '"', '“', '‘']).chars().next_back().is_none_or(|c| ".!?。！？\n".contains(c))
}

/// V2 to V3 is a new version, not a correction.
fn only_digits_differ(a: &str, b: &str) -> bool {
    let strip = |s: &str| s.to_lowercase().chars().filter(|&c| !is_number(c) && !" .-".contains(c)).collect::<String>();
    (has_number(a) || has_number(b)) && strip(a) == strip(b)
}

fn risky(a: &str, b: &str) -> bool {
    ChineseFormatter::number_or_negation_risk(a, b).is_some()
}

// MARK: - Chinese

pub(crate) const PARTICLES: &str = "的了在是我你他她它这那有个到和跟与就都也还要会能可把被给用对从里去来说看做想让很太不没又再吧吗呢啊呀哦嗯么拿叫找问请将向为以所而且或";
const CONNECTORS: [&str; 58] = [
    "那个", "这个", "我们", "你们", "他们", "一个", "一下", "什么", "怎么", "这样", "那样", "然后", "就是", "可以", "没有", "不是",
    "因为", "所以", "如果", "但是", "或者", "以及", "现在", "已经", "还是", "时候", "里面", "上面", "下面", "之后", "之前",
    "不错", "不好", "不行", "不能", "不要", "一样", "一点", "有点", "还好", "挺好", "很好", "需要", "应该", "可能", "觉得", "知道", "开始",
    "今天", "明天", "昨天", "后天", "上午", "下午", "晚上", "早上", "刚才", "刚刚",
];

pub(crate) fn complete_name_change(pair: &EditPair) -> bool {
    !pair.ordinary && pair.from.chars().next() == pair.to.chars().next()
        && pair.to.chars().next().is_some_and(|c| crate::formatter::common_surnames().contains(&c))
        && crate::sound_alike::one_homophone(&pair.from, &pair.to)
}

fn chinese_pair(old: &str, new: &str, left: &str, right: &str, entries: &[LexiconEntry], words: &CommonWords) -> Option<EditPair> {
    let (old, new): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    if old.len() != new.len() || old.len() > 6 {
        return None;
    }
    let cjk = |c: &char| PinyinHelper::is_cjk_char(*c);
    let mut head: Vec<char> = left.chars().rev().take(6).take_while(cjk).collect();
    head.reverse();
    let tail: Vec<char> = right.chars().take(6).take_while(cjk).collect();
    let hunk = head.len()..head.len() + old.len();
    let before = [head.as_slice(), &old, &tail].concat();
    let after = [head.as_slice(), &new, &tail].concat();
    let text = |s: &[char]| s.iter().collect::<String>();

    // A lexicon term that contains the whole change.
    let term = |chars: &[char]| -> Option<(&LexiconEntry, Range<usize>)> {
        entries.iter().filter(|e| e.enabled && PinyinHelper::is_pure_cjk(&e.term)).find_map(|entry| {
            let want: Vec<char> = entry.term.chars().collect();
            if want.len() < old.len().max(2) {
                return None;
            }
            let found = chars.windows(want.len()).enumerate().find(|(start, part)| {
                *start <= hunk.start && start + want.len() >= hunk.end && *part == want
            });
            found.map(|(start, _)| (entry, start..start + want.len()))
        })
    };
    match (term(&before), term(&after)) {
        (Some((entry, range)), None) => {
            let heard = text(&after[range.clone()]);
            let ours = entry.aliases.contains(&heard) || range.len() >= 3 && plausible(&heard, &entry.term, false);
            return ours.then(|| EditPair::back(&entry.term, heard));
        }
        (_, Some((entry, range))) => {
            let heard = text(&before[range.clone()]);
            if !plausible(&heard, &entry.term, false) || risky(&heard, &entry.term) {
                return None;
            }
            let ordinary = words.contains(&heard);
            return Some(EditPair { ordinary, ..EditPair::new(heard, entry.term.as_str(), range.len() >= 3 && !ordinary) });
        }
        (None, None) => {}
    }

    // A common two-character word can hide the unchanged final character of a name.
    if before.len() == 3 && hunk == (0..2) && words.contains(&text(&old)) && !PARTICLES.contains(before[2])
        && crate::formatter::common_surnames().contains(&before[0])
        && crate::formatter::common_surnames().contains(&after[0]) && !words.contains(&text(&new)) {
        let (from, to) = (text(&before), text(&after));
        if !words.contains(&from) && !words.contains(&to) && plausible(&from, &to, false) && !risky(&from, &to) {
            return Some(EditPair::new(from, to, true));
        }
    }

    let segments = words.segments(&before);
    let mut span = hunk.clone();
    for s in segments.iter().filter(|s| s.start < hunk.end && hunk.start < s.end) {
        span = span.start.min(s.start)..span.end.max(s.end);
    }
    let ending_at = |i: usize| segments.iter().find(|s| s.end == i);
    let starting_at = |i: usize| segments.iter().find(|s| s.start == i);
    // Characters outside every dictionary word are probably part of the same unknown name.
    if !words.contains(&text(&before[span.clone()])) {
        let loose = |s: &&Range<usize>| s.len() == 1 && !PARTICLES.contains(before[s.start]);
        while let Some(s) = ending_at(span.start).filter(|_| span.len() < 4).filter(loose) {
            span.start = s.start;
        }
        while let Some(s) = starting_at(span.end).filter(|_| span.len() < 4).filter(loose) {
            span.end = s.end;
        }
    }
    // 商会 is a real word. 商会大师 is not, so the correction needs its neighbour.
    if span.len() == 1 || words.contains(&text(&before[span.clone()])) {
        let usable = |s: &&Range<usize>| s.len() > 1 && !CONNECTORS.contains(&text(&before[(*s).clone()]).as_str());
        if let Some(s) = starting_at(span.end).filter(usable) {
            span.end = s.end;
        } else if let Some(s) = ending_at(span.start).filter(usable) {
            span.start = s.start;
        }
    }
    let (from, to) = (text(&before[span.clone()]), text(&after[span.clone()]));
    let known = |part: &[char]| words.segments(part).iter().all(|s| s.len() > 1);
    // Both are ordinary words: a homophone chosen wrongly here, right somewhere else.
    if span.len() < 2 || known(&after[span.clone()]) || !plausible(&from, &to, false) || risky(&from, &to) {
        return None;
    }
    let certain = span.len() >= 3 && !known(&before[span]);
    Some(EditPair { ordinary: words.contains(&from), grammar: is_grammar(&from, &to, words), ..EditPair::new(from, to, certain) })
}

// MARK: - Following the typed text inside a field

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditResult {
    pub typed: String,
    pub raw: String,
    pub kept: String,
    /// The last keystroke came right before the field was cleared, so a letter may be missing.
    pub hasty: bool,
}

struct Region {
    typed: Vec<u16>,
    raw: String,
    range: Range<usize>,
    settled: Vec<u16>,
    replacing_tail: bool,
}

/// Keeps track of the stretch of text we typed while the owner edits around and inside it.
/// The rest of the field is held in memory only to follow positions. It is never compared, stored or sent.
#[derive(Default)]
pub struct EditTracker {
    value: Vec<u16>,
    regions: Vec<Region>,
    changed_at: f64,
}

/// Text as the tracker compares it. Fields differ in how they store spaces and line ends.
pub fn field_units(text: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    for (i, &unit) in text.iter().enumerate() {
        match unit {
            0xD if text.get(i + 1) == Some(&0xA) => {}
            0xD | 0xB | 0x2028 => out.push(0xA),
            0xA0 => out.push(0x20),
            _ => out.push(unit),
        }
    }
    out
}

impl EditTracker {
    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    /// Seconds on the same clock as `update`.
    pub fn changed_at(&self) -> f64 {
        self.changed_at
    }

    /// Finds freshly pasted text in the current value. The caret sits right behind it.
    pub fn adopt(&mut self, text: &str, raw: &str, caret: Option<usize>) -> bool {
        let want = field_units(&text.trim().encode_utf16().collect::<Vec<_>>());
        if want.is_empty() || self.value.len() < want.len() {
            return false;
        }
        let here = |value: &[u16], start: usize| value.get(start..start + want.len()) == Some(&want[..]);
        // A correction and this text may have arrived between two looks. What sits right before the caret is ours,
        // so an earlier stretch that seems to reach into it ends where it begins.
        if let Some(start) = caret.and_then(|c| c.checked_sub(want.len())).filter(|&s| here(&self.value, s)) {
            // Dictated again over an earlier text. That was no correction, and the stretch is this text now.
            let ours = start..start + want.len();
            self.regions.retain(|r| !ours.contains(&r.range.start) || self.value[r.range.clone()] == r.settled[..]);
            for region in self.regions.iter_mut().filter(|r| r.range.start < start && start < r.range.end) {
                region.range.end = start;
            }
        }
        let matches = |start: usize| {
            let end = start + want.len();
            here(&self.value, start) && !self.regions.iter().any(|r| r.range.start < end && start < r.range.end)
        };
        let near = (0..=2).filter_map(|gap| caret?.checked_sub(want.len() + gap)).find(|&s| matches(s));
        let start = near.or_else(|| {
            let mut hits = (0..=self.value.len() - want.len()).filter(|&s| matches(s));
            hits.next().filter(|_| hits.next().is_none())
        });
        let Some(start) = start else { return false };
        self.regions.push(Region { range: start..start + want.len(), settled: want.clone(), typed: want, raw: raw.into(), replacing_tail: false });
        true
    }

    /// Follows one change of the field. Returns the text that was there just before it was sent or cleared.
    pub fn update(&mut self, next: Vec<u16>, now: f64) -> Vec<EditResult> {
        if next == self.value {
            return Vec::new();
        }
        let hasty = now - self.changed_at < 0.3;
        let value = std::mem::replace(&mut self.value, next);
        let next = &self.value;
        let a = value.iter().zip(next).take_while(|(x, y)| x == y).count();
        let tail = value[a..].iter().rev().zip(next[a..].iter().rev()).take_while(|(x, y)| x == y).count();
        let (b, c) = (value.len() - tail, next.len() - tail);
        let mut gone = Vec::new();
        self.regions.retain_mut(|region| {
            let Range { start: s, end: e } = region.range;
            let continuing = std::mem::take(&mut region.replacing_tail);
            if b <= s {
                region.range = s + c - b..e + c - b;
            } else if a == e && b == e && c > a && continuing
                && (next[a..c].iter().all(|u| matches!(u, 65..=90 | 97..=122))
                    || c - s <= region.typed.len() && PinyinHelper::is_pure_cjk(&String::from_utf16_lossy(&next[a..c]))
                        && PinyinHelper::is_pure_cjk(&String::from_utf16_lossy(&region.typed[e-s..c-s]))) {
                // Follow IME commits up to the original Han span, not the next sentence.
                region.range = s..c;
                region.replacing_tail = true;
            } else if a < e {
                region.replacing_tail = b == e && c < b;
                let (start, end) = (a.min(s), if b > e { c } else { e + c - b });
                // Cleared, or replaced as a whole by something unrelated.
                if a <= s && b >= e && (c == a || a < s || b > e) || end <= start {
                    gone.extend(region.result(&value, hasty));
                    return false;
                }
                // Replaced in one go. A chat box does that when the message was sent and its hint is shown again.
                if a == s && b == e {
                    if let Some(result) = region.result(&value, hasty) {
                        gone.push(result);
                        region.settled = value[s..e].to_vec();
                    }
                }
                region.range = start..end;
                // Two places changed between two looks. Our text still ends where its last characters are.
                if b > e {
                    if let Some(tail) = anchor(&value[s.max(a).max(e.saturating_sub(6))..e], &next[a..c]) {
                        region.range.end = a + tail.end;
                    }
                }
                if a < s {
                    if let Some(head) = anchor(&value[s..e.min(b).min(s + 6)], &next[a..c]) {
                        region.range.start = a + head.start;
                    }
                }
                return region.range.start < region.range.end;
            }
            true
        });
        self.changed_at = now;
        gone
    }

    /// What has changed since the last call. The regions stay in place.
    pub fn settle(&mut self, now: f64) -> Vec<EditResult> {
        let hasty = now - self.changed_at < 0.3;
        let mut out = Vec::new();
        for region in &mut self.regions {
            region.replacing_tail = false;
            if let Some(result) = region.result(&self.value, hasty) {
                out.push(result);
                region.settled = self.value[region.range.clone()].to_vec();
            }
        }
        out
    }
}

impl Region {
    fn result(&self, value: &[u16], hasty: bool) -> Option<EditResult> {
        let kept = &value[self.range.clone()];
        (kept != self.settled).then(|| EditResult {
            typed: String::from_utf16_lossy(&self.typed),
            raw: self.raw.clone(),
            kept: String::from_utf16_lossy(kept),
            hasty,
        })
    }
}

/// The only place where these characters occur.
fn anchor(edge: &[u16], text: &[u16]) -> Option<Range<usize>> {
    if edge.len() < 2 {
        return None;
    }
    let mut hits = text.windows(edge.len()).enumerate().filter(|(_, part)| *part == edge);
    let start = hits.next()?.0;
    hits.next().is_none().then_some(start..start + edge.len())
}
