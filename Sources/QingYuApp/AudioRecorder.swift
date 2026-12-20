import QingYuCore
import Foundation
import AVFoundation

enum MicrophonePermissionState {
    case authorized
    case notDetermined
    case denied

    var title: String {
        switch self {
        case .authorized: return uiText("已授权")
        case .notDetermined: return uiText("未申请")
        case .denied: return uiText("已拒绝")
        }
    }
}

enum RecorderError: LocalizedError {
    case permissionDenied
    case failedToStart

    var errorDescription: String? {
        switch self {
        case .permissionDenied:
            return uiText("尚未获得麦克风权限，请在「权限与快捷键」或系统设置中授权后再录音。")
        case .failedToStart:
            return uiText("无法启动麦克风录音，请检查当前默认输入设备。")
        }
    }
}

@MainActor
final class AudioRecorder: ObservableObject {
    @Published private(set) var isRecording = false
    @Published private(set) var elapsedSeconds: TimeInterval = 0
    @Published private(set) var levels: [CGFloat] = Array(repeating: 0.12, count: 24)

    private var recorder: AVAudioRecorder?
    private(set) var currentURL: URL?
    private var startedAt: Date?
    private var meterTimer: Timer?

    static func permissionState() -> MicrophonePermissionState {
        switch AVCaptureDevice.authorizationStatus(for: .audio) {
        case .authorized: return .authorized
        case .notDetermined: return .notDetermined
        case .denied, .restricted: return .denied
        @unknown default: return .denied
        }
    }

    static func requestPermission() async -> Bool {
        await withCheckedContinuation { continuation in
            AVCaptureDevice.requestAccess(for: .audio) { granted in
                continuation.resume(returning: granted)
            }
        }
    }

    func start() async throws {
        try Task.checkCancellation()
        if isRecording { return }

        let state = Self.permissionState()
        if state == .notDetermined {
            let granted = await Self.requestPermission()
            guard granted else { throw RecorderError.permissionDenied }
        } else if state == .denied {
            throw RecorderError.permissionDenied
        }

        try Task.checkCancellation()
        guard !isRecording else { return }
        let tempDir = FileManager.default.temporaryDirectory.appendingPathComponent("qingyu-audio", isDirectory: true)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let url = tempDir.appendingPathComponent("rec-\(UUID().uuidString).wav")

        let settings: [String: Any] = [
            AVFormatIDKey: Int(kAudioFormatLinearPCM),
            AVSampleRateKey: 16_000.0,
            AVNumberOfChannelsKey: 1,
            AVLinearPCMBitDepthKey: 16,
            AVLinearPCMIsFloatKey: false,
            AVLinearPCMIsBigEndianKey: false
        ]

        defer { if currentURL != url { try? FileManager.default.removeItem(at: url) } }
        let rec = try AVAudioRecorder(url: url, settings: settings)
        rec.isMeteringEnabled = true
        guard rec.prepareToRecord(), rec.record() else {
            throw RecorderError.failedToStart
        }

        self.recorder = rec
        self.currentURL = url
        self.startedAt = Date()
        self.elapsedSeconds = 0
        self.levels = Array(repeating: 0.14, count: 24)
        self.isRecording = true

        meterTimer?.invalidate()
        let timer = Timer(timeInterval: 1.0 / 24.0, repeats: true) { [weak self] _ in
            Task { @MainActor in
                self?.sampleMeter()
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        meterTimer = timer
    }

    func stop() -> (url: URL, durationMs: Int)? {
        guard isRecording else { return nil }
        meterTimer?.invalidate()
        meterTimer = nil

        let duration = Date().timeIntervalSince(startedAt ?? Date())
        recorder?.stop()
        recorder = nil
        isRecording = false
        elapsedSeconds = 0
        levels = Array(repeating: 0.12, count: 24)

        guard let url = currentURL else { return nil }
        currentURL = nil
        return (url, Int(duration * 1000))
    }

    func cancel() {
        if let result = stop() {
            try? FileManager.default.removeItem(at: result.url)
        }
    }

    private func sampleMeter() {
        guard let rec = recorder, rec.isRecording else { return }
        rec.updateMeters()
        let db = rec.averagePower(forChannel: 0) // -160 ... 0
        let clamped = max(-52.0, min(-2.0, Double(db)))
        let normalized = CGFloat((clamped + 52.0) / 50.0)
        let eased = max(0.10, pow(normalized, 0.78))

        levels.removeFirst()
        levels.append(eased)
        if let startedAt {
            elapsedSeconds = Date().timeIntervalSince(startedAt)
        }
    }
}
