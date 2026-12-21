import XCTest
import AppKit
import Carbon.HIToolbox
import Darwin
import QingYuCore
@testable import QingYuApp

/// Speech that has not reached the user's document yet must survive whatever happens next.
@MainActor
final class UnfinishedDictationTests: XCTestCase {
    /// Loopback speech service on a free port. Answers every request after a delay.
    private final class Service: @unchecked Sendable {
        let port: UInt16
        private let fd: Int32

        init(status: Int = 200, body: String, delay: Double = 0) {
            let listener = Darwin.socket(AF_INET, SOCK_STREAM, 0)
            fd = listener
            var address = sockaddr_in()
            var length = socklen_t(MemoryLayout<sockaddr_in>.size)
            address.sin_len = UInt8(length)
            address.sin_family = sa_family_t(AF_INET)
            address.sin_addr.s_addr = inet_addr("127.0.0.1")
            _ = withUnsafeMutablePointer(to: &address) {
                $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                    Darwin.bind(listener, $0, length) + Darwin.listen(listener, 16) + getsockname(listener, $0, &length)
                }
            }
            port = UInt16(bigEndian: address.sin_port)
            let reply = Array(("HTTP/1.1 \(status) X\r\nContent-Type: text/plain; charset=utf-8\r\n"
                + "Content-Length: \(body.utf8.count)\r\nConnection: close\r\n\r\n\(body)").utf8)
            Thread.detachNewThread {
                while case let client = Darwin.accept(listener, nil, nil), client >= 0 {
                    var on: Int32 = 1
                    setsockopt(client, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
                    Thread.detachNewThread {
                        // Closing with unread input would reset the connection and lose the reply.
                        var request = Data(), buffer = [UInt8](repeating: 0, count: 8192)
                        while request.last != UInt8(ascii: "}"), case let n = Darwin.recv(client, &buffer, buffer.count, 0), n > 0 {
                            request.append(contentsOf: buffer[..<n])
                        }
                        Thread.sleep(forTimeInterval: delay)
                        _ = Darwin.send(client, reply, reply.count, 0)
                        Darwin.close(client)
                    }
                }
            }
        }
        deinit { Darwin.close(fd) }
    }

    private var services: [Service] = [] // They stop listening when released.
    private let editor = FocusTarget(pid: 999_999, bundleID: "test.editor", appName: "Editor")
    private let vault = FocusTarget(pid: 999_998, bundleID: "com.bitwarden.desktop", appName: "Bitwarden")

    private func folder() throws -> URL {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("qingyu-test-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: dir) }
        return dir
    }

    private func model(_ dir: URL, _ service: Service? = nil) -> AppViewModel {
        let vm = AppViewModel(dataDirectory: dir.appendingPathComponent("data"), enableSystemHooks: false,
                              secretStore: InMemorySecretStore())
        if let service {
            services.append(service)
            vm.settings.localQwenURL = "http://127.0.0.1:\(service.port)"
            vm.persistSettings()
        }
        return vm
    }

    /// 16 kHz mono PCM16, as the recorder writes it. A crash leaves the sizes at zero.
    @discardableResult
    private func clip(in dir: URL, seconds: Double = 1, finished: Bool = true, age: TimeInterval = 0) throws -> URL {
        let bytes = Int(seconds * 32_000) / 2 * 2
        func le<T: FixedWidthInteger>(_ value: T) -> Data { withUnsafeBytes(of: value.littleEndian) { Data($0) } }
        var data = Data("RIFF".utf8) + le(UInt32(finished ? 36 + bytes : 0)) + Data("WAVEfmt ".utf8) + le(UInt32(16))
        data += le(UInt16(1)) + le(UInt16(1)) + le(UInt32(16_000)) + le(UInt32(32_000)) + le(UInt16(2)) + le(UInt16(16))
        data += Data("data".utf8) + le(UInt32(finished ? bytes : 0)) + Data(repeating: 7, count: bytes)
        let url = dir.appendingPathComponent("rec-\(UUID().uuidString).wav")
        try data.write(to: url)
        try FileManager.default.setAttributes([.modificationDate: Date(timeIntervalSinceNow: -age)], ofItemAtPath: url.path)
        return url
    }

    /// The next press of the shortcut. The start task is cancelled before it runs, so no microphone is used.
    private func pressAgain(_ vm: AppViewModel) {
        vm.startRecording(inSandbox: true)
        vm.dismissHUD()
    }

    private func wait(_ condition: () -> Bool) async {
        let start = Date()
        while !condition(), Date().timeIntervalSince(start) < 8 { try? await Task.sleep(for: .milliseconds(20)) }
        XCTAssertTrue(condition(), "timed out")
    }

    private func exists(_ url: URL) -> Bool { FileManager.default.fileExists(atPath: url.path) }

    func testNextDictationKeepsUnconfirmedText() async throws {
        let vm = model(try folder())
        defer { vm.shutDown() }
        let session = await vm.pipeline.buildRuleSession(rawText: "这一段还没有确认", audioDurationMs: 2000, activeAppName: "Editor",
                                                         activeBundleID: editor.bundleID, target: editor)
        vm.hudMode = .candidates(session)
        pressAgain(vm)
        XCTAssertEqual(vm.history.map(\.finalText), [session.editedText])
        vm.hudMode = .focusMismatch(FocusMismatchPrompt(text: "选中的版本", rawText: session.rawText, style: .raw, session: session,
                                                        expected: editor, actual: vault))
        pressAgain(vm)
        XCTAssertEqual(vm.history.first?.finalText, "选中的版本")
        XCTAssertNil(vm.unconfirmedResult)

        let sample = await vm.pipeline.buildRuleSession(rawText: "键入的样例")
        vm.hudMode = .candidates(sample)
        pressAgain(vm)
        XCTAssertEqual(vm.history.count, 2, "typed text is still in its input field")
    }

    func testPrivateTextIsKeptInMemoryOnly() async throws {
        let dir = try folder()
        let vm = model(dir)
        defer { vm.shutDown() }
        let session = await vm.pipeline.buildRuleSession(rawText: "不应写入硬盘", audioDurationMs: 2000, activeAppName: "Bitwarden",
                                                         activeBundleID: vault.bundleID, target: vault)
        XCTAssertTrue(session.isPrivateApp)
        vm.hudMode = .candidates(session)
        pressAgain(vm)
        XCTAssertTrue(vm.history.isEmpty)
        XCTAssertEqual(vm.unconfirmedResult?.id, session.id)
        XCTAssertTrue(vm.isDictationBusy, "an update must not discard it")
        vm.restoreUnconfirmedResult()
        guard case .candidates(let restored) = vm.hudMode else { return XCTFail("not restored") }
        XCTAssertEqual(restored.editedText, session.editedText)
        XCTAssertEqual(restored.target, vault)
        XCTAssertNil(vm.unconfirmedResult)
        pressAgain(vm)
        vm.discardUnconfirmedResult()
        XCTAssertFalse(vm.isDictationBusy)
        for file in try FileManager.default.subpathsOfDirectory(atPath: dir.path) {
            let data = (try? Data(contentsOf: dir.appendingPathComponent(file))) ?? Data()
            XCTAssertNil(data.range(of: Data("不应写入硬盘".utf8)), file)
        }
    }

    func testQuittingKeepsSpeechThatHasNoTextYet() async throws {
        let dir = try folder()
        let vm = model(dir, Service(body: "很重要的一段话", delay: 3))
        let ordinary = try clip(in: dir), secret = try clip(in: dir)
        vm.transcribeRecording((ordinary, 1000), target: editor, inSandbox: false)
        pressAgain(vm)
        vm.transcribeRecording((secret, 1000), target: vault, inSandbox: false)
        vm.shutDown(keepsUnfinishedAudio: true)
        XCTAssertTrue(exists(ordinary))
        XCTAssertFalse(exists(secret), "recordings from private apps are never kept")

        let next = model(dir)
        next.recoverRecordings(in: dir)
        XCTAssertEqual(next.pendingRecordings.map(\.url.lastPathComponent), [ordinary.lastPathComponent])
        XCTAssertEqual(next.pendingRecordings.first?.destination.location, .local)
        XCTAssertFalse(next.isDictationBusy, "it survives the restart of an update")
        let export = try folder()
        next.exportPendingRecordings(to: export)
        next.exportPendingRecordings(to: export)
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: export.path).count, 2, "an export never overwrites")
        next.discardPendingRecordings()
        XCTAssertFalse(exists(ordinary))
        next.shutDown()
    }

    func testRecoveryRepairsHeadersAndDropsExpiredClips() throws {
        let dir = try folder()
        let crashed = try clip(in: dir, seconds: 2, finished: false, age: 60)
        let recent = try clip(in: dir, seconds: 1)
        let expired = try clip(in: dir, age: 8 * 86_400)
        let short = try clip(in: dir, seconds: 0.1)
        let foreign = dir.appendingPathComponent("notes.wav")
        try Data("x".utf8).write(to: foreign)
        let secret = dir.appendingPathComponent("private-1.wav")
        try FileManager.default.copyItem(at: recent, to: secret)
        let found = AudioRecorder.leftovers(in: dir)
        XCTAssertEqual(found.map(\.url.lastPathComponent), [crashed, recent].map(\.lastPathComponent))
        XCTAssertEqual(found.map(\.durationMs), [2000, 1000])
        XCTAssertFalse(exists(expired))
        XCTAssertFalse(exists(short))
        XCTAssertFalse(exists(secret))
        XCTAssertTrue(exists(foreign))
        XCTAssertEqual(try Data(contentsOf: crashed).count, 44 + 64_000)
    }

    func testShortSilentClipsDoNotPileUp() async throws {
        let dir = try folder()
        let vm = model(dir, Service(status: 422, body: "no speech recognized"))
        defer { vm.shutDown() }
        for (ms, kept) in [(1000, 0), (60_000, 1)] {
            let url = try clip(in: dir)
            vm.transcribeRecording((url, ms), target: nil, inSandbox: true)
            await wait { if case .error = vm.hudMode { true } else { false } }
            pressAgain(vm)
            XCTAssertEqual(vm.pendingRecordings.count, kept)
            XCTAssertEqual(exists(url), kept == 1)
        }
    }

    func testUnreadableLexiconDoesNotQueueASavedDictation() async throws {
        let dir = try folder(), data = dir.appendingPathComponent("data")
        try FileManager.default.createDirectory(at: data, withIntermediateDirectories: true)
        try Data("{broken".utf8).write(to: data.appendingPathComponent("lexicon.json"))
        let vm = model(dir, Service(body: "第一段内容", delay: 0.4))
        defer { vm.shutDown() }
        let url = try clip(in: dir)
        vm.transcribeRecording((url, 1000), target: nil, inSandbox: true)
        try await Task.sleep(for: .milliseconds(150))
        pressAgain(vm)
        await wait { !vm.history.isEmpty }
        XCTAssertTrue(vm.pendingRecordings.isEmpty)
        XCTAssertEqual(LexiconStore(dataDirectory: data).history.count, 1)
    }

    // MARK: Shortcut

    func testMissedKeyUpIsNoticedOnlyAfterTheKeyWasSeenDown() {
        var watch = ReleaseWatch()
        for _ in 0..<10 { XCTAssertFalse(watch.missedRelease(isDown: false), "polling may not see this key at all") }
        watch = ReleaseWatch()
        XCTAssertEqual([true, false, false, true, false, false, false].map { watch.missedRelease(isDown: $0) },
                       [false, false, false, false, false, false, true])
    }

    func testHeldModifierUsedInACombinationIsNotADictation() throws {
        func log(_ events: [(NSEvent.EventType, Int, Bool, TimeInterval)]) throws -> [String] {
            let manager = HotkeyManager()
            var log: [String] = []
            manager.onHoldStart = { log.append("start") }
            manager.onHoldEnd = { log.append("stop") }
            manager.onHoldCancel = { log.append("cancel") }
            manager.handlePress(true, hold: true)
            manager.handlePress(false, hold: true)
            log = []
            for (type, code, option, time) in events {
                let flags = option ? UInt(NX_DEVICERALTKEYMASK) | NSEvent.ModifierFlags.option.rawValue : 0
                manager.handleModifier(try XCTUnwrap(NSEvent.keyEvent(
                    with: type, location: .zero, modifierFlags: .init(rawValue: flags), timestamp: time, windowNumber: 0, context: nil,
                    characters: "", charactersIgnoringModifiers: "", isARepeat: false, keyCode: UInt16(code))), doubleTap: false)
            }
            return log
        }
        let down = (NSEvent.EventType.flagsChanged, kVK_RightOption, true, 1.0)
        XCTAssertEqual(try log([down, (.keyDown, kVK_LeftArrow, true, 1.2), (.flagsChanged, kVK_RightOption, false, 1.3)]), ["start", "cancel"])
        XCTAssertEqual(try log([down, (.keyDown, kVK_LeftArrow, true, 4), (.flagsChanged, kVK_RightOption, false, 5)]), ["start", "stop"],
                       "a key pressed while already speaking must not discard the recording")
    }

    // MARK: Clipboard

    func testTemporaryTextIsMarkedForClipboardManagers() {
        let pb = NSPasteboard.withUniqueName()
        defer { pb.releaseGlobally() }
        let transient = NSPasteboard.PasteboardType("org.nspasteboard.TransientType")
        XCTAssertEqual(TextInjector.replaceContents(of: pb, with: "听写", temporary: true), pb.changeCount)
        XCTAssertEqual(pb.string(forType: .string), "听写")
        XCTAssertTrue(pb.types?.contains(transient) == true)
        _ = TextInjector.replaceContents(of: pb, with: "留在剪贴板", temporary: false)
        XCTAssertFalse(pb.types?.contains(transient) == true)
    }

    func testSlowClipboardOwnerCannotStallPasting() {
        final class Slow: NSObject, NSPasteboardItemDataProvider {
            func pasteboard(_ pb: NSPasteboard?, item: NSPasteboardItem, provideDataForType type: NSPasteboard.PasteboardType) {
                Thread.sleep(forTimeInterval: 0.6)
                item.setData(Data("x".utf8), forType: type)
            }
        }
        let pb = NSPasteboard.withUniqueName()
        defer { pb.releaseGlobally() }
        let owner = Slow(), item = NSPasteboardItem()
        item.setDataProvider(owner, forTypes: [.rtf, .html, .pdf, .tiff, .png])
        pb.clearContents()
        pb.writeObjects([item])
        let start = Date()
        let saved = TextInjector().snapshotPasteboard(pb)
        XCTAssertLessThan(Date().timeIntervalSince(start), 2)
        XCTAssertNotNil(saved.first?.dataByType[.rtf])
    }

    // MARK: Update

    /// Runs the real updater script on plain folders. `open` and `ps` are the only replaced commands.
    private func update(newVersionStarts: Bool) throws -> String {
        let root = try folder(), fs = FileManager.default
        func app(_ name: String, _ text: String) throws -> URL {
            let app = root.appendingPathComponent(name)
            try fs.createDirectory(at: app.appendingPathComponent("Contents/MacOS"), withIntermediateDirectories: true)
            try Data(text.utf8).write(to: app.appendingPathComponent("Contents/version"))
            return app
        }
        let old = try app("Installed/QingYu.app", "old"), new = try app("Mount/QingYu.app", "new")
        let work = root.appendingPathComponent("work")
        try fs.createDirectory(at: work, withIntermediateDirectories: true)
        let running = newVersionStarts ? "echo \"1 $DST/Contents/MacOS/QingYuApp\"" : "true"
        let script = MacUpdater.updaterScript
            .replacingOccurrences(of: "/usr/bin/open -n \"$DST\"", with: "true")
            .replacingOccurrences(of: "/bin/ps -axo pid=,command=", with: running)
            .replacingOccurrences(of: "-ge 150", with: "-ge 2")
        XCTAssertNotEqual(script, MacUpdater.updaterScript)
        XCTAssertFalse(script.contains("/bin/ps"))
        let file = work.appendingPathComponent("apply-update.sh")
        try Data(script.utf8).write(to: file)
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/bin/bash")
        process.arguments = [file.path, "999999", root.appendingPathComponent("Mount").path, new.path, old.path, work.path, "0"]
        process.standardOutput = FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice
        try process.run()
        process.waitUntilExit()
        let left = try fs.contentsOfDirectory(atPath: root.appendingPathComponent("Installed").path)
        XCTAssertEqual(left, ["QingYu.app"], "no backup or partial copy may remain")
        return try String(contentsOf: old.appendingPathComponent("Contents/version"), encoding: .utf8)
    }

    func testUpdateRollsBackWhenTheNewVersionDoesNotStart() throws {
        XCTAssertEqual(try update(newVersionStarts: true), "new")
        XCTAssertEqual(try update(newVersionStarts: false), "old")
    }

    func testUpdateRejectsAnotherPublisher() throws {
        // Signed by Apple, but not by the developer of QingYu.
        XCTAssertFalse(MacUpdater.isSigned(URL(fileURLWithPath: "/System/Applications/TextEdit.app"), byTeam: "ABCDE12345"))
        XCTAssertFalse(MacUpdater.isSigned(try folder(), byTeam: "ABCDE12345"))
    }
}
