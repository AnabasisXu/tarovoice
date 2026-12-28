import Foundation
import Observation
import os

/// Only UI copy enters this type. Interpolated values (including dictated text)
/// remain separate from the lookup key and are inserted exactly once.
public struct InterfaceMessage: ExpressibleByStringInterpolation {
    fileprivate var key: String
    fileprivate var values: [String] = []

    public init(stringLiteral value: String) { key = value }

    public struct StringInterpolation: StringInterpolationProtocol {
        fileprivate var message: InterfaceMessage = ""

        public init(literalCapacity: Int, interpolationCount: Int) {
            message.key.reserveCapacity(literalCapacity)
            message.values.reserveCapacity(interpolationCount)
        }

        public mutating func appendLiteral(_ literal: String) { message.key += literal }

        public mutating func appendInterpolation<T>(_ value: T) {
            message.key += "{\(message.values.count)}"
            message.values.append(String(describing: value))
        }
    }

    public init(stringInterpolation: StringInterpolation) { self = stringInterpolation.message }

    func render(using translations: [String: String]) -> String {
        let format = translations[key] ?? key
        guard !values.isEmpty else { return format }
        return format.replacing(#/\{([0-9]+)\}/#) { match in
            guard let index = Int(match.1), values.indices.contains(index) else { return String(match.0) }
            return values[index]
        }
    }
}

/// SwiftUI observes this snapshot even in separate AppKit hosting views.
/// Core and CLI have a Chinese fallback and do not depend on the app bundle.
public final class InterfaceLocalization: Observable, Sendable {
    public static let shared = InterfaceLocalization()
    private let registrar = ObservationRegistrar()
    private let storage = OSAllocatedUnfairLock(initialState: [String: String]())

    private var translations: [String: String] {
        registrar.access(self, keyPath: \.translations)
        return storage.withLock { $0 }
    }

    @MainActor public func install(_ table: [String: String]) {
        registrar.withMutation(of: self, keyPath: \.translations) {
            storage.withLock { $0 = table }
        }
    }

    func localized(_ message: InterfaceMessage) -> String {
        message.render(using: translations)
    }

    /// The interface is in Simplified Chinese, and the system does not ask for Traditional.
    public static func prefersSimplifiedChinese(systemLanguages: [String] = Locale.preferredLanguages) -> Bool {
        guard shared.storage.withLock({ $0.isEmpty }) else { return false }
        let chinese = systemLanguages.lazy.map { Locale(identifier: $0).language }.first { $0.languageCode?.identifier == "zh" }
        return chinese?.script?.identifier != "Hant"
    }
}

public func uiText(_ message: InterfaceMessage) -> String {
    InterfaceLocalization.shared.localized(message)
}
