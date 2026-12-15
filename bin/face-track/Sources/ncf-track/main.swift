import AVFoundation
import ImageIO
import NCFTrackCore

var usage: String { """
usage: ncf-track --video PATH [--out params.jsonl] [options]
       ncf-track --image PATH
       ncf-track [live options]

Turns a face and voice into Live2D standard parameters (avatar sides,
mirrored): \(parameterOrder.joined(separator: ", ")).

Offline (--video): every frame is tracked, the neutral face is the median
of the calibration window, each channel is smoothed forward and backward
(no lag), and the file's audio adds to ParamMouthOpenY. Writes one JSON
object per frame: {"frame":n,"time":seconds,...}.

  --video PATH      track a video file
  --out PATH        write JSON lines to a different file (requires --video)
  --calib-start S   calibration window start, seconds (default 0)
  --calib-end S     calibration window end, seconds (default 1)
  --image PATH      run one still image through Vision, print its parameters
  --debug           print raw measurements per frame to stderr

Shared:
  --voice-only      mouth opening from the voice only
  --no-voice        mouth opening from the picture only
  --voice-gate DB   voice noise gate in dBFS (default -50)
  --no-mirror       the avatar copies the user instead of mirroring them

Live (camera + microphone, one JSON object per UDP datagram):

  --host H          destination host (default 127.0.0.1)
  --port N          destination port (default 39540)
  --rate HZ         positive send rate (default 60)
  --print           also print each datagram to stdout
  --camera N        camera index from --list-cameras (default 0)
  --list-cameras    list cameras and exit

While tracking live: press c to recalibrate (look at the camera, eyes open,
mouth closed, for 2 s), q to quit.
""" }

struct UsageError: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

// stat follows links and recognizes hard links and case aliases on the input volume.
private func sameFile(_ a: String, _ b: String) -> Bool {
    var first = stat(), second = stat()
    return a == b || (stat(a, &first) == 0 && stat(b, &second) == 0
                      && first.st_dev == second.st_dev && first.st_ino == second.st_ino)
}

struct Options {
    var host = "127.0.0.1", port: UInt16 = 39540, rate = 60.0
    let sendInterval: DispatchTimeInterval
    var print = false, camera = 0, listCameras = false
    var voiceOnly = false, noVoice = false, voiceGate = -50.0
    var mirror = true, debug = false
    var image: String?, video: String?, out: String?
    var calibStart = 0.0, calibEnd = 1.0

    init(_ args: [String]) throws {
        var it = args.makeIterator()
        var supplied = Set<String>()
        func value(_ flag: String) throws -> String {
            guard let v = it.next(), !v.isEmpty, !v.hasPrefix("--"), v != "-h" else {
                throw UsageError("\(flag) needs a value\n\n\(usage)")
            }
            return v
        }
        func number<T: LosslessStringConvertible>(_ flag: String) throws -> T {
            let v = try value(flag)
            guard let n = T(v) else { throw UsageError("bad value for \(flag): \(v)") }
            return n
        }
        func finiteNumber(_ flag: String) throws -> Double {
            let n: Double = try number(flag)
            guard n.isFinite else { throw UsageError("\(flag) needs a finite number") }
            return n
        }
        while let a = it.next() {
            if !supplied.insert(a).inserted, ["--video", "--image", "--out"].contains(a) {
                throw UsageError("specify \(a) only once")
            }
            switch a {
            case "--host": host = try value(a)
            case "--port": port = try number(a)
            case "--rate": rate = try finiteNumber(a)
            case "--print": print = true
            case "--camera": camera = try number(a)
            case "--list-cameras": listCameras = true
            case "--voice-only": voiceOnly = true
            case "--no-voice": noVoice = true
            case "--voice-gate": voiceGate = try finiteNumber(a)
            case "--no-mirror": mirror = false
            case "--image": image = try value(a)
            case "--video": video = try value(a)
            case "--out": out = try value(a)
            case "--calib-start": calibStart = try finiteNumber(a)
            case "--calib-end": calibEnd = try finiteNumber(a)
            case "--debug": debug = true
            case "-h", "--help": Swift.print(usage); exit(0)
            default: throw UsageError("unknown option \(a)\n\n\(usage)")
            }
        }
        if voiceOnly && noVoice { throw UsageError("--voice-only and --no-voice exclude each other") }
        guard calibStart <= calibEnd else {
            throw UsageError("--calib-start must be at or before --calib-end")
        }
        // Check the actual timer interval before requesting device access.
        guard rate > 0, let ns = Int(exactly: (1e9 / rate).rounded(.down)), ns > 0 else {
            throw UsageError("--rate must give a positive interval that fits in nanoseconds")
        }
        sendInterval = .nanoseconds(ns)
        if listCameras && supplied.count > 1 { throw UsageError("use --list-cameras alone") }
        if image != nil && video != nil { throw UsageError("--image and --video exclude each other") }
        if video == nil, let flag = ["--out", "--calib-start", "--calib-end"].first(where: supplied.contains) {
            throw UsageError("\(flag) requires --video")
        }
        if image != nil || video != nil {
            if let flag = ["--host", "--port", "--rate", "--print", "--camera"].first(where: supplied.contains) {
                throw UsageError("\(flag) is for live capture only")
            }
        } else if debug {
            throw UsageError("--debug requires --image or --video")
        }
        if let video, let out, sameFile(video, out) {
            throw UsageError("--out must be a different file from --video")
        }
    }
}

func debugLine(_ r: Reading) -> String {
    let m = FaceMetrics.measure(r.face), pose = r.pose
    let d = 180 / Double.pi
    return String(format: "conf %.2f ", r.confidence) + String(format: "pose yaw %.1f pitch %.1f roll %.1f | eye %.3f %.3f gaze %.3f %.3f brow %.3f %.3f mouth open %.3f corners %.3f width %.3f",
                  pose.yaw * d, pose.pitch * d, pose.roll * d, m.eyeLeft, m.eyeRight, m.gazeX, m.gazeY,
                  m.browLeft, m.browRight, m.mouthOpen, m.mouthCorners, m.mouthWidth)
}

// MARK: offline

func runImage(_ path: String, _ o: Options) {
    guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else { fail("ncf-track: cannot read image \(path)") }
    let found: Reading?
    do { found = try FaceReader().read(image) }
    catch { fail("ncf-track: Vision failed for \(path): \(error.localizedDescription)") }
    guard let r = found else { fail("ncf-track: no face found in \(path)") }
    if o.debug { note(debugLine(r)) }
    let (face, pose) = (r.face, r.pose)
    // A still has no calibration: measure against a typical face.
    print(encodeJSON(mapFace(FaceMetrics.measure(face), pose: pose, neutral: .typical, mirror: o.mirror)))
}

func blocking<T>(_ work: @escaping () async throws -> T) throws -> T {
    let done = DispatchSemaphore(value: 0)
    var result: Result<T, Error>!
    Task {
        do { result = .success(try await work()) } catch { result = .failure(error) }
        done.signal()
    }
    done.wait()
    return try result.get()
}

/// The file's first audio track as mono float samples, with the time of the first sample.
func readAudio(_ asset: AVURLAsset) -> (samples: [Float], rate: Double, start: Double)? {
    guard let track = (try? blocking { try await asset.loadTracks(withMediaType: .audio) })?.first,
          let reader = try? AVAssetReader(asset: asset) else { return nil }
    let rate = 48000.0
    let output = AVAssetReaderTrackOutput(track: track, outputSettings: [
        AVFormatIDKey: kAudioFormatLinearPCM, AVLinearPCMBitDepthKey: 32, AVLinearPCMIsFloatKey: true,
        AVLinearPCMIsNonInterleaved: false, AVLinearPCMIsBigEndianKey: false,
        AVNumberOfChannelsKey: 1, AVSampleRateKey: rate,
    ])
    reader.add(output)
    guard reader.startReading() else { return nil }
    var samples: [Float] = [], start: Double?
    while let sample = output.copyNextSampleBuffer() {
        if start == nil { start = CMSampleBufferGetPresentationTimeStamp(sample).seconds }
        guard let block = CMSampleBufferGetDataBuffer(sample) else { continue }
        let bytes = CMBlockBufferGetDataLength(block)
        var chunk = [Float](repeating: 0, count: bytes / MemoryLayout<Float>.size)
        chunk.withUnsafeMutableBytes { _ = CMBlockBufferCopyDataBytes(block, atOffset: 0, dataLength: $0.count, destination: $0.baseAddress!) }
        samples += chunk
    }
    return reader.status == .completed ? (samples, rate, start ?? 0) : nil
}

func runVideo(_ path: String, _ o: Options) {
    let asset = AVURLAsset(url: URL(fileURLWithPath: path))
    guard let track = (try? blocking { try await asset.loadTracks(withMediaType: .video) })?.first,
          let transform = try? blocking({ try await track.load(.preferredTransform) }),
          let reader = try? AVAssetReader(asset: asset) else { fail("ncf-track: cannot read a video track from \(path)") }
    let output = AVAssetReaderTrackOutput(track: track, outputSettings: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA])
    output.alwaysCopiesSampleData = false
    reader.add(output)
    guard reader.startReading() else { fail("ncf-track: cannot decode \(path): \(reader.error?.localizedDescription ?? "")") }

    let upright = orientation(of: transform)
    let faces = FaceReader()
    var frames: [TrackedFrame] = []
    while let sample = output.copyNextSampleBuffer() {
        guard let pixels = CMSampleBufferGetImageBuffer(sample) else { continue }
        let t = CMSampleBufferGetPresentationTimeStamp(sample).seconds
        let found: Reading?
        do { found = try faces.read(pixels, orientation: upright) }
        catch { fail("ncf-track: Vision failed for \(path) at frame \(frames.count): \(error.localizedDescription)") }
        if o.debug, let found { note(String(format: "%.3f ", t) + debugLine(found)) }
        frames.append(TrackedFrame(time: t, face: found?.face, pose: found?.pose ?? .zero, confidence: found?.confidence ?? 0))
        if frames.count % 300 == 0 { note("ncf-track: \(frames.count) frames") }
    }
    if reader.status != .completed { fail("ncf-track: video decode failed: \(reader.error?.localizedDescription ?? "")") }
    if frames.isEmpty { fail("ncf-track: no video frames in \(path)") }

    var voice: [Double]?
    if !o.noVoice {
        if let audio = readAudio(asset) {
            voice = voicePerFrame(samples: audio.samples, sampleRate: audio.rate, audioStart: audio.start,
                                  times: frames.map(\.time), mouth: VoiceMouth(gateDB: o.voiceGate))
        } else if o.voiceOnly {
            fail("ncf-track: --voice-only needs an audio track in \(path)")
        } else {
            note("ncf-track: no audio track; mouth from the picture only")
        }
    }

    var settings = OfflineOptions()
    settings.mirror = o.mirror
    settings.voiceOnly = o.voiceOnly
    settings.calibrationStart = o.calibStart
    settings.calibrationEnd = o.calibEnd
    let result = trackOffline(frames, voice: voice, options: settings)
    let report = result.report

    var text = ""
    for (n, frame) in frames.enumerated() {
        text += String(format: "{\"frame\":%d,\"time\":%.4f,\"tracked\":%@,", n, frame.time, result.tracked[n] ? "true" : "false")
            + encodeJSON(result.params[n]).dropFirst() + "\n"
    }
    if let out = o.out {
        do { try text.write(toFile: out, atomically: true, encoding: .utf8) } catch { fail("ncf-track: cannot write \(out): \(error.localizedDescription)") }
    } else {
        FileHandle.standardOutput.write(text.data(using: .utf8)!)
    }

    let agreement = zip(["yaw", "pitch", "roll"], report.poseAgreement).map { String(format: "%@ %.2f", $0, $1) }
    note("ncf-track: \(frames.count) frames, \(report.framesTracked) tracked, neutral from \(report.calibrationFrames)"
         + (voice == nil ? "" : ", voice from the audio track"))
    if report.framesTracked > 0 {
        note("ncf-track: pose vs landmark cues (should be positive): \(agreement.joined(separator: ", "))")
    }
}

// MARK: live

/// What the camera, microphone, keyboard and sender share.
final class LiveState {
    private let lock = NSLock()
    private var _face: [String: Double]?
    private var _voice = 0.0
    private var _recalibrate = false

    var face: [String: Double]? {
        get { lock.withLock { _face } }
        set { lock.withLock { _face = newValue } }
    }
    var voice: Double {
        get { lock.withLock { _voice } }
        set { lock.withLock { _voice = newValue } }
    }
    func requestRecalibrate() { lock.withLock { _recalibrate = true } }
    func takeRecalibrate() -> Bool { lock.withLock { defer { _recalibrate = false }; return _recalibrate } }
}

func runLive(_ o: Options) {
    let devices = cameras()
    guard !devices.isEmpty else { fail("ncf-track: no camera found") }
    guard devices.indices.contains(o.camera) else { fail("ncf-track: no camera \(o.camera); see --list-cameras") }
    guard requestAccess(.video) else { fail(deniedMessage("Camera"), code: 77) }
    let useMic = !o.noVoice
    if useMic && !requestAccess(.audio) {
        if o.voiceOnly { fail(deniedMessage("Microphone"), code: 77) }
        note(deniedMessage("Microphone") + "\nContinuing with the camera's mouth only.")
    }

    let sender: UDPSender
    do { sender = try UDPSender(host: o.host, port: o.port) } catch { fail("ncf-track: \(error.localizedDescription)") }

    let state = LiveState()
    let faces = FaceReader(), tracker = FaceTracker(mirror: o.mirror)
    var wasCalibrated = false, sawFace = false, visionFailed = false
    let camera: Camera
    do {
        camera = try Camera(device: devices[o.camera]) { pixels, t in
            if state.takeRecalibrate() {
                tracker.recalibrate()
                wasCalibrated = false
                note("ncf-track: recalibrating: look at the camera, eyes open, mouth closed")
            }
            let found: Reading?
            do {
                found = try faces.read(pixels)
                visionFailed = false
            } catch {
                if !visionFailed { note("ncf-track: Vision failed: \(error.localizedDescription). Holding the last pose.") }
                visionFailed = true
                return
            }
            guard let reading = found else {
                if sawFace { sawFace = false; note("ncf-track: face lost; holding the last pose") }
                return
            }
            if !sawFace { sawFace = true; note("ncf-track: face found") }
            state.face = tracker.update(reading.face, pose: reading.pose, at: t)
            if tracker.calibrated && !wasCalibrated { wasCalibrated = true; note("ncf-track: calibrated") }
        }
    } catch { fail("ncf-track: cannot open camera: \(error.localizedDescription)") }

    var mic: Microphone?
    if useMic && AVCaptureDevice.authorizationStatus(for: .audio) == .authorized {
        mic = Microphone(gateDB: o.voiceGate) { state.voice = $0 }
        do { try mic?.start() } catch {
            mic = nil
            if o.voiceOnly { fail("ncf-track: cannot start the microphone: \(error.localizedDescription)") }
            note("ncf-track: cannot start the microphone (\(error.localizedDescription)); camera mouth only")
        }
    }

    func quit() -> Never {
        Keys.restore()
        camera.stop()
        mic?.stop()
        exit(0)
    }
    Keys.listen { key in
        switch key {
        case "c", "C": state.requestRecalibrate()
        case "q", "Q": quit()
        default: break
        }
    }
    signal(SIGINT, SIG_IGN)
    let interrupt = DispatchSource.makeSignalSource(signal: SIGINT, queue: .main)
    interrupt.setEventHandler { quit() }
    interrupt.resume()

    let rest = mapFace(Neutral.typical.metrics, pose: .zero, neutral: .typical)
    let timer = DispatchSource.makeTimerSource(queue: DispatchQueue(label: "ncf-track.send"))
    timer.schedule(deadline: .now(), repeating: o.sendInterval, leeway: .milliseconds(1))
    timer.setEventHandler {
        var params = state.face ?? rest
        let visual = params["ParamMouthOpenY"] ?? 0
        let voice = mic == nil ? 0 : state.voice
        params["ParamMouthOpenY"] = o.voiceOnly ? voice : max(visual, voice)
        let json = encodeJSON(params)
        sender.send(json)
        if o.print { print(json); fflush(stdout) }
    }

    camera.start()
    timer.resume()
    let rate = String(format: "%g", o.rate)
    note("ncf-track: sending to \(o.host):\(o.port) at \(rate) Hz from \(devices[o.camera].localizedName)\(mic == nil ? "" : " + microphone")")
    note("ncf-track: calibrating for 2 s: look at the camera, eyes open, mouth closed. Keys: c recalibrate, q quit")
    withExtendedLifetime((camera, mic, timer, interrupt)) { dispatchMain() }
}

// MARK: main

let options: Options
do { options = try Options(Array(CommandLine.arguments.dropFirst())) }
catch { fail("ncf-track: \(error)", code: 64) }
if options.listCameras {
    for (i, d) in cameras().enumerated() { print("\(i)  \(d.localizedName)") }
} else if let path = options.image {
    runImage(path, options)
} else if let path = options.video {
    runVideo(path, options)
} else {
    runLive(options)
}
