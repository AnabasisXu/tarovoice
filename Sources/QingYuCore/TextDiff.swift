import Foundation

public struct DiffSegment: Identifiable, Equatable, Codable, Sendable {
    public enum Kind: String, Codable, Sendable {
        case unchanged
        case deleted
        case inserted
    }

    public var id: String
    public var text: String
    public var kind: Kind

    public init(id: String = UUID().uuidString, text: String, kind: Kind) {
        self.id = id
        self.text = text
        self.kind = kind
    }
}

public enum TextDiff {
    /// Splits mixed CJK/ASCII text into human-friendly diff tokens:
    /// each CJK scalar, each contiguous ASCII alphanumeric/underscore/hyphen word, or punctuation/whitespace.
    public static func tokenize(_ text: String) -> [String] {
        var tokens: [String] = []
        var asciiBuf = ""

        func flushASCII() {
            if !asciiBuf.isEmpty {
                tokens.append(asciiBuf)
                asciiBuf = ""
            }
        }

        for scalar in text.unicodeScalars {
            let isASCIIWord = (scalar.value >= 0x30 && scalar.value <= 0x39)
                || (scalar.value >= 0x41 && scalar.value <= 0x5A)
                || (scalar.value >= 0x61 && scalar.value <= 0x7A)
                || scalar.value == 0x5F
            if isASCIIWord {
                asciiBuf.unicodeScalars.append(scalar)
            } else {
                flushASCII()
                tokens.append(String(scalar))
            }
        }
        flushASCII()
        return tokens
    }

    public static func diff(from oldText: String, to newText: String) -> [DiffSegment] {
        if oldText == newText {
            return oldText.isEmpty ? [] : [DiffSegment(id: "u-0", text: oldText, kind: .unchanged)]
        }
        let a = tokenize(oldText)
        let b = tokenize(newText)
        if a.isEmpty { return [DiffSegment(id: "i-0", text: newText, kind: .inserted)] }
        if b.isEmpty { return [DiffSegment(id: "d-0", text: oldText, kind: .deleted)] }

        // Trim common prefix & suffix for speed
        var prefix = 0
        while prefix < a.count && prefix < b.count && a[prefix] == b[prefix] {
            prefix += 1
        }
        var suffix = 0
        while suffix < (a.count - prefix) && suffix < (b.count - prefix)
                && a[a.count - 1 - suffix] == b[b.count - 1 - suffix] {
            suffix += 1
        }

        let midA = Array(a[prefix..<(a.count - suffix)])
        let midB = Array(b[prefix..<(b.count - suffix)])

        var raw: [(DiffSegment.Kind, String)] = []
        if prefix > 0 {
            raw.append((.unchanged, a[0..<prefix].joined()))
        }

        let m = midA.count
        let n = midB.count
        if m == 0 {
            if n > 0 { raw.append((.inserted, midB.joined())) }
        } else if n == 0 {
            raw.append((.deleted, midA.joined()))
        } else if m * n > 120_000 {
            // Guard against pathological memory on very long transcripts
            raw.append((.deleted, midA.joined()))
            raw.append((.inserted, midB.joined()))
        } else {
            var dp = Array(repeating: Array(repeating: 0, count: n + 1), count: m + 1)
            for i in stride(from: m - 1, through: 0, by: -1) {
                for j in stride(from: n - 1, through: 0, by: -1) {
                    if midA[i] == midB[j] {
                        dp[i][j] = dp[i + 1][j + 1] + 1
                    } else {
                        dp[i][j] = max(dp[i + 1][j], dp[i][j + 1])
                    }
                }
            }
            var i = 0
            var j = 0
            while i < m && j < n {
                if midA[i] == midB[j] {
                    raw.append((.unchanged, midA[i]))
                    i += 1
                    j += 1
                } else if dp[i + 1][j] >= dp[i][j + 1] {
                    raw.append((.deleted, midA[i]))
                    i += 1
                } else {
                    raw.append((.inserted, midB[j]))
                    j += 1
                }
            }
            while i < m {
                raw.append((.deleted, midA[i]))
                i += 1
            }
            while j < n {
                raw.append((.inserted, midB[j]))
                j += 1
            }
        }

        if suffix > 0 {
            raw.append((.unchanged, a[(a.count - suffix)...].joined()))
        }

        // Merge consecutive segments of the same kind
        var merged: [DiffSegment] = []
        for (kind, text) in raw where !text.isEmpty {
            if let last = merged.last, last.kind == kind {
                merged[merged.count - 1].text += text
            } else {
                merged.append(DiffSegment(id: "seg-\(merged.count)-\(kind.rawValue)", text: text, kind: kind))
            }
        }
        return merged
    }

    /// Merge a rule toggle into a user-edited draft. All ranges refer to the same baseline.
    /// Refuse overlapping changes rather than dropping either side of the user's text.
    public static func mergingToggle(baseline: String, draft: String, result: String) -> String? {
        guard draft != baseline else { return result }
        guard result != baseline else { return draft }

        struct Patch: Equatable {
            var range: Range<Int>
            var replacement: String
        }
        func patches(to text: String) -> [Patch] {
            var offset = 0
            var changes: [Patch] = []
            for segment in diff(from: baseline, to: text) {
                if segment.kind == .unchanged {
                    offset += segment.text.unicodeScalars.count
                    continue
                }
                if changes.last?.range.upperBound != offset {
                    changes.append(Patch(range: offset..<offset, replacement: ""))
                }
                let i = changes.count - 1
                if segment.kind == .deleted {
                    offset += segment.text.unicodeScalars.count
                    changes[i].range = changes[i].range.lowerBound..<offset
                } else {
                    changes[i].replacement += segment.text
                }
            }
            return changes
        }
        let manual = patches(to: draft)
        var all = manual
        for patch in patches(to: result) where !manual.contains(patch) {
            for edit in manual {
                let a = edit.range, b = patch.range
                if a.overlaps(b) || (a.isEmpty && b.isEmpty && a == b)
                    || (a.isEmpty && b.lowerBound < a.lowerBound && a.lowerBound < b.upperBound)
                    || (b.isEmpty && a.lowerBound < b.lowerBound && b.lowerBound < a.upperBound) {
                    return nil
                }
            }
            all.append(patch)
        }
        var scalars = Array(baseline.unicodeScalars)
        for change in all.sorted(by: {
            ($0.range.lowerBound, $0.range.upperBound) > ($1.range.lowerBound, $1.range.upperBound)
        }) {
            scalars.replaceSubrange(change.range, with: change.replacement.unicodeScalars)
        }
        return String(String.UnicodeScalarView(scalars))
    }

    /// Computes normalized similarity in [0, 1] ignoring minor whitespace/punctuation differences
    /// so we avoid displaying two nearly identical long candidates side by side.
    public static func normalizedSimilarity(_ lhs: String, _ rhs: String) -> Double {
        let a = stripMinorChars(lhs)
        let b = stripMinorChars(rhs)
        if a == b { return 1.0 }
        let ca = Array(a)
        let cb = Array(b)
        let maxLen = max(ca.count, cb.count)
        guard maxLen > 0 else { return 1.0 }
        if ca.count * cb.count > 80_000 {
            let setA = Set(ca)
            let setB = Set(cb)
            let inter = setA.intersection(setB).count
            let union = setA.union(setB).count
            return union == 0 ? 1.0 : Double(inter) / Double(union)
        }
        let dist = levenshtein(ca, cb)
        return max(0.0, 1.0 - Double(dist) / Double(maxLen))
    }

    public static func levenshtein<T: Equatable>(_ a: [T], _ b: [T]) -> Int {
        if a.isEmpty { return b.count }
        if b.isEmpty { return a.count }
        var prev = Array(0...b.count)
        var curr = Array(repeating: 0, count: b.count + 1)
        for i in 1...a.count {
            curr[0] = i
            for j in 1...b.count {
                let cost = (a[i - 1] == b[j - 1]) ? 0 : 1
                curr[j] = min(prev[j] + 1, curr[j - 1] + 1, prev[j - 1] + cost)
            }
            swap(&prev, &curr)
        }
        return prev[b.count]
    }

    private static func stripMinorChars(_ s: String) -> String {
        let ignored = CharacterSet.whitespacesAndNewlines
            .union(CharacterSet(charactersIn: "，。、；：！？,.;:!?“”‘’\"'()-（）·"))
        let scalars = s.lowercased().unicodeScalars.filter { !ignored.contains($0) }
        return String(String.UnicodeScalarView(scalars))
    }
}
