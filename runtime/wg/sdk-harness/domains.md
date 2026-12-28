# How domain libraries grow around libnothing

**Domain review v1 · Ratified for internal alpha use · 16 December 2026** · [Full inventory](inventory.md) · [Decision ledger](domain-ledger.md) · [Promotion review](promotion-01.md) · [Precedents](../research/video-editor/domain-apis.md)

Use the [six SDK decisions](design.md#six-decisions-for-every-proposal)
for each operation. This document supplies the domain-specific tests for
ownership, reuse and support. The [film and animation families](film-animation.md)
are ways to find jobs. Their labels carry no promise of a module.

The [ring review](rings.md) records how a dependency boundary and a
tool's maturity can change independently. The [station walkthrough](station.md)
removes the outer helpers while preserving the original consumer jobs.

**Let a filmmaker speak in shots, an animator in exposures and a rigger
in poses.** A good library makes those choices explicit and gives the
author a useful result they can keep working with. A third party should
be able to write that library with the same published tools as a first
party.

The [trial](trial-01.md) has four public names under `import nothing`.
Treat them as a starting point. A small primitive surface is useful only
while it lets people build the next library.

## How to choose a promotion

1. **List the work first.** Read the [combined inventory](inventory.md)
   across the whole production, including jobs an outside tool already
   handles well. Record the term and the change the user must be able
   to make. Preserve conflicting examples under the same words.
2. **Select one promise.** Find two concrete uses or a decisive
   counterexample. State the inputs, output and the action the caller
   retains. Remove the helper and compare the remaining public steps.
3. **Locate the responsibility.** If the missing guarantee requires a
   format rule, an evaluator answer or a host decision, bring the smallest
   failing case to that owner. If known operations suffice, try a recipe.
   Propose sharing when unrelated consumers repeat the consequential work.
4. **Ratify the scope of the trial.** Name the change that should get
   easier and the failure that would disqualify the helper. Vote separately
   on each operation. Compare independent authors before adopting a shared
   contract. Public support and distribution have their own review below.

On a tie, prefer a proven second edit, then reuse across distinct workflows,
then fewer dependencies. Preserve the smaller alternative. A failed
handoff cannot be offset by the number of happy paths.

The nine proposed browsing families remain useful search terms. Editing,
Footage, Graphics and layout, Animation, Rigging and deformation, Titles
and captions, Data visualization, Compositing, and Rendering and delivery
can all lead to the same operation. There is no quota per family. Global
[archetypes and primitives](../archetypes.md) have independent review
and lifetime.

## What belongs at each level

Take the distinction between a creator's word, an operation and its owner
from the [Via ledger](https://github.com/softmarshmallow/via/tree/main/docs/ledger).
Use it to discover common operations across films. Keep the operational
meaning in the [authoring and sampling contracts](../../../sdk/python/README.md).

| Level | Example from the sign | Example from a character shot |
| --- | --- | --- |
| Production choice | The amber Harbor sign and route colors | How the fringe crosses the cheek |
| Domain concept | A progress meter | A pose grid |
| Operation to explain | Attach the dot so a width edit moves it | Revise a pose without erasing another artist's correction |
| Mechanism available to an author | Rectangle, width keys and an attached circle | Python arithmetic today. Reading and preserving a received rig is still a gap. |

The operation is a way to classify a need. It earns no automatic place
in the SDK. The same display may use several operations. File a row by
the one whose failure would break that particular promise.

This also leaves authors free to choose a mental model. One library can
record cues in story order, another can keep a graph of poses, and a third
can return a value from a function. Each must explain the handoff. When
two artists can revise the delivered file, regenerating from the first
author's recipe alone can lose the second artist's work.

## Start with what the author can take away

| Operation | What the author keeps | What remains possible |
| --- | --- | --- |
| Calculate a layout, a cue sheet or pose weights | Ordinary values with explicit units and identifiers | Inspect, replace or use the calculation without NCF or a renderer. |
| Add a meter to an existing `Scene` | A handle to the width track | Revise that part, add a pin and choose when to freeze the whole drawing. |
| Build a self-contained title | A frozen `Drawing` if the format can carry every required edit | Save, render or hand off the revision. Reopening restores only relationships encoded in NCF. |
| Hold a pose for two frames | A `Source` with a stated clock and repeat policy | Wrap the source again. The same operation can address outside pictures. |
| Lay out a cut | A sequence of placements, with the writer chosen separately | Inspect timing before preparing media or touching a project. |

Prefer the smallest of these results that survives the next required
change. If the author wants to draw into a scene, take it explicitly.
If a convenience creates the whole scene, say so. Never assume a current
document, an ambient clock or permission to publish a revision.

Three [precedents](../research/video-editor/domain-apis.md) suggest
concrete tests. Following Seaborn, try adding the same graphic to a scene
someone else owns. Following Compose, rebuild one styled component using
only the public layer below it. Following Remotion's caption example,
let the author inspect the timed words before committing to any typeface
or drawing method. A library can be useful even if it draws nothing.

### Example of a higher-level promise

For [J10](jobs.md#j10-add-a-view-to-a-turning-head), the rigger wants
to add a column of views and later move it from ¼ to ⅓. A useful pose
library could take the axis samples and return the contributing pose IDs
and weights. It can compute them with ordinary Python. The artist can
inspect which four poses affected the cheek before asking for a drawing.

On the original 3 × 3 grid, before inserting a column, a (+8, −8)
correction in the upper right contributes (+2, −2) once at (½, ½).
The library can own that math. Keeping both artists'
ear and fringe corrections across a reopen requires stable authored
correspondence and a way to revise received work. A successful blend
alone warrants no claim about that handoff. Record the missing operation
separately, including what should happen when a drawing is absent.

## Decide who can keep the promise

1. **Identify the consequence.** “Delay the second entrance without
   moving the exit” can be tested. “Add motion tools” cannot.
2. **Try a normal Python function first.** Put an opinionated choice of
   style or workflow in a project. Show the whole implementation, including
   validation and the second edit. Keep existing tools available as controls.
3. **Extract a domain library when the same decision recurs.** Own the
   vocabulary, algorithms, defaults and useful diagnostics of that domain.
   Keep the result usable by authors who prefer a different style or
   producer. A library may be a complete product in its own right.
4. **Escalate a missing capability to its owner.** Ask what a stranger
   cannot implement through supported operations. A missing writer for
   representable NCF data is a different problem from a missing format
   relationship, a placed runtime measurement or authorization to accept
   late work. Record a minimal failing case for the relevant owner. Keep
   the rest of the domain outside that request.

A provider can prepare assets. The film chooses placement and accepts a
revision. Nothing owns native evaluation. A library may calculate arbitrary
values without acquiring any of those privileges. No special registration,
private imports or parallel evaluator are needed for the three
[experiments](domain-trial-01.md).

## Make the next edit the design test

- **Remove the helper.** Show the equivalent public operations or identify
  the exact gap. If using the primitives directly is clearer, keep a recipe.
- **Replace one choice.** Change the pointer design without replacing the
  bar, or switch a drawing source for numbered plates. Check what survives.
- **Move the operation.** Holding the take before a cut and holding the
  cut after placement can pick different pictures. Name the clock, origin,
  endpoint and any history or repeated work.
- **Interrupt it.** Fail the second input after the first mutation. Say what
  remains in the scene, what can be retried and whether the accepted version
  stays usable. Test the promised recovery.
- **Reopen it.** If the contract promises editable text, ask a recipient
  with only the delivered assets to change a word. If the contract promises
  pixels alone, check the pixels. Avoid imposing a second job.

## Separate reuse, ownership and release

Anyone can start an isolated trial, including one with invented inputs.
For promotion to a shared library, look for two independently motivated
consumers that shape the same guarantee. Multiple camera angles, replays
or two variants of a brief can sharpen tests. Count their shared origin once.

Before proposing a supported library, record the two consumers, the
smaller alternative, the consequential edit and a failed attempt. Have
another author use just the documented entry points. Give the owning
module tests for defaults, failure and compatibility, and identify who
will maintain them. For time-dependent behavior include scrambled seeks
and the last legal sample. For handoffs test what the recipient actually
gets. An unsatisfied obligation remains visible in the ledger.

**A package boundary is a separate decision.** An optional dependency,
independent release cycle or distinct maintainer can justify a separate
distribution. Start with an ordinary importable module. Keep domain
dependencies out of the base install. A need for native speed requires a
matched comparison of the same operation and output. It need not decide
the Python interface.

A popular library can stay a library indefinitely. Consider adding a
primitive only when an invariant needs one shared authority or independent
libraries cannot meet the same requirement through the current surface.
A correctness defect in an existing promise can be fixed immediately.

## Maintain the record

Use the [domain ledger](domain-ledger.md) for vocabulary and decisions, the
[consumer harness](doctrine.md) for job revisions, the
[production ledger](../research/video-editor/ledger.md) for techniques
and the [backlog](../todos/README.md) for work items. A new observation
can change the decision without rewriting the job. Retain the previous
decision, its evidence and any migration obligation. The ledger alone
cannot grant public API status or change a file contract.
