# libnothing study plan

[Design doctrine](design.md) · [Review set 01](README.md) · [Collection method](doctrine.md)

The study separates the question of what a consumer needs from the choice
of interface and the eventual implementation. Its unit of comparison is
the same job, including the next edit, under different assumptions.

For each iteration use the [six review decisions](design.md#six-decisions-for-every-proposal).
The [M5 film and animation briefs](film-animation.md) start a new comparison
within the alpha. The original selection and stage 3 protocol remain below.

## Five stages

| Stage | Work | Evidence needed to advance |
| --- | --- | --- |
| 1. Plan collection | Choose sources, treatment of duplicates, biases and missing evidence. | A repeatable method for selecting and revising jobs. |
| 2. Prepare the harness | Record needs without syntax. Freeze inputs and checks. Keep unfamiliar briefs aside. | [Set 01](README.md) has 15 visible jobs and two reserved jobs at r1, with provenance and omissions. |
| 3. Sketch, review, iterate | Give genuinely different designs a fair attempt. Retain the first drafts. Challenge them with reserved jobs and repair specific failures. | A comparison, counterexamples, revisions and remaining gaps. No winner is required. |
| 4. Find the useful boundary | Remove conveniences, compare smaller combinations, test the strongest competing explanation. | A recommendation with a complete path or named gap for every job, explicit dissent and a short list of decisive experiments. |
| 5. Ratify, implement, dogfood | Agree on the promises to trial, then test vertical slices with independent consumers and the real editor. | Reproducible observations, failure cases, ownership of each guarantee and a separate decision about what can be stabilized. |

## Stage 3 protocol

**First pass.** Work from [J01–J15](jobs.md). Keep the reserve packet
closed. Hold naming and desired outcomes fixed. Give equal standing to
five starting points, each with a distinct account of what happens when
a consumer runs the program again.

| Starting point | Question the attempt should answer |
| --- | --- |
| Ordinary values and functions | How far can recomputing a description from explicit inputs go? |
| A scene owned by the script | What does identity buy when dependencies and edits accumulate? |
| A recorded performance | Can an author tell a story in order and still inspect it out of order? |
| A live host session | What becomes easier if the runtime owns the working state and can answer immediately? |
| A producer answering requests | How little can we assume about the authoring tool and still participate in a film? |

These are starting points for independent drafts. Additional designs or
combinations can be introduced if a consequential difference is missing.
Keep ordinary Python and existing production tools available as controls.
The old editor API supplies no default vocabulary or fallback.

Each attempt gives the consumer a brief mental model and proposed Python
for the same jobs. Walk through creation, revision, failure and handoff
where relevant. Explain nontrivial helpers, inputs, setup, execution and
losses. Record a route or an explicit gap for every job. Where a separate
tool is needed, specify its operation and who uses it. An attractive
placeholder for an unexamined capability earns no credit.

**Review.** Preserve all first drafts together before opening the reserved
briefs. Record how each draft handles the new jobs using only its original
facilities. Keep that review separate from subsequent changes. Treat the
reserved jobs as disclosed after this round.

**Iteration.** For each approach try a specific improvement with a visible
before and after. Include a regression check against an easy job and a hard
one. Label each conclusion as an inference, observed outcome or unresolved
question. Use the [same review terms](doctrine.md#compare-fairly) throughout.
No ranking by number of jobs, lines of code or resemblance to a favorite tool.

## Later decisions

The [stage 4 recommendation](boundary.md) draws on the
[implementation comparisons](evidence.md) and [job audit](routes.md).
The [first stage 5 trial](trial-01.md) adopts a small set of behaviors
for local use. Public API stability remains open.

In stage 4, vary the implementation behind an unchanged consumer example
and vary the example over an unchanged evaluator. Compare the cost of
installation, seeking, crossing process or language boundaries and returning
large results. Separate predicted costs from measured ones. A decision
about the runtime does not settle whether file editing belongs in Python.

In stage 5, use different authors and recipients where possible. Check the
packaged experience, an ordinary one-off, a consequential second edit and
an outside producer. Reopen from the delivered material alone. Exercise
failure and replay. Treat the need to read private internals or manually
repair hidden state as evidence against the proposed boundary. Return to
the earlier stage that owns the mistaken assumption.
