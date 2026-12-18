import QingYuCore
import Foundation
import SwiftUI
import AppKit

struct ReleaseNotice: Decodable, Identifiable, Sendable {
    let tag_name: String
    let prerelease: Bool
    let draft: Bool
    let body: String?
    var id: String { tag_name }

    static let repository = "cloveric/tarobird-voice"
    static let endpoint = URL(string: "https://api.github.com/repos/\(repository)/releases/latest")!
    static let page = URL(string: "https://github.com/\(repository)/releases/latest")!

    static func version(_ tag: String) -> [Int]? {
        let raw = tag.lowercased().hasPrefix("v") ? String(tag.dropFirst()) : tag
        let parts = raw.split(separator: ".", omittingEmptySubsequences: false)
        guard parts.count == 3 else { return nil }
        let values = parts.compactMap { part -> Int? in
            guard part.allSatisfy({ $0.isASCII && $0.isNumber }) else { return nil }
            return Int(part)
        }
        return values.count == 3 ? values : nil
    }

    func isNewer(than current: String) -> Bool {
        guard !draft, !prerelease, let installed = Self.version(current),
              let candidate = Self.version(tag_name) else { return false }
        return installed.lexicographicallyPrecedes(candidate)
    }

    static func latest(using session: URLSession) async throws -> ReleaseNotice {
        var request = URLRequest(url: endpoint, timeoutInterval: 12)
        request.setValue("QingYu", forHTTPHeaderField: "User-Agent")
        request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        let (data, response) = try await session.data(for: request)
        guard (response as? HTTPURLResponse)?.statusCode == 200 else { throw URLError(.badServerResponse) }
        let release = try JSONDecoder().decode(ReleaseNotice.self, from: data)
        guard version(release.tag_name) != nil else { throw URLError(.cannotParseResponse) }
        return release
    }
}

@MainActor
extension AppViewModel {
    static var updatesViaStore: Bool {
        #if MAC_APP_STORE
        return true
        #else
        guard let receipt = Bundle.main.appStoreReceiptURL else { return false }
        return FileManager.default.fileExists(atPath: receipt.path)
        #endif
    }

    func checkForUpdates(manual: Bool) async {
        guard systemHooksEnabled, !checkingForUpdates else { return }
        if Self.updatesViaStore {
            if manual, let url = URL(string: "macappstore://showUpdatesPage") { NSWorkspace.shared.open(url) }
            return
        }
        guard let installed = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String,
              ReleaseNotice.version(installed) != nil else {
            if manual { NSWorkspace.shared.open(ReleaseNotice.page) }
            return
        }
        let key = "lastReleaseCheck"
        if !manual, let last = UserDefaults.standard.object(forKey: key) as? Date,
           (0..<86400).contains(Date().timeIntervalSince(last)) { return }
        checkingForUpdates = true
        defer { checkingForUpdates = false }
        let session = URLSession(configuration: .ephemeral)
        defer { session.finishTasksAndInvalidate() }
        do {
            let notice = try await ReleaseNotice.latest(using: session)
            try Task.checkCancellation()
            UserDefaults.standard.set(Date(), forKey: key)
            if notice.isNewer(than: installed) {
                updateNotice = notice
            } else if manual {
                showBanner(uiText("清语 \(installed) 已是最新正式版"))
            }
        } catch {
            if manual && !Task.isCancelled { showBanner(uiText("暂时无法检查更新，请稍后重试")) }
        }
    }
}

struct UpdatePrompt: ViewModifier {
    @ObservedObject var viewModel: AppViewModel
    @AppStorage("automaticallyCheckForUpdates") private var automatic = true

    func body(content: Content) -> some View {
        let enabled = automatic && !viewModel.showOnboarding && viewModel.systemHooksEnabled && !AppViewModel.updatesViaStore
        content
            .task(id: enabled) {
                guard enabled else { return }
                while !Task.isCancelled {
                    await viewModel.checkForUpdates(manual: false)
                    do { try await Task.sleep(for: .seconds(3600)) } catch { return }
                }
            }
            .alert(item: $viewModel.updateNotice) { release in
                let notes = (release.body ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
                let summary = notes.isEmpty ? uiText("前往 GitHub 查看更新说明并下载新版。") : String(notes.prefix(220))
                return Alert(title: Text(uiText("发现清语新版本 \(release.tag_name)")),
                             message: Text(verbatim: summary),
                             primaryButton: .default(Text(uiText("查看更新"))) { NSWorkspace.shared.open(ReleaseNotice.page) },
                             secondaryButton: .cancel(Text(uiText("稍后提醒"))))
            }
    }
}
