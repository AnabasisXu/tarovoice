import Foundation
import Security
import LocalAuthentication
import QingYuCore

struct SecretCacheKey: Hashable, Sendable {
    let mode: ASREngineMode
    let slot: SecretSlot
    let storage: CredentialStorageMode
}

struct LLMSecretCacheKey: Hashable, Sendable {
    let presetID: String
    let storage: CredentialStorageMode
}

enum SecretStoreError: LocalizedError {
    case keychainFailure(OSStatus)

    var errorDescription: String? {
        switch self {
        case .keychainFailure(let status):
            if let cfMsg = SecCopyErrorMessageString(status, nil) as String? {
                return uiText("macOS 钥匙串操作失败（\(status)）：\(cfMsg)")
            }
            return uiText("macOS 钥匙串操作失败（状态码 \(status)）")
        }
    }
}

protocol SecretStoring: Sendable {
    func read(mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) -> String?
    func hasSecret(mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) -> Bool
    func save(_ value: String, mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) throws
    func delete(mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) throws

    func readLLM(presetID: String, storage: CredentialStorageMode) -> String?
    func hasLLMSecret(presetID: String, storage: CredentialStorageMode) -> Bool
    func saveLLM(_ value: String, presetID: String, storage: CredentialStorageMode) throws
    func deleteLLM(presetID: String, storage: CredentialStorageMode) throws
}

/// Pure in-memory secret store used for unit tests, preview rendering, and non-hook sandboxes.
/// Never reads from or writes to macOS Keychain.
final class InMemorySecretStore: SecretStoring, @unchecked Sendable {
    private let lock = NSLock()
    private var values: [SecretCacheKey: String] = [:]
    private var llmValues: [LLMSecretCacheKey: String] = [:]

    func read(mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) -> String? {
        guard storage != .environment else { return nil }
        lock.lock()
        defer { lock.unlock() }
        return values[SecretCacheKey(mode: mode, slot: slot, storage: storage)]
    }

    func hasSecret(mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) -> Bool {
        read(mode: mode, slot: slot, storage: storage) != nil
    }

    func save(_ value: String, mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) throws {
        guard storage != .environment else { return }
        let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
        lock.lock()
        defer { lock.unlock() }
        let key = SecretCacheKey(mode: mode, slot: slot, storage: storage)
        if trimmed.isEmpty {
            values.removeValue(forKey: key)
        } else {
            values[key] = trimmed
        }
    }

    func delete(mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) throws {
        guard storage != .environment else { return }
        lock.lock()
        defer { lock.unlock() }
        values.removeValue(forKey: SecretCacheKey(mode: mode, slot: slot, storage: storage))
    }

    func readLLM(presetID: String, storage: CredentialStorageMode) -> String? {
        guard storage != .environment else { return nil }
        lock.lock()
        defer { lock.unlock() }
        return llmValues[LLMSecretCacheKey(presetID: presetID, storage: storage)]
    }

    func hasLLMSecret(presetID: String, storage: CredentialStorageMode) -> Bool {
        readLLM(presetID: presetID, storage: storage) != nil
    }

    func saveLLM(_ value: String, presetID: String, storage: CredentialStorageMode) throws {
        guard storage != .environment else { return }
        let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
        lock.lock()
        defer { lock.unlock() }
        let key = LLMSecretCacheKey(presetID: presetID, storage: storage)
        if trimmed.isEmpty {
            llmValues.removeValue(forKey: key)
        } else {
            llmValues[key] = trimmed
        }
    }

    func deleteLLM(presetID: String, storage: CredentialStorageMode) throws {
        guard storage != .environment else { return }
        lock.lock()
        defer { lock.unlock() }
        llmValues.removeValue(forKey: LLMSecretCacheKey(presetID: presetID, storage: storage))
    }
}

/// Production secret store backed by macOS Keychain (`.keychain`) and process memory (`.sessionOnly`).
/// Never writes secrets to disk or settings.json, and never calls Keychain APIs during initialization.
final class KeychainSecretStore: SecretStoring, @unchecked Sendable {
    private let service: String
    private let lock = NSLock()
    private var sessionValues: [SecretCacheKey: String] = [:]
    private var llmSessionValues: [String: String] = [:]

    init(service: String = "com.tarobird.qingyu") {
        self.service = service
    }

    private func account(for mode: ASREngineMode, slot: SecretSlot) -> String {
        "asr.\(mode.rawValue).\(slot.rawValue)"
    }

    private func llmAccount(for presetID: String) -> String {
        "llm.\(presetID).primary"
    }

    func read(mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) -> String? {
        switch storage {
        case .environment:
            return nil
        case .sessionOnly:
            lock.lock()
            defer { lock.unlock() }
            return sessionValues[SecretCacheKey(mode: mode, slot: slot, storage: .sessionOnly)]
        case .keychain:
            let query: [String: Any] = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: account(for: mode, slot: slot),
                kSecReturnData as String: true,
                kSecMatchLimit as String: kSecMatchLimitOne
            ]
            var item: CFTypeRef?
            let status = SecItemCopyMatching(query as CFDictionary, &item)
            guard status == errSecSuccess,
                  let data = item as? Data,
                  let str = String(data: data, encoding: .utf8) else {
                return nil
            }
            let trimmed = str.trimmingCharacters(in: .whitespacesAndNewlines)
            return trimmed.isEmpty ? nil : trimmed
        }
    }

    func hasSecret(mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) -> Bool {
        switch storage {
        case .environment:
            return false
        case .sessionOnly:
            lock.lock()
            defer { lock.unlock() }
            return sessionValues[SecretCacheKey(mode: mode, slot: slot, storage: .sessionOnly)] != nil
        case .keychain:
            // Background metadata checks must not open a system authentication sheet.
            let context = LAContext()
            context.interactionNotAllowed = true
            let query: [String: Any] = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: account(for: mode, slot: slot),
                kSecUseAuthenticationContext as String: context,
                kSecReturnAttributes as String: true,
                kSecMatchLimit as String: kSecMatchLimitOne
            ]
            return SecItemCopyMatching(query as CFDictionary, nil) == errSecSuccess
        }
    }

    func save(_ value: String, mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) throws {
        let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty {
            try delete(mode: mode, slot: slot, storage: storage)
            return
        }
        switch storage {
        case .environment:
            return
        case .sessionOnly:
            lock.lock()
            defer { lock.unlock() }
            sessionValues[SecretCacheKey(mode: mode, slot: slot, storage: .sessionOnly)] = trimmed
        case .keychain:
            let data = Data(trimmed.utf8)
            let acct = account(for: mode, slot: slot)
            let matchQuery: [String: Any] = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: acct
            ]
            let updateAttrs: [String: Any] = [
                kSecValueData as String: data,
                kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            ]
            let updateStatus = SecItemUpdate(matchQuery as CFDictionary, updateAttrs as CFDictionary)
            if updateStatus == errSecSuccess {
                return
            }
            if updateStatus != errSecItemNotFound {
                throw SecretStoreError.keychainFailure(updateStatus)
            }
            var addQuery = matchQuery
            addQuery[kSecValueData as String] = data
            addQuery[kSecAttrLabel as String] = uiText("清语输入法 · \(mode.shortTitle)")
            addQuery[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            let addStatus = SecItemAdd(addQuery as CFDictionary, nil)
            if addStatus != errSecSuccess {
                throw SecretStoreError.keychainFailure(addStatus)
            }
        }
    }

    func delete(mode: ASREngineMode, slot: SecretSlot, storage: CredentialStorageMode) throws {
        switch storage {
        case .environment:
            return
        case .sessionOnly:
            lock.lock()
            defer { lock.unlock() }
            sessionValues.removeValue(forKey: SecretCacheKey(mode: mode, slot: slot, storage: .sessionOnly))
        case .keychain:
            let query: [String: Any] = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: account(for: mode, slot: slot)
            ]
            let status = SecItemDelete(query as CFDictionary)
            if status != errSecSuccess && status != errSecItemNotFound {
                throw SecretStoreError.keychainFailure(status)
            }
        }
    }

    func readLLM(presetID: String, storage: CredentialStorageMode) -> String? {
        switch storage {
        case .environment:
            return nil
        case .sessionOnly:
            lock.lock()
            defer { lock.unlock() }
            return llmSessionValues[presetID]
        case .keychain:
            let query: [String: Any] = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: llmAccount(for: presetID),
                kSecReturnData as String: true,
                kSecMatchLimit as String: kSecMatchLimitOne
            ]
            var item: CFTypeRef?
            let status = SecItemCopyMatching(query as CFDictionary, &item)
            guard status == errSecSuccess,
                  let data = item as? Data,
                  let str = String(data: data, encoding: .utf8) else {
                return nil
            }
            let trimmed = str.trimmingCharacters(in: .whitespacesAndNewlines)
            return trimmed.isEmpty ? nil : trimmed
        }
    }

    func hasLLMSecret(presetID: String, storage: CredentialStorageMode) -> Bool {
        switch storage {
        case .environment:
            return false
        case .sessionOnly:
            lock.lock()
            defer { lock.unlock() }
            return llmSessionValues[presetID] != nil
        case .keychain:
            let context = LAContext()
            context.interactionNotAllowed = true
            let query: [String: Any] = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: llmAccount(for: presetID),
                kSecUseAuthenticationContext as String: context,
                kSecReturnAttributes as String: true,
                kSecMatchLimit as String: kSecMatchLimitOne
            ]
            return SecItemCopyMatching(query as CFDictionary, nil) == errSecSuccess
        }
    }

    func saveLLM(_ value: String, presetID: String, storage: CredentialStorageMode) throws {
        let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty {
            try deleteLLM(presetID: presetID, storage: storage)
            return
        }
        switch storage {
        case .environment:
            return
        case .sessionOnly:
            lock.lock()
            defer { lock.unlock() }
            llmSessionValues[presetID] = trimmed
        case .keychain:
            let data = Data(trimmed.utf8)
            let acct = llmAccount(for: presetID)
            let matchQuery: [String: Any] = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: acct
            ]
            let updateAttrs: [String: Any] = [
                kSecValueData as String: data,
                kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            ]
            let updateStatus = SecItemUpdate(matchQuery as CFDictionary, updateAttrs as CFDictionary)
            if updateStatus == errSecSuccess { return }
            if updateStatus != errSecItemNotFound {
                throw SecretStoreError.keychainFailure(updateStatus)
            }
            let title = RewritePresetCatalog.shared.preset(id: presetID).localizedShortTitle
            var addQuery = matchQuery
            addQuery[kSecValueData as String] = data
            addQuery[kSecAttrLabel as String] = uiText("清语输入法 · \(title)")
            addQuery[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            let addStatus = SecItemAdd(addQuery as CFDictionary, nil)
            if addStatus != errSecSuccess {
                throw SecretStoreError.keychainFailure(addStatus)
            }
        }
    }

    func deleteLLM(presetID: String, storage: CredentialStorageMode) throws {
        switch storage {
        case .environment:
            return
        case .sessionOnly:
            lock.lock()
            defer { lock.unlock() }
            llmSessionValues.removeValue(forKey: presetID)
        case .keychain:
            let query: [String: Any] = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: llmAccount(for: presetID)
            ]
            let status = SecItemDelete(query as CFDictionary)
            if status != errSecSuccess && status != errSecItemNotFound {
                throw SecretStoreError.keychainFailure(status)
            }
        }
    }
}
