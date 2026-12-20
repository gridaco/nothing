# Designing libnothing

**SDK design doctrine v1.1 · Ratified for internal alpha reviews · 16 December 2026**

Apply this review to additions, revisions and removals, including the
current alpha. Ratification covers how we decide. Each operation, name,
owner and release commitment still needs its own evidence.
[Study plan](study.md) · [Consumer jobs](jobs.md) · [How jobs are collected](doctrine.md)
· [Milestones](milestones.md) · [First production review](stellar-parallax.md)

## What an author can change

**Judge the work by the direction an author can give and what survives
the next edit.** A useful abstraction keeps related motion together,
leaves unrelated work alone and gives the recipient a visible way to
change course. Find out which decision the author still has to make
twice. The six review questions below still apply.

1. **Start small.** Keep one understandable example with a visible
   change, a plausible mistake and a way back. Give the best ordinary
   Python solution the same inputs and expected result.
2. **Test the whole workflow before claiming production use.** Take an
   existing work chosen independently of the proposed API. From a clean
   install, rebuild the deliverable and reopen it in the receiving tool.
   Include reused sources, clocks, assets and handoffs where relevant.
   State what was imported, generated, flattened, done by outside tools
   or left out. A small probe can settle a small claim.
3. **Withhold a consequential revision.** Give a fresh author the
   delivered materials and installed documentation. Record the first
   assumption that breaks, the repair and the edits that follow.
   Distinguish a coding agent from a practicing artist. Multiple
   contributors, exports or cuts of one film count as one production.
4. **Inspect both change and preservation.** Name which relationships
   should move together, what must stay fixed and what must remain
   editable after delivery. Check the picture at the cut, the adjacent
   samples and a repeated seek. Check sound, markers and dependencies
   separately. Preserve the failed attempt and verify rejected edits
   leave useful work intact.
5. **Account for the work.** Separate original setup and refactoring
   from the final call. Report authored lines, imported art, generated
   output and changed files separately when useful. State whether
   anyone measured time or judged the creative result. A shorter script
   alone establishes neither speed nor visual quality.

In [Stellar Parallax](stellar-parallax.md#the-retake), shortening a beat
made a flight start before the previous landing. Count the repair even
though the eventual retake took eight lines. The flight rule belongs
to that film. A reusable rule still needs two independently motivated
consumers. Missing access to a ratified operation can be demonstrated
by one case.

## Keep the consumer check

Keep a small [development harness](../../../sdk/python/harness/README.md)
in the checkout. Select a case when losing the behavior would break a
consumer's next edit. Retain the expected result, the check for what
must survive and the retry. Prefer an existing owner test where it
distinguishes the same outcomes. Keep one-time productions and study
artifacts outside the maintained suite.

The [review record](library-composition.md#repeat-the-handoff) carries
the author's prediction, discovery and first failure. Replaying the
fixed case checks behavior. Repeat the independent handoff to evaluate
discovery after a design change.

## Coverage of NCF authoring

The [M14A matrix](../../../sdk/parity/capabilities.md) defines the
supported profiles for internal review and separates structural,
behavioral and native evidence. Follow the [M14B method](../../../sdk/parity/semantics.md#how-to-review-one-operation)
for a revision, refusal, recovery and picture comparison.

**Internal alpha requirement.** Provide a documented public way to author
every ratified operation in each supported NCF profile. A missing
writer for an existing capability is a coverage gap. Record it even
when the first user is a single production. The six decisions below
still govern the interface. A higher-level helper still needs
[independent uses](domains.md#separate-reuse-ownership-and-release).

Keep NCF authoritative. Derive the inventory from the format and
verify the saved result independently of the writer. Count setting
a field, keying it and targeting it with a morph separately. Require
evidence for the next edit, a useful refusal and the recipient's result
before claiming support. [Engineering review](parity.md) ·
[Current structural evidence](../../../sdk/python/parity/README.md) ·
[Profile and limits](release-profile.md).

Keep separate records for syntax emitted, values the author can choose
or omit, reader acceptance, evaluated samples and independent revision.
Require a counterexample for a conditional rule. An emitted field alone
cannot establish control of its default, inherited value or behavior in
another placement. Show trial syntax separately and review changes to
the profile when the format changes.

## Six decisions for every proposal

**Keep the job fixed. Let the interface change.** An experiment may
fail because the feature belongs elsewhere, the name misleads, the call
is awkward or existing tools already suffice. Preserve the required
outcome and the evidence for each failed attempt. A broken delivery,
lost edit or incorrect sample still fails the job.

| Decision | Evidence to bring |
| --- | --- |
| **What would the author do without it?** | Show the best complete route using documented calls, ordinary Python, a local function or an existing tool. Include the revision, setup, validation and the recipient's work. Identify the mistake, repeated decision or inaccessible information we could remove. |
| **Should we ship it?** | State the smallest useful promise and who would use it again. Compare doing nothing, improving discovery or an example, keeping a recipe and supporting an operation. Give a concrete result that would make us withdraw it. |
| **Who can keep the promise?** | Rebuild it as an outside author. Trace any private access to its owner. Separate reusable Python policy, missing SDK access, saved meaning, native evaluation and host authority. Record the [ring](rings.md) independently of maturity and packaging. |
| **What would an author call it?** | Start with production vocabulary. Compare plausible spellings at the call site. Ask a fresh author what they would search for and what they predict the call changes, returns and leaves alone. Record misleading guesses, including expectations the name creates but the tool cannot satisfy. |
| **How should it feel to use?** | Compare a first script and a surprise revision. Hold behavior fixed while varying call shape. Observe discovery from the installed guide, signatures and errors without coaching or contributor skills. Record what the author can inspect, override, combine, undo or recover. |
| **What else should change?** | Name the closest existing operations. Compare adding a sibling with changing, combining or deleting an existing concept. Replay the old easy case and a different demanding case. Show the old and new calls, what gets simpler and who has to migrate. A justified answer may be “leave the rest alone.” |

## How to decide

1. **Before sketching**, freeze the job, next edit, failure, checks and
   acceptable losses. Give the ordinary solution a fair implementation.
   Keep the [five study stages](study.md#five-stages) available for larger changes.
2. **Compare whole attempts.** Sketch competing interfaces only where
   they predict a real difference. Change one assumption at a time. Test
   the incorrect call a plausible name invites. Distinguish an author's
   first guess from a preference expressed after seeing the answer.
3. **Record six answers** in the [decision record](domain-ledger.md#how-to-update-this-file)
   or a linked comparison. Mark unobserved answers unknown. A successful
   picture can settle feasibility while naming or placement stays open.
   No aggregate score or line count overrules a failed requirement.
4. **Decide scope separately.** An isolated trial can start on one
   invented brief. For shared support apply the [independent consumer
   and release requirements](domains.md#separate-reuse-ownership-and-release).
   A clearer example can be the entire result. Reopen on a counterexample.

## Deliberate changes during alpha

The current [alpha](compatibility.md#what-an-author-can-depend-on) is
the control for the next review. A clean redesign may replace even a core
operation in a private comparison. Prefer it when it explains more jobs
with fewer exceptions and preserves the required outcomes. Avoid keeping
two permanent ways to express the same promise just because one came first.

Before accepting a break, identify callers, examples, files and meanings
affected. Show a migration or an explicit loss, compare old and new results,
and document how to return to the prior build. Review any change to a
[scoped invariant](../ring-0.md) or [primitive](../ring-1.md) with its
owner across unrelated jobs. Preserve published obligations, including
the existing editor import and file compatibility. A private experiment
has no authority to retire a published contract or change a reader.

The [film and animation review](film-animation.md) applies this doctrine
to ten families. It starts with the decision to animate several actions
together and follow the last one to finish.

## What should someone be able to do?

An author can bring a program to a film. It might describe editable
drawings, compute a value at a particular instant, perform an animation
or deliver pictures made elsewhere. An editor should be able to reuse,
trim and revisit the result on the film's clock. A person making one
drawing may have no film at all.

Two independent questions motivate the study.

1. What is the nicest way to **make and work with NCF** from Python,
   including using ordinary functions, libraries and data structures?
2. What is the least an arbitrary producer and the editor need to agree
   on to **participate in time**, including revision, reuse and recovery?

They may deserve different answers, or one design may serve both well.
The agreed naming is distribution `libnothing` and import `nothing`.

## Start fresh

The existing Python editor API is legacy for this study. Its write model,
types, implementation, platform constraints and import history carry no
design weight. Treat [the earlier proposal](../rfcs/0015-scripted-sources.md)
and its examples as a record of ideas and evidence. Even the split between
building, editing and sampling is a hypothesis. No migration or removal is
authorized by the study.

Treat today's [file and timing contracts](../../spec/README.md) as facts
when a job calls for interoperability. A candidate may require an extension.
Identify the smallest missing capability, who would have to provide it and
what an existing reader could still do. Keep draft motion assumptions visible.
Distinguish the editor owning a cut from the SDK owning an editor.

J06 requires a byte-preserving edit and conflict detection. The writer
could be a person using another tool, the editor, an application service or
the SDK. J12 requires a numeric result. That leaves the evaluator's location
open. Charge each design for the work its chosen route requires.

## Design by observable differences

**Begin with a prediction.** Before learning the implementation, can the
author predict what changes on the second call, the second instance, the
next seek and the next open? A minimal example earns its simplicity when
those predictions still hold under composition.

**Show where meaning lives.** Follow one value from Python through a
revision and a delivery. Who owns it? Is the author holding a measurement,
a relationship, a command or a reference? What fixes its identity when
siblings move? What survives after that interpreter exits?

**Make time inspectable.** Keep the request, source clock, available
interval, history and delivered sample distinguishable in the explanation.
An algorithm may use mutable state, precomputation or replay. Test what a
cold seek means and what can invalidate the answer. Check re-use with a
record of actual work.

**Name the effects.** Identify when arbitrary user code runs, who enables
it, which data can change and how to recover from failure. Track the
difference between a value visible in a session and a result another
person can reopen. A candidate can be wholly live, wholly offline, or
support both. Mark any missing handoff honestly.

**Let Python carry real work.** A short script can be excellent, and a
long mathematical procedure can be exactly the work the author wants
to own. Open the helper that contains the hard step. Show when ordinary
Python is enough, where a library can contribute, and what requires
privileged knowledge of the host. Include setup and the recipient's labor.

## Keep independent choices independent

| Question | Possibilities worth comparing |
| --- | --- |
| What does the consumer touch? | Values, objects, recorded instructions, a live application, requests and results |
| Who owns state? | A call, a Python session, a native session, a producer, a saved artifact, some explicit combination |
| When does work happen? | Construction, compilation, on demand, continuous playback, range generation, explicit publication |
| What crosses the boundary? | Structured drawing, change set, answer to a query, pictures, time range, resource reference |
| Where can execution live? | Standalone Python, native binding, embedded Python, external worker or command, hybrid |
| What is durable? | Nothing for a transient query, the recipe, editable data, a movie, a pinned generation |

For instance, a runtime can be driven by a Python function or recorded
instructions. A Rust binding can return an ordinary value. A Python-owned
object can require native evaluation. Vary one choice at a time when
explaining a tradeoff. Avoid attributing process startup to the authoring
model, or assuming a language boundary dictates object identity.

## What earns a commitment?

Keep the strongest case for each alternative and the smallest job that
breaks it. If an idea fails, try a bounded repair and identify the new
concept or cost. Preserve the original attempt. Compare full workflows
under the same assumptions before combining approaches.

The eventual decision should explain who must guarantee a behavior, how
an independent author could build on it, what a smaller design loses and
which observation would change the decision. A popular precedent supplies
a useful mechanism to examine. A proposed guarantee needs evidence from
the work people actually do.
