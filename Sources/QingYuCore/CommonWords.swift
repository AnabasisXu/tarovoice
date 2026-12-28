import Foundation
import os

/// Ordinary words that automatic corrections must leave alone.
/// The file is searched in place, so 130,000 words cost one buffer rather than a set of strings.
public struct CommonWords: Sendable {
    public enum Kind: Sendable { case word, name }

    private let bytes: [UInt8]
    private let english: Range<Int>
    private let names: Range<Int>
    private let chinese: Range<Int>

    /// Nil unless the data has the three blocks written by scripts/build-common-words.py.
    public init?(_ data: Data) {
        let bytes = [UInt8](data).filter { $0 != 13 }
        var blocks: [Range<Int>] = []
        var start = 0
        for i in bytes.indices.dropFirst() where bytes[i] == 10 && bytes[i - 1] == 10 {
            blocks.append(start..<i)
            start = i + 1
        }
        blocks.append(start..<bytes.count)
        guard blocks.count == 3, blocks.allSatisfy({ !$0.isEmpty }) else { return nil }
        self.bytes = bytes
        (english, names, chinese) = (blocks[0], blocks[1], blocks[2])
    }

    public func kind(of word: String) -> Kind? {
        let key = Array(word.lowercased().utf8)
        guard let first = key.first else { return nil }
        if first >= 0x80 { return find(key, in: chinese) != nil ? .word : nil }
        if key.count == 1 { return .word }
        return find(key, in: english) != nil ? .word : find(key, in: names) != nil ? .name : nil
    }

    /// The way an English word or a name is usually written: rust, London, GitHub. Nil when it is not listed.
    public func spelling(of word: String) -> String? {
        let key = Array(word.lowercased().utf8)
        guard key.count > 1 else { return nil }
        return (find(key, in: english) ?? find(key, in: names)).map { String(decoding: bytes[$0], as: UTF8.self) }
    }

    public func contains(_ word: String) -> Bool { kind(of: word) != nil }

    private func find(_ key: [UInt8], in block: Range<Int>) -> Range<Int>? {
        var low = block.lowerBound, high = block.upperBound
        while low < high {
            var start = (low + high) / 2
            while start > low, bytes[start - 1] != 10 { start -= 1 }
            var i = start, k = 0, order = 0
            while i < high, bytes[i] != 10, order == 0 {
                let byte = (65...90).contains(bytes[i]) ? bytes[i] | 32 : bytes[i]
                order = k == key.count || byte > key[k] ? 1 : byte < key[k] ? -1 : 0
                (i, k) = (i + 1, k + 1)
            }
            if order == 0, k == key.count { return start..<i }
            if order > 0 { high = start; continue }
            while i < high, bytes[i] != 10 { i += 1 }
            low = i + 1
        }
        return nil
    }

    /// Longest dictionary words first. Characters that belong to no word stay single.
    func segments(_ text: [Character]) -> [Range<Int>] {
        var out: [Range<Int>] = []
        var i = 0
        while i < text.count {
            var size = min(4, text.count - i)
            while size > 1, !(PinyinHelper.isPureCJK(String(text[i..<i + size])) && contains(String(text[i..<i + size]))) { size -= 1 }
            out.append(i..<i + size)
            i += size
        }
        return out
    }

    // Set once by the app at launch. The command-line tool ships without the list and skips these corrections.
    private static let installed = OSAllocatedUnfairLock<CommonWords?>(initialState: nil)
    public static var shared: CommonWords? { installed.withLock { $0 } }
    public static func install(_ words: CommonWords?) { installed.withLock { $0 = words } }
}
