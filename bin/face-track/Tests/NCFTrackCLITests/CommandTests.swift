import Foundation
import Testing
@testable import ncf_track

// Exercise parsing directly. Even a regression must never dispatch to live capture.
@Test(arguments: [
    ["--out", "take.jsonl"], ["--calib-start", "0"], ["--calib-end", "1"], ["--debug"],
    ["--host", "--video"], ["--image", "still.png", "--video", "take.mov"],
    ["--video", "take.mov", "--camera", "0"], ["--list-cameras", "--image", "still.png"],
    ["--video", "one.mov", "--video", "two.mov"], ["--video", "take.mov", "--out", "take.mov"],
])
func invalidModesFailBeforeCapture(_ args: [String]) {
    #expect(throws: UsageError.self) { try Options(args) }
}

@Test(arguments: ["0", "-1", "nan", "inf", "1e-200", "1e300"])
func invalidLiveRateFailsWithoutFileFlags(_ rate: String) {
    #expect(throws: UsageError.self) { try Options(["--rate", rate]) }
}

@Test func validModesStillParse() throws {
    let live = try Options([])
    #expect(live.image == nil && live.video == nil && !live.listCameras)
    let image = try Options(["--image", "still.png", "--debug"])
    #expect(image.image == "still.png")
    let video = try Options(["--out", "take.jsonl", "--calib-start", "0", "--video", "take.mov"])
    #expect(video.video == "take.mov" && video.out == "take.jsonl")
}

@Test func outputCannotAliasVideo() throws {
    let manager = FileManager.default
    let dir = manager.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try manager.createDirectory(at: dir, withIntermediateDirectories: false)
    defer { try? manager.removeItem(at: dir) }
    let source = dir.appendingPathComponent("take.mov")
    let hardLink = dir.appendingPathComponent("hard-link")
    let symlink = dir.appendingPathComponent("symlink")
    try Data("input".utf8).write(to: source)
    try manager.linkItem(at: source, to: hardLink)
    try manager.createSymbolicLink(at: symlink, withDestinationURL: source)
    for alias in [hardLink, symlink] {
        #expect(throws: UsageError.self) { try Options(["--video", source.path, "--out", alias.path]) }
    }
}

@Test func failedVisionRequestIsNotAMissedFace() throws {
    enum Backend: Error { case unavailable }
    let reader = FaceReader()
    let empty = try reader.read(size: .zero) { _ in }
    #expect(empty == nil)
    #expect(throws: Backend.unavailable) {
        try reader.read(size: .zero) { _ in throw Backend.unavailable }
    }
}
