use std::borrow::Cow;
use std::ops::Range;
use std::sync::OnceLock;

use crate::pinyin::PinyinHelper;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordKind {
    Word,
    Name,
}

/// Ordinary words that automatic corrections must leave alone.
/// The list is searched in place, so 130,000 words cost no memory beyond the file itself.
pub struct CommonWords {
    bytes: Cow<'static, [u8]>,
    english: Range<usize>,
    names: Range<usize>,
    chinese: Range<usize>,
}

// Set once by the app at launch. The command-line tool ships without the list and skips these corrections.
static SHARED: OnceLock<CommonWords> = OnceLock::new();

impl CommonWords {
    /// `None` unless the data has the three blocks written by scripts/build-common-words.py.
    pub fn new(data: &'static [u8]) -> Option<Self> {
        // Git may have checked the file out with Windows line endings.
        let bytes: Cow<'static, [u8]> = if data.contains(&b'\r') {
            data.iter().copied().filter(|&b| b != b'\r').collect::<Vec<_>>().into()
        } else {
            data.into()
        };
        let mut blocks = Vec::new();
        let mut start = 0;
        for i in 1..bytes.len() {
            if bytes[i] == b'\n' && bytes[i - 1] == b'\n' {
                blocks.push(start..i);
                start = i + 1;
            }
        }
        blocks.push(start..bytes.len());
        if blocks.iter().any(Range::is_empty) {
            return None;
        }
        let [english, names, chinese] = <[_; 3]>::try_from(blocks).ok()?;
        Some(Self { bytes, english, names, chinese })
    }

    pub fn install(data: &'static [u8]) {
        if SHARED.get().is_none() {
            if let Some(words) = Self::new(data) {
                let _ = SHARED.set(words);
            }
        }
    }

    pub fn shared() -> Option<&'static Self> {
        SHARED.get()
    }

    pub fn kind(&self, word: &str) -> Option<WordKind> {
        let key = word.to_lowercase();
        let key = key.as_bytes();
        if *key.first()? >= 0x80 {
            return self.find(key, &self.chinese).map(|_| WordKind::Word);
        }
        if key.len() == 1 || self.find(key, &self.english).is_some() {
            return Some(WordKind::Word);
        }
        self.find(key, &self.names).map(|_| WordKind::Name)
    }

    /// The way an English word or a name is usually written: rust, London, GitHub. None when it is not listed.
    pub fn spelling(&self, word: &str) -> Option<&str> {
        let key = word.to_lowercase();
        if key.len() < 2 {
            return None;
        }
        let line = self.find(key.as_bytes(), &self.english).or_else(|| self.find(key.as_bytes(), &self.names))?;
        std::str::from_utf8(line).ok()
    }

    pub fn contains(&self, word: &str) -> bool {
        self.kind(word).is_some()
    }

    fn find(&self, key: &[u8], block: &Range<usize>) -> Option<&[u8]> {
        let (mut low, mut high) = (block.start, block.end);
        while low < high {
            let mid = (low + high) / 2;
            let start = self.bytes[low..mid].iter().rposition(|&b| b == b'\n').map_or(low, |i| low + i + 1);
            let end = self.bytes[start..high].iter().position(|&b| b == b'\n').map_or(high, |i| start + i);
            let line = &self.bytes[start..end];
            match line.iter().map(u8::to_ascii_lowercase).cmp(key.iter().copied()) {
                std::cmp::Ordering::Equal => return Some(line),
                std::cmp::Ordering::Less => low = end + 1,
                std::cmp::Ordering::Greater => high = start,
            }
        }
        None
    }

    /// Longest dictionary words first. Characters that belong to no word stay single.
    pub(crate) fn segments(&self, text: &[char]) -> Vec<Range<usize>> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < text.len() {
            let size = (2..=4.min(text.len() - i))
                .rev()
                .find(|&n| {
                    let part: String = text[i..i + n].iter().collect();
                    PinyinHelper::is_pure_cjk(&part) && self.contains(&part)
                })
                .unwrap_or(1);
            out.push(i..i + size);
            i += size;
        }
        out
    }
}
