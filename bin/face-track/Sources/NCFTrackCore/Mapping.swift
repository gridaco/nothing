import Foundation

/// The user's resting face: an open, relaxed eye, a closed mouth, and the
/// head pose they hold toward the camera. Metrics are frontal (see `frontal`). Defaults are rough population
/// values so a still image maps sensibly without calibration.
public struct Neutral: Sendable, Equatable {
    public var metrics: FaceMetrics
    public var pose: HeadPose
    public init(metrics: FaceMetrics, pose: HeadPose) { self.metrics = metrics; self.pose = pose }

    public static let typical = Neutral(
        metrics: FaceMetrics(eyeLeft: 0.32, eyeRight: 0.32, gazeX: 0, gazeY: 0,
                             browLeft: 0.32, browRight: 0.32, mouthOpen: 0.02,
                             mouthCorners: 0.04, mouthWidth: 0.85),
        pose: .zero)

    /// The median of each frontal measurement over a run of samples.
    public static func median(of raw: [(FaceMetrics, HeadPose)]) -> Neutral? {
        guard !raw.isEmpty else { return nil }
        let samples = raw.map { (frontal($0.0, $0.1), $0.1) }
        func med(_ f: ((FaceMetrics, HeadPose)) -> Double) -> Double {
            let v = samples.map(f).sorted()
            return v.count % 2 == 1 ? v[v.count / 2] : (v[v.count / 2 - 1] + v[v.count / 2]) / 2
        }
        return Neutral(
            metrics: FaceMetrics(eyeLeft: med { $0.0.eyeLeft }, eyeRight: med { $0.0.eyeRight },
                                 gazeX: med { $0.0.gazeX }, gazeY: med { $0.0.gazeY },
                                 browLeft: med { $0.0.browLeft }, browRight: med { $0.0.browRight },
                                 mouthOpen: med { $0.0.mouthOpen }, mouthCorners: med { $0.0.mouthCorners },
                                 mouthWidth: med { $0.0.mouthWidth }),
            pose: HeadPose(yaw: med { $0.1.yaw }, pitch: med { $0.1.pitch }, roll: med { $0.1.roll }))
    }
}

/// How far a measurement moves from neutral to reach a full parameter.
/// Guesses from the geometry of a typical face; tune by eye.
public enum Gain {
    /// An eye counts as shut at this fraction of its neutral lid gap.
    public static let eyeClosedFraction = 0.4
    public static let gazeX = 0.22, gazeY = 0.15
    public static let brow = 0.08
    public static let mouthOpen = 0.45
    public static let mouthCorners = 0.06, mouthWidth = 0.15
    /// How far the mouth corners sit behind the lip centre, in mouth widths
    /// (fit to Vision landmarks over a talking-head take: corners vs pitch).
    public static let cornerDepth = 0.45
    /// Corner lift per unit of lip gap from the jaw alone (same fit).
    public static let jawCoupling = 0.17
}

func clamp(_ v: Double, _ lo: Double, _ hi: Double) -> Double { min(max(v, lo), hi) }

/// Undo foreshortening: turning the head shrinks horizontal lengths by
/// cos(yaw), nodding shrinks vertical ones by cos(pitch). Ratios of a
/// vertical to a horizontal length are scaled back to a frontal view.
/// The mouth corners sit behind the lip centre, so nodding also moves
/// them against it: looking up reads as a frown, looking down as a smile.
public func frontal(_ m: FaceMetrics, _ pose: HeadPose) -> FaceMetrics {
    let pitch = clamp(pose.pitch, -1.2, 1.2)
    let f = cos(clamp(pose.yaw, -1.2, 1.2)) / cos(pitch)
    var m = m
    m.eyeLeft *= f; m.eyeRight *= f; m.gazeY *= f
    m.browLeft *= f; m.browRight *= f
    m.mouthOpen *= f
    m.mouthCorners = m.mouthCorners * f + Gain.cornerDepth * sin(pitch)
    return m
}

/// Map one face to Live2D standard parameters. Output sides are the avatar's
/// own. With `mirror` the avatar behaves like the user's mirror image: the
/// user's right eye (image left) drives the avatar's left eye, and screen
/// directions follow the mirrored picture (ParamAngleX > 0 = face toward
/// screen right, ParamAngleZ > 0 = counter-clockwise on screen).
public func mapFace(_ m: FaceMetrics, pose: HeadPose, neutral n: Neutral, mirror: Bool = true) -> [String: Double] {
    let m = frontal(m, pose)
    let deg = 180 / Double.pi
    // Screen-direction channels flip sign in the mirror.
    let s: Double = mirror ? -1 : 1
    let yaw = s * (pose.yaw - n.pose.yaw) * deg
    let pitch = (pose.pitch - n.pose.pitch) * deg
    let roll = s * (pose.roll - n.pose.roll) * deg

    func eyeOpen(_ r: Double, _ r0: Double) -> Double {
        let closed = r0 * Gain.eyeClosedFraction
        return clamp((r - closed) / max(r0 - closed, 1e-9), 0, 1)
    }
    var openImageLeft = eyeOpen(m.eyeLeft, n.metrics.eyeLeft)
    var openImageRight = eyeOpen(m.eyeRight, n.metrics.eyeRight)
    // With the head turned, the far eye foreshortens more than the near
    // one and reads as a squint; link the eyes as the turn grows.
    let link = clamp((abs(pose.yaw) * deg - 10) / 20, 0, 1)
    let mean = (openImageLeft + openImageRight) / 2
    openImageLeft += (mean - openImageLeft) * link
    openImageRight += (mean - openImageRight) * link
    let browImageLeft = clamp((m.browLeft - n.metrics.browLeft) / Gain.brow, -1, 1)
    let browImageRight = clamp((m.browRight - n.metrics.browRight) / Gain.brow, -1, 1)

    // Corners are measured against the middle of the lip gap, which drops
    // as the jaw opens; take that out so talking does not read as smiling.
    func lift(_ x: FaceMetrics) -> Double { x.mouthCorners - Gain.jawCoupling * x.mouthOpen }
    let corners = (lift(m) - lift(n.metrics)) / Gain.mouthCorners
    let widen = (m.mouthWidth / max(n.metrics.mouthWidth, 1e-9) - 1) / Gain.mouthWidth
    let form = clamp((corners + widen) / 2, -1, 1)
    // A smile narrows the eyes from below; drive the eye-smile shape from it.
    let eyeSmile = clamp((form - 0.2) / 0.8, 0, 1)

    // Image left is the user's right: the avatar's left in a mirror, its right otherwise.
    let (openL, openR) = mirror ? (openImageLeft, openImageRight) : (openImageRight, openImageLeft)
    let (browL, browR) = mirror ? (browImageLeft, browImageRight) : (browImageRight, browImageLeft)

    return [
        "ParamAngleX": clamp(yaw, -30, 30),
        "ParamAngleY": clamp(pitch, -30, 30),
        "ParamAngleZ": clamp(roll, -30, 30),
        "ParamBodyAngleX": clamp(yaw / 3, -10, 10),
        "ParamBodyAngleY": clamp(pitch / 3, -10, 10),
        "ParamBodyAngleZ": clamp(roll / 3, -10, 10),
        "ParamEyeLOpen": openL,
        "ParamEyeROpen": openR,
        "ParamEyeLSmile": eyeSmile,
        "ParamEyeRSmile": eyeSmile,
        "ParamEyeBallX": clamp(s * (m.gazeX - n.metrics.gazeX) / Gain.gazeX, -1, 1),
        "ParamEyeBallY": clamp((m.gazeY - n.metrics.gazeY) / Gain.gazeY, -1, 1),
        "ParamBrowLY": browL,
        "ParamBrowRY": browR,
        "ParamMouthOpenY": clamp((m.mouthOpen - n.metrics.mouthOpen) / Gain.mouthOpen, 0, 1),
        "ParamMouthForm": form,
    ]
}

/// Parameters in a fixed order, so every datagram and printed line reads the same.
public let parameterOrder = [
    "ParamAngleX", "ParamAngleY", "ParamAngleZ",
    "ParamBodyAngleX", "ParamBodyAngleY", "ParamBodyAngleZ",
    "ParamEyeLOpen", "ParamEyeROpen", "ParamEyeLSmile", "ParamEyeRSmile",
    "ParamEyeBallX", "ParamEyeBallY", "ParamBrowLY", "ParamBrowRY",
    "ParamMouthOpenY", "ParamMouthForm",
]

/// One JSON object, keys in `parameterOrder`, three decimals.
public func encodeJSON(_ params: [String: Double]) -> String {
    let fields = parameterOrder.compactMap { key in
        params[key].map { "\"\(key)\":\(String(format: "%.3f", $0 == 0 ? 0 : $0))" }
    }
    return "{" + fields.joined(separator: ",") + "}"
}
