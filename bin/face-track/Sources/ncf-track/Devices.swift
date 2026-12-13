import AVFoundation
import NCFTrackCore

func fail(_ message: String, code: Int32 = 1) -> Never {
    FileHandle.standardError.write((message + "\n").data(using: .utf8)!)
    exit(code)
}

func note(_ message: String) {
    FileHandle.standardError.write((message + "\n").data(using: .utf8)!)
}

/// Ask for camera or microphone access. A command-line tool is granted
/// access through the terminal app that runs it.
func requestAccess(_ media: AVMediaType) -> Bool {
    switch AVCaptureDevice.authorizationStatus(for: media) {
    case .authorized: return true
    case .notDetermined:
        let done = DispatchSemaphore(value: 0)
        var granted = false
        AVCaptureDevice.requestAccess(for: media) { granted = $0; done.signal() }
        done.wait()
        return granted
    default: return false
    }
}

func deniedMessage(_ what: String) -> String {
    let host = ProcessInfo.processInfo.environment["TERM_PROGRAM"] ?? "your terminal app"
    return """
    ncf-track: \(what) access is not allowed.
    Open System Settings > Privacy & Security > \(what), turn on \(host), then quit and reopen \(host) and run ncf-track again.
    """
}

func cameras() -> [AVCaptureDevice] {
    AVCaptureDevice.DiscoverySession(
        deviceTypes: [.builtInWideAngleCamera, .external, .continuityCamera],
        mediaType: .video, position: .unspecified
    ).devices
}

/// Delivers unmirrored BGRA camera frames on a private queue, dropping late ones.
final class Camera: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate {
    private let session = AVCaptureSession()
    private let queue = DispatchQueue(label: "ncf-track.camera")
    private let onFrame: (CVPixelBuffer, Double) -> Void

    init(device: AVCaptureDevice, onFrame: @escaping (CVPixelBuffer, Double) -> Void) throws {
        self.onFrame = onFrame
        super.init()
        session.beginConfiguration()
        session.sessionPreset = .high
        session.addInput(try AVCaptureDeviceInput(device: device))
        let output = AVCaptureVideoDataOutput()
        output.videoSettings = [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA]
        output.alwaysDiscardsLateVideoFrames = true
        output.setSampleBufferDelegate(self, queue: queue)
        session.addOutput(output)
        if let connection = output.connection(with: .video), connection.isVideoMirroringSupported {
            connection.automaticallyAdjustsVideoMirroring = false
            connection.isVideoMirrored = false
        }
        session.commitConfiguration()
    }

    func start() { session.startRunning() }
    func stop() { session.stopRunning() }

    func captureOutput(_ output: AVCaptureOutput, didOutput sample: CMSampleBuffer, from connection: AVCaptureConnection) {
        guard let pixels = CMSampleBufferGetImageBuffer(sample) else { return }
        onFrame(pixels, CMSampleBufferGetPresentationTimeStamp(sample).seconds)
    }
}

/// Microphone level → mouth opening, via an input tap on AVAudioEngine.
final class Microphone {
    private let engine = AVAudioEngine()
    private var mouth: VoiceMouth
    private let onLevel: (Double) -> Void

    init(gateDB: Double, onLevel: @escaping (Double) -> Void) {
        mouth = VoiceMouth(gateDB: gateDB)
        self.onLevel = onLevel
    }

    func start() throws {
        let input = engine.inputNode
        let format = input.outputFormat(forBus: 0)
        input.installTap(onBus: 0, bufferSize: 512, format: format) { [weak self] buffer, _ in
            guard let self, let channel = buffer.floatChannelData?[0] else { return }
            let samples = UnsafeBufferPointer(start: channel, count: Int(buffer.frameLength))
            let dt = Double(buffer.frameLength) / format.sampleRate
            self.onLevel(self.mouth.update(db: VoiceMouth.rmsDB(samples), dt: dt))
        }
        try engine.start()
    }

    func stop() { engine.stop() }
}

/// One JSON object per UDP datagram.
final class UDPSender {
    private let fd: Int32
    private var address = sockaddr_storage()
    private let length: socklen_t

    init(host: String, port: UInt16) throws {
        var hints = addrinfo(ai_flags: 0, ai_family: AF_UNSPEC, ai_socktype: SOCK_DGRAM,
                             ai_protocol: IPPROTO_UDP, ai_addrlen: 0, ai_canonname: nil, ai_addr: nil, ai_next: nil)
        var info: UnsafeMutablePointer<addrinfo>?
        guard getaddrinfo(host, String(port), &hints, &info) == 0, let first = info else {
            throw NSError(domain: "ncf-track", code: 1, userInfo: [NSLocalizedDescriptionKey: "cannot resolve \(host)"])
        }
        defer { freeaddrinfo(info) }
        fd = socket(first.pointee.ai_family, SOCK_DGRAM, IPPROTO_UDP)
        guard fd >= 0 else { throw NSError(domain: "ncf-track", code: 2, userInfo: [NSLocalizedDescriptionKey: "cannot open a UDP socket"]) }
        length = first.pointee.ai_addrlen
        withUnsafeMutableBytes(of: &address) { $0.copyMemory(from: UnsafeRawBufferPointer(start: first.pointee.ai_addr, count: Int(length))) }
    }

    func send(_ text: String) {
        var bytes = Array(text.utf8)
        withUnsafePointer(to: &address) { addr in
            addr.withMemoryRebound(to: sockaddr.self, capacity: 1) { sa in
                _ = sendto(fd, &bytes, bytes.count, 0, sa, length)
            }
        }
    }

    deinit { close(fd) }
}

/// Single-key commands from the terminal while tracking (c, q).
enum Keys {
    private static var saved = termios()
    private static var raw = false

    static func listen(_ onKey: @escaping (Character) -> Void) {
        guard isatty(STDIN_FILENO) == 1 else { return }
        tcgetattr(STDIN_FILENO, &saved)
        var t = saved
        t.c_lflag &= ~tcflag_t(ICANON | ECHO)
        tcsetattr(STDIN_FILENO, TCSANOW, &t)
        raw = true
        Thread.detachNewThread {
            var byte: UInt8 = 0
            while read(STDIN_FILENO, &byte, 1) == 1 { onKey(Character(UnicodeScalar(byte))) }
        }
    }

    static func restore() {
        if raw { tcsetattr(STDIN_FILENO, TCSANOW, &saved); raw = false }
    }
}
