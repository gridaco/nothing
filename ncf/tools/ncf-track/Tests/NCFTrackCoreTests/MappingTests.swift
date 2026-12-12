import Foundation
import Testing
@testable import NCFTrackCore

/// A synthetic face in head units: eyes at x = ±1, mouth 1.2 below.
struct Synthetic {
    var eyeOpen = 0.3           // lid gap / eye width
    var leftEyeOpen: Double?    // image-left override
    var browHeight = 0.35
    var gaze = Point(0, 0)      // pupil offset, eye widths
    var mouthGap = 0.0          // inner gap / mouth width
    var cornerLift = 0.0        // corner height above lip centre, mouth widths
    var mouthWidth = 0.85

    func landmarks(scale: Double = 100, angle: Double = 0, offset: Point = Point(300, 400), yDown: Bool = false) -> FaceLandmarks {
        func ellipse(_ c: Point, _ w: Double, _ h: Double, _ n: Int = 8) -> [Point] {
            (0..<n).map { i in
                let t = Double(i) / Double(n) * 2 * .pi
                return Point(c.x + w / 2 * cos(t), c.y + h / 2 * sin(t))
            }
        }
        let eyeW = 0.6
        let le = ellipse(Point(-1, 0), eyeW, eyeW * (leftEyeOpen ?? eyeOpen))
        let re = ellipse(Point(1, 0), eyeW, eyeW * eyeOpen)
        let brow = { (x: Double) in (0..<5).map { Point(x - 0.3 + Double($0) * 0.15, browHeight) } }
        // The jaw drops the lower lip: the gap's middle falls by half the
        // gap, the corners by a little less (`Gain.jawCoupling`).
        let w = mouthWidth, drop = w * mouthGap / 2, mouthY = -1.2 - drop
        let inner = ellipse(Point(0, mouthY), w * 0.7, max(w * mouthGap, 1e-4), 6)
        var outer = ellipse(Point(0, mouthY), w, w * 0.25 + w * mouthGap, 12)
        let lift = (cornerLift + Gain.jawCoupling * mouthGap) * w
        outer[0].y += lift; outer[6].y += lift
        func place(_ p: Point) -> Point {
            let r = Point(p.x * cos(angle) - p.y * sin(angle), p.x * sin(angle) + p.y * cos(angle))
            let q = Point(offset.x + r.x * scale, offset.y + r.y * scale)
            return yDown ? Point(q.x, 1000 - q.y) : q
        }
        return FaceLandmarks(
            leftEye: le.map(place), rightEye: re.map(place),
            leftBrow: brow(-1).map(place), rightBrow: brow(1).map(place),
            leftPupil: place(Point(-1 + gaze.x * eyeW, gaze.y * eyeW)),
            rightPupil: place(Point(1 + gaze.x * eyeW, gaze.y * eyeW)),
            outerLips: outer.map(place), innerLips: inner.map(place))
    }
}

let neutralFace = Neutral(metrics: FaceMetrics.measure(Synthetic().landmarks()), pose: .zero)

func params(_ s: Synthetic, pose: HeadPose = .zero, mirror: Bool = true) -> [String: Double] {
    mapFace(FaceMetrics.measure(s.landmarks()), pose: pose, neutral: neutralFace, mirror: mirror)
}

@Test func metricsIgnoreScaleRotationAndAxis() {
    let s = Synthetic(eyeOpen: 0.25, browHeight: 0.4, gaze: Point(0.1, 0.05), mouthGap: 0.2, cornerLift: 0.05)
    let base = FaceMetrics.measure(s.landmarks())
    for m in [FaceMetrics.measure(s.landmarks(scale: 37, angle: 0.4, offset: Point(50, 900))),
              FaceMetrics.measure(s.landmarks(angle: -0.3, yDown: true))] {
        #expect(abs(m.eyeLeft - base.eyeLeft) < 1e-6)
        #expect(abs(m.browRight - base.browRight) < 1e-6)
        #expect(abs(m.gazeX - base.gazeX) < 1e-6 && abs(m.gazeY - base.gazeY) < 1e-6)
        #expect(abs(m.mouthOpen - base.mouthOpen) < 1e-6)
        #expect(abs(m.mouthCorners - base.mouthCorners) < 1e-6)
    }
    #expect(abs(base.eyeLeft - 0.25) < 0.01)
}

@Test func neutralFaceMapsToRest() {
    let p = params(Synthetic())
    for key in ["ParamAngleX", "ParamAngleY", "ParamAngleZ", "ParamEyeBallX", "ParamEyeBallY",
                "ParamBrowLY", "ParamBrowRY", "ParamMouthOpenY", "ParamMouthForm"] {
        #expect(abs(p[key]!) < 1e-6, "\(key) = \(p[key]!)")
    }
    #expect(p["ParamEyeLOpen"] == 1 && p["ParamEyeROpen"] == 1)
}

@Test func eyesCloseAndSidesMirror() {
    // Image-left is the user's right eye: the mirrored avatar's left eye.
    let wink = Synthetic(leftEyeOpen: 0.05)
    #expect(params(wink)["ParamEyeLOpen"]! < 0.01)
    #expect(params(wink)["ParamEyeROpen"]! == 1)
    #expect(params(wink, mirror: false)["ParamEyeROpen"]! < 0.01)
    let half = params(Synthetic(eyeOpen: 0.3 * 0.7))["ParamEyeLOpen"]!
    #expect(half > 0.3 && half < 0.7)
}

@Test func headAnglesFollowTheMirror() {
    let turned = HeadPose(yaw: 20 * .pi / 180, pitch: 10 * .pi / 180, roll: 15 * .pi / 180)
    let m = params(Synthetic(), pose: turned)
    // Face toward image right shows as toward screen left in a mirror.
    #expect(abs(m["ParamAngleX"]! + 20) < 1e-9)
    #expect(abs(m["ParamAngleY"]! - 10) < 1e-9)
    #expect(abs(m["ParamAngleZ"]! + 15) < 1e-9)
    let copy = params(Synthetic(), pose: turned, mirror: false)
    #expect(abs(copy["ParamAngleX"]! - 20) < 1e-9)
    #expect(abs(copy["ParamAngleZ"]! - 15) < 1e-9)
    #expect(params(Synthetic(), pose: HeadPose(yaw: 1, pitch: 0, roll: 0))["ParamAngleX"] == -30)
}

@Test func gazeBrowsAndMouth() {
    let look = params(Synthetic(gaze: Point(0.15, 0)))
    #expect(look["ParamEyeBallX"]! < -0.5)                      // image right = screen left in a mirror
    #expect(params(Synthetic(browHeight: 0.55))["ParamBrowLY"]! > 0.9)
    #expect(params(Synthetic(browHeight: 0.25))["ParamBrowRY"]! < -0.5)
    let open = params(Synthetic(mouthGap: 0.3))
    #expect(open["ParamMouthOpenY"]! > 0.5)
    #expect(abs(open["ParamMouthForm"]!) < 0.2)                 // talking is not smiling
    #expect(params(Synthetic(cornerLift: 0.06))["ParamMouthForm"]! > 0.4)
    #expect(params(Synthetic(cornerLift: -0.06))["ParamMouthForm"]! < -0.4)
    #expect(params(Synthetic(cornerLift: 0.1, mouthWidth: 1.0))["ParamEyeLSmile"]! > 0.5)
}

@Test func lookingUpIsNotAFrown() {
    // Corners sit behind the lip centre: a nod moves them by depth × sin(pitch).
    let pitch = 0.3
    let s = Synthetic(cornerLift: -Gain.cornerDepth * sin(pitch))
    let m = mapFace(FaceMetrics.measure(s.landmarks()), pose: HeadPose(yaw: 0, pitch: pitch, roll: 0), neutral: neutralFace)
    #expect(abs(m["ParamMouthForm"]!) < 0.15)
}

@Test func sidesAreSortedByImagePosition() {
    var face = Synthetic(leftEyeOpen: 0.1).landmarks()
    swap(&face.leftEye, &face.rightEye)
    swap(&face.leftBrow, &face.rightBrow)
    let sorted = face.sortedBySide()
    #expect(centroid(sorted.leftEye).x < centroid(sorted.rightEye).x)
    #expect(FaceMetrics.measure(face).eyeLeft < 0.15)
}

@Test func jsonKeepsTheParameterOrder() {
    let json = encodeJSON(["ParamMouthForm": 0.5, "ParamAngleX": -1.23456, "Unknown": 1])
    #expect(json == #"{"ParamAngleX":-1.235,"ParamMouthForm":0.500}"#)
}
