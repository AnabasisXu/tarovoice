//! A program of its own, because the list of ordinary words is installed for the whole process.
use qingyu_core::*;

#[test]
fn a_sentence_still_starts_with_a_capital() {
    CommonWords::install(include_bytes!("../../../../Sources/QingYuApp/Resources/common-words.txt"));
    let entries = ["rust", "npm"].map(|term| {
        let mut entry = LexiconEntry::new(term);
        entry.aliases.push(format!("{term}x"));
        entry.history_aliases.push(format!("{term}x"));
        entry
    });
    for (said, written) in [("Rust is fast. Rust is safe.", "Rust is fast. Rust is safe."), ("我用 Rust 写", "我用 rust 写"),
        ("RUST 很快", "rust 很快"), ("Rustx 很快", "rust 很快"), ("Npm 很慢", "npm 很慢")] {
        assert_eq!(ChineseFormatter::apply_aliases(said, &entries).0, written);
    }
}
