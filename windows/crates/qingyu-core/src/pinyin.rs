use pinyin::ToPinyin;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PinyinAnalysis {
    pub syllables: Vec<String>,
    pub joined: String,
    pub initials: String,
}

impl PinyinAnalysis {
    pub fn new(syllables: Vec<String>) -> Self {
        let joined = syllables.join(" ");
        let initials: String = syllables
            .iter()
            .filter_map(|s| s.chars().next())
            .collect();
        Self {
            syllables,
            joined,
            initials,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchQuality {
    Exact,
    Fuzzy,
    None,
}

pub struct PinyinHelper;

impl PinyinHelper {
    pub fn analyze(text: &str) -> PinyinAnalysis {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return PinyinAnalysis::default();
        }

        let mut tokens: Vec<String> = Vec::new();
        let mut current = String::new();

        let flush = |buf: &mut String, out: &mut Vec<String>| {
            if !buf.is_empty() {
                out.push(std::mem::take(buf));
            }
        };

        for ch in trimmed.chars() {
            if Self::is_cjk_char(ch) {
                flush(&mut current, &mut tokens);
                if let Some(py) = ch.to_pinyin() {
                    let normalized = normalize_plain_pinyin(py.plain());
                    if !normalized.is_empty() {
                        tokens.push(normalized);
                    }
                }
            } else if ch.is_alphanumeric() {
                for lc in ch.to_lowercase() {
                    let stripped = match lc {
                        'ü' | 'ǖ' | 'ǘ' | 'ǚ' | 'ǜ' => 'u',
                        'ê' | 'ế' | 'ề' => 'e',
                        other => other,
                    };
                    current.push(stripped);
                }
            } else {
                flush(&mut current, &mut tokens);
            }
        }
        flush(&mut current, &mut tokens);

        PinyinAnalysis::new(tokens)
    }

    pub fn joined(text: &str) -> String {
        Self::analyze(text).joined
    }

    pub fn compact(text: &str) -> String {
        Self::analyze(text).syllables.concat()
    }

    pub fn initials(text: &str) -> String {
        Self::analyze(text).initials
    }

    /// Normalizes common Mandarin fuzzy pinyin pairs (平翘舌、前后鼻音、n/l).
    pub fn fuzzy_normalize(syllable: &str) -> String {
        let mut s = syllable.to_lowercase();
        if let Some(rest) = s.strip_prefix("zh") {
            s = format!("z{rest}");
        } else if let Some(rest) = s.strip_prefix("ch") {
            s = format!("c{rest}");
        } else if let Some(rest) = s.strip_prefix("sh") {
            s = format!("s{rest}");
        } else if let Some(rest) = s.strip_prefix('l') {
            s = format!("n{rest}");
        }

        if let Some(stem) = s.strip_suffix("ang") {
            s = format!("{stem}an");
        } else if let Some(stem) = s.strip_suffix("eng") {
            s = format!("{stem}en");
        } else if let Some(stem) = s.strip_suffix("ing") {
            s = format!("{stem}in");
        }
        s
    }

    pub fn is_pure_cjk(text: &str) -> bool {
        !text.is_empty() && text.chars().all(Self::is_cjk_char)
    }

    pub fn contains_cjk(text: &str) -> bool {
        text.chars().any(Self::is_cjk_char)
    }

    pub fn is_cjk_char(ch: char) -> bool {
        matches!(
            ch as u32,
            0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF
        )
    }

    pub fn compare_chinese_pinyin(lhs: &str, rhs: &str, allow_fuzzy: bool) -> MatchQuality {
        let a = Self::analyze(lhs).syllables;
        let b = Self::analyze(rhs).syllables;
        if a.is_empty() || a.len() != b.len() {
            return MatchQuality::None;
        }
        if a == b {
            return MatchQuality::Exact;
        }
        if !allow_fuzzy {
            return MatchQuality::None;
        }

        let mut fuzzy_diffs = 0usize;
        for (sa, sb) in a.iter().zip(b.iter()) {
            if sa == sb {
                continue;
            }
            if Self::fuzzy_normalize(sa) == Self::fuzzy_normalize(sb) {
                fuzzy_diffs += 1;
            } else {
                return MatchQuality::None;
            }
        }
        if fuzzy_diffs <= 1 {
            MatchQuality::Fuzzy
        } else {
            MatchQuality::None
        }
    }
}

fn normalize_plain_pinyin(plain: &str) -> String {
    plain
        .chars()
        .map(|ch| match ch {
            'ü' | 'v' => 'u',
            'ê' => 'e',
            other => other.to_ascii_lowercase(),
        })
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect()
}
