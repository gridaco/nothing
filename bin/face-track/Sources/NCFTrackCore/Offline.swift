import Foundation

/// One decoded video frame: its time and the face found in it, if any.
public struct TrackedFrame: Sendable {
    public var time: Double
    public var face: FaceLandmarks?
    public var pose: HeadPose
    /// The detector's confidence in the landmarks, 0...1.
    public var confidence: Double
    public init(time: Double, face: FaceLandmarks?, pose: HeadPose = .zero, confidence: Double = 1) {
        self.time = time; self.face = face; self.pose = pose; self.confidence = confidence
    }
}

public struct OfflineOptions: Sendable {
    public var mirror = true
    /// Seconds whose faces define the neutral face (median).
    public var calibrationStart = 0.0
    public var calibrationEnd = 1.0
    public var voiceOnly = false
    /// Below this landmark confidence a frame is not trusted.
    public var minConfidence = 0.7
    /// A head angle this far (degrees) from its 5-frame median is a glitch
    /// (a hand or hair over the face), not motion.
    public var spikeDegrees = 12.0
    /// Seconds to ease from held values back onto the tracked ones.
    public var easeIn = 0.25
    public init() {}
}

/// What happened along the way, for the user to read.
public struct OfflineReport: Sendable {
    public var framesTracked = 0
    public var calibrationFrames = 0
    /// Correlation between the detector's angle and the 2D landmark cue for
    /// yaw, pitch, roll. Clearly negative means a sign convention is wrong.
    public var poseAgreement: [Double] = []
}

public struct OfflineResult: Sendable {
    public var params: [[String: Double]]
    /// False where the face was missing or untrusted and values are held.
    public var tracked: [Bool]
    public var report: OfflineReport
}

/// Track a whole sequence: drop untrusted frames, calibrate on a time
/// window, map every frame, hold the last good values over gaps and ease
/// back in, smooth each channel forward and backward (no lag), and fold in
/// the voice's mouth opening.
public func trackOffline(_ frames: [TrackedFrame], voice: [Double]? = nil,
                         options: OfflineOptions = OfflineOptions()) -> OfflineResult {
    var report = OfflineReport()
    let poses = frames.map(\.pose)
    var metrics = frames.map { f in f.face.flatMap { f.confidence >= options.minConfidence ? FaceMetrics.measure($0) : nil } }

    // Glitches: a head angle that leaves its neighbours for a frame or two.
    let deg = 180 / Double.pi
    for angle in [\HeadPose.yaw, \HeadPose.pitch, \HeadPose.roll] {
        let values = frames.indices.map { metrics[$0] == nil ? nil : poses[$0][keyPath: angle] * deg }
        for i in frames.indices {
            guard let v = values[i] else { continue }
            let near = values[max(0, i - 2)...min(values.count - 1, i + 2)].compactMap { $0 }.sorted()
            if abs(v - near[near.count / 2]) > options.spikeDegrees { metrics[i] = nil }
        }
    }
    let seen = frames.indices.filter { metrics[$0] != nil }
    report.framesTracked = seen.count

    // The landmark cues should rise and fall with the detector's angles.
    let cues: [((HeadPose) -> Double, (FaceMetrics) -> Double)] = [
        ({ $0.yaw }, { $0.noseX }), ({ $0.pitch }, { $0.noseHeight }), ({ $0.roll }, { $0.eyeLineAngle }),
    ]
    report.poseAgreement = cues.map { angle, cue in
        correlation(seen.map { angle(poses[$0]) }, seen.map { cue(metrics[$0]!) })
    }

    var window = seen.filter { (options.calibrationStart...options.calibrationEnd).contains(frames[$0].time) }
    if window.isEmpty { window = Array(seen.prefix(30)) }
    report.calibrationFrames = window.count
    var neutral = Neutral.median(of: window.map { (metrics[$0]!, poses[$0]) }) ?? .typical
    // People talk through the calibration window, so the resting mouth
    // comes from the whole take: the frames with the least lip gap.
    if !seen.isEmpty {
        let closed = seen.sorted { metrics[$0]!.mouthOpen < metrics[$1]!.mouthOpen }.prefix(max(1, seen.count / 7))
        if let rest = Neutral.median(of: closed.map { (metrics[$0]!, poses[$0]) }) {
            neutral.metrics.mouthOpen = rest.metrics.mouthOpen
            neutral.metrics.mouthCorners = rest.metrics.mouthCorners
            neutral.metrics.mouthWidth = rest.metrics.mouthWidth
        }
    }

    let raw: [[String: Double]?] = frames.indices.map { i in
        metrics[i].map { mapFace($0, pose: poses[i], neutral: neutral, mirror: options.mirror) }
    }
    let rest = mapFace(Neutral.typical.metrics, pose: .zero, neutral: .typical)
    let times = frames.map(\.time)
    var out = Array(repeating: [String: Double](), count: frames.count)
    for key in parameterOrder {
        let held = holdGaps(raw.map { $0?[key] }, times: times, easeIn: options.easeIn, rest: rest[key] ?? 0)
        let smooth = smoothZeroPhase(held, times: times, filter: filterFor(key))
        for i in frames.indices { out[i][key] = smooth[i] }
    }
    if let voice {
        for i in out.indices {
            let v = i < voice.count ? voice[i] : 0
            let visual = out[i]["ParamMouthOpenY"] ?? 0
            out[i]["ParamMouthOpenY"] = options.voiceOnly ? v : max(visual, v)
        }
    }
    return OfflineResult(params: out, tracked: metrics.map { $0 != nil }, report: report)
}

/// Fill missing values by holding the last good one (the first good one
/// before any), then ease from the held value onto the tracked ones over
/// `easeIn` seconds after each gap.
public func holdGaps(_ values: [Double?], times: [Double], easeIn: Double, rest: Double) -> [Double] {
    guard let first = values.firstIndex(where: { $0 != nil }) else { return values.map { _ in rest } }
    var out: [Double] = []
    var gapEnd: (time: Double, value: Double)?
    for (v, t) in zip(values, times) {
        guard let v else {
            // A second loss can interrupt recovery from the previous one.
            let held = out.last ?? values[first]!
            gapEnd = (t, held)
            out.append(held)
            continue
        }
        if let g = gapEnd, easeIn > 0, t - g.time < easeIn {
            let f = (t - g.time) / easeIn, k = f * f * (3 - 2 * f)
            out.append(g.value + (v - g.value) * k)
        } else {
            gapEnd = nil
            out.append(v)
        }
    }
    return out
}

/// The filter run forward, then backward over its own output: the two
/// lags cancel, so features land on the frame where they happen.
public func smoothZeroPhase(_ values: [Double], times: [Double], filter: OneEuro) -> [Double] {
    var forward = filter, backward = filter
    let once = zip(values, times).map { forward($0, at: $1) }
    return zip(once.reversed(), times.reversed()).map { backward($0, at: -$1) }.reversed()
}

/// Pearson correlation; 0 when either side does not vary.
public func correlation(_ a: [Double], _ b: [Double]) -> Double {
    let n = Double(min(a.count, b.count))
    guard n > 2 else { return 0 }
    let ma = a.reduce(0, +) / n, mb = b.reduce(0, +) / n
    var sab = 0.0, saa = 0.0, sbb = 0.0
    for (x, y) in zip(a, b) { sab += (x - ma) * (y - mb); saa += (x - ma) * (x - ma); sbb += (y - mb) * (y - mb) }
    guard saa > 1e-12, sbb > 1e-12 else { return 0 }
    return sab / (saa * sbb).squareRoot()
}

/// Voice level per video frame: RMS over each frame's span of mono audio
/// (frame i spans times[i] ..< times[i+1]), through `mouth`'s gate and envelope.
public func voicePerFrame(samples: [Float], sampleRate: Double, audioStart: Double,
                          times: [Double], mouth: VoiceMouth = VoiceMouth()) -> [Double] {
    guard !times.isEmpty else { return [] }
    var mouth = mouth
    let spans = zip(times, times.dropFirst()).map { $1 - $0 }.sorted()
    let typical = spans.isEmpty ? 1.0 / 30 : spans[spans.count / 2]
    return times.indices.map { i in
        let start = times[i], end = i + 1 < times.count ? times[i + 1] : start + typical
        let lo = max(0, min(samples.count, Int(((start - audioStart) * sampleRate).rounded())))
        let hi = max(lo, min(samples.count, Int(((end - audioStart) * sampleRate).rounded())))
        let db = samples[lo..<hi].withUnsafeBufferPointer { VoiceMouth.rmsDB($0) }
        return mouth.update(db: db, dt: end - start)
    }
}
