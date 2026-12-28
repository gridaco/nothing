# RFC 0015 — Scripted shots and editable scenes

**Earlier hypothesis.** The [fresh SDK study](../sdk-harness/design.md)
reopens the programming model, runtime, file-writing responsibilities and
implementation choices below. The compatibility suggestion is unratified.

**Proposed for review.** This proposal introduces no file syntax,
executable project content or public API.
[Current Python SDK](../../../sdk/python/README.md) · [Examples and measurements](../scripted-sources-study.md)
· [Precedents](../research/video-editor/scripted-graphics-precedents.md)
· [Blender and scene authoring models](../research/video-editor/scene-authoring-models.md)

## Who owns the next edit?

**The film owns the cut. A script can own the construction of a shot.
The editor plays an accepted result.** A director can hold a place in the
cut with a rough drawing, replace it with a Blender render and trim either
use without changing the script. A second artist can take an editable
scene away and keep working without the generator.

Give Python two independent jobs. It can **author NCF**, and it can
**supply a timed source**. A script that fixes one drawing needs no
provider. A renderer that supplies footage needs no NCF object model.
Both jobs meet in a normal film. The [timeline](../../../timeline/spec/README.md)
owns placements and tracks. [NCF](../../../ncf/DOCTRINE.md) owns the saved
scene. [Nothing](../../spec/render-requests.md) evaluates accepted inputs.

### Choose a script-owned scene for creation

Let an author build objects, keep direct references to them, change them,
compute one property from another and schedule motion. The script owns
this **authoring graph**. Its lifetime can be one call or a whole working
session. Export resolves this richer structure into a normal scene.

| Question | Edit a document | Build a scene |
| --- | --- | --- |
| What does a handle point to? | An owner in one revision of existing source | An object created by this invocation |
| What does mutation do? | Accumulate a proposed patch against the original bytes | Change a private draft or record a local animation |
| What can be expressed? | Edits the target format can retain | Factories, shared parameters, cross-references, calculated layouts, conditional topology and arbitrary code |
| What survives reopening? | The source, including other people's edits and comments | The published values, native relationships and media. Rebuilding the recipe needs its inputs and code. |
| Where can a change land? | A checked write to the selected source | A new take, or an explicitly handed-off editable document |

Making the existing document the only model forces reusable components
and formulas into a format designed for local edits. Making every saved
document a generated scene would sacrifice byte-preserving repairs.
Keep both entry points explicit. They can share property names, units,
diagnostics and typed values. They have different write permissions.

### What an author can rely on

1. **Ownership is a tree. Dependencies form a graph.** A drawing
   has one parent. NCF resolves painting order at each sample, including
   interleaved members of open groups in a rig. Calling a component twice
   creates two instances.
   Sharing a control, referring to a saved scene and copying a drawing
   are three distinct operations. Inserting the same mutable child twice
   requires an explicit choice. For example, two eyes may share a blink
   while keeping separate eyelid corrections.
2. **Read the value you mean.** An authored base value, a scheduled track
   and a sample at time t are distinct. A tween records its target,
   endpoints, timing and release behavior. A relative endpoint resolves
   from the declared starting state. Seeking never rewrites that state.
   Labels and nested cues are conveniences for a shot's local clock.
   Only an explicit editorial edit can change a film row.
3. **Allow computation without serializing a programming language.**
   A label may follow a point, a shadow may depend on a silhouette, and
   a for-loop may make hundreds of drawings. Evaluate acyclic dependencies
   at the requested time. Report a cycle with its dependency chain.
   History needs a defined initial state and replay. Ordinary mutable
   Python is fine during construction. Persistent state from the last
   scrub cannot determine the next result.
4. **Keep handles local.** Published instance keys, where needed for a
   rebuild, belong to the recipe. A child index is valid only against
   the read revision. Avoid synthesizing XML IDs for every object.
   In [the motion draft](https://github.com/gridaco/nothing/pull/197),
   even adding an ID to a group can activate rig vocabulary throughout
   an older scene and give an existing host field a new meaning.
5. **Preserve omission.** In the same draft, adding `opacity="1"` to
   an otherwise open group makes it composite as one unit. Its children
   can no longer interleave with a sibling's. Distinguish an omitted
   value from a value explicitly set to its default.

An immediate drawing style can record a fresh frame with scoped transforms
and paints. An object-oriented style can retain handles and animate
shared values. Either style can produce the same scene. The host supplies
time in both cases. Neither needs a second playback loop.

### Three operations that should feel different

**Build** creates objects and establishes dependencies in a private scene.
**Edit** proposes a change to the authored document at a known revision.
**Sample** reads a result for an explicit time and inputs. A sample may
construct fresh output and populate a cache. It cannot advance a shared
playhead, issue a document edit or implicitly write back a computed value.
This holds even when one program performs all three operations in sequence.

Consider a label following the edge of a folding map.

| Author's intent | What the script retains | When the map changes |
| --- | --- | --- |
| Place a pin where the edge was at frame 8 | A measured point in a named coordinate space | The pin stays put. |
| Attach the label to the edge | A reference to an owner and a rule for finding its edge in the label parent's space | The label follows. Export keeps the relationship if expressible, otherwise it reports the required bake. |
| Let an artist nudge one label | A separate offset on that instance | The label follows with the offset. Resetting it restores the shared behavior. |

A measurement is a value. A binding is a dependency. Reading a number
does not quietly subscribe the reader to future updates. A callback
that performs a measurement again at each sample explicitly supplies
the computation. If its dependencies are opaque, invalidate conservatively.

For a rebuild, identify a surviving instance by a declared key within
its owner. Inserting another label before it must preserve its adjustment.
Reject duplicate keys in that scope. If a key disappears or its binding
becomes incompatible, report the orphaned adjustment and retain it for
review. Never transfer it to the next sibling by index. A temporarily
invisible drawing can still own an adjustment.

Resolve targets explicitly. Active selection and editor mode may help
a host choose an edit target. The resulting operation should still work
headlessly, with two projects open and requests arriving in either order.

## What gets saved

Preserve the most editable representation the author requests. Report
what survives **before** accepting an output.

| Result | Example | Guarantee |
| --- | --- | --- |
| Native scene | A factory makes two eyes and assigns a shared morph | Expand the factory, preserve groups, separate drawings, supported references, curves and controls. Report which dependencies remain live. |
| Sampled scene | A formula produces positions on a declared grid | With permission, bake ordinary keys. State the grid, interpolation and valid interval. Check intermediate times before claiming equivalence between samples. |
| Rendered take | A simulation or external renderer supplies pictures | Preserve time, framing, color and available handles. Pixel output loses internal selection and control edits. |

Flattening resolves **authoring abstractions**. Rasterization trades
away the drawings. These choices have different consequences. A request
for editable output must report an unsupported dependency if preserving
it is impossible. No implicit raster fallback. For example, a changing
number of children may require an explicit bake or a rendered take.

### One writer per result

- **Linked.** The recipe owns its generated take. Keep editorial changes
  in the enclosing composition or scene and expose intentional per-instance
  adjustments as inputs. Save the baseline digest of the published result
  and its dependencies. If someone edits that result, surface the difference
  and stop automatic replacement even when the current writer opened it
  after that edit. Offer an explicit input change or detachment.
- **Handed off.** The artist owns the ordinary scene. A tool may reopen
  it, identify the selected structure and propose a narrow patch. Show
  the diff, validate in context and check the read revision before writing.
  Refuse uncertain ownership. A no-op preserves every byte.
- **Detach one use.** Copy its editable definition and preserve the
  reference base for its assets and controls. Retarget just the selected
  use. If the parent is shared, isolate the path to that use first or
  report why that cannot be done. Detaching footage gives an independent
  media reference. It cannot recover the drawing program.

An arbitrary flattened drawing does not uniquely determine its generator.
Automatic two-way synchronization would have to guess whether an edit to
one eye should change that eye, the component or the shared control.

## The timed source contract

A **source** is the reusable shot. A **take** is one immutable result.
A **placement** is a use. A **request** selects a source sample. The
editor can ask for a particular time even if generation requires a whole
range. One invocation per frame would make a slow renderer unusable.

| Operation | Required information | Observable outcome |
| --- | --- | --- |
| Describe | Source identity and revision, declared dependencies, controls and defaults, available interval, clock, origin, dimensions and supported outputs | The host can compare the requested cut with what can be delivered. |
| Evaluate | Exact source time or half-open range with explicit sample times, resolved controls and their relevant history, output grid, fidelity, color and alpha conventions, seed when used | A candidate scene or timed media with actual coverage, sample mapping, dependency receipt and diagnostics. Failure or cancellation leaves the accepted take untouched. |
| Accept | Validated candidate, expected link and project revisions, current placement requirements | Publish one complete generation locally. A stale job can populate a cache but cannot change the active link. |

The first trial concerns picture. A future audio source supplies half-open
sample ranges on its own clock. The picture callback cannot advance audio.

Use the existing [in-point rule](../../../timeline/spec/README.md#in-point)
and [sequence clocks](../../../ncf/spec/sequences.md). At 24 fps, consider
two uses of a shot containing 30 fps footage starting at file number 1001.

```text
#timeline 0.9
composition fps 24/1 size 160x96
[0,6) V1 shot.nothing
[6,12) V1 shot.nothing in 2
```

| Film frame | Source time | Constant-rate picture, zero based | External number |
| ---: | ---: | ---: | ---: |
| 2 | 2/24 s | 2 | 1003 |
| 5 | 5/24 s | 6 | 1007 |
| 6 | 2/24 s | 2 | 1003 |
| 11 | 7/24 s | 8 | 1009 |

Frame 6 belongs only to the second row. Its sample can reuse frame 2's
source work. A different parent effect can still make their final pictures
differ. For variable-rate media, use the containing presentation interval.
Never round through an intermediate frame clock.

Direct, forward and backward requests must agree for pinned inputs.
Simulation may replay from a known start, restore a valid checkpoint or
bake a range in order. Two identical current turns with different earlier
motion can leave different hair positions. Retain the input curves through
the in-point. Under the motion draft, saved performance inputs belong on
the sequence **directly** referencing the rig. Inserting a wrapper between
them changes the binding. Bare timeline rows carry trims.

### Refresh without losing the cut

Use a normal scene with a timed reference as the first placeholder.
It can show an authored slate before generation. A recipe is optional
authoring information outside the playback path. Opening, seeking and
exporting a film never launch project Python on their own. An author
explicitly runs or enables a trusted producer. A separate process alone
provides no sandbox.

In an enabled live session, a file change can request a fresh preview.
While scrubbing, keep only the newest outstanding request for that view.
Label previews with the input revision they used. A late completion
cannot replace a newer preview or accept a take. Export pins its chosen
revision for the entire job. Use the same evaluator for a one-off batch
and a warm authoring session.

1. Resolve current uses and requested handles. Stage a fresh, immutable
   generation with its referenced resources. A numbered sequence may be
   intermediate input to a producer that delivers a supported movie.
2. Validate every required interval, presentation time, viewport, media
   profile and binding. A missing interior frame or a shorter take needs
   a diagnostic. Preserve the cut and last good version. A wrapper can
   legitimately go transparent outside its duration, so syntax validation
   alone cannot establish promised coverage.
3. Preflight the staged project. Compare the previously accepted digest
   and recheck relevant inputs, link and placements at publication.
   The atomic switch of one reference commits the new take on disk.
   A failure before that point leaves the old film intact. If an existing
   session then fails to reload, label it as still showing its earlier
   revision. Preserve the old generation while any snapshot, export or
   retained version needs it.
4. Report the accepted result, pending changes or a failed refresh.
   Reopening without the worker uses the accepted take. An exporter
   requesting a pending result must wait or fail. It must never claim an
   older take satisfies that request.

| Identity | Purpose |
| --- | --- |
| Recipe and sample key | Reuse computation across placements. Include producer and dependency versions or digests, declared inputs and history, exact local time or range, seed, output and fidelity. Include a parent clock only when explicitly bound. |
| Artifact digest | Identify the actual bytes and dependency closure. Accepted takes travel with the film. Only disposable work and previews may be evicted freely. |
| Session, revision and request | Decide who may accept or display a result. Keep editorial placement and downstream effects in the composed picture's identity. |

Moving a cut can reuse source samples. Changing a dependency at the same
path invalidates dependent samples. Changing one shared definition can
damage several disjoint intervals. Follow the [reload contract](../../spec/host-protocol.md#live-project-reload).
If external reads or randomness cannot be tracked, allow an explicit
render and pin its bytes. Disable automatic recipe reuse for that job.

## Python and the native engine

**Distribute as `libnothing`. Author with `import nothing`.** A script can
use a local alias such as `import nothing as nt`. The engine's name need
not appear in a scene recipe. The [published alpha](https://pypi.org/project/libnothing/0.0.1a1/)
used the earlier editor import. The [first authoring SDK](../../../sdk/README.md)
supersedes the proposed compatibility import. From dev22 use
`from nothing.editor import Project` for the single native editing
implementation. [Packaging work](https://github.com/gridaco/nothing/issues/199).

**Choose a standalone Python authoring layer with a native execution
boundary.** The existing [Python package](../../../sdk/python/README.md) calls
the CLI and uses POSIX locking.

| Choice | Benefit | Cost and decision |
| --- | --- | --- |
| All semantics in Python | A self-contained install for every operation | A second interpretation of timing, rig history, media, source patches and rendering would need permanent parity testing. Reject. |
| Bind the whole engine | Fast repeated in-process calls and potential buffer sharing | Couples authoring to native builds, device lifetime and host Python compatibility. Requiring engine objects also constrains the construction graph. Defer. |
| Python construction plus batched native operations | Author, compute, test recipes and emit a draft without an installed Nothing engine. Reuse native behavior for checked operations. | Requires runtime discovery and capability checks. Accept this cost at validation, project edit, sampling and rendering boundaries. |

Use the [NCF type model](../../../ncf/spec/type-model.md) for structural
names and authoring hints. Derive types, units, defaults, owner constraints
and keyability for both editor and Python tooling from shared descriptions.
Retain the distinction between a declared default and its presence in a
particular file. Hand-design the operations for composition and sampling.
A draft can be produced offline. Only the
native reader can attest to Nothing acceptance. Missing or incompatible native
support must give an actionable error before changing project source or
accepting a take. Offline drafts remain writable. Match capabilities
such as the supported NCF features and batch operations before submitting
work. A Python package version alone cannot describe a separately installed
engine.

Send one candidate or edit batch across the boundary. Keep the
[format reader](../../format/README.md) responsible for source semantics
and the [engine](../../engine/README.md) responsible for sampled results.
Start with existing CLI capabilities. Compare a persistent worker before
introducing a binding. If repeated measured workloads still miss their
interactive target due to transport or copies, test a narrow optional
binding for the affected operation. Reuse the same cases and diagnostics
across transports. No per-property process launches in the proposed builder.

## Evidence for adoption

- **Construction and handoff.** Use the [two-axis study](https://github.com/gridaco/nothing/issues/198)
  on both Arcade and a folding map. Build from reusable controls, emit
  ordinary drives, products and targets, then reopen without the generator.
  A corner change of (+8, −8) contributes (+2, −2) at the half-by-half
  sample. Blink contributes once. Move the inserted column from ¼ to ⅓
  with one number changed. Keep another artist's correction and comment.
  Refuse incomplete grids and unrelated consumers of generated helpers.
  Revisit syntax if exchanging required membership proves essential.
- **A second kind of edit.** The [mesh attachment study](https://github.com/gridaco/nothing/issues/200)
  exercises rebinding from saved drawings, distinguishing generated
  correction from artist offsets and repeating a repair with zero changes.
  Keep special-purpose helpers provisional until distinct examples agree.
- **External generation.** Repeat the two cuts above, replace a slate with
  a movie, then interrupt the next refresh. Reopen with the producer
  absent, seek in both directions and export a pinned generation during a
  later refresh. Record actual reuse separately from pixel agreement.
  This tests the source refresh portion of the [original release criterion](0005-video-editor-v1.md)
  using an ordinary movie as the handoff.

The first decision is ownership and observable behavior. A public callback
ABI, live execution inside playback, a new grid element and a persistent
graph file format all need further evidence.
