# Text animation in production

A title designer, a caption editor and a game UI designer can all ask for
“one word at a time” and mean different edits. Their tools differ in how
they identify the text, where the timing comes from, and what survives a
change of copy.

## Sequence one movement through editable copy

In Blackmagic's Resolve 20 title lesson, a designer keys a 15-frame rise
on the name in a lower third. Fusion's Text+ Follower delays each character
by two frames. Opacity can join the movement. A rectangle masks the text
where it enters the title. The rise duration, character delay and window
are three independently editable decisions. [Fusion Visual Effects Guide, lesson 6 addendum](https://documents.blackmagicdesign.com/UserManuals/DaVinci-Resolve-20-Fusion-Visual-Effects.pdf)

Apple Motion's Sequence Text can distribute a keyed property curve over
characters, words or lines. The character modes let spaces consume a step
or skip it. A Motion designer can publish a title with placeholder text,
and a Final Cut editor supplies the actual name. With a longer replacement,
fixed time between letters and a fixed time for the whole name to arrive
imply different performances. That copy edit is a practical test of a
sequencing model. [Sequence Text controls](https://support.apple.com/en-sa/guide/motion/motn1607df2b/mac) · [Keyframed sequencing](https://support.apple.com/en-asia/guide/motion/motn1607d44a/6.4/mac/26.6) · [Final Cut title templates](https://support.apple.com/en-kz/guide/motion/motn141bb14b/mac)

Cavalry builds a bouncing title from a Text Shape, a keyed Sub-Mesh Y
position and a Stagger connected to the Sub-Mesh time offset. Its Sub-Mesh
controls expose levels for characters, words and lines. This is a practical
precedent for sharing timing machinery across geometry types while giving
artists text-specific choices. [Scripted bounce example](https://cavalry.studio/docs/tech-info/scripting/scripting-getting-started/) · [Sub-Mesh](https://cavalry.studio/docs/nodes/behaviours/sub-mesh/)

## Move or hold a selection over the text

An After Effects text animator can apply several properties through the
same selector. A designer can give a range a triangular falloff and move
its offset across a headline. Letters at the center receive the strongest
scale change. Pausing the offset holds that graduated emphasis on screen.
The selector can count characters, characters excluding spaces, words or
lines. Anchor Point Grouping separately controls which pivot the selected
text uses. An AE author can expose Source Text in a Motion Graphics
template for a Premiere editor to replace. [Text animators and selectors](https://helpx.adobe.com/after-effects/desktop/animating-text/text-animation/animating-text.html) · [Adobe's worked text examples](https://helpx.adobe.com/after-effects/desktop/animating-text/text-animation-examples/examples-resources-text-animation.html) · [Motion Graphics templates](https://helpx.adobe.com/after-effects/desktop/motion-graphics/work-with-motion-graphics-templates/creating-motion-graphics-templates.html)

Rive's Text Modifier Group similarly owns properties and ranges. Its
falloff and offset can send a scale wave across a word. The designer can
restrict the range to an authored text run. Rive illustrates the use of
runs with a greeting whose username the application replaces at runtime.
Scoping a modifier to that run gives the designer an address that survives
a different prefix or a longer username. [Rive Text Modifiers](https://rive.app/docs/editor/text/text-modifiers) · [Rive Text Runs](https://rive.app/docs/editor/text/text-runs)

SwiftUI provides a public SDK example of carrying that identity through
layout. Apple's WWDC24 demonstration marks a literal phrase with a custom
`TextAttribute`. Its `TextRenderer` reads the mark on laid-out runs and
gives the marked content a different entrance from the surrounding text.
The application interpolates the marked phrase into the sentence.
[Apple's text transition and sample code](https://developer.apple.com/videos/play/wwdc2024/10151/?time=841)

## What extensions and project files expose

### After Effects

An ExtendScript author can add an `ADBE Text Animator` to a text layer,
retrieve its `ADBE Text Animator Properties` group, add a font axis by its
OpenType tag with `addVariableFontAxis("wght")`, and key the returned
property with `setValueAtTime`. A selector controls how strongly those
properties affect each text unit. An expression selector receives the
current unit index, the unit count, and the preceding selection value.
Animating the selector offset moves the affected range while the property
keys stay in place. [Adobe's ExtendScript example](https://helpx.adobe.com/after-effects/desktop/variable-font-axes/work-with-variable-font-axes/scripting-support-for-variable-font-axes.html) · [Selector evaluation](https://helpx.adobe.com/after-effects/desktop/animating-text/text-animation/animating-text.html)

The APIs expose different answers to a click on a rendered line. In the
UXP beta, a `ComposedLineRange` can return a `CharacterRange` capturing
its calculated start and end. The returned range is independent of later
changes to the line-range object. At the native C++ layer,
`AEGP_GetNewTextOutlines` takes a layer and a layer time and returns
outlines enumerable as paths. Editing the key that moved the line requires
identifying its owning animator in the property graph.
[ComposedLineRange](https://developer.adobe.com/after-effects/uxp/after-effects-api/composedlinerange) · [UXP beta availability](https://blog.developer.adobe.com/en/publish/2026/11/uxp-plugin-support-comes-to-after-effects-public-beta-now-open) · [AEGP text outline suite](https://ae-plugins.docsforadobe.dev/aegps/aegp-suites/#working-with-text-outlines)

### Apple Motion

Apple's archived Motion XML guide describes offline edits to a scene graph
containing text objects and behaviors. Its published scope excludes behavior
parameters and curve interpolation formulas. Two Apple-supplied titles in
Final Cut Pro 13.0 illustrate the on-disk structure. In the Build In/Out
collection, `Typewriter.moti` stores a Sequence Text behavior with an
Opacity value under Format and a two-key, zero-to-one curve under
Controls → Custom Speed. In `Tracking.moti`, Track In and Track Out refer
to the same behavior factory as Sequence Text and carry Tracking under
Format. Both files report OZML 5.13. These observations describe the shipped
files. The Motion guide specifies that Custom Speed controls progress through
the text and Spread controls the falloff between units. [Motion XML guide and scope](https://developer.apple.com/library/archive/documentation/AppleApplications/Conceptual/motion_XML_guide/About/About.html) · [Sequence Text controls](https://support.apple.com/guide/motion/sequence-text-behavior-controls-motn1607df2b/mac)

The public FxPlug 4 render contract accepts source image tiles, a destination,
plug-in state and a requested time. It exposes parameters declared by the
plug-in. Apple's documented rendering interface provides no access to the
built-in Sequence Text behavior's per-unit evaluation. In Final Cut Pro XML,
a title instance references an effect and can supply text, styles and
parameter values. [FxPlug rendering](https://developer.apple.com/documentation/professional-video-applications/rendering-in-fxplug) · [Plug-in parameters](https://developer.apple.com/documentation/professional-video-applications/adding-parameters-to-plug-ins) · [Final Cut Pro XML DTD](https://developer.apple.com/documentation/professional-video-applications/document-type-definition)

## Attach timing to speech or music

Resolve Studio's Word Highlight subtitle template consumes word timing from
transcription. The editor can apply another Fusion subtitle template to the
same track. The recording determines when the next word becomes active.
[Resolve 20 New Features Guide, Animated Subtitles](https://documents.blackmagicdesign.com/SupportNotes/DaVinci_Resolve_20_New_Features_Guide.pdf#page=28)

In ASS karaoke, an author chooses syllable boundaries, listens to the
recording and times each piece. This example is an ASS dialogue payload:

```text
{\kf20}mar{\kf45}ket
```

The sweep takes 0.20 seconds across “mar” and 0.45 across “ket”. The fill
can be partway across the ink of a single letter. Plain `\k` instead switches
the whole syllable's fill at its onset. The authored syllable, its clock and
the drawing of the highlight are distinguishable even in this compact
notation. [ASS karaoke tags](https://aegisub.org/docs/latest/ass_tags/#karaoke-effect) · [Aegisub timing workflow](https://aegisub.org/docs/latest/karaoke_timing_tutorial/)

## Which unit is receiving the animation?

An extended grapheme cluster is a Unicode segmentation of source text.
For example, `e` followed by U+0301 COMBINING ACUTE ACCENT is one
cluster. A font may draw `fi`, two clusters, as one ligature glyph.
A laid-out line has another kind of membership, which can change with the
paragraph width. A tool's control labelled *Characters* alone establishes
neither its Unicode segmentation algorithm nor its policy for shared ink.
[Unicode Text Segmentation](https://www.unicode.org/reports/tr29/) · [HarfBuzz clusters](https://harfbuzz.github.io/clusters.html)

Rive makes one such policy visible in its public runtime. The
`glyphCoverage` function averages the modifier coverage of the source
code points that contribute to a glyph. That is an implementation answer
to the case in which a selection edge falls inside the source for one
piece of ink. [Rive text modifier implementation](https://github.com/rive-app/rive-runtime/blob/main/src/text/text_modifier_group.cpp)
