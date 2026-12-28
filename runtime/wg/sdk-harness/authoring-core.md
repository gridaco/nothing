# Where should the authoring rules live?

**17 December 2026 · Design recommendation · No implementation decision**
· [Side-by-side scripts](paired-authoring.md) · [Parity cases](behavioral-parity.md)

**Start with language-native builders against one behavioral contract.**
Keep Python usable on its own. Design a standalone JavaScript authoring
API with TypeScript declarations. Use the same NCF model, independent
expectations and native validation and evaluation for both. Defer a
shared mutable builder until there is evidence that keeping the two
drafts correct costs more than maintaining two bindings.

The [first trial](paired-spike.md) exercised A on two briefs.
[Station and Lucky Cats](paired-films.md) added retained track revisions
and independent edits on 45 placements across two drafts.
The [18-case review](authoring-review.md) supports keeping A as the
baseline. The [precision fix](authoring-review.md#saved-parameter-timing)
required a change only in the shared evaluator.
The existing
[Python wheel](../../../sdk/python/README.md) and [JS host kit](../../web/editor-kit/README.md)
serve different jobs. The private TS writer is separate from that kit.
The shared Rust builder remains a design. The trials measured correctness
only. An editor bridge, JSX and new NCF features are independent decisions.

## Two ways to deliver identical calls

| Responsibility | A · Language-native builders | B · Shared Rust builder |
| --- | --- | --- |
| Public calls | Python functions and JS methods own arguments, defaults and documentation. | Keep the same public calls. Thin wrappers check language-specific input and translate errors. |
| Draft | Each language owns its ordered scene, placements, track handles and atomic edits. | A headless Rust library owns drafts, typed operations, handle validity and complete state changes. Each wrapper uses its own instance of the same model. |
| Time | Python fractions and JS exact integer arithmetic implement the same rules twice. | Rust compares exact times once the bindings have preserved units and integer components. |
| Capture | Each writer checks and serializes a valid local snapshot. Compare the editable output. | Rust checks and serializes once per capture. Wrappers return stable values with independent lifetimes. |
| Native check and evaluation | The receiving reader resolves links, resources and sampled behavior. | Same receiver and expectations. Calling the builder cannot certify its own output. |
| Main risk | Duplicate semantics diverge on revisions which a structural inventory cannot see. | Input conversion, stale handles, installation or startup break a valid script before it reaches the shared rules. |

Both designs keep ordinary functions, loops, user state and creative
decisions in the language. A shared builder need not embed a renderer.
A shared serializer alone leaves both mutation and failure behavior
in the two languages.

## Follow the revisions

| Direction | A · Where duplication matters | B · What sharing buys and still costs |
| --- | --- | --- |
| [Delay one bird and blink](paired-authoring.md#let-the-second-bird-answer) | Both writers check syntax, distinguish known shots from unresolved links, copy key lists and clear individual assignments. | Rust can own an assignment on one placement and reject malformed replacements atomically. Both bindings must still distinguish clear, zero and missing. File access stays with the caller. |
| [Shorten Station and pin 07](paired-authoring.md#shorten-the-train-journey) | Both preserve track identity across captures and distinguish a frame key from a seconds key. Changing the ticket parent is one local function call. | A Rust track handle can enforce ownership and address rules consistently. The wrapper must keep it live after capture. Moving a helper call still belongs in the script. |
| [Sync the cats](paired-authoring.md#bring-fifteen-paws-up-together) | Local loops are cheap to express. Both builders must isolate the 45 placements and retain independent file maps. | Rust can share placement checks and emission. Each call crosses a binding. A worker round trip per method would change the interaction. Count those costs before proposing batching. |
| [Retime one play](paired-authoring.md#fit-the-second-play-exactly) | Two writers must validate the complete candidate schedule with exact arithmetic before changing any field. | Strongest case for sharing. One operation can validate and commit the new play. It still fails if a wrapper rounds a fraction or silently drops an explicit zero. |

The second play separates **sharing a calculation** from **sharing a
draft**. A calculator can answer whether the fades fit the proposed
duration. It cannot know that the caller picked the second occurrence,
retained the first take, or leaked a new start time when the call
failed. Those are builder promises. Each design must pass [T1–T3](behavioral-parity.md#the-second-play).

## What to share first

1. **Inventory and expected behavior.** Resolve the [NCF type model](../../../ncf/spec/type-model.md)
   for each supported profile. Generate structural inventories and
   unambiguous choices where useful. Review public verbs, ownership,
   spelling, omission, timing and error recovery per operation. Keep
   independent expected results outside the generator. [Pulumi's package
   schema](https://www.pulumi.com/docs/iac/guides/building-extending/providers/build-a-provider/)
   illustrates generating language surfaces from shared descriptions.
   It does not determine these edit semantics.
2. **Existing reader responsibilities.** [NCF motion](../../../ncf/shared/motion/src/lib.rs)
   samples and validates rigs. [Nothing format](../../format/README.md) checks
   project sources and preserves text when editing. They have different
   responsibilities from a new in-memory builder. Keep the linked-file
   check and [entry-bound text measurement](inspection.md#will-the-label-fit)
   with the receiver that knows the resources.
3. **A calculation, if justified.** First ask the owner of the
   [play timing rule](../../../ncf/shared/motion/src/sample/action.rs#L64)
   for a pure check of a complete proposed play at a specified clock.
   The owner can reasonably decline to expose parser nodes, take over
   draft identity or require the reader to construct a scene. A small
   calculation needs its own equality, overrun and freeze cases. Compare
   the cost of a new runtime dependency with maintaining two short exact
   implementations. Keep it local if the duplication is cheaper.
4. **A complete builder only with state-related evidence.** If independent
   revisions repeatedly expose divergent ownership, refusal or snapshot
   rules, compare a shared draft against the same scripts. Moving just
   the XML writer would leave those failures in place.

This division follows [the rings](rings.md). Ring 0 constrains both
implementations. Ring 1 names the capability and its owner. Shared
recipes still need independent uses, and a film's seats and shot
choices stay local. Ring numbers do not select a programming language.

## If Rust owns the draft

Borrow the draft for an edit. Pass one complete request for the
selected placement, track or play. Check owner and target before
writing. Commit only after validating the proposed state. Keep
internal identifiers scoped to the draft. A handle from another
scene cannot resolve by matching an index or name. Capture must leave
the working scene usable. Neither exposed pointers nor a second public
scene hierarchy are needed.

| Boundary | Condition to preserve |
| --- | --- |
| Python extension | A PyO3 wrapper must preserve keyword diagnostics, exact integers and prior scripts. [PyO3 distribution](https://pyo3.rs/main/building-and-distribution.html) adds platform builds. A stable ABI can reduce Python version combinations. Review the cost against the current pure wheel. |
| JS and WebAssembly | Keep [module initialization](https://wasm-bindgen.github.io/wasm-bindgen/examples/without-a-bundler.html) explicit for hosts that need it. Once ready, edits stay synchronous. [Passing an exported Rust value by ownership](https://wasm-bindgen.github.io/wasm-bindgen/reference/types/exported-rust-types.html) can consume the JS object. Test reuse after capture, release and buffer growth. |
| Both bindings | Check bounds before narrowing. Reject [unsafe JS integers](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Number/isSafeInteger) and transmit large rational components losslessly. Never infer an address unit from its numerical value. Return actionable errors at the public call. |
| Worker or CLI | Suitable for explicit checks or a batch of samples. An asynchronous draft behind every synchronous method would require a different API. The [reader measurements](runtime.md#cost-of-asking) give no timings for authoring. |

[OpenTimelineIO's language bridges](https://opentimelineio.readthedocs.io/en/v0.18.0/cxx/bridges.html)
document why value versus reference semantics matter even when the
native model is shared. Here a captured take is a value and the play
is a continuing reference to a particular edit target.

## Decision and reversal

| [Design question](design.md#six-decisions-for-every-proposal) | Proposed answer |
| --- | --- |
| What works without it? | Author in Python and open the deliverable in the existing editor. A JS author who needs to construct a film without that process is the missing consumer. |
| What should ship? | No new dependency or API from this review. First establish a standalone JS authoring need. |
| Who owns it? | The language owns ergonomics. The builder owns the working state. NCF defines saved meaning. A reader with context resolves and evaluates. The editor owns session history. |
| What should it be called? | Use familiar verbs such as `sequence`, `delay`, `freeze` and `retime`. Review `set_key` and `setKey` as the same operation. Leave package names open. |
| How should it feel? | One handle per edit target, one synchronous refusal for a bad local change and a useful path back. Keep file access explicit. |
| What else should change? | Preserve the Python contract and existing editor. A builder choice grants no live cursor and adds no saved parameters. |

**If comparing the shared builder.** Give both designs the same paired
cases, starting with B3/B4 and T1–T3. Require the same
independent results before counting costs. Compare clean install and
cold first snapshot, repeated edits and capture of the 45 placements,
peak retained memory, artifact size, supported hosts and the work to
change one rule and its diagnostics. Check [upgrade and rollback](compatibility.md#upgrade-and-rollback)
on the same Nothing line. A repeated timing defect can justify one shared
calculation. Prefer a shared builder only if it removes recurring
state-related defects or material maintenance cost and preserves those
installation and authoring expectations. If neither case materializes,
keep the simpler independent path.
