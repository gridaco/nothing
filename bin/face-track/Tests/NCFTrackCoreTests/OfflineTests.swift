import Foundation
import Testing
@testable import NCFTrackCore

let fps = 30.0
let frameTimes = (0..<90).map { Double($0) / fps }

@Test func zeroPhaseSmoothingDoesNotLag() {
    let step = frameTimes.map { $0 < 1.5 ? 0.0 : 1.0 }
    let filter = OneEuro(minCutoff: 1, beta: 0)
    var forward = filter
    let causal = zip(step, frameTimes).map { forward($0, at: $1) }
    let smooth = smoothZeroPhase(step, times: frameTimes, filter: filter)
    func crossing(_ v: [Double]) -> Double { frameTimes[v.firstIndex { $0 >= 0.5 }!] }
    #expect(crossing(causal) >= 1.5 + 3 / fps)
    #expect(abs(crossing(smooth) - 1.5) < 1.5 / fps)
}

@Test func gapsHoldThenEaseBackIn() {
    var values: [Double?] = frameTimes.map { _ in 1.0 }
    for i in 30..<45 { values[i] = nil }
    for i in 45..<90 { values[i] = 3 }
    let out = holdGaps(values, times: frameTimes, easeIn: 0.25, rest: 0)
    #expect(out[29] == 1 && out[44] == 1)          // held
    #expect(out[45] > 1 && out[45] < 1.2)          // ease starts near the held value
    #expect(out[47] > 1 && out[47] < 3)            // eases in
    #expect(out[60] == 3)
    #expect(holdGaps([nil, nil, 2], times: [0, 1, 2], easeIn: 0, rest: 0) == [2, 2, 2])
    #expect(holdGaps([nil, nil], times: [0, 1], easeIn: 0, rest: 7) == [7, 7])
}

@Test func anotherGapHoldsThePartiallyRecoveredPose() {
    let out = holdGaps([0, nil, 1, nil, 1], times: [0, 0.1, 0.3, 0.31, 0.41], easeIn: 0.25, rest: 0)
    #expect(abs(out[2] - 0.896) < 1e-9)
    #expect(out[3] == out[2])
    #expect(out[4] > out[3] && out[4] < 1)
}

@Test func voiceGateAndEnvelope() {
    let rate = 48000.0
    let samples: [Float] = (0..<Int(rate * 3)).map { i in
        let t = Double(i) / rate
        return t >= 1 && t < 2 ? Float(0.3 * sin(2 * .pi * 220 * t)) : Float(0.0005 * sin(Double(i)))
    }
    let v = voicePerFrame(samples: samples, sampleRate: rate, audioStart: 0, times: frameTimes)
    #expect(v[20] == 0)                            // noise under the gate
    #expect(v[45] > 0.9)                           // loud speech
    #expect(v[75] < 0.05)                          // released after it stops
    #expect(voicePerFrame(samples: [], sampleRate: rate, audioStart: 0, times: frameTimes).allSatisfy { $0 == 0 })
}

@Test func offlineTrackCalibratesHoldsAndKeepsBlinks() {
    var frames = frameTimes.map { t in
        TrackedFrame(time: t, face: Synthetic(eyeOpen: 0.32).landmarks(), pose: .zero, confidence: 0.9)
    }
    // A three-frame blink, a lost face, a low-confidence frame, a glitch.
    for i in 40..<43 { frames[i].face = Synthetic(eyeOpen: 0.02).landmarks() }
    for i in 60..<64 { frames[i].face = nil }
    frames[70].confidence = 0.2
    frames[80].pose = HeadPose(yaw: 0.8, pitch: 0, roll: 0)
    let result = trackOffline(frames)
    #expect(result.params.count == frames.count)
    #expect(result.tracked.filter { !$0 }.count == 6)
    #expect(!result.tracked[61] && !result.tracked[70] && !result.tracked[80])
    #expect(result.params[41]["ParamEyeLOpen"]! < 0.3)    // the blink survives smoothing
    #expect(result.params[20]["ParamEyeLOpen"]! > 0.95)   // calibrated to this face
    #expect(abs(result.params[80]["ParamAngleX"]!) < 1)   // the glitch is held over

    let voiced = trackOffline(frames, voice: frameTimes.map { _ in 0.7 })
    #expect(voiced.params[10]["ParamMouthOpenY"]! == 0.7)
}
