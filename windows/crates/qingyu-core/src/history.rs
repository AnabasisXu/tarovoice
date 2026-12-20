use crate::diff::{DiffSegmentKind, TextDiff};
use crate::models::{LexiconCategory, LexiconEntry};
use crate::pinyin::PinyinHelper;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Correction {
    pub from: String,
    pub to: String,
}

impl Correction {
    pub fn appears_in_transcript(&self, text: &str) -> bool {
        !crate::formatter::find_alias_matches(text, &self.from, &[]).is_empty()
    }

    pub fn suggestions(before: &str, after: &str) -> Vec<Self> {
        let (mut left, mut removed, mut added) = (String::new(), String::new(), String::new());
        let mut pairs = Vec::new();
        let mut parts = TextDiff::diff(before, after);
        if before.split_whitespace().count() > 1
            && !parts.iter().any(|part| {
                part.kind == DiffSegmentKind::Unchanged
                    && part.text.chars().any(char::is_alphabetic)
            })
        {
            return Vec::new();
        }
        parts.push(crate::diff::DiffSegment::new(
            "",
            DiffSegmentKind::Unchanged,
        ));
        for part in parts {
            match part.kind {
                DiffSegmentKind::Deleted => removed.push_str(&part.text),
                DiffSegmentKind::Inserted => added.push_str(&part.text),
                DiffSegmentKind::Unchanged => {
                    if let Some(pair) = Self::phrase(&left, &removed, &added, &part.text) {
                        if !pairs.contains(&pair) {
                            pairs.push(pair);
                        }
                    }
                    left = part.text;
                    removed.clear();
                    added.clear();
                }
            }
        }
        pairs
            .iter()
            .filter(|pair| {
                !pairs
                    .iter()
                    .any(|other| other.from.eq_ignore_ascii_case(&pair.from) && other.to != pair.to)
            })
            .cloned()
            .collect()
    }

    fn phrase(left: &str, old: &str, new: &str, right: &str) -> Option<Self> {
        if old.is_empty() || new.is_empty() {
            return None;
        }
        let latin =
            |s: &str| (2..=32).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphabetic());
        if latin(old) && latin(new) {
            return Some(Self {
                from: old.into(),
                to: new.into(),
            });
        }
        if !PinyinHelper::is_pure_cjk(old) || !PinyinHelper::is_pure_cjk(new) {
            return None;
        }
        let (a, b) = (old.chars().count(), new.chars().count());
        if a.max(b) > 4 {
            return None;
        }
        // Match a short phrase around a changed character, with preference for the following word.
        let room = 4 - a.min(b);
        let following: String = right
            .chars()
            .take(4)
            .take_while(|c| PinyinHelper::is_cjk_char(*c))
            .collect();
        let tail: String = following.chars().skip(2).collect();
        let ends_word = tail.starts_with("一下")
            || tail
                .chars()
                .next()
                .is_some_and(|ch| "了的着过吧吗呢啊呀在和就都要也再".contains(ch));
        let suffix_size =
            if ends_word && room == 3 && left.chars().last().is_some_and(PinyinHelper::is_cjk_char)
            {
                2
            } else if room == 2 && following.chars().count() == 3 && !ends_word {
                3
            } else {
                room
            };
        let suffix: String = following.chars().take(suffix_size).collect();
        let left_rev: String = left
            .chars()
            .rev()
            .take(room.saturating_sub(suffix.chars().count()))
            .take_while(|c| PinyinHelper::is_cjk_char(*c))
            .collect();
        let prefix: String = left_rev.chars().rev().collect();
        if prefix.is_empty() && suffix.is_empty() && (a.min(b) < 2 || a.max(b) > 2) {
            return None;
        }
        Some(Self {
            from: format!("{prefix}{old}{suffix}"),
            to: format!("{prefix}{new}{suffix}"),
        })
    }

    pub(crate) fn teach(&self, entries: &mut Vec<LexiconEntry>) -> bool {
        for e in entries
            .iter()
            .filter(|e| !e.term.eq_ignore_ascii_case(&self.to))
        {
            if e.term.eq_ignore_ascii_case(&self.from)
                || e.aliases
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(&self.from) || a.eq_ignore_ascii_case(&self.to))
            {
                return false;
            }
        }
        if let Some(e) = entries
            .iter_mut()
            .find(|e| e.term.eq_ignore_ascii_case(&self.to))
        {
            if !e.enabled || e.term != self.to {
                return false;
            }
            let alias = e
                .aliases
                .iter()
                .find(|a| a.eq_ignore_ascii_case(&self.from))
                .unwrap_or(&self.from)
                .clone();
            if e.history_aliases.contains(&alias) {
                return false;
            }
            if !e.aliases.contains(&alias) {
                e.aliases.push(alias.clone());
            }
            e.history_aliases.push(alias);
        } else {
            let mut e = LexiconEntry::new(&self.to);
            e.category = LexiconCategory::Custom;
            e.aliases.push(self.from.clone());
            e.history_aliases.push(self.from.clone());
            entries.insert(0, e);
        }
        true
    }
}
