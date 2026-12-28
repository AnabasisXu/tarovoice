//! The word pack as it ships, checked against eval/word_pack_cases.json like the Mac app.
//! A separate process, because the shared lists would change the results of the other tests.
use std::collections::HashSet;

use qingyu_core::{
    edit_pairs, with_word_pack, AppSettings, ChineseFormatter, CommonWords, LexiconCategory, LexiconEntry, LexiconStore, SceneMode, SoundHint, WordKind,
    WordPack,
};

#[derive(serde::Deserialize)]
struct Cases {
    fixed: Vec<[String; 2]>,
    suggested: Vec<[String; 3]>,
    untouched: Vec<String>,
}

fn set_up() -> (Cases, &'static CommonWords, &'static WordPack) {
    CommonWords::install(include_bytes!("../../../../Sources/QingYuApp/Resources/common-words.txt"));
    WordPack::install(include_str!("../../../../Sources/QingYuApp/Resources/word-pack.txt"));
    let cases = serde_json::from_str(include_str!("../../../../eval/word_pack_cases.json")).unwrap();
    (cases, CommonWords::shared().unwrap(), WordPack::shared().unwrap())
}

fn everything(pack: &WordPack) -> Vec<LexiconEntry> {
    let mut settings = AppSettings::default();
    settings.word_pack_groups = pack.groups.iter().map(|g| (g.id.clone(), true)).collect();
    with_word_pack(&[], &settings)
}

fn write(text: &str, entries: &[LexiconEntry], scene: SceneMode) -> String {
    ChineseFormatter::format(text, scene, &AppSettings::default(), entries, None).primary_text
}

fn store() -> LexiconStore {
    LexiconStore::open(Some(std::env::temp_dir().join(format!("word-pack-{}", uuid::Uuid::new_v4()))), false)
}

#[test]
fn the_shipped_list_is_in_order() {
    let (_, words, pack) = set_up();
    assert_eq!(pack.groups.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), ["ai", "dev", "brand", "fun", "med"]);
    assert_eq!(pack.groups.iter().filter(|g| !g.on_by_default).map(|g| g.id.as_str()).collect::<Vec<_>>(), ["med"]);
    let mut seen = HashSet::new();
    for word in pack.groups.iter().flat_map(|g| &g.entries) {
        for spelling in std::iter::once(&word.term).chain(&word.aliases) {
            assert!(seen.insert(spelling), "{spelling} is listed twice");
        }
        for heard in &word.aliases {
            assert_ne!(words.kind(heard), Some(WordKind::Word), "{heard} would always become {}", word.term);
        }
    }
    assert!(pack.groups.iter().all(|g| g.title() != g.id));
}

#[test]
fn misheard_names_are_fixed_and_ordinary_sentences_stay_as_they_are() {
    let (cases, _, pack) = set_up();
    let entries = everything(pack);
    for [said, written] in &cases.fixed {
        assert_eq!(&write(said, &entries, SceneMode::General), written);
    }
    for text in &cases.untouched {
        assert_eq!(write(text, &entries, SceneMode::General), write(text, &[], SceneMode::General));
    }
    for [text, heard, meant] in &cases.suggested {
        let hint = SoundHint { heard: heard.clone(), meant: meant.clone() };
        assert!(ChineseFormatter::sound_hints(text, &entries, &AppSettings::default()).contains(&hint), "{text}");
        assert_eq!(write(text, &entries, SceneMode::General), write(text, &[], SceneMode::General));
    }
    for text in ["这台质谱仪需要定期校准", "帮我用 google 搜一下", "把文件发给 Laurie 了", "我装了 LM Studio", "The queen has a cloud code."] {
        assert!(ChineseFormatter::sound_hints(text, &entries, &AppSettings::default()).is_empty(), "{text}");
    }
    assert_eq!(write("pip install django", &entries, SceneMode::Coding), "pip install django");
}

/// Without Redis in the list, redis is still no Reddit.
#[test]
fn a_word_that_is_off_does_not_become_another() {
    let (_, _, pack) = set_up();
    for word in pack.groups.iter().flat_map(|g| &g.entries) {
        let mut settings = AppSettings::default();
        settings.word_pack_groups = pack.groups.iter().map(|g| (g.id.clone(), true)).collect();
        settings.word_pack_off = vec![word.term.clone()];
        let entries = with_word_pack(&[], &settings);
        let lower = word.term.to_lowercase();
        for said in [format!("我们在用 {} 呢", word.term), format!("我们在用 {lower} 呢")] {
            let same = |entries: &[LexiconEntry]| write(&said, entries, SceneMode::General).to_lowercase();
            assert_eq!(same(&entries), same(&[]));
            let hints = ChineseFormatter::sound_hints(&said, &entries, &settings);
            assert!(!hints.iter().any(|h| lower.contains(&h.heard.to_lowercase())), "{said}: {hints:?}");
        }
    }
}

/// A model on this computer is also told the entries that roughly sound like the sentence, but only the owner's.
#[test]
fn the_rough_match_is_for_the_owners_words() {
    let (_, _, pack) = set_up();
    let (entries, settings) = (everything(pack), AppSettings::default());
    for (said, term) in [("这台质谱仪需要定期校准", "智谱"), ("我说的无非就是这些", "得物")] {
        let told = |entries: &[LexiconEntry]| ChineseFormatter::prepare_for_llm(said, entries, &settings, 10).1;
        assert_eq!(told(&entries), [""; 0], "{said}");
        let mut own = entries.clone();
        own.retain(|e| e.term != term);
        let mut mine = LexiconEntry::new(term);
        mine.category = LexiconCategory::Custom;
        own.insert(0, mine);
        assert_eq!(told(&own), [term], "{said}");
    }
}

#[test]
fn what_the_owner_decided_stays() {
    let (_, words, _) = set_up();
    let general = |s: &str, store: &LexiconStore| write(s, &store.words(), SceneMode::General);

    let mut s = store();
    assert_eq!(general("我用 redis", &s), "我用 Redis");
    assert!(s.entries.is_empty(), "the pack is not copied into the owner's lexicon");
    s.set_word_pack("Redis", false);
    assert_eq!(general("我用 redis", &s), "我用 redis");
    s.set_word_pack("Redis", true);
    assert_eq!(general("我用 redis", &s), "我用 Redis");
    // Deleting a word of one's own does not leave the same one from the pack behind.
    let own = LexiconEntry::new("Redis");
    let id = own.id;
    s.replace_entries(vec![own]);
    s.delete_entry(id);
    assert_eq!(general("我用 redis", &s), "我用 redis");
    let _ = std::fs::remove_dir_all(&s.data_directory);

    for (ours, said) in [("先装一下 Ollama 再说", "先装一下 olamma 再说"), ("最近在玩绝区零", "最近在玩绝躯灵"), ("后端用 Redis 写", "后端用 redis 写")] {
        let mut s = store();
        assert_eq!(general(said, &s), ours);
        let pairs = edit_pairs(ours, said, said, &s.words(), words, false);
        s.learn(&pairs, false, false);
        assert_eq!(general(said, &s), said);
        let _ = std::fs::remove_dir_all(&s.data_directory);
    }
}
