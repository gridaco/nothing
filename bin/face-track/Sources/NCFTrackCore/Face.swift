import Foundation

public struct Point: Equatable, Sendable {
    public var x: Double
    public var y: Double
    public init(_ x: Double, _ y: Double) { self.x = x; self.y = y }

    static func + (a: Point, b: Point) -> Point { Point(a.x + b.x, a.y + b.y) }
    static func - (a: Point, b: Point) -> Point { Point(a.x - b.x, a.y - b.y) }
    static func * (a: Point, s: Double) -> Point { Point(a.x * s, a.y * s) }
    var length: Double { (x * x + y * y).squareRoot() }
}

func centroid(_ points: [Point]) -> Point {
    guard !points.isEmpty else { return Point(0, 0) }
    return points.reduce(Point(0, 0), +) * (1 / Double(points.count))
}

/// One face's landmarks in image pixels, y up (Vision's convention).
/// Sides are image sides of the unmirrored camera frame: `left` is the
/// region with the smaller x, which is the user's right.
public struct FaceLandmarks: Sendable {
    public var leftEye: [Point]
    public var rightEye: [Point]
    public var leftBrow: [Point]
    public var rightBrow: [Point]
    public var leftPupil: Point?
    public var rightPupil: Point?
    public var outerLips: [Point]
    public var innerLips: [Point]
    /// Nose outline and crest; only used to check the detector's pose signs.
    public var nose: [Point]

    public init(leftEye: [Point], rightEye: [Point], leftBrow: [Point], rightBrow: [Point],
                leftPupil: Point?, rightPupil: Point?, outerLips: [Point], innerLips: [Point],
                nose: [Point] = []) {
        self.leftEye = leftEye; self.rightEye = rightEye
        self.leftBrow = leftBrow; self.rightBrow = rightBrow
        self.leftPupil = leftPupil; self.rightPupil = rightPupil
        self.outerLips = outerLips; self.innerLips = innerLips
        self.nose = nose
    }

    /// Put each left/right pair on its image side, whatever the detector called it.
    public func sortedBySide() -> FaceLandmarks {
        guard centroid(leftEye).x > centroid(rightEye).x else { return self }
        return FaceLandmarks(leftEye: rightEye, rightEye: leftEye, leftBrow: rightBrow, rightBrow: leftBrow,
                             leftPupil: rightPupil, rightPupil: leftPupil,
                             outerLips: outerLips, innerLips: innerLips, nose: nose)
    }
}

/// Head pose in radians as the face detector reports it, in the raw image:
/// `yaw` > 0 when the face points to image right, `pitch` > 0 when it points
/// up, `roll` > 0 when the head turns counter-clockwise (y up).
public struct HeadPose: Sendable, Equatable {
    public var yaw: Double
    public var pitch: Double
    public var roll: Double
    public init(yaw: Double, pitch: Double, roll: Double) { self.yaw = yaw; self.pitch = pitch; self.roll = roll }
    public static let zero = HeadPose(yaw: 0, pitch: 0, roll: 0)
}

/// Scale- and roll-free measurements of one face. Lengths are taken in a
/// head frame: origin between the eyes, x along the eye line toward image
/// right, unit = distance between the eye centres.
public struct FaceMetrics: Sendable, Equatable {
    /// Eyelid gap / eye width, image-left and image-right eye.
    public var eyeLeft: Double
    public var eyeRight: Double
    /// Pupil offset from the eye-box centre, in eye widths, averaged over both eyes.
    public var gazeX: Double
    public var gazeY: Double
    /// Brow height above the eye centre, in eye distances.
    public var browLeft: Double
    public var browRight: Double
    /// Inner-lip gap / mouth width.
    public var mouthOpen: Double
    /// Mouth-corner height above the inner-lip centre, in mouth widths.
    public var mouthCorners: Double
    /// Mouth width in eye distances.
    public var mouthWidth: Double
    /// 2D pose cues from the landmarks alone, signed like `HeadPose`:
    /// nose offset toward image right (eye distances), nose height as a
    /// fraction of the way from mouth to eyes, eye-line angle (radians, ccw).
    public var noseX = 0.0
    public var noseHeight = 0.0
    public var eyeLineAngle = 0.0

    public init(eyeLeft: Double, eyeRight: Double, gazeX: Double, gazeY: Double,
                browLeft: Double, browRight: Double, mouthOpen: Double,
                mouthCorners: Double, mouthWidth: Double) {
        self.eyeLeft = eyeLeft; self.eyeRight = eyeRight
        self.gazeX = gazeX; self.gazeY = gazeY
        self.browLeft = browLeft; self.browRight = browRight
        self.mouthOpen = mouthOpen; self.mouthCorners = mouthCorners; self.mouthWidth = mouthWidth
    }

    public static func measure(_ face: FaceLandmarks) -> FaceMetrics {
        let face = face.sortedBySide()
        let l = centroid(face.leftEye), r = centroid(face.rightEye)
        let axis = r - l
        let unit = max(axis.length, 1e-9)
        let cosA = axis.x / unit, sinA = axis.y / unit
        let origin = (l + r) * 0.5
        // Rotate into the head frame and scale by the eye distance. "Up" is
        // away from the mouth, so the frame holds for y-up and y-down images.
        func rotate(_ p: Point) -> Point {
            let d = p - origin
            return Point((d.x * cosA + d.y * sinA) / unit, (-d.x * sinA + d.y * cosA) / unit)
        }
        let up: Double = rotate(centroid(face.outerLips)).y > 0 ? -1 : 1
        func h(_ p: Point) -> Point { let q = rotate(p); return Point(q.x, up * q.y) }
        func box(_ ps: [Point]) -> (minX: Double, maxX: Double, minY: Double, maxY: Double) {
            let hs = ps.map(h)
            return (hs.map(\.x).min() ?? 0, hs.map(\.x).max() ?? 0, hs.map(\.y).min() ?? 0, hs.map(\.y).max() ?? 0)
        }
        func eye(_ ps: [Point]) -> (ratio: Double, box: (minX: Double, maxX: Double, minY: Double, maxY: Double)) {
            let b = box(ps)
            let width = max(b.maxX - b.minX, 1e-9)
            return ((b.maxY - b.minY) / width, b)
        }
        let el = eye(face.leftEye), er = eye(face.rightEye)

        var gaze: [Point] = []
        for (pupil, b) in [(face.leftPupil, el.box), (face.rightPupil, er.box)] {
            guard let pupil else { continue }
            let p = h(pupil), width = max(b.maxX - b.minX, 1e-9)
            gaze.append(Point((p.x - (b.minX + b.maxX) / 2) / width, (p.y - (b.minY + b.maxY) / 2) / width))
        }
        let g = centroid(gaze)

        func brow(_ brow: [Point], _ eye: [Point]) -> Double { h(centroid(brow)).y - h(centroid(eye)).y }

        let outer = box(face.outerLips), inner = box(face.innerLips)
        let mouthWidth = max(outer.maxX - outer.minX, 1e-9)
        let lips = face.outerLips.map(h)
        let leftCorner = lips.min { $0.x < $1.x } ?? Point(0, 0)
        let rightCorner = lips.max { $0.x < $1.x } ?? Point(0, 0)
        let innerCentre = (inner.minY + inner.maxY) / 2

        var m = FaceMetrics(
            eyeLeft: el.ratio, eyeRight: er.ratio, gazeX: g.x, gazeY: g.y,
            browLeft: brow(face.leftBrow, face.leftEye), browRight: brow(face.rightBrow, face.rightEye),
            mouthOpen: (inner.maxY - inner.minY) / mouthWidth,
            mouthCorners: ((leftCorner.y + rightCorner.y) / 2 - innerCentre) / mouthWidth,
            mouthWidth: mouthWidth)
        if !face.nose.isEmpty {
            let nose = h(centroid(face.nose)), mouthY = h(centroid(face.outerLips)).y
            m.noseX = nose.x
            m.noseHeight = (nose.y - mouthY) / max(-mouthY, 1e-9)
        }
        m.eyeLineAngle = up * atan2(axis.y, axis.x)
        return m
    }
}
