//! Finds words that were heard almost right: "terroberg" for TaroBird, "gutuup" for GitHub.

use std::collections::{HashMap, HashSet};

use crate::common_words::{CommonWords, WordKind};
use crate::diff::TextDiff;
use crate::formatter::ChineseFormatter;
use crate::i18n::ui_text_fmt;
use crate::models::{EditKind, EditRisk, LexiconCategory, LexiconEntry, TextEditItem};
use crate::pinyin::PinyinHelper;

type Span = (usize, usize);

const REWRITES: [(&[u8], &[u8]); 11] = [
    (b"igh", b"i"), (b"ph", b"f"), (b"gh", b"g"), (b"ck", b"k"), (b"qu", b"k"), (b"qw", b"k"),
    (b"sch", b"sk"), (b"ch", b"g"), (b"sh", b"s"), (b"th", b"t"), (b"wh", b"w"),
];

pub(crate) fn letters(text: &str) -> Vec<u8> {
    text.to_lowercase().bytes().filter(|b| b.is_ascii_lowercase() || b.is_ascii_digit()).collect()
}

/// A rough sound of a word. Vowels, voiced and doubled consonants are what recognition confuses.
fn fold(word: &[u8]) -> Vec<u8> {
    let mut text = word.to_vec();
    for (from, to) in REWRITES {
        let mut i = 0;
        while i + from.len() <= text.len() {
            if text[i..].starts_with(from) {
                text.splice(i..i + from.len(), to.iter().copied());
                i += to.len();
            } else {
                i += 1;
            }
        }
    }
    let mut out: Vec<u8> = Vec::new();
    for (i, c) in text.iter().enumerate() {
        let sound: &[u8] = match c {
            b'a' | b'e' | b'i' | b'o' | b'u' | b'y' => b"a",
            b'c' if matches!(text.get(i + 1), Some(b'e' | b'i' | b'y')) => b"s",
            b'x' => b"ks",
            b'c' | b'g' | b'k' | b'q' | b'j' => b"k",
            b'z' | b's' => b"s",
            b'v' | b'f' | b'w' => b"f",
            b'd' | b't' => b"t",
            b'b' | b'p' => b"p",
            b'h' => b"",
            _ => std::slice::from_ref(c),
        };
        for s in sound {
            if out.last() != Some(s) {
                out.push(*s);
            }
        }
    }
    out
}

/// 0 is the same word, 1 is unrelated. Half spelling, half sound.
pub(crate) fn distance(a: &[u8], b: &[u8]) -> f64 {
    folded_distance(a, &fold(a), b, &fold(b))
}

fn folded_distance(a: &[u8], x: &[u8], b: &[u8], y: &[u8]) -> f64 {
    if a.is_empty() || b.is_empty() || x.is_empty() || y.is_empty() {
        return 1.0;
    }
    let part = |p: &[u8], q: &[u8]| TextDiff::levenshtein(p, q) as f64 / p.len().max(q.len()) as f64 / 2.0;
    part(a, b) + part(x, y)
}

/// Short words have near neighbours everywhere, so they must match more closely.
fn limit(length: usize) -> f64 {
    match length {
        6.. => 0.3,
        5 => 0.2,
        _ => 0.13,
    }
}

pub(crate) fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

// MARK: - Automatic correction

struct Term<'a> {
    entry: &'a LexiconEntry,
    key: Vec<u8>,
    sound: Vec<u8>,
}

/// Words close to a lexicon term, unless they are words of their own.
pub(crate) fn edits(text: &str, entries: &[LexiconEntry], words: &CommonWords, blocked: &[Span]) -> Vec<TextEditItem> {
    let mut out = latin_edits(text, entries, words, blocked);
    out.extend(chinese_edits(text, entries, words, blocked));
    out
}

fn edit(original: &str, entry: &LexiconEntry, range: Span) -> TextEditItem {
    let reason = ui_text_fmt("读音和词库里的「{0}」很像", &[&entry.term]);
    let mut item = TextEditItem::new(
        "", EditKind::AliasCorrection, EditRisk::Medium, original, entry.term.as_str(), reason, true, None, false,
    );
    item.alias_ranges = Some(vec![range]);
    item
}

fn rejects(entry: &LexiconEntry, heard: &str) -> bool {
    entry.rejected_aliases.iter().any(|a| same(a, heard))
}

/// Runs of letters that stand alone: no part of an address, a path, a file name or an identifier.
fn latin_words(text: &str) -> Vec<Span> {
    let bytes = text.as_bytes();
    let joined = |b: u8| b.is_ascii_alphanumeric() || b"_@/-".contains(&b);
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
            i += 1;
        }
        let before = start.checked_sub(1).map(|p| bytes[p]);
        let after = bytes.get(i).copied();
        let dotted = after == Some(b'.') && bytes.get(i + 1).is_some_and(u8::is_ascii_alphanumeric);
        if !before.is_some_and(|b| joined(b) || b == b'.') && !after.is_some_and(joined) && !dotted {
            out.push((start, i));
        }
    }
    out
}

fn latin_edits(text: &str, entries: &[LexiconEntry], words: &CommonWords, blocked: &[Span]) -> Vec<TextEditItem> {
    let tokens = latin_words(text);
    if tokens.is_empty() {
        return Vec::new();
    }
    let terms: Vec<Term> = entries
        .iter()
        .filter(|e| e.enabled && e.term.bytes().all(|b| b.is_ascii_alphabetic() || b == b' '))
        .filter_map(|entry| {
            let key = letters(&entry.term);
            (4..=32).contains(&key.len()).then(|| Term { entry, sound: fold(&key), key })
        })
        .collect();
    if terms.is_empty() {
        return Vec::new();
    }
    let spelled: Vec<&str> = tokens.iter().map(|&(s, e)| &text[s..e]).collect();
    // In other languages written with Latin letters every word would look like a mistake.
    let familiar = spelled.iter().filter(|w| words.contains(w)).count();
    if !PinyinHelper::contains_cjk(text) && familiar * 2 < spelled.len() {
        return Vec::new();
    }
    let keys: HashSet<&[u8]> = terms.iter().map(|t| t.key.as_slice()).collect();
    let mut results = Vec::new();
    let mut i = 0;
    'next: while i < tokens.len() {
        for size in (1..=3.min(tokens.len() - i)).rev() {
            let span = (tokens[i].0, tokens[i + size - 1].1);
            let one_space = tokens[i..i + size].windows(2).all(|w| &text[w[0].1..w[1].0] == " ");
            if !one_space || blocked.iter().any(|b| b.0 < span.1 && span.0 < b.1) {
                continue;
            }
            let heard = &text[span.0..span.1];
            let Some(term) = best_match(heard, &spelled[i..i + size], &terms, &keys, words) else { continue };
            if heard != term.entry.term {
                results.push(edit(heard, term.entry, span));
            }
            i += size;
            continue 'next;
        }
        i += 1;
    }
    results
}

fn has_upper(text: &str) -> bool {
    text.chars().any(char::is_uppercase)
}

/// A capital that does not only start a word.
pub(crate) fn is_camel(text: &str) -> bool {
    text.chars().skip(1).any(char::is_uppercase)
}

fn best_match<'t, 'a>(
    heard: &str, parts: &[&str], terms: &'t [Term<'a>], keys: &HashSet<&[u8]>, words: &CommonWords,
) -> Option<&'t Term<'a>> {
    let key = letters(heard);
    // Only the spacing or the capitals differ.
    if let Some(known) = terms.iter().find(|t| t.key == key) {
        let term = &known.entry.term;
        if parts.len() == 1 {
            return (heard == term || is_camel(term)).then_some(known);
        }
        // "type less" is English. A name the owner added or taught is not.
        // And an entry typed in lower case must not flatten a well written name.
        let owned = known.entry.category == LexiconCategory::Custom || !known.entry.history_aliases.is_empty();
        let english = parts.iter().all(|p| words.kind(p) == Some(WordKind::Word));
        return (has_upper(term) && (owned || !english)).then_some(known);
    }
    if parts.iter().all(|p| words.contains(p)) {
        return None;
    }
    if parts.len() > 1 {
        // "Mac or", "cloud AI": a term or an abbreviation next to an unrelated word.
        if parts.iter().any(|p| p.len() == 1 || (**p == p.to_uppercase() && words.contains(p))) {
            return None;
        }
        for a in 0..parts.len() {
            for b in a + 1..=parts.len() {
                if b - a < parts.len() && keys.contains(letters(&parts[a..b].concat()).as_slice()) {
                    return None;
                }
            }
        }
    }
    let sound = fold(&key);
    let mut best: Option<(f64, &Term)> = None;
    for term in terms {
        let gap = term.key.len().abs_diff(key.len());
        if term.sound.first() != sound.first()
            || gap > if parts.len() > 1 { 2 } else { 4 }
            || rejects(term.entry, heard)
            || differs_in_suffix(heard, &term.entry.term)
            // InputMethod is a word of its own next to InputMethodKit.
            || (gap > 1 && (term.key.starts_with(&key) || key.starts_with(&term.key)))
        {
            continue;
        }
        let score = folded_distance(&key, &sound, &term.key, &term.sound);
        if score <= limit(term.key.len()) && score < best.map_or(1.0, |b| b.0) {
            best = Some((score, term));
        }
    }
    best.map(|b| b.1)
}

/// SwiftPM is not a misheard SwiftUI.
fn differs_in_suffix(a: &str, b: &str) -> bool {
    fn split(s: &str) -> (&str, &str) {
        s.split_at(s.trim_end_matches(char::is_uppercase).len())
    }
    let (x, y) = (split(a), split(b));
    !x.0.is_empty() && same(x.0, y.0) && x.1.len() > 1 && y.1.len() > 1 && x.1 != y.1
}

/// Chinese names of three or more characters that sound the same. Two characters are too easily another word.
fn chinese_edits(text: &str, entries: &[LexiconEntry], words: &CommonWords, blocked: &[Span]) -> Vec<TextEditItem> {
    let mut terms: Vec<(&LexiconEntry, Vec<char>)> = entries
        .iter()
        .filter(|e| e.enabled && PinyinHelper::is_pure_cjk(&e.term))
        .map(|e| (e, e.term.chars().collect::<Vec<_>>()))
        .filter(|(_, term)| (3..=8).contains(&term.len()))
        .collect();
    let chars: Vec<char> = text.chars().collect();
    if terms.is_empty() || chars.len() < 3 {
        return Vec::new();
    }
    terms.sort_by_key(|(_, term)| std::cmp::Reverse(term.len()));

    let mut cache: HashMap<char, String> = HashMap::new();
    let mut syllable = |c: char| {
        let sound = || if PinyinHelper::is_cjk_char(c) { PinyinHelper::compact(c.encode_utf8(&mut [0; 4])) } else { String::new() };
        cache.entry(c).or_insert_with(sound).clone()
    };
    let spoken: Vec<String> = chars.iter().map(|&c| syllable(c)).collect();
    let mut offsets: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    offsets.push(text.len());

    let known: HashSet<&str> = entries.iter().map(|e| e.term.as_str()).collect();
    let mut taken = blocked.to_vec();
    let mut results = Vec::new();
    for (entry, term) in terms {
        let want: Vec<String> = term.iter().map(|&c| syllable(c)).collect();
        for (start, sounds) in spoken.windows(want.len()).enumerate() {
            let differs = |(a, b): (&String, &String)| a != b;
            let fuzzy = sounds.iter().zip(&want).filter(|&p| differs(p)).count();
            let near = |(a, b): (&String, &String)| {
                a == b || !a.is_empty() && PinyinHelper::fuzzy_normalize(a) == PinyinHelper::fuzzy_normalize(b)
            };
            if sounds[0].is_empty() || fuzzy > usize::from(want.len() >= 4) || !sounds.iter().zip(&want).all(near) {
                continue;
            }
            let range = (offsets[start], offsets[start + want.len()]);
            let heard = &text[range.0..range.1];
            if heard == entry.term || words.contains(heard) || known.contains(heard) || rejects(entry, heard)
                || ChineseFormatter::number_or_negation_risk(heard, &entry.term).is_some()
                || taken.iter().any(|t| t.0 < range.1 && range.0 < t.1)
            {
                continue;
            }
            taken.push(range);
            results.push(edit(heard, entry, range));
        }
    }
    results
}

// MARK: - Would a listener confuse these two?

/// Looser than the automatic correction, because here the owner has already replaced one with the other.
/// `nonsense`: what was heard is not a word at all, so the owner had no other reason to replace it.
pub(crate) fn plausible(heard: &str, meant: &str, nonsense: bool) -> bool {
    if PinyinHelper::is_pure_cjk(heard) && PinyinHelper::is_pure_cjk(meant) {
        let sounds = |s: &str| s.chars().map(|c| PinyinHelper::compact(c.encode_utf8(&mut [0; 4]))).collect::<Vec<_>>();
        let (x, y) = (sounds(heard), sounds(meant));
        let total: f64 = x.iter().zip(&y).map(|(a, b)| syllable_distance(a, b)).sum();
        return x.len() == y.len() && total / x.len() as f64 <= 0.34;
    }
    if !PinyinHelper::contains_cjk(heard) && !PinyinHelper::contains_cjk(meant) {
        let (x, y) = (letters(heard), letters(meant));
        // Measured on 120 spoken product names: 95 of 98 nonsense words get learned instead of 82,
        // while an unrelated name passes in less than 2% of all pairs.
        let limit = match nonsense && x.len() >= 4 {
            false => 0.45,
            true if x.first() == y.first() => 0.6,
            true => 0.5,
        };
        return distance(&x, &y) <= limit;
    }
    // "yunsim" and 云栖木 can only be compared by sound. Recognition mixes up l and r here too.
    let spoken = |s: &str| -> Vec<u8> {
        letters(&PinyinHelper::compact(s)).into_iter().map(|b| if b == b'r' { b'l' } else { b }).collect()
    };
    distance(&spoken(heard), &spoken(meant)) <= 0.5
}

fn syllable_distance(a: &str, b: &str) -> f64 {
    let vowels = |s: &str| s.trim_start_matches(|c| !"aeiouv".contains(c)).to_owned();
    if a == b {
        0.0
    } else if PinyinHelper::fuzzy_normalize(a) == PinyinHelper::fuzzy_normalize(b) {
        0.15
    } else if vowels(a) == vowels(b) || a.starts_with(b) || b.starts_with(a) {
        0.5
    } else {
        1.0
    }
}
