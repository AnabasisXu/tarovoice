use std::collections::HashSet;
use std::ops::Range;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffSegmentKind {
    Unchanged,
    Deleted,
    Inserted,
}

impl DiffSegmentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::Deleted => "deleted",
            Self::Inserted => "inserted",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffSegment {
    pub id: String,
    pub text: String,
    pub kind: DiffSegmentKind,
}

impl DiffSegment {
    pub fn new(text: impl Into<String>, kind: DiffSegmentKind) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            text: text.into(),
            kind,
        }
    }

    pub fn with_id(id: impl Into<String>, text: impl Into<String>, kind: DiffSegmentKind) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            kind,
        }
    }
}

pub struct TextDiff;

impl TextDiff {
    /// Splits mixed CJK/ASCII text into human-friendly diff tokens:
    /// each CJK/non-word scalar, each contiguous ASCII alphanumeric/underscore word,
    /// or punctuation/whitespace.
    pub fn tokenize(text: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        let mut ascii_buf = String::new();

        for ch in text.chars() {
            let is_ascii_word = ch.is_ascii_alphanumeric() || ch == '_';
            if is_ascii_word {
                ascii_buf.push(ch);
            } else {
                if !ascii_buf.is_empty() {
                    tokens.push(std::mem::take(&mut ascii_buf));
                }
                tokens.push(ch.to_string());
            }
        }
        if !ascii_buf.is_empty() {
            tokens.push(ascii_buf);
        }
        tokens
    }

    pub fn diff(old_text: &str, new_text: &str) -> Vec<DiffSegment> {
        if old_text == new_text {
            return if old_text.is_empty() {
                Vec::new()
            } else {
                vec![DiffSegment::with_id("u-0", old_text, DiffSegmentKind::Unchanged)]
            };
        }
        let a = Self::tokenize(old_text);
        let b = Self::tokenize(new_text);
        if a.is_empty() {
            return vec![DiffSegment::with_id("i-0", new_text, DiffSegmentKind::Inserted)];
        }
        if b.is_empty() {
            return vec![DiffSegment::with_id("d-0", old_text, DiffSegmentKind::Deleted)];
        }

        let mut prefix = 0;
        while prefix < a.len() && prefix < b.len() && a[prefix] == b[prefix] {
            prefix += 1;
        }
        let mut suffix = 0;
        while suffix < (a.len() - prefix)
            && suffix < (b.len() - prefix)
            && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix]
        {
            suffix += 1;
        }

        let mid_a = &a[prefix..a.len() - suffix];
        let mid_b = &b[prefix..b.len() - suffix];

        let mut raw: Vec<(DiffSegmentKind, String)> = Vec::new();
        if prefix > 0 {
            raw.push((DiffSegmentKind::Unchanged, a[..prefix].concat()));
        }

        let m = mid_a.len();
        let n = mid_b.len();
        if m == 0 {
            if n > 0 {
                raw.push((DiffSegmentKind::Inserted, mid_b.concat()));
            }
        } else if n == 0 {
            raw.push((DiffSegmentKind::Deleted, mid_a.concat()));
        } else if m * n > 120_000 {
            raw.push((DiffSegmentKind::Deleted, mid_a.concat()));
            raw.push((DiffSegmentKind::Inserted, mid_b.concat()));
        } else {
            let stride = n + 1;
            let mut dp = vec![0usize; (m + 1) * stride];
            for i in (0..m).rev() {
                for j in (0..n).rev() {
                    dp[i * stride + j] = if mid_a[i] == mid_b[j] {
                        dp[(i + 1) * stride + (j + 1)] + 1
                    } else {
                        dp[(i + 1) * stride + j].max(dp[i * stride + (j + 1)])
                    };
                }
            }
            let mut i = 0;
            let mut j = 0;
            while i < m && j < n {
                if mid_a[i] == mid_b[j] {
                    raw.push((DiffSegmentKind::Unchanged, mid_a[i].clone()));
                    i += 1;
                    j += 1;
                } else if dp[(i + 1) * stride + j] >= dp[i * stride + (j + 1)] {
                    raw.push((DiffSegmentKind::Deleted, mid_a[i].clone()));
                    i += 1;
                } else {
                    raw.push((DiffSegmentKind::Inserted, mid_b[j].clone()));
                    j += 1;
                }
            }
            while i < m {
                raw.push((DiffSegmentKind::Deleted, mid_a[i].clone()));
                i += 1;
            }
            while j < n {
                raw.push((DiffSegmentKind::Inserted, mid_b[j].clone()));
                j += 1;
            }
        }

        if suffix > 0 {
            raw.push((DiffSegmentKind::Unchanged, a[a.len() - suffix..].concat()));
        }

        let mut merged: Vec<DiffSegment> = Vec::new();
        for (kind, text) in raw {
            if text.is_empty() {
                continue;
            }
            if let Some(last) = merged.last_mut() {
                if last.kind == kind {
                    last.text.push_str(&text);
                    continue;
                }
            }
            let id = format!("seg-{}-{}", merged.len(), kind.as_str());
            merged.push(DiffSegment::with_id(id, text, kind));
        }
        merged
    }

    /// Merge a rule toggle into a user-edited draft. All ranges refer to the same baseline.
    /// Returns `None` on overlapping changes rather than dropping either side of the user's text.
    pub fn merging_toggle(baseline: &str, draft: &str, result: &str) -> Option<String> {
        if draft == baseline {
            return Some(result.to_string());
        }
        if result == baseline {
            return Some(draft.to_string());
        }

        #[derive(Clone, PartialEq, Eq)]
        struct Patch {
            range: Range<usize>,
            replacement: String,
        }

        fn patches(baseline: &str, text: &str) -> Vec<Patch> {
            let mut offset = 0usize;
            let mut changes: Vec<Patch> = Vec::new();
            for segment in TextDiff::diff(baseline, text) {
                if segment.kind == DiffSegmentKind::Unchanged {
                    offset += segment.text.chars().count();
                    continue;
                }
                if changes.last().map(|p| p.range.end) != Some(offset) {
                    changes.push(Patch {
                        range: offset..offset,
                        replacement: String::new(),
                    });
                }
                let last = changes.last_mut().expect("pushed above");
                if segment.kind == DiffSegmentKind::Deleted {
                    offset += segment.text.chars().count();
                    last.range = last.range.start..offset;
                } else {
                    last.replacement.push_str(&segment.text);
                }
            }
            changes
        }

        let manual = patches(baseline, draft);
        let mut all = manual.clone();
        for patch in patches(baseline, result) {
            if manual.contains(&patch) {
                continue;
            }
            for edit in &manual {
                let a = &edit.range;
                let b = &patch.range;
                let non_empty_overlap = a.start < b.end && b.start < a.end;
                let same_insert = a.is_empty() && b.is_empty() && a.start == b.start;
                let a_inside_b = a.is_empty() && b.start < a.start && a.start < b.end;
                let b_inside_a = b.is_empty() && a.start < b.start && b.start < a.end;
                if non_empty_overlap || same_insert || a_inside_b || b_inside_a {
                    return None;
                }
            }
            all.push(patch);
        }

        let mut chars: Vec<char> = baseline.chars().collect();
        all.sort_by(|lhs, rhs| {
            (rhs.range.start, rhs.range.end).cmp(&(lhs.range.start, lhs.range.end))
        });
        for change in all {
            chars.splice(change.range, change.replacement.chars());
        }
        Some(chars.into_iter().collect())
    }

    /// Computes normalized similarity in `[0, 1]` ignoring minor whitespace/punctuation differences.
    pub fn normalized_similarity(lhs: &str, rhs: &str) -> f64 {
        let a = strip_minor_chars(lhs);
        let b = strip_minor_chars(rhs);
        if a == b {
            return 1.0;
        }
        let ca: Vec<char> = a.chars().collect();
        let cb: Vec<char> = b.chars().collect();
        let max_len = ca.len().max(cb.len());
        if max_len == 0 {
            return 1.0;
        }
        if ca.len() * cb.len() > 80_000 {
            let set_a: HashSet<char> = ca.into_iter().collect();
            let set_b: HashSet<char> = cb.into_iter().collect();
            let inter = set_a.intersection(&set_b).count();
            let union = set_a.union(&set_b).count();
            return if union == 0 {
                1.0
            } else {
                inter as f64 / union as f64
            };
        }
        let dist = Self::levenshtein(&ca, &cb);
        (1.0 - dist as f64 / max_len as f64).max(0.0)
    }

    pub fn levenshtein<T: PartialEq>(a: &[T], b: &[T]) -> usize {
        if a.is_empty() {
            return b.len();
        }
        if b.is_empty() {
            return a.len();
        }
        let mut prev: Vec<usize> = (0..=b.len()).collect();
        let mut curr = vec![0usize; b.len() + 1];
        for i in 1..=a.len() {
            curr[0] = i;
            for j in 1..=b.len() {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
            }
            std::mem::swap(&mut prev, &mut curr);
        }
        prev[b.len()]
    }
}

pub fn merging_toggle(baseline: &str, draft: &str, result: &str) -> Option<String> {
    TextDiff::merging_toggle(baseline, draft, result)
}

fn strip_minor_chars(s: &str) -> String {
    const IGNORED: &str = "，。、；：！？,.;:!?“”‘’\"'()-（）·";
    s.to_lowercase()
        .chars()
        .filter(|ch| !ch.is_whitespace() && !IGNORED.contains(*ch))
        .collect()
}
