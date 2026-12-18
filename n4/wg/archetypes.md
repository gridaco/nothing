# Archetypes and primitives

**Standing architecture review · proposed method.** This record spans
scene authoring, film time, evaluation and host integration. Its lifetime
is independent of any SDK release, language binding or domain library.
The [governing specifications](../spec/README.md) remain authoritative.

The [foundation study](archetype-study.md) develops the proposed rules
against an [index of changes and counterexamples](archetype-index.md)
covering the production and SDK ledgers.

Read the [Ring 0 decisions](ring-0.md) and [Ring 1 capability map](ring-1.md)
for the current decisions. The [M11 review](sdk-harness/foundation.md)
repeats the comparison after the six M10 experiments and revisits each
heading. These records apply independently of the disposition of any
domain library.

An **archetype** describes a recurring relationship and the rules that
survive a change of subject or implementation. A **primitive** is a
specific operation or representation that an owning system supplies
to uphold a rule. A domain library may combine many primitives. Removing
every optional library should leave the meaning of a saved document,
a time address and a request intact.

## Layers of meaning

| Layer | Design question | Example |
| --- | --- | --- |
| Values and identity | Which things are distinct, in which units and scope? | Time in seconds, a frame on a named grid, an occurrence path, an authored property and a revision |
| Archetypes | What relation must hold through an edit, seek or handoff? | Two occurrences of one source can request different local times without changing that source. |
| Primitives | What concrete construct maintains the relation and who owns it? | A timeline row records a start, exclusive end and in-point. The evaluator maps a parent request through that row. |
| Domain vocabulary | Which decisions do practitioners routinely make together? | Assemble chapters, slip an interview, expose a drawing for two frames. |
| Production | What is specific to this work? | Keep the arrival visible for nine frames and let the background pan continue. |

These are distinctions for design. They imply no dependency on a shared
base class, common serialized graph or particular execution engine. A
primitive can already exist in an authoring format even when a particular
binding cannot reach it. An archetype can describe more than one primitive.

## What the foundation review must protect

1. **Identity and scope.** Distinguish a definition from its occurrences,
   the selected property from its evaluated value and a captured revision
   from the current working copy. State what survives serialization.
2. **Units and boundaries.** Give every address its coordinate system or
   clock. Specify where conversion happens, what is excluded at an end,
   and whether the answer is exact or a selected discrete sample.
3. **Authority.** Say which rule belongs to a format, which is calculated
   by an evaluator and which requires the right to change accepted work.
   A convenience function acquires no additional permission.
4. **Observation and failure.** State what a second author can verify
   without privileged access. Identify lost distinctions, missing inputs,
   partial effects and recovery. A first picture rarely settles the rule.

## Cases for a separate design pass

These are evidence for the questions above. The global set of archetypes
and their boundaries remain open. Similar words in a domain ledger carry
no vote here.

| Candidate relation | Rule to test across subjects | Existing primitive or authority | Counterexample |
| --- | --- | --- | --- |
| An authored address selects a value | A frame key and a seconds key can agree today and diverge when the rate changes. Try a gradient stop and a camera property. | NCF [key addresses](../../ncf/spec/animation.md#key-addresses) and [local ownership](../../ncf/DOCTRINE.md#authorship-and-ownership) | At 24 fps frame 12 and ½ s coincide. At 30 fps frame 12 is 0.4 s. Rewriting both as seconds destroys the distinction. |
| A placement maps time | Restrict the parent request to the occurrence's active interval, then derive the local time. Check nested compositions and reused artwork. | [Timeline in-points](../../timeline/spec/README.md#in-point) and [NCF sequence evaluation](../../ncf/spec/sequences.md#resolving-a-composition-at-time-t) each define their own clocks. | Rounding a local instant to an authored key frame can change a comparison. A source can have multiple simultaneous occurrences. |
| A source supplies a sample | Distinguish an address, work done to answer it and the returned result. Try an independent still and a history-dependent simulation. | [Native requests](../spec/render-requests.md#sources-and-samples) identify a snapshot and time. The [Python trial](../../sdk/python/README.md#ask-for-source-frames-in-any-order) invokes the caller for each request. | Two requests at one time do not establish one computation, identical results or safe caching. |
| A dependent follows its host | Preserve a locator and resolve it against the changed host. Compare a pointer on a box and a waypoint on a contour. | [NCF attachments](../../ncf/spec/attached-drawables.md#hosts) define available geometry and [compositing scope](../../ncf/spec/attached-drawables.md#order-and-compositing). | A copied position can match every initial frame and fail after a single width edit. An independently painted sibling may inherit different opacity. |
| A revision can be captured and later accepted | Keep an earlier result intelligible after a new candidate exists. Separate constructing a candidate from selecting it. Compare a drawing revision and a host picture. | [Source-preserving edits](../../ncf/spec/README.md#source-preserving-editing), [snapshot identity](../spec/render-requests.md#sources-and-samples) and [host generations](../spec/host-protocol.md#control-and-pictures) protect different boundaries. | Freezing references does not pin the files they name. Rejecting a stale preview does not by itself implement durable approval of a take. |

## How the record evolves

- Start with two different subjects and one change that can expose a
  mistaken equivalence. Write the inputs, result, invariant, refusal and
  counterexample in terms independent of a package.
- Try explaining the behavior using existing relations. If composition
  suffices, document the derivation. Leave an unexplained case visible.
  A new candidate needs a rule that fails independently.
- Identify existing primitives, gaps in access and genuine semantic gaps
  separately. Route a missing binding to the binding owner. A change in
  file meaning goes through the [format and compatibility process](topology.md#the-saved-film)
  with old inputs and a conformance case.
- Ratify a rule only in its owning contract. Link the rule, tests and
  decision here. Preserve the superseded rule and describe what existing
  files or callers would observe. Revisit on a counterexample even when
  no new library is planned.

A domain experiment may supply a counterexample. Its adoption, popularity
or retirement cannot silently change the foundation.
