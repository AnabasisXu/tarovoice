import Foundation

/// Finds words that were heard almost right: “terroberg” for TaroBird, “gutuup” for GitHub.
public enum SoundAlike {
    private static let rewrites: [([UInt8], [UInt8])] = [
        ("igh", "i"), ("ph", "f"), ("gh", "g"), ("ck", "k"), ("qu", "k"), ("qw", "k"),
        ("sch", "sk"), ("ch", "g"), ("sh", "s"), ("th", "t"), ("wh", "w")
    ].map { (Array($0.0.utf8), Array($0.1.utf8)) }

    static func letters(_ text: String) -> [UInt8] {
        text.lowercased().utf8.filter { ($0 >= 97 && $0 <= 122) || ($0 >= 48 && $0 <= 57) }
    }

    /// A rough sound of a word. Vowels, voiced and doubled consonants are what recognition confuses.
    static func fold(_ word: [UInt8]) -> [UInt8] {
        var text = word
        for (from, to) in rewrites where text.count >= from.count {
            var i = 0
            while i + from.count <= text.count {
                if text[i..<i + from.count].elementsEqual(from) {
                    text.replaceSubrange(i..<i + from.count, with: to)
                    i += to.count
                } else { i += 1 }
            }
        }
        var out: [UInt8] = []
        for (i, c) in text.enumerated() {
            let next = i + 1 < text.count ? text[i + 1] : 0
            let sound: String
            switch Character(UnicodeScalar(c)) {
            case "a", "e", "i", "o", "u", "y": sound = "a"
            case "c": sound = next == 101 || next == 105 || next == 121 ? "s" : "k"
            case "x": sound = "ks"
            case "g", "k", "q", "j": sound = "k"
            case "z", "s": sound = "s"
            case "v", "f", "w": sound = "f"
            case "d", "t": sound = "t"
            case "b", "p": sound = "p"
            case "h": sound = ""
            default: sound = String(UnicodeScalar(c))
            }
            for s in sound.utf8 where out.last != s { out.append(s) }
        }
        return out
    }

    /// 0 is the same word, 1 is unrelated. Half spelling, half sound.
    static func distance(_ a: [UInt8], _ b: [UInt8], sounds: ([UInt8], [UInt8])? = nil) -> Double {
        let (x, y) = sounds ?? (fold(a), fold(b))
        guard !a.isEmpty, !b.isEmpty, !x.isEmpty, !y.isEmpty else { return 1 }
        return Double(TextDiff.levenshtein(a, b)) / Double(max(a.count, b.count)) / 2
            + Double(TextDiff.levenshtein(x, y)) / Double(max(x.count, y.count)) / 2
    }

    /// Short words have near neighbours everywhere, so they must match more closely.
    private static func limit(_ length: Int) -> Double {
        length >= 6 ? 0.3 : length == 5 ? 0.2 : 0.13
    }

    // MARK: - Automatic correction

    private struct Term {
        let entry: LexiconEntry
        let key: [UInt8]
        let sound: [UInt8]
    }

    private static let word = try! NSRegularExpression(
        pattern: #"(?<![A-Za-z0-9_.@/-])[A-Za-z]+(?![A-Za-z0-9_@/-]|\.[A-Za-z0-9])"#)

    /// Words close to a lexicon term, unless they are words of their own.
    static func edits(in text: String, entries: [LexiconEntry], words: CommonWords,
                      excluding blocked: [NSRange]) -> [TextEditItem] {
        latinEdits(in: text, entries: entries, words: words, blocked: blocked)
            + chineseEdits(in: text, entries: entries, words: words, blocked: blocked)
    }

    private static func edit(_ original: String, _ entry: LexiconEntry, _ ranges: [NSRange]) -> TextEditItem {
        var item = TextEditItem(id: "", kind: .aliasCorrection, risk: .medium, original: original,
                                replacement: entry.term, reason: uiText("读音和词库里的「\(entry.term)」很像"), applied: true)
        item.aliasRanges = ranges
        return item
    }

    private static func rejects(_ entry: LexiconEntry, _ heard: String) -> Bool {
        entry.rejectedAliases?.contains { $0.caseInsensitiveCompare(heard) == .orderedSame } == true
    }

    private static func latinEdits(in text: String, entries: [LexiconEntry], words: CommonWords,
                                   blocked: [NSRange]) -> [TextEditItem] {
        let ns = text as NSString
        let tokens = word.matches(in: text, range: NSRange(location: 0, length: ns.length)).map(\.range)
        guard !tokens.isEmpty else { return [] }
        let terms = entries.compactMap { entry -> Term? in
            guard entry.enabled, entry.term.allSatisfy({ $0.isASCII && ($0.isLetter || $0 == " ") }) else { return nil }
            let key = letters(entry.term)
            guard (4...32).contains(key.count) else { return nil }
            return Term(entry: entry, key: key, sound: fold(key))
        }
        guard !terms.isEmpty else { return [] }
        let spelled = tokens.map { ns.substring(with: $0) }
        // In other languages written with Latin letters every word would look like a mistake.
        let familiar = spelled.filter { words.contains($0) }.count
        guard PinyinHelper.containsCJK(text) || familiar * 2 >= spelled.count else { return [] }

        let keys = Set(terms.map(\.key))
        var results: [TextEditItem] = []
        var i = 0
        next: while i < tokens.count {
            for size in stride(from: min(3, tokens.count - i), through: 1, by: -1) {
                let span = NSUnionRange(tokens[i], tokens[i + size - 1])
                let parts = Array(spelled[i..<i + size])
                let heard = ns.substring(with: span)
                guard heard.count == parts.reduce(size - 1, { $0 + $1.count }),
                      heard.filter({ $0 == " " }).count == size - 1,
                      !blocked.contains(where: { NSIntersectionRange($0, span).length > 0 }) else { continue }
                let key = letters(heard)
                guard let term = match(key, heard: heard, parts: parts, terms: terms, keys: keys, words: words) else { continue }
                if heard != term.entry.term { results.append(edit(heard, term.entry, [span])) }
                i += size
                continue next
            }
            i += 1
        }
        return results
    }

    private static func match(_ key: [UInt8], heard: String, parts: [String], terms: [Term],
                              keys: Set<[UInt8]>, words: CommonWords) -> Term? {
        // Only the spacing or the capitals differ.
        if let same = terms.first(where: { $0.key == key }) {
            if parts.count == 1 {
                let camel = same.entry.term.dropFirst().contains(where: \.isUppercase)
                return heard == same.entry.term || camel ? same : nil
            }
            // “type less” is English. A name the owner added or taught is not.
            // And an entry typed in lower case must not flatten a well written name.
            guard same.entry.term.contains(where: \.isUppercase) else { return nil }
            let owned = same.entry.category == .custom || same.entry.historyAliases?.isEmpty == false
            return owned || !parts.allSatisfy({ words.kind(of: $0) == .word }) ? same : nil
        }
        guard !parts.allSatisfy({ words.contains($0) }) else { return nil }
        if parts.count > 1 {
            // “Mac or”, “cloud AI”: a term or an abbreviation next to an unrelated word.
            for part in parts where part.count == 1 || (part == part.uppercased() && words.contains(part)) { return nil }
            for a in parts.indices {
                for b in a..<parts.count where b - a + 1 < parts.count {
                    if keys.contains(letters(parts[a...b].joined())) { return nil }
                }
            }
        }
        let sound = fold(key)
        var best: (score: Double, term: Term)?
        for term in terms where term.sound.first == sound.first && abs(term.key.count - key.count) <= (parts.count > 1 ? 2 : 4) {
            guard !rejects(term.entry, heard), !differsInSuffix(heard, term.entry.term) else { continue }
            // InputMethod is a word of its own next to InputMethodKit.
            if abs(term.key.count - key.count) > 1, term.key.starts(with: key) || key.starts(with: term.key) { continue }
            let score = distance(key, term.key, sounds: (sound, term.sound))
            if score <= limit(term.key.count), score < best?.score ?? 1 { best = (score, term) }
        }
        return best?.term
    }

    /// SwiftPM is not a misheard SwiftUI.
    private static func differsInSuffix(_ a: String, _ b: String) -> Bool {
        func split(_ s: String) -> (String, String) {
            let tail = s.reversed().prefix { $0.isUppercase }.reversed()
            return (s.dropLast(tail.count).lowercased(), String(tail))
        }
        let (x, y) = (split(a), split(b))
        return x.0 == y.0 && !x.0.isEmpty && x.1.count > 1 && y.1.count > 1 && x.1 != y.1
    }

    /// Chinese names of three or more characters that sound the same. Two characters are too easily another word.
    private static func chineseEdits(in text: String, entries: [LexiconEntry], words: CommonWords,
                                     blocked: [NSRange]) -> [TextEditItem] {
        let terms = entries.filter { $0.enabled && (3...8).contains($0.term.count) && PinyinHelper.isPureCJK($0.term) }
        guard !terms.isEmpty else { return [] }
        let chars = Array(text)
        guard chars.count >= 3 else { return [] }
        var cache: [Character: String] = [:]
        func syllable(_ c: Character) -> String {
            if let known = cache[c] { return known }
            let value = PinyinHelper.isPureCJK(String(c)) ? PinyinHelper.compact(String(c)) : ""
            cache[c] = value
            return value
        }
        let spoken = chars.map(syllable)
        var offsets = [0]
        for c in chars { offsets.append(offsets.last! + c.utf16.count) }
        var taken = blocked
        var results: [TextEditItem] = []
        let known = Set(entries.map(\.term))
        for entry in terms.sorted(by: { $0.term.count > $1.term.count }) {
            let want = entry.term.map(syllable)
            guard chars.count >= want.count else { continue }
            for start in 0...(chars.count - want.count) where !spoken[start].isEmpty {
                var fuzzy = 0
                var same = true
                for i in want.indices where spoken[start + i] != want[i] {
                    fuzzy += 1
                    if want.count < 4 || fuzzy > 1 || spoken[start + i].isEmpty
                        || PinyinHelper.fuzzyNormalize(spoken[start + i]) != PinyinHelper.fuzzyNormalize(want[i]) { same = false; break }
                }
                guard same else { continue }
                let heard = String(chars[start..<start + want.count])
                let range = NSRange(location: offsets[start], length: offsets[start + want.count] - offsets[start])
                guard heard != entry.term, !words.contains(heard), !known.contains(heard), !rejects(entry, heard),
                      ChineseFormatter.numberOrNegationRisk(from: heard, to: entry.term) == nil,
                      !taken.contains(where: { NSIntersectionRange($0, range).length > 0 }) else { continue }
                taken.append(range)
                results.append(edit(heard, entry, [range]))
            }
        }
        return results
    }

    // MARK: - Would a listener confuse these two?

    /// Looser than the automatic correction, because here the owner has already replaced one with the other.
    /// `nonsense`: what was heard is not a word at all, so the owner had no other reason to replace it.
    static func plausible(_ heard: String, _ meant: String, nonsense: Bool = false) -> Bool {
        let a = PinyinHelper.containsCJK(heard), b = PinyinHelper.containsCJK(meant)
        if a && b, PinyinHelper.isPureCJK(heard), PinyinHelper.isPureCJK(meant) {
            let x = heard.map { PinyinHelper.compact(String($0)) }, y = meant.map { PinyinHelper.compact(String($0)) }
            guard x.count == y.count else { return false }
            let total = zip(x, y).reduce(0.0) { $0 + syllableDistance($1.0, $1.1) }
            return total / Double(x.count) <= 0.34
        }
        guard a || b else {
            let x = letters(heard), y = letters(meant)
            // Measured on 120 spoken product names: 95 of 98 nonsense words get learned instead of 82,
            // while an unrelated name passes in less than 2% of all pairs.
            let limit = !nonsense || x.count < 4 ? 0.45 : x.first == y.first ? 0.6 : 0.5
            return distance(x, y) <= limit
        }
        // “yunsim” and 云栖木 can only be compared by sound. Recognition mixes up l and r here too.
        func spoken(_ s: String) -> [UInt8] {
            letters(PinyinHelper.compact(s)).map { $0 == 114 ? 108 : $0 }
        }
        return distance(spoken(heard), spoken(meant)) <= 0.5
    }

    private static func syllableDistance(_ a: String, _ b: String) -> Double {
        if a == b { return 0 }
        if PinyinHelper.fuzzyNormalize(a) == PinyinHelper.fuzzyNormalize(b) { return 0.15 }
        func final(_ s: String) -> Substring { s.drop { !"aeiouv".contains($0) } }
        if final(a) == final(b) || a.hasPrefix(b) || b.hasPrefix(a) { return 0.5 }
        return 1
    }
}
