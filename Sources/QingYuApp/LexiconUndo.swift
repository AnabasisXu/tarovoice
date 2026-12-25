import Foundation
import QingYuCore

extension LexiconUndoItem {
    func restore(in store: LexiconStore) -> Bool {
        guard let after else { return false }
        var rebound: [UUID: UUID] = [:]
        let entries = reverting(store.entries, previousEntries, after.entries,
            conflicts: { $0.term.caseInsensitiveCompare($1.term) == .orderedSame },
            merge: { live, old in
                // A correction recreated this word after deletion. Keep the original identity.
                rebound[live.id] = old.id
                return LexiconStore.mergingEntry(live, into: old)
            }, reconcile: restoreEntry)
        var learned = reverting(store.learned, previousLearning, after.learned,
            conflicts: { $0.from == $1.from && $0.to == $1.to })
        for index in learned.indices {
            if let current = learned[index].entryID, let original = rebound[current] {
                learned[index].entryID = original
                learned[index].addedEntry = false
            }
        }
        let rules = previousAssociations.map {
            reverting(store.associations, $0, after.rules,
                conflicts: { $0.trigger == $1.trigger && $0.suggestion == $1.suggestion })
        }
        return store.restoreLexicon(entries: entries, learned: learned, associations: rules)
    }

    /// Revert only rows this action touched, leaving newer learning and decisions intact.
    private func reverting<T: Identifiable & Equatable>(
        _ current: [T], _ before: [T], _ after: [T],
        conflicts: (T, T) -> Bool, merge: (T, T) -> T = { live, _ in live },
        reconcile: (T, T?, T) -> T? = { live, _, _ in live }
    ) -> [T] {
        guard before != after else { return current }
        let prior = Dictionary(before.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let post = Dictionary(after.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        var result = current.compactMap { live -> T? in
            guard let end = post[live.id] else { return live }
            let start = prior[live.id]
            if start == end { return live }
            return live == end ? start : reconcile(live, start, end)
        }
        for (i, row) in before.enumerated() where post[row.id] == nil {
            if let j = result.firstIndex(where: { $0.id == row.id || conflicts($0, row) }) {
                if result[j].id != row.id { result[j] = merge(result[j], row) }
            } else {
                result.insert(row, at: min(i, result.count))
            }
        }
        return result
    }

    /// A later correction or usage count may belong to the very same entry.
    private func restoreEntry(_ live: LexiconEntry, _ old: LexiconEntry?, _ end: LexiconEntry) -> LexiconEntry? {
        var entry = live
        guard let old else {
            // Using a word doesn't disable undo. Keep any rules learned after it was added.
            var used = end
            used.frequency = live.frequency
            used.lastUsedAt = live.lastUsedAt
            if used == live { return nil }
            entry.aliases.removeAll(where: end.aliases.contains)
            entry.historyAliases = live.historyAliases?.filter(entry.aliases.contains)
            entry.heardAs?.removeAll { end.heardAs?.contains($0) == true }
            return entry
        }
        func restore<T: Equatable>(_ key: WritableKeyPath<LexiconEntry, T>) {
            if live[keyPath: key] == end[keyPath: key] { entry[keyPath: key] = old[keyPath: key] }
        }
        restore(\.term)
        restore(\.pinyin)
        restore(\.initials)
        restore(\.category)
        restore(\.frequency)
        restore(\.lastUsedAt)
        restore(\.enabled)
        restore(\.pinned)
        restore(\.note)
        func aliases(_ current: [String]?, _ before: [String]?, _ after: [String]?) -> [String]? {
            if current == after { return before }
            let removed = Set(after ?? []).subtracting(before ?? [])
            var kept = (current ?? []).filter { !removed.contains($0) }
            for a in before ?? [] where after?.contains(a) != true && !kept.contains(a) { kept.append(a) }
            return kept.isEmpty ? nil : kept
        }
        entry.rejectedAliases = aliases(live.rejectedAliases, old.rejectedAliases, end.rejectedAliases)
        let rejected = Set(entry.rejectedAliases ?? [])
        entry.aliases = (aliases(live.aliases, old.aliases, end.aliases) ?? []).filter { !rejected.contains($0) }
        entry.historyAliases = aliases(live.historyAliases, old.historyAliases, end.historyAliases)?.filter(entry.aliases.contains)
        entry.heardAs = aliases(live.heardAs, old.heardAs, end.heardAs)?.filter { !rejected.contains($0) }
        return entry
    }
}
