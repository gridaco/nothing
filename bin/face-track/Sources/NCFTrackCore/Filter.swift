import Foundation

/// The one-euro filter (Casiez, Roussel, Vogel, CHI 2012): a low-pass whose
/// cutoff rises with speed, so slow motion is steady and fast motion lags little.
public struct OneEuro: Sendable {
    public var minCutoff: Double
    public var beta: Double
    public var derivativeCutoff: Double
    private var last: (t: Double, x: Double, dx: Double)?

    public init(minCutoff: Double, beta: Double, derivativeCutoff: Double = 1) {
        self.minCutoff = minCutoff; self.beta = beta; self.derivativeCutoff = derivativeCutoff
    }

    private static func alpha(_ cutoff: Double, _ dt: Double) -> Double {
        let tau = 1 / (2 * Double.pi * cutoff)
        return 1 / (1 + tau / dt)
    }

    public mutating func callAsFunction(_ x: Double, at t: Double) -> Double {
        guard let last else { self.last = (t, x, 0); return x }
        guard t > last.t else { return last.x }
        let dt = t - last.t
        let dx = last.dx + Self.alpha(derivativeCutoff, dt) * ((x - last.x) / dt - last.dx)
        let cutoff = minCutoff + beta * abs(dx)
        let y = last.x + Self.alpha(cutoff, dt) * (x - last.x)
        self.last = (t, y, dx)
        return y
    }

    public mutating func reset() { last = nil }
}

/// Per-channel smoothing. Eye openness gets a high cutoff so blinks stay snappy.
func filterFor(_ key: String) -> OneEuro {
    switch key {
    case let k where k.hasPrefix("ParamAngle") || k.hasPrefix("ParamBodyAngle"):
        return OneEuro(minCutoff: 1.0, beta: 0.02)       // degrees
    case "ParamEyeLOpen", "ParamEyeROpen":
        return OneEuro(minCutoff: 4.0, beta: 3.0, derivativeCutoff: 8)
    case "ParamEyeBallX", "ParamEyeBallY":
        return OneEuro(minCutoff: 1.5, beta: 0.5)
    case "ParamMouthOpenY":
        return OneEuro(minCutoff: 3.0, beta: 1.0)
    default:
        return OneEuro(minCutoff: 1.0, beta: 0.3)
    }
}

/// Faces in, smoothed parameters out. Calibrates on the first
/// `calibrationSeconds` of faces it sees, and again after `recalibrate()`.
public final class FaceTracker {
    public var mirror: Bool
    public let calibrationSeconds: Double
    public private(set) var neutral: Neutral
    public private(set) var calibrated = false
    private var samples: [(FaceMetrics, HeadPose)] = []
    private var calibrationStart: Double?
    private var filters: [String: OneEuro] = [:]

    public init(mirror: Bool = true, calibrationSeconds: Double = 2, neutral: Neutral = .typical) {
        self.mirror = mirror
        self.calibrationSeconds = calibrationSeconds
        self.neutral = neutral
    }

    public func recalibrate() {
        calibrated = false
        samples.removeAll()
        calibrationStart = nil
    }

    /// Feed one detected face at time `t` (seconds); returns smoothed parameters.
    public func update(_ face: FaceLandmarks, pose: HeadPose, at t: Double) -> [String: Double] {
        let metrics = FaceMetrics.measure(face)
        if !calibrated {
            if calibrationStart == nil { calibrationStart = t }
            samples.append((metrics, pose))
            if t - calibrationStart! >= calibrationSeconds, let n = Neutral.median(of: samples) {
                neutral = n
                calibrated = true
                samples.removeAll()
            }
        }
        var out = mapFace(metrics, pose: pose, neutral: neutral, mirror: mirror)
        for (key, value) in out {
            var f = filters[key] ?? filterFor(key)
            out[key] = f(value, at: t)
            filters[key] = f
        }
        return out
    }
}

/// Voice level to mouth opening: RMS in dBFS above a noise gate, with a fast
/// attack and slower release so the jaw opens on syllables and closes smoothly.
public struct VoiceMouth: Sendable {
    public var gateDB: Double
    public var rangeDB: Double
    public var attack: Double     // seconds to rise ~63%
    public var release: Double    // seconds to fall ~63%
    public private(set) var level = 0.0

    public init(gateDB: Double = -50, rangeDB: Double = 30, attack: Double = 0.03, release: Double = 0.12) {
        self.gateDB = gateDB; self.rangeDB = rangeDB; self.attack = attack; self.release = release
    }

    public static func rmsDB(_ samples: UnsafeBufferPointer<Float>) -> Double {
        guard !samples.isEmpty else { return -160 }
        var sum = 0.0
        for s in samples { sum += Double(s) * Double(s) }
        let rms = (sum / Double(samples.count)).squareRoot()
        return 20 * log10(max(rms, 1e-8))
    }

    /// Advance by `dt` seconds with the buffer's level; returns 0...1.
    public mutating func update(db: Double, dt: Double) -> Double {
        let target = clamp((db - gateDB) / rangeDB, 0, 1)
        let tau = target > level ? attack : release
        level += (target - level) * (1 - exp(-dt / tau))
        return level
    }
}
