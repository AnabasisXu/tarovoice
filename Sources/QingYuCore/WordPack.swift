import Foundation
import os

/// Names that come with the app: models, tools, brands. They are kept apart from the owner's lexicon,
/// so every update brings the new ones to everybody, and what the owner has decided always wins.
public struct WordPack: Sendable {
    public struct Group: Identifiable, Sendable {
        public let id: String
        public let isOnByDefault: Bool
        public let entries: [LexiconEntry]

        public var title: String {
            switch id {
            case "ai": return uiText("AI 模型和工具")
            case "dev": return uiText("编程开发")
            case "brand": return uiText("应用和品牌")
            case "fun": return uiText("影视游戏和流行话题")
            case "med": return uiText("医药健康")
            default: return id
            }
        }
    }

    public let groups: [Group]
    private let heard: Set<String>
    private let byName: [String: LexiconEntry]

    /// `# ai` starts a group and `# med off` one that is off until the owner turns it on. Below it is one word a line:
    /// `Term = what it is heard as | another ! an ordinary word that must stay | another`
    public init?(_ data: Data) {
        guard let text = String(data: data, encoding: .utf8) else { return nil }
        func list(_ s: Substring?) -> [String] {
            (s ?? "").split(separator: "|").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        }
        var groups: [Group] = []
        var head: [Substring] = [], entries: [LexiconEntry] = []
        func close() {
            guard let id = head.first, !entries.isEmpty else { return }
            groups.append(Group(id: String(id), isOnByDefault: head.last != "off", entries: entries))
            entries = []
        }
        for line in text.split(whereSeparator: \.isNewline) {
            if line.hasPrefix("#") {
                close()
                head = line.dropFirst().split(separator: " ")
                continue
            }
            let parts = line.split(separator: "!", maxSplits: 1)
            let named = parts[0].split(separator: "=", maxSplits: 1)
            var entry = LexiconEntry(term: String(named[0]), category: head.first == "brand" ? .peopleBrand : .tech,
                                     aliases: list(named.dropFirst().first), frequency: 0)
            let kept = list(parts.dropFirst().first)
            if !kept.isEmpty { entry.rejectedAliases = kept }
            entries.append(entry)
        }
        close()
        guard !groups.isEmpty else { return nil }
        self.groups = groups
        byName = Dictionary(groups.flatMap(\.entries).map { ($0.term.lowercased(), $0) }, uniquingKeysWith: { a, _ in a })
        heard = Set(groups.flatMap(\.entries).flatMap { word in word.aliases.map { Self.key($0, word.term) } })
    }

    private static func key(_ alias: String, _ term: String) -> String { alias.lowercased() + "\t" + term }

    /// Every way of hearing a word that the pack lists was tried on recordings and on ordinary sentences first.
    func hears(_ alias: String, as term: String) -> Bool { heard.contains(Self.key(alias, term)) }

    public func entry(_ term: String) -> LexiconEntry? { byName[term.lowercased()] }

    /// The owner's entries, then every word of the pack the owner has no entry for.
    func adding(to own: [LexiconEntry], settings: AppSettings) -> [LexiconEntry] {
        var out = own
        var index: [String: Int] = [:]
        var taken = Set<String>()
        for (i, e) in own.enumerated() {
            index[e.term.lowercased()] = i
            taken.insert(e.term.lowercased())
            for alias in e.aliases + (e.heardAs ?? []) { taken.insert(alias.lowercased()) }
        }
        let off = Set(settings.wordPackOff.map { $0.lowercased() })
        for group in groups where settings.usesWordPack(group) {
            for word in group.entries {
                let key = word.term.lowercased()
                if off.contains(key) { continue }
                let free = word.aliases.filter { $0.lowercased() == key || !taken.contains($0.lowercased()) }
                if let i = index[key] {
                    // Someone who writes it another way, or has switched it off, knows better.
                    guard out[i].enabled, out[i].term == word.term else { continue }
                    let refused = Set((out[i].rejectedAliases ?? []).map { $0.lowercased() })
                    out[i].aliases += free.filter { !refused.contains($0.lowercased()) }
                    if let kept = word.rejectedAliases { out[i].rejectedAliases = (out[i].rejectedAliases ?? []) + kept }
                } else if !taken.contains(key) {
                    var word = word
                    word.aliases = free
                    out.append(word)
                }
            }
        }
        return out
    }

    // Set once by the app at launch, like CommonWords. The command-line tool ships without it.
    private static let installed = OSAllocatedUnfairLock<WordPack?>(initialState: nil)
    public static var shared: WordPack? { installed.withLock { $0 } }
    public static func install(_ pack: WordPack?) { installed.withLock { $0 = pack } }
}

extension AppSettings {
    public func usesWordPack(_ group: WordPack.Group) -> Bool { wordPackGroups[group.id] ?? group.isOnByDefault }
}

extension LexiconStore {
    /// What dictation is corrected with. `entries` holds only what belongs to the owner.
    public var words: [LexiconEntry] { WordPack.shared?.adding(to: entries, settings: settings) ?? entries }

    /// Switches one word of the pack on or off.
    public func setWordPack(_ term: String, on: Bool) {
        settings.wordPackOff.removeAll { Self.same($0, term) }
        if !on { settings.wordPackOff.append(term) }
        saveSettings()
    }
}
