import CoreVideo
import NCFTrackCore
import Vision

/// Runs Vision's face landmarks (76-point constellation) on one image and
/// returns the largest face.
final class FaceReader {
    // Revision 3 face rectangles carry continuous yaw, pitch and roll; the
    // landmarks request's own detector only gives 45° steps.
    private let rectangles: VNDetectFaceRectanglesRequest = {
        let r = VNDetectFaceRectanglesRequest()
        r.revision = VNDetectFaceRectanglesRequestRevision3
        return r
    }()
    private let request: VNDetectFaceLandmarksRequest = {
        let r = VNDetectFaceLandmarksRequest()
        r.revision = VNDetectFaceLandmarksRequestRevision3
        r.constellation = .constellation76Points
        return r
    }()

    /// `orientation` turns the stored frame upright (rotated phone video).
    func read(_ pixels: CVPixelBuffer, orientation: CGImagePropertyOrientation = .up) throws -> Reading? {
        let w = CVPixelBufferGetWidth(pixels), h = CVPixelBufferGetHeight(pixels)
        let sideways: Set<CGImagePropertyOrientation> = [.left, .right, .leftMirrored, .rightMirrored]
        let size = sideways.contains(orientation) ? CGSize(width: h, height: w) : CGSize(width: w, height: h)
        let handler = VNImageRequestHandler(cvPixelBuffer: pixels, orientation: orientation)
        return try read(size: size, perform: handler.perform)
    }

    func read(_ image: CGImage) throws -> Reading? {
        let handler = VNImageRequestHandler(cgImage: image, orientation: .up)
        return try read(size: CGSize(width: image.width, height: image.height), perform: handler.perform)
    }

    /// No usable face is a tracking gap. A failed Vision request is a processing error.
    func read(size: CGSize, perform: ([VNRequest]) throws -> Void) throws -> Reading? {
        func area(_ f: VNFaceObservation) -> CGFloat { f.boundingBox.width * f.boundingBox.height }
        try perform([rectangles])
        guard let detected = rectangles.results?.max(by: { area($0) < area($1) }) else { return nil }
        request.inputFaceObservations = [detected]
        try perform([request])
        guard let face = request.results?.first, let lm = face.landmarks else { return nil }
        // Upright image pixels, origin bottom-left.
        func points(_ region: VNFaceLandmarkRegion2D?) -> [Point] {
            region?.pointsInImage(imageSize: size).map { Point(Double($0.x), Double($0.y)) } ?? []
        }
        func middle(_ region: VNFaceLandmarkRegion2D?) -> Point? {
            let p = points(region)
            guard !p.isEmpty else { return nil }
            return Point(p.map(\.x).reduce(0, +) / Double(p.count), p.map(\.y).reduce(0, +) / Double(p.count))
        }
        let landmarks = FaceLandmarks(
            leftEye: points(lm.leftEye), rightEye: points(lm.rightEye),
            leftBrow: points(lm.leftEyebrow), rightBrow: points(lm.rightEyebrow),
            leftPupil: middle(lm.leftPupil), rightPupil: middle(lm.rightPupil),
            outerLips: points(lm.outerLips), innerLips: points(lm.innerLips),
            nose: points(lm.nose) + points(lm.noseCrest))
        guard [landmarks.leftEye, landmarks.rightEye, landmarks.outerLips, landmarks.innerLips,
               landmarks.leftBrow, landmarks.rightBrow].allSatisfy({ $0.count >= 2 }) else { return nil }
        let pose = HeadPose(
            yaw: VisionPose.yawSign * (detected.yaw?.doubleValue ?? 0),
            pitch: VisionPose.pitchSign * (detected.pitch?.doubleValue ?? 0),
            roll: VisionPose.rollSign * (detected.roll?.doubleValue ?? 0))
        return Reading(face: landmarks.sortedBySide(), pose: pose, confidence: Double(lm.confidence))
    }
}

struct Reading {
    var face: FaceLandmarks
    var pose: HeadPose
    /// Vision's landmark confidence, 0...1.
    var confidence: Double
}

/// Signs that bring Vision's angles to `HeadPose`'s convention
/// (yaw > 0 toward image right, pitch > 0 up, roll > 0 counter-clockwise).
/// Measured on a real clip against the landmark cues (see `trackOffline`):
/// Vision's yaw and roll agree, its pitch is positive looking down.
enum VisionPose {
    static let yawSign = 1.0
    static let pitchSign = -1.0
    static let rollSign = 1.0
}

/// The orientation that turns a video track's stored frames upright.
func orientation(of transform: CGAffineTransform) -> CGImagePropertyOrientation {
    switch (transform.a.rounded(), transform.b.rounded(), transform.c.rounded(), transform.d.rounded()) {
    case (0, 1, -1, 0): return .right
    case (0, -1, 1, 0): return .left
    case (-1, 0, 0, -1): return .down
    default: return .up
    }
}
