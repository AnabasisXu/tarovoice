import Foundation

public struct PinyinAnalysis: Equatable, Sendable {
    public let syllables: [String]
    public let joined: String
    public let initials: String

    public init(syllables: [String]) {
        self.syllables = syllables
        self.joined = syllables.joined(separator: " ")
        self.initials = syllables.compactMap { $0.first.map(String.init) }.joined()
    }
}

public enum PinyinHelper {
    public static func analyze(_ text: String) -> PinyinAnalysis {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return PinyinAnalysis(syllables: []) }

        let mutable = NSMutableString(string: trimmed)
        CFStringTransform(mutable, nil, kCFStringTransformToLatin, false)
        CFStringTransform(mutable, nil, kCFStringTransformStripCombiningMarks, false)

        let lowered = (mutable as String).lowercased()
        var tokens: [String] = []
        var current = ""

        for scalar in lowered.unicodeScalars {
            if CharacterSet.alphanumerics.contains(scalar) {
                current.unicodeScalars.append(scalar)
            } else if !current.isEmpty {
                tokens.append(current)
                current = ""
            }
        }
        if !current.isEmpty {
            tokens.append(current)
        }

        return PinyinAnalysis(syllables: tokens)
    }

    public static func joined(_ text: String) -> String {
        analyze(text).joined
    }

    public static func compact(_ text: String) -> String {
        analyze(text).syllables.joined()
    }

    public static func initials(_ text: String) -> String {
        analyze(text).initials
    }

    /// Normalizes common Mandarin fuzzy pinyin pairs (平翘舌、前后鼻音、n/l).
    public static func fuzzyNormalize(_ syllable: String) -> String {
        var s = syllable.lowercased()
        if s.hasPrefix("zh") {
            s = "z" + s.dropFirst(2)
        } else if s.hasPrefix("ch") {
            s = "c" + s.dropFirst(2)
        } else if s.hasPrefix("sh") {
            s = "s" + s.dropFirst(2)
        } else if s.hasPrefix("l") {
            s = "n" + s.dropFirst(1)
        }

        if s.hasSuffix("ang") {
            s = String(s.dropLast(1))
        } else if s.hasSuffix("eng") {
            s = String(s.dropLast(1))
        } else if s.hasSuffix("ing") {
            s = String(s.dropLast(1))
        }
        return s
    }

    public static func isPureCJK(_ text: String) -> Bool {
        guard !text.isEmpty else { return false }
        return text.unicodeScalars.allSatisfy(isCJKScalar)
    }

    public static func containsCJK(_ text: String) -> Bool {
        text.unicodeScalars.contains(where: isCJKScalar)
    }

    public static func isCJKScalar(_ scalar: UnicodeScalar) -> Bool {
        switch scalar.value {
        case 0x4E00...0x9FFF,
             0x3400...0x4DBF,
             0xF900...0xFAFF:
            return true
        default:
            return false
        }
    }

    public enum MatchQuality: Equatable, Sendable {
        case exact
        case fuzzy
        case none
    }

    public static func compareChinesePinyin(_ lhs: String, _ rhs: String, allowFuzzy: Bool) -> MatchQuality {
        let a = analyze(lhs).syllables
        let b = analyze(rhs).syllables
        guard !a.isEmpty, a.count == b.count else { return .none }
        if a == b { return .exact }
        guard allowFuzzy else { return .none }

        var fuzzyDiffs = 0
        for (sa, sb) in zip(a, b) {
            if sa == sb { continue }
            if fuzzyNormalize(sa) == fuzzyNormalize(sb) {
                fuzzyDiffs += 1
            } else {
                return .none
            }
        }
        // Keep fuzzy matching conservative to avoid noisy false positives.
        return fuzzyDiffs <= 1 ? .fuzzy : .none
    }
}
