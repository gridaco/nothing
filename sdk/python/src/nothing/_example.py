"""On my way. A three-second film with two editable shots.

In a blank folder, run
    python -m nothing > short.py
    python short.py

Start with scene = n.Scene(640, 360, fps=24). Keep editing that Scene
after scene.freeze() returns an immutable Drawing. For full examples run
    from importlib.metadata import metadata
    print(metadata("libnothing")["Description"])

Pick a tool
    nothing.timeline    Assemble a new project with Timeline (experimental).
                        Use place for V1, overlays and sound, marker for cues.
                        clip.source_time(12) maps an active frame to seconds.
                        Take a shorter edit with excerpt(start=0, duration=24).
                        See the complete two-shot edit below.
    nothing.delivery    Hand off a fresh edit with deliver (experimental).
                        Keep entries and sha256 for verify on another machine.
                        inspect returns definition_ids and uses on one read.
    n.Scene             Draw with group, rect, circle, ellipse and text.
                        For contours try line, polyline, polygon and path.
    scene.boolean       Cut a moving hole out of a disc (experimental).
                        moon = scene.boolean("subtraction", fill="white")
                        moon.transform(at=(120, 90), rotation=-20)
                        moon.circle(at=(0, 0), r=58)
                        hole = moon.circle(at=(0, 0), r=58)
                        hole.x.linear([(0, 0), (20, 42)], fill="freeze")
    nothing.paint       Try a gradient, a brush or a shadow (experimental).
                        from nothing import paint
                        glow = paint.linear((0, 0), (80, 0), [(0, "red"), (1, "white")])
                        mark = scene.line((0, 0), (80, 0))
                        ink = mark.stroke(glow, width=8)
                        ink.brush("taper.svg")  # Supply artwork beside the file.
                        mark.drop_shadow("#00000066", dy=2, sigma=3)
                        Use nothing render on disk for files with external artwork.
    stroke.brush        Scatter marks along a contour. Spacing is the distance
                        between centers in local contour units.
                        stroke = scene.line((0, 20), (240, 20)).stroke("red", width=8)
                        brush = stroke.brush("star.svg", type="scatter", spacing=60)
                        For a fixed change, rerun with spacing=30. For animation,
                        start a track with at least two positive spacing values.
                        brush.spacing.hold([(0, 60), (12, 30)], fill="freeze")
                        brush.spacing.set_key(frame=12, value=40)  # Revise one key.
    group.x.linear      Move a layer. Use opacity.hold for a hard switch.
                        Give a list or tuple of (frame or seconds, value)
                        pairs. Keep the returned track to revise a key.
                        Use fill="freeze" to stay at the last stop.
    nothing.animation   Keep a cue in seconds while other keys stay on frames.
                        from nothing.animation import Spline, seconds
                        cue = seconds(1, 2)
                        flash = scene.background.animate(
                            [(0, "red"), (cue, "white"), (18, "red")],
                            ease=[Spline(.4, 0, .8, 1), "hold"], repeat=2)
                        flash.set_key(at=cue, value="#FFCE62FF")
                        Add a second track with overlap=True. Keep its handle.
                        At 24 fps, frame=12 misses the seconds key above.
                        Retry with at=seconds(1, 2) on the same track.
    scene.action        Play a gesture twice while other tracks run (experimental).
                        hop = scene.action("hop", duration=12)
                        hop.linear(ball.y, [(0, 90), (6, 30), (12, 90)])
                        hop.play(start=4, rate=2)
                        again = hop.play(start=24)
                        again.start = 30  # Move only the second play.
                        Use retime(rate=2, repeat=2, fade_in=3) on a play
                        to revise one occurrence including its fades.
                        In nothing.edit, placement.delay("hop", frames=6)
                        moves both hops on just that copy.
    group.morph         Expose a parameter on a group with both bounds (experimental).
                        face = scene.group()
                        turn = face.morph("turn", min=-1, max=1)
                        eye = face.circle(at=(80, 60), r=8, fill="white")
                        eye.x.target(turn, 128)
                        halfway = eye.x.target(turn, 104, at=.5)
                        turn.weight.linear([(0, 0), (24, 1)], fill="freeze")
                        halfway.set(110)  # Keep the same keys.
                        Try drive_angle, drive_weight or combine on a fresh
                        morph. Use face.pose to cross-fade named groups.
                        A driven, combined or spring output stays private.
                        Try placement.parameter("turn", .5) on a copy.
    nothing.edit        Discover controls on a frozen drawing or .nothing path.
                        from nothing.edit import controls
                        info = controls("bird-hop.nothing")  # Or controls(scene.freeze()).
                        print(info.parameters, info.actions)
                        Use parameter and delay on just one placement.
    scene.ik            Reach for a named target (experimental).
                        goal = scene.group(name="goal", at=(120, 60))
                        upper = scene.group(name="upper", at=(40, 60))
                        lower = upper.group(name="lower", at=(48, 0))
                        lower.line((0, 0), (40, 0)).stroke("red", width=6)
                        arm = scene.ik([upper, lower], tip=(40, 0), target=goal, bend="cw")
                        arm.mix.linear([(0, 0), (8, 1)], fill="freeze")
                        Try group.aim or group.follow for a pointer, spring
                        for a pendant or group.morph_spring to write weights.
    path.skin           Bind a path, polyline, polygon or mesh to named
                        groups. Keep the binding to rebind later.
                        Try scene.warp to bend paintings on a grid.
    scene.camera        Try named 2D views on one scene clock (experimental).
                        wide = scene.camera("wide")  # First view at frame 0.
                        close = scene.camera("close", center=(320, 180), zoom=2)
                        close.center_x.linear([(0, 320), (24, 360)], fill="freeze")
                        scene.cut(to=close, at=12)  # Pan already at x = 340.
                        scene.cut(to=wide, at=24)   # Last view stays selected.
                        Animate center_x, center_y, zoom and roll independently.
                        For repeating cuts, start with scene.view.hold.
    shape.attached      Pin a shape, group or sequence to the host geometry.
                        ticket = scene.rect(at=(160, 90), width=150, height=60, fill="white")
                        pin = ticket.attached(u=1, v=.5).circle(at=(0, 0), r=4, fill="red")
                        pin.v.linear([(0, .5), (12, .3)])
                        Set order on a named group to sort it above another.
                        Animate order in the parent to sort linked shots.
    scene.sequence      Place a reference or draw on an inline timeline.
                        from nothing.animation import seconds
                        take = scene.sequence("./take.mp4", start=0, duration=24)
                        take.slip(source_start=seconds(1, 2))
                        take.gain.linear([(0, 0), (12, 1)])
                        take.mask().circle(at=(80, 90), r=40)
                        Keep gain static for audio playback with Nothing.
                        Use take.crop(start=6) to keep the remaining samples
                        in place, or take.move(start=6) to move the whole use.
                        To change all three fields together, use
                        take.replace_window(start=2, duration=26, source_start=seconds(1, 4)).
                        Use mask on a shape or group too. Key mask.mode with hold.
                        Use scene.mesh and clip to follow a painted silhouette.
                        Meshes accept PNG, JPEG, static WebP, single-frame GIF
                        or self-contained static SVG with dimensions or a viewBox.
    line.span           Give a word its own color or fill track.
                        span.fill keys the bottom local solid at paints[0].
                        Nest spans to inherit style. Set inline_size for wrapping.
    line.value.hold     Replace a whole line without spans (experimental).
                        For a line with spans, key the changing word instead.
                        One change takes two keys. Start with the original
                        copy at frame 0 and freeze the new copy at frame 24.
                        word = line.span("Hill", fill="white")
                        word.value.hold([(0, "Hill"), (24, "Pier")], fill="freeze")
                        word.size.linear([(24, 36), (28, 48), (32, 36)])
                        Use line.size.linear to resize the whole line.
    nothing.typography  Move letters or words independently (experimental).
                        from nothing.typography import measure
                        line = measure("SPIN", font="Arial", size=48)  # Runs Nothing.
                        parts = line.draw(scene, at=(40, 90), fill="white")
                        parts[0].group.rotation.linear([(0, -30), (12, 0)])
                        Try line.follow(route, fill="red") for a curved baseline.
                        Pass entry= to measure with an existing project's fonts.
                        Render that entry with Nothing. Remeasure after changing a face.
                        For new copy, draw a fresh layout or key an intact line.
    scene.polyline      Try polyline, polygon and SVG path data (experimental).
                        Use a list or tuple of (x, y) pairs. For incoming
                        rows, keep points = [(x, y) for x, y in rows].
                        Revise the same vertices with route.set_points(points).
                        Key path.d for curves or polygon.points for vertices.
                        Reach a bend at frame 8 on a static open polyline.
                        from nothing.recipes import vertex_progress
                        points = [(30, 30), (90, 30), (90, 70)]
                        route = scene.polyline(points)
                        stripe = route.stroke("red", width=4, end=0)
                        tip = route.attach(orient="auto")
                        tip.circle(at=(0, 0), r=5, fill="white")
                        progress = vertex_progress(points)
                        keys = list(zip([0, 8, 24], progress, strict=True))
                        stripe.end.linear(keys, fill="freeze")
                        tip.along.linear(keys, fill="freeze")
                        Recompute both tracks for a reroute. Get new fractions
                        before replacing the points so a failed measure is harmless.
                        Pulse stroke.width or change stroke.color on arrival.
    scene.freeze        Capture a Drawing. Write drawing.ncf() to save it.
    n.Source            Sample your own Python function at exact local times.
                        source.request(frames=range(6)) checks all frames
                        first. A UserList of frame indices works too.
    n.render            Request PNGs of one drawing from the Nothing CLI.
    nothing.recipes     Show a group with during and highlight a word with
                        cue (experimental). Keep the tracks from explicit
                        holds if another author may overlap your animation.
                        pages splits a stream of Word objects before IDs.
                        Save break_before as a list or tuple for retries.
    nothing.timing      Plan beats in parallel or sequence. Check a deadline
                        with plan.at(start, by=deadline) (experimental).
    nothing.exposure    Hold still drawings for one or more frames (experimental).
                        from nothing.exposure import Sheet
                        sheet = Sheet([("A", 2), ("B", 5), ("C", 1)])
                        assert sheet.duration == 8 and sheet.at(3) == "B"
                        assert sheet.spans(start=3) == ((3, 4, "B"), (7, 1, "C"))
                        Each (start, duration, cel) keeps its sheet frame.
                        For twos, use Sheet((cel, 2) for cel in cels).
                        A new sheet starts a new pair at its own frame zero.
                        Repeating an address cannot freeze a live source.
    nothing.edit        Layer editable drawings in film frames (experimental).
                        from nothing.edit import Composition, Shot
                        film = Composition(640, 360, fps=24)
                        a = Shot("way", first, frames=54)
                        b = Shot("bed", second, frames=30)
                        left = film.place(a, start=0, duration=48)
                        right = film.place(b, start=48, duration=24, source_start=6)
                        film.dissolve(left, right, frames=12)  # Zero restores the cut.
                        Save film.files() in a new folder. Give main.nothing
                        all 72 frames on V1. For a slide, overlap the shots
                        yourself and animate right.x.linear in film frames.
    film.masked         Reveal several shots through one moving path.
                        opening = film.masked("M-80 -80 L80 -80 L80 80 L-80 80Z", at=(80, 180))
                        opening.place(a, start=0, duration=48)
                        opening.mask.x.linear([(0, 80), (47, 560)], fill="freeze")
    film.matte          Use a shared shot's alpha or luminance for coverage.
                        view = film.matte(b, mode="luminance", start=16, duration=24)
                        view.place(a, start=0, duration=48)
                        Each group paints where you create it. Try these
                        alternatives on fresh compositions in nothing.edit.

For Nothing review on macOS use Metal, Arial, FFmpeg and new output paths.
    nothing check on-my-way
    nothing render --strict on-my-way --frames 0,47,48,71 --out review
    nothing export --strict on-my-way --out short.mp4
"""

from pathlib import Path

import nothing as n
from nothing.timeline import Timeline


def shot(label: str, paper: str, ink: str) -> n.Drawing:
    scene = n.Scene(640, 360, fps=24, background=paper)
    title = scene.group(at=(320, 190))
    title.y.linear([(0, 210), (6, 187), (9, 190)], fill="freeze")
    title.text(label, at=(0, 0), font="Arial", size=64, weight=700,
               anchor="middle", fill=ink)
    return scene.freeze()


if __name__ == "__main__":
    folder = Path("on-my-way")
    night, sun = "#182139FF", "#FFCE62FF"
    first = shot("On my way!", night, sun)
    second = shot("Still in bed.", sun, night)

    # Move the cut here. Each shot's animation starts at its own frame 0.
    cut = 48
    edit = Timeline(640, 360, fps=24)
    edit.place("way.nothing", start=0, duration=cut)
    edit.place("bed.nothing", start=cut, duration=72-cut)
    files = edit.files(drawings={"way.nothing": first, "bed.nothing": second})
    folder.mkdir()  # Keep any existing film intact.
    for path, data in files.items():
        (folder / path).write_bytes(data)
