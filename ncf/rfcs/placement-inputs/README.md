# What can one placement change in a shared scene?

**Problem statement accepted for internal review · 17 December 2026.**
A format decision is deferred. No change to Level 1 or Level 2, no
reserved syntax and no commitment to a later level.

> Can a recipient supply a new value to one use of a shared drawing,
> reopen the film without the original authoring tool, and still inherit
> the artist's next edit to the drawing?

[Two signs](departures.nothing) · [Shared artwork](sign.nothing) ·
[Precedents](precedents.md) · [Level 1 doctrine](../../DOCTRINE.md#what-a-document-represents)

## The next destination

A station film shows **EAST HARBOR** and **EAST QUAY** at the same
instant. Each sign centers the entire line. The designer owns the
type, the route mark and the entrance motion. The producer supplies
the destination.

After delivery the producer needs **EAST WATERFRONT** on the right.
Quay must remain available. The designer subsequently slows the
entrance once. Both signs should inherit that change. Reopening the
film should preserve the new destination, the shared timing and the
ability to change the right sign again.

The decisive detail is whether the producer needs to keep **both**
the local value and the link to future artwork. An author who can
regenerate both signs has a good solution already. A producer with a
finished, approved version may actively want to sever the link.

## What works today

A function can accept names, colors, other drawings, even a database
query. It can change the number of children or choose an entirely
different design. The producer resolves those choices and writes normal
editable scenes. The function and its arguments belong to the authoring
source. A recipient can edit the result without recovering the function.

Level 1 has no general component declaration, variable environment
or expression language. It does have a way to keep a choice alive. A
[parameter](../../spec/parameters.md#the-range) is a named morph with
both bounds and no drive, combine or spring writing its weight.
A [saved performance](../../spec/performances.md#saved-performances)
on a referenced scene can set that number or a track in source time.
It can also delay the plays of a named action. The assignment belongs
to that placement. It stops at the immediate reference. A matching
host value takes precedence at sampling time.

The [shared sign](sign.nothing) uses a [pose](../../spec/poses.md)
to turn a number into a choice between two prepared text groups.
Saved performances also let [two uses of a portrait](../rig-primitives/performers/README.md)
perform differently while an edit to the artwork reaches both.
The [parent](departures.nothing) contains the following second use.

```xml
<sequence href="sign.nothing" begin="0f" dur="48f" source-start="0s" translate-x="488" translate-y="16">
  <performance inputs="destination=1"/>
</sequence>
```

Change `1` to `0` to show Harbor on the right. The same technique can
select prepared colorways or illustrations. A selector cannot spell an
unforeseen word. [Morph targets](../../spec/shape-keys.md#what-a-target-may-set)
can change geometry and other continuous properties. They cannot
supply literal text, a color value or a file reference. A
[held text key](../../spec/text.md#content-and-ownership) changes
authored copy over time. Both uses here sample the same source time.

## What the experiment showed

The standalone preview and the native renderer both reproduced these changes. The
drawing runs at 24 fps. Compare the two halves at frame 8 and return
to it after frames 16 and 4. A parent generated with the private
Python SDK gave the same preview PNGs as the handwritten parent at
all four samples. That comparison used the same linked sign.

| Edit from the original unless stated | Left | Right |
| --- | --- | --- |
| Change the second input to 0 | Harbor unchanged | Harbor |
| Change it to 2 | Unchanged | Still Quay, because the weight clamps to 1 |
| Move the end of the entrance in the shared file from frame 8 to 16 | Text 8 units lower | Text 8 units lower |
| Copy the sign, replace QUAY in the copy and redirect the second use | Harbor unchanged | Waterfront, still centered |
| Then slow the entrance in the original only | Text 8 units lower | Keeps the old timing |

Both readers refused the literal assignment `destination=WATERFRONT`.
The control expects a number.

At frame 16 the two timings give the same picture. Checking only a
settled title would miss the lost relationship. Applying the timing
change separately to the copy repairs this revision. The next edit
still has two owners. [Repeat the comparison](#reproduce-the-comparison)

The artist could add Waterfront as a third prepared group in the shared
file and extend the selector range. This keeps the entrance shared and
works well for a maintained catalog. Every new destination then requires
a change to the artist's file. The unresolved case is a recipient who
can only edit the film that uses it.

## Where should a value live?

| Job | Smallest existing answer | What the recipient keeps |
| --- | --- | --- |
| Generate a hundred localized titles | An authoring function with ordinary arguments | Editable titles. The generator owns bulk revisions. |
| Share an entrance and choose from a fixed menu | A bounded parameter and prepared parts | One drawing with independent saved selections |
| Supply a new label in a separate area | Place the shared artwork and draw the caption in the parent | A local caption. The parent owns its placement and timing. |
| Protect a booked version from later changes | Copy and redirect its source | An intentionally independent edit |
| Supply new words **inside** a shared line that must keep reflowing | Generate the complete line again or revise a copy | The current result. An independent file loses future revisions to the shared line. |

For the third row, an author can measure and position two separate
objects to match a particular frame. Changing the type later can
invalidate that measurement. One centered line preserves the
relationship between the prefix and the destination.

## The middle ground

**Keep construction in the authoring tool.** The
[flattening rule](../../DOCTRINE.md#what-a-document-represents)
allows explicit references between scenes. It asks the producer to
resolve component overrides and styles into locally editable values.
An editor can expose a form over a template, keep its bindings in the
authoring project and materialize ordinary scenes on delivery. This
works whenever the authoring project travels with subsequent revisions.
A recipient with only the delivered scenes cannot rely on that form.

**If the relationship must travel in the film**, the smallest open
question is whether a drawing could deliberately expose *one literal
text value* for a placement to supply. The drawing would still own
layout, appearance and motion. The caller would own only the supplied
copy. This would extend the current contract even if it resembled a
saved performance. Existing readers have no such interpretation.

An explicit input on a reference and a variable shared across a document
solve different problems. The signs need neither free access to internal
nodes nor a global lookup scope. Arbitrary expressions, inherited styles,
lists, child slots, shared variables, media substitution and nested
forwarding each need their own use case. Even color deserves a separate
comparison with prepared variants and ordinary paint edits.

This distinction has a local precedent. The earlier
[.n0.xml parameter study](../../../docs/wg/format/n2-xml-component-parameters.md)
resolved typed arguments before rendering. Its
[social post](../../../fixtures/test-n0-xml/examples/social-feed/post-card.n2.xml)
takes the author's name and avatar color as values. A separate slot
accepts the caller's media. A linker can do that work while keeping
the delivered picture simple. The [migration notes](../../docs/n2-xml-migration.md)
explain which links and edit identities an ordinary flattened delivery
loses. None of that older syntax belongs to Level 1.

## What would justify reopening the format?

The example demonstrates a trade-off. It does not establish that a
production needs a new file feature. A deciding handoff would identify
a recipient who needs the link after the generator is gone. Compare the
same revision with a shared plate and local text, a prepared menu,
regeneration and a detached copy. Keep the simpler route if it preserves
the required edit.

A future proposal would need to account for the following cases before
choosing a spelling or a format level.

- **Locality.** Supply an unforeseen destination on the right. Keep
  Harbor and Quay available. Change the shared entrance once, save,
  reopen, seek and confirm both copies still follow it.
- **Reset and identity.** Distinguish missing input, an empty string and
  an explicit value equal to today's default. Change that default. Reset
  one use. Reorder the source spans or remove the exposed value. Show
  how the editor finds the right owner or reports a broken assignment.
- **Layout and time.** Try longer copy, mixed scripts and a font
  replacement. Explain what happens when the same span has held keys,
  when a host supplies a value and when the scene is itself nested.
- **Interchange.** Identify the source patch for each edit, including
  text escaping. Show what an older reader sees, what a flattened
  export loses and which behaviors an independent reader can verify.

[After Effects, Rive and the other precedents](precedents.md) separate
these decisions in different ways. After Effects is closest to the
shared title edit. Remotion is closer to a function that generates each
version. Neither requires importing its entire programming model to
answer the handoff question.

## Reproduce the comparison

From the repository root, prepare the [font fixtures and preview](../../tools/ncf-preview/README.md#first-build).
With Python and Pillow installed, run the [study check](check.py).
It uses temporary copies and the preview's bundled PT Serif Bold.

```sh
python3 ncf/rfcs/placement-inputs/check.py ncf/target/debug/ncf-preview
```

The optional `--nothing runtime/target/release/nothing` repeats the comparisons with
a matching native build, a temporary font binding and a graphics adapter.
The checks compare revisions inside each reader. They make no claim of
pixel identity between different renderers.
