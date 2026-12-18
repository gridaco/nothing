# Editorial operations and animation timing in other systems

**Upstream survey · 15 December 2026.** Five common requests have several
plausible meanings. The examples below follow the cited operations. The
numbers are worked examples, independent of a particular film.

## Contiguous sequences and chapters

[Remotion Series](https://www.remotion.dev/docs/series) computes each
child's start from its predecessors. With unit playback rates and no
offsets, lengths 40, 20 and 70 place the children at 0, 40 and 60.
Shortening the second to 12 moves the third to 52. An explicit offset
shifts that sequence and its successors. At other rates the running time
depends on the child's duration divided by its rate. Overlap has its own
contract in [TransitionSeries](https://www.remotion.dev/docs/transitions/transitionseries).

[Final Cut Pro's FCPXML example](https://developer.apple.com/documentation/professional-video-applications/associating-ratings-keywords-markers-and-metadata-with-media?language=objc)
puts a chapter marker inside a clip. It has its own start, a one-frame
duration, a value and an optional poster offset. Clip association and a
chapter at every cut are independent editorial decisions. A poster can
refer to a different picture from the chapter point.

## Reverse match frame

[Resolve's Editor’s Guide, p. 194](https://documents.blackmagicdesign.com/UserManuals/DaVinci-Resolve-20-Editors-Guide.pdf#page=194)
describes matching the frame in the source viewer back into the timeline.
The operation answers an editor's navigation question. Enumerating all
occurrences adds a separate requirement when the source appears twice.

[GStreamer Editing Services, GESClip](https://gstreamer.freedesktop.org/documentation/gst-editing-services/gesclip.html)
provides both directions. For a child without time effects and with all
times in the same units, the inverse calculation is
`clip.start + internal_time − child.in_point`. In
`get_timeline_time_from_internal_time` the clip end can be exceeded.
That is useful for determining how far to trim. A resulting address alone
does not prove that the edit uses it. Source frame conversion is a
separate operation.

[OpenTimelineIO time ranges](https://opentimelineio.readthedocs.io/en/latest/tutorials/time-ranges.html)
distinguish media availability, the clip's trim, transition handles and
placement in a parent. A parent's trim can shorten or remove a child's
`trimmed_range_in_parent()`. A reverse query through a tree has to retain
the path and apply each ancestor's restriction, or consume an already
restricted occurrence. Reusing the media reference does not reuse a path.

## Frame iteration and delivery

[VapourSynth's Python VideoNode](https://www.vapoursynth.com/doc/pythonreference.html)
allows indexed access with `get_frame(n)`, iteration with `frames()`
and writing a stream with `output(fileobj)`. An iterator consumer can
stop early. The iterator's prefetch and backlog govern concurrent work
and the number of unconsumed frames. Stopping after one result can still
have caused additional work.

[Remotion renderFrames](https://www.remotion.dev/docs/renderer/render-frames)
can write to an output directory or supply buffers to a callback. The
range option can express ordered, disjoint spans. The progress callback
distinguishes work completed from the frame number. When a cover is
rendered before the first picture, those are already different coordinates.

## Spacing versus duration

[GSAP stagger](https://gsap.com/resources/getting-started/Staggers/)
can specify a constant delay between starts using `each`, distribute an
`amount` across the group or calculate each delay from its index and
target. In the first case adding a fourth item after starts 0, 0.2,
0.4 seconds gives 0.6. A fixed group spread can redistribute earlier
times. A [timeline position](https://gsap.com/docs/v3/GSAP/Timeline/)
can separately anchor another event.

[Manim AnimationGroup and LaggedStart](https://docs.manim.community/en/stable/_modules/manim/animation/composition.html)
compute the next start by adding the preceding animation's duration
times `lag_ratio`. Each end adds that child's own duration. The natural
span is the largest end. For durations 10 and 1 with ratio 0.1 the second
ends at 2 and the first at 10. A specified group runtime changes how the
internal span is traversed. Changing an entrance length under this model
can change the spacing.

## Drawing exposures and sampling

[OpenToonz Xsheet, Step commands](https://opentoonz.readthedocs.io/en/latest/working_in_xsheet.html)
repeat selected cells. Exposing drawings A, B and C on step two gives
A A B B C C. The selected cells describe an authored exposure sheet.

[After Effects posterizeTime](https://helpx.adobe.com/after-effects/desktop/work-with-expressions/expression-language-reference/expression-language-reference.html)
specifies an evaluation frequency for the rest of an expression. A
property can therefore change less often than its surroundings.

[VapourSynth SelectEvery](https://www.vapoursynth.com/doc/functions/video/selectevery.html)
specifies a cycle and offsets within that cycle. Offsets can repeat. With
duration adjustment enabled, the rate multiplier is the number of offsets
divided by the cycle length. For complete two-frame cycles, `[0]` selects
A C from A B C D at half rate. `[0, 0]` selects A A C C at the original
rate. Both differ from exposing every input drawing twice.

## Cross-domain precedents

- [OpenUSD edit targets](https://openusd.org/release/glossary.html#edittarget)
  select where to author an opinion while working with the composed stage.
  Value resolution can then combine opinions from several contributing
  sites. Reading a final value alone cannot identify the intended writer.
- [OpenFX image effect actions](https://openfx.readthedocs.io/en/main/Reference/ofxImageEffectActions.html)
  distinguish the region an effect can produce, the input regions needed
  for a requested output and the input frames needed for an output time.
  A spatial filter can enlarge an input region. Temporal denoising can
  enlarge the time window independently.
- [W3C Compositing and Blending, sections 8 and 10](https://www.w3.org/TR/compositing-1/)
  define group backdrop and blend arithmetic separately. An isolated
  group begins with a transparent backdrop. The same child blend can
  therefore see different colors when moved across a group boundary.
