use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::i18n::ui_text;
use crate::models::{AppSettings, LexiconCategory, LexiconEntry};
use crate::store::LexiconStore;

/// Names that come with the app: models, tools, brands. They are kept apart from the owner's lexicon,
/// so every update brings the new ones to everybody, and what the owner has decided always wins.
pub struct WordPack {
    pub groups: Vec<WordPackGroup>,
    heard: HashSet<(String, String)>,
    by_name: HashMap<String, LexiconEntry>,
}

pub struct WordPackGroup {
    pub id: String,
    pub on_by_default: bool,
    pub entries: Vec<LexiconEntry>,
}

impl WordPackGroup {
    pub fn title(&self) -> String {
        match self.id.as_str() {
            "ai" => ui_text("AI 模型和工具"),
            "dev" => ui_text("编程开发"),
            "brand" => ui_text("应用和品牌"),
            "fun" => ui_text("影视游戏和流行话题"),
            "med" => ui_text("医药健康"),
            other => other.to_string(),
        }
    }
}

// Set once by the app at launch, like CommonWords. The command-line tool ships without it.
static SHARED: OnceLock<WordPack> = OnceLock::new();

impl WordPack {
    /// `# ai` starts a group and `# med off` one that is off until the owner turns it on. Below it is one word a line:
    /// `Term = what it is heard as | another ! an ordinary word that must stay | another`
    pub fn new(text: &str) -> Option<Self> {
        let list = |s: Option<&str>| -> Vec<String> {
            s.unwrap_or_default().split('|').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
        };
        let mut groups: Vec<WordPackGroup> = Vec::new();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            if let Some(head) = line.strip_prefix('#') {
                let mut head = head.split_whitespace();
                let id = head.next()?.to_string();
                groups.push(WordPackGroup { id, on_by_default: head.next() != Some("off"), entries: Vec::new() });
                continue;
            }
            let group = groups.last_mut()?;
            let (named, kept) = line.split_once('!').map_or((line, None), |(a, b)| (a, Some(b)));
            let (term, aliases) = named.split_once('=').map_or((named, None), |(a, b)| (a, Some(b)));
            let mut entry = LexiconEntry::new(term.trim());
            entry.category = if group.id == "brand" { LexiconCategory::PeopleBrand } else { LexiconCategory::Tech };
            entry.aliases = list(aliases);
            entry.rejected_aliases = list(kept);
            entry.frequency = 0;
            group.entries.push(entry);
        }
        groups.retain(|g| !g.entries.is_empty());
        let heard = groups.iter().flat_map(|g| &g.entries)
            .flat_map(|w| w.aliases.iter().map(|a| (a.to_lowercase(), w.term.clone())))
            .collect();
        let by_name = groups.iter().flat_map(|g| &g.entries).map(|e| (e.term.to_lowercase(), e.clone())).collect();
        (!groups.is_empty()).then_some(Self { groups, heard, by_name })
    }

    /// Every way of hearing a word that the pack lists was tried on recordings and on ordinary sentences first.
    pub(crate) fn hears(&self, alias: &str, term: &str) -> bool {
        self.heard.contains(&(alias.to_lowercase(), term.to_string()))
    }

    pub fn install(text: &str) {
        if SHARED.get().is_none() {
            if let Some(pack) = Self::new(text) {
                let _ = SHARED.set(pack);
            }
        }
    }

    pub fn shared() -> Option<&'static Self> {
        SHARED.get()
    }

    pub fn entry(&self, term: &str) -> Option<&LexiconEntry> {
        self.by_name.get(&term.to_lowercase())
    }

    /// The owner's entries, then every word of the pack the owner has no entry for.
    pub(crate) fn adding_to(&self, own: &[LexiconEntry], settings: &AppSettings) -> Vec<LexiconEntry> {
        let mut out = own.to_vec();
        let index: HashMap<String, usize> = own.iter().enumerate().map(|(i, e)| (e.term.to_lowercase(), i)).collect();
        let taken: HashSet<String> = own.iter()
            .flat_map(|e| std::iter::once(&e.term).chain(&e.aliases).chain(&e.heard_as))
            .map(|s| s.to_lowercase())
            .collect();
        let off: HashSet<String> = settings.word_pack_off.iter().map(|s| s.to_lowercase()).collect();
        for word in self.groups.iter().filter(|g| settings.uses_word_pack(g)).flat_map(|g| &g.entries) {
            let key = word.term.to_lowercase();
            if off.contains(&key) {
                continue;
            }
            let free = word.aliases.iter().map(|a| (a, a.to_lowercase())).filter(|(_, a)| *a == key || !taken.contains(a)).map(|(a, _)| a.clone());
            if let Some(&i) = index.get(&key) {
                // Someone who writes it another way, or has switched it off, knows better.
                if out[i].enabled && out[i].term == word.term {
                    let refused: HashSet<String> = out[i].rejected_aliases.iter().map(|a| a.to_lowercase()).collect();
                    out[i].aliases.extend(free.filter(|a| !refused.contains(&a.to_lowercase())));
                    out[i].rejected_aliases.extend(word.rejected_aliases.iter().cloned());
                }
            } else if !taken.contains(&key) {
                out.push(LexiconEntry { aliases: free.collect(), ..word.clone() });
            }
        }
        out
    }
}

impl AppSettings {
    pub fn uses_word_pack(&self, group: &WordPackGroup) -> bool {
        self.word_pack_groups.get(&group.id).copied().unwrap_or(group.on_by_default)
    }
}

impl LexiconStore {
    /// What dictation is corrected with. `entries` holds only what belongs to the owner.
    pub fn words(&self) -> Vec<LexiconEntry> {
        with_word_pack(&self.entries, &self.settings)
    }

    /// Switches one word of the pack on or off.
    pub fn set_word_pack(&mut self, term: &str, on: bool) {
        self.settings.word_pack_off.retain(|t| t.to_lowercase() != term.to_lowercase());
        if !on {
            self.settings.word_pack_off.push(term.into());
        }
        self.save_settings();
    }
}

pub fn with_word_pack(entries: &[LexiconEntry], settings: &AppSettings) -> Vec<LexiconEntry> {
    WordPack::shared().map_or_else(|| entries.to_vec(), |p| p.adding_to(entries, settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_owners_words_come_first() {
        let pack = WordPack::new("# ai\nRedis = redis | ready s\nKimi = 奇米\n# med off\n司美格鲁肽\n").unwrap();
        let settings = AppSettings::default();
        let terms = |out: &[LexiconEntry]| out.iter().map(|e| e.term.clone()).collect::<Vec<_>>();

        let mut lower = LexiconEntry::new("redis");
        assert_eq!(terms(&pack.adding_to(&[lower.clone()], &settings)), ["redis", "Kimi"]);
        lower.aliases = vec!["奇米".into()];
        assert!(pack.adding_to(&[lower], &settings)[1].aliases.is_empty());

        let mut own = LexiconEntry::new("Redis");
        own.rejected_aliases = vec!["ready s".into()];
        assert_eq!(pack.adding_to(&[own.clone()], &settings)[0].aliases, ["redis"]);
        own.enabled = false;
        let out = pack.adding_to(&[own], &settings);
        assert!(out[0].aliases.is_empty());
        assert_eq!(out.len(), 2);

        let mut settings = AppSettings::default();
        settings.word_pack_groups = [("ai".to_string(), false), ("med".to_string(), true)].into();
        assert_eq!(terms(&pack.adding_to(&[], &settings)), ["司美格鲁肽"]);
    }
}
