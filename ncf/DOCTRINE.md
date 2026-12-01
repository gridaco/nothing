# .nothing Level 1 design doctrine

**Basis for the [first Level 1 review draft](spec/README.md).** The gradient
stop and road casing cases establish local animation ownership and independent
strokes on shared geometry. Use unresolved cases, including selectors over reflowed lines and
geometry branches, to review the principles as the draft evolves.

## What a document represents

`.nothing` is the ASCII (textual) representation of instructions for the n0
(“nothing”) graphics engine. It describes the geometry, paint, layout,
composition, sound, and timing of an editable scene. A still illustration
uses the same model as a video shot, with no inputs changing over time.

Level 1 is designed for direct control over a particular asset. Its styling
and component instances are **already flattened**. A producer resolves
cascading styles, shared style tables, and component overrides into locally
owned values before writing the document. That leaves an artist free to
change one paint in one shot. Explicit references to images, footage, and
nested compositions remain useful. Each placement owns its timing and
position within the parent composition.

A video editor consumes and produces this scene description. The format
owns the facts needed to edit a shot and sample it at an instant. An editor
owns the workflows that discover or generate those facts. For example, it
can align an interview transcript to speech and save the resulting words
and timing as ordinary text and keys. Use a finished movie as a source
when the intended edit is to its framing or timing.

## Authorship and ownership

**The text is the source for both authoring workflows.** Agents and people
can patch it directly. Designers primarily manipulate the scene through a
visual editor. Both workflows should preserve the source: opening and saving
without an edit preserves every byte. Changing an existing key patches its
value, and reopening the document reproduces the edit.

**Authoring intent lives physically beside its owner.** A gradient stop
owns its offset and the keys that animate it. A selection in the viewport
can lead through a group or mask to the particular paint the artist wants
to change. Once the artist selects that paint and its property, the editor
can trace the edit to one location in the source. The editor chooses the
gesture. The format supplies the unambiguous target.

**Preserve the parts that people edit independently.** A boolean keeps its
operands, a text object keeps its copy and spans, and a fill keeps its
ordered paints. Two descriptions may draw the same frame but respond
differently to the next edit. Moving a circular operand should move the
cutout and leave the artist free to change its radius afterward.

**Make membership explicit.** Nest operands inside their operation and attach
modifiers to the element they affect. Order has a meaning within that scope
when the operation calls for it. In a subtraction, the first operand is the
region to cut. In a masked group, the mask applies to the assembled group
whether its declaration appears before, between, or after the drawables.
An artist changes membership by moving an element into or out of its owner.

## Learning the format

**An author should be able to predict how to write a new combination.**
Design for a person or language model working in plain text. Use familiar
terms and explicit ownership. Apply the same spelling, nesting, and scope
rules wherever the same concept appears. A shorthand that saves characters
can still cost the author another rule to remember. Count that cost when
reviewing abbreviations, aliases, implicit targets, and exceptions.

Aim to teach Level 1 in a self-contained authoring guide of roughly 10,000
tokens or fewer, suitable for `llms.txt`. The guide should cover the
vocabulary and rules needed to compose advanced work as well as common
edits. Use the token budget to judge the format's learning curve. The full
specification can give evaluation algorithms and edge cases the space they
need. Linters, schemas, and completion tools can check an author's reading
of the rules. The source and the guide should make that reading possible
in a plain text editor.

**Test with an example the guide has never shown.** Teach animation on a
gradient stop, then ask an author to animate the width of the second of two
strokes. Can they place the track, predict which stroke changes, and patch
one key using the same rule? If they need to look up a stroke-specific
example, identify the missing rule or simplify the syntax. Apply this test
when a proposal adds expressive power as well as when it shortens an edit.

## Rendering operations and their syntax

**Geometry and appearance are orthogonal.** A path defines a contour.
Stroke width, alignment, caps, and joins turn that contour into an area.
An ordered stack of paints gives the area its appearance. A highlight can
move across a steady base color while one width track controls the whole
stroke. Editing a vertex changes the contour for both paints.

**Keep syntax as flat as ownership allows.** Introduce a level of nesting
when it establishes a scope, an operation, or an independent edit target.
A gradient needs somewhere to own its stops. An unstyled passage can sit
directly inside its text element.

**Give each operation one meaning and one canonical spelling.** Adopt an
SVG name when its semantics agree. Combine variants when their structure
and evaluation rules agree and the shared form is practical to edit.
Specify defaults, units, coordinate spaces, and evaluation order wherever
they affect the result.

**Choose operations that compose.** Define a primitive in terms that hold
across production techniques. For example, selecting a laid-out line needs
text-specific semantics because changing the available width can change
which words belong to the line. A typewriter reveal is a useful case for
testing how text selection and timing work together.

## Animation and evaluation

Appearance, geometry, and sound properties are animatable by default. A key
uses its property's type, units, and range. The type determines how values
interpolate or switch. Each exception needs an explicit reason, particularly
when an edit would change a clock, replace a resource, or alter the tree.

Use animation to test how finely an operation should be exposed:

1. **Independent control.** What would the artist key, and what should stay
   shared? Which values would otherwise have to be kept in sync?
2. **Practical need.** In what concrete authoring task does that control
   matter?
3. **Cost of expression.** Write the competing representations and make the
   next edit in each. Does the independent target save enough repeated work
   to justify the syntax and choices it adds? Two explicit elements can be
   easier to read, select, and animate.

A road illustrates two levels of independent control. The casing and center
are separate strokes on one contour. Widening the casing changes one stroke.
Moving a bend changes the contour once and both strokes follow. Several
paints within either stroke share its width. Illustrator's Appearance
panel uses the same term for independently editable strokes on one object.
[Illustrator multiple fills and strokes](https://helpx.adobe.com/in/illustrator/desktop/paint-and-fill/learn-painting-basics/create-multiple-fills-and-strokes.html)

**Resolve the scene at an explicit time.** With the same document,
resources, and environment, seeking directly to an instant should produce
the same result as playing to it. Preserve whether an artist pinned a key
to a frame or to an exact time. Each nested composition retains its local
timeline, and a placement maps parent time to source time for both picture
and sound.

## Evidence for a design decision

**Study relevant predecessors before making any Level 1 design decision.**
Start with a concrete authoring question. For a stroke, ask what happens
to a casing and its center line when the artist keys a bend in their
shared path. Use that same edit to compare how each system represents the
path, which values the artist can change independently, and which edits
require duplication or a workaround.

Choose predecessors by the question. SVG and HTML/CSS are useful for
painting and layout, Figma and Rive for editable graphics, and After
Effects, Apple Motion, and Blender for animation authoring. OpenTimelineIO
and OpenUSD are further references for timing and composition. Cite the
relevant specification section, public SDK, implementation, or documented
authoring workflow. An existing study can supply this evidence. If the
search finds no close precedent, record where you looked and what remains
unknown.

Record what each approach makes easy and where its limits appear in the
example. Distinguish a documented design rationale from a trade-off
inferred from behavior. Then apply this doctrine to the findings. Adopting
an existing model, adapting it, or introducing a different abstraction
each requires the same justification: show how the choice serves the
artist's edit and what it costs in the source.

Every addition should have a small authored example, an observable result,
and an expected source patch for a concrete edit. Exercise it alongside
another primitive. Two overlapping shapes under group opacity expose a
compositing decision that a single shape cannot reveal.

SVG interchange is the first milestone. The existing Grida renderer supplies
precedents for visual semantics. For each conversion, account for the
rendered result and the editing relationships that survive it, and identify
any loss. Copying one shared SVG gradient into two fills can preserve the
picture while changing what happens when the artist edits a stop.

During review, an idea can **ratify** an existing principle, earn
**promotion** into the doctrine if it guides decisions across primitives,
or be **dropped** with a reason. A rule specific to one primitive belongs
in its specification. When two readings imply different behavior, keep the
**question open** and write the smallest case that distinguishes them.
