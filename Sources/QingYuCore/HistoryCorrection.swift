import Foundation

/// An explicit phrase pair, never an entire history entry or a global CJK character mapping.
public struct HistoryCorrection: Hashable, Sendable {
    public let from: String
    public let to: String

    public func appearsInTranscript(_ text: String) -> Bool {
        ChineseFormatter.makeAliasRegex(from)?.firstMatch(in: text, range: NSRange(text.startIndex..., in: text)) != nil
    }

    public static func suggestions(_ before: String, _ after: String) -> [Self] {
        var left = "", removed = "", added = ""
        var pairs: [Self] = []
        func flush(_ right: String) {
            defer { left = right; removed = ""; added = "" }
            guard !removed.isEmpty, !added.isEmpty else { return }
            func latin(_ s: String) -> Bool {
                (2...32).contains(s.count) && s.allSatisfy { $0.isASCII && $0.isLetter }
            }
            var old = removed, new = added
            if PinyinHelper.isPureCJK(old) && PinyinHelper.isPureCJK(new) {
                guard max(old.count, new.count) <= 4 else { return }
                // Prefer a shared suffix (时→实 + 机测试). For a change inside a
                // phrase, take the remaining characters on the left (时 + 机 + 测试).
                let room = max(0, 4 - min(old.count, new.count))
                let following = String(right.unicodeScalars.prefix(4).prefix(while: PinyinHelper.isCJKScalar))
                // Avoid taking the start of a trailing particle or modifier (…测试一下).
                let tail = following.dropFirst(2)
                let endsWord = tail.hasPrefix("一下") || tail.first.map { "了的着过吧吗呢啊呀在和就都要也再".contains($0) } == true
                var suffixSize = room
                if endsWord && room == 3 && left.unicodeScalars.last.map(PinyinHelper.isCJKScalar) == true {
                    suffixSize = 2
                } else if room == 2 && following.count == 3 && !endsWord {
                    suffixSize = 3
                }
                let suffix = String(following.prefix(suffixSize))
                let prefix = String(String.UnicodeScalarView(left.unicodeScalars.reversed()
                    .prefix(max(0, room - suffix.count)).prefix(while: PinyinHelper.isCJKScalar).reversed()))
                old = prefix + old + suffix
                new = prefix + new + suffix
                guard min(old.count, new.count) >= 2, !prefix.isEmpty || !suffix.isEmpty || max(old.count, new.count) <= 2 else { return }
            } else if !latin(old) || !latin(new) { return }
            let pair = Self(from: old, to: new)
            if !pairs.contains(pair) { pairs.append(pair) }
        }
        let parts = TextDiff.diff(from: before, to: after)
        if before.split(whereSeparator: \.isWhitespace).count > 1 &&
            !parts.contains(where: { $0.kind == .unchanged && $0.text.contains(where: \.isLetter) }) { return [] }
        for part in parts {
            switch part.kind {
            case .unchanged: flush(part.text)
            case .deleted: removed += part.text
            case .inserted: added += part.text
            }
        }
        flush("")
        return pairs.filter { pair in
            !pairs.contains { $0.from.lowercased() == pair.from.lowercased() && $0.to != pair.to }
        }
    }

    func teach(_ entries: inout [LexiconEntry]) -> Bool {
        let key = from.lowercased(), target = to.lowercased()
        for entry in entries where entry.term.lowercased() != target {
            if entry.term.lowercased() == key || entry.aliases.contains(where: {
                $0.lowercased() == key || $0.lowercased() == target
            }) { return false }
        }
        if let i = entries.firstIndex(where: { $0.term.lowercased() == target }) {
            guard entries[i].enabled, entries[i].term == to else { return false }
            let alias = entries[i].aliases.first { $0.lowercased() == key } ?? from
            if entries[i].historyAliases?.contains(alias) == true { return false }
            if !entries[i].aliases.contains(alias) { entries[i].aliases.append(alias) }
            entries[i].historyAliases = (entries[i].historyAliases ?? []) + [alias]
        } else {
            var entry = LexiconEntry(term: to, category: .custom, aliases: [from])
            entry.historyAliases = [from]
            entries.insert(entry, at: 0)
        }
        return true
    }
}
