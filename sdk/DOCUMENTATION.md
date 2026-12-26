# Documenting libnothing

**Ratified for SDK contributors.** These rules govern what we write, derive
and verify. They describe the standard for the documentation. The
[SDK manual](https://nothing.graphics/docs/sdk) publishes them with every
website deployment. The [support review](TODO.md#active) decides which
operations carry an experimental label.

An author should be able to find an operation by intent or spelling,
predict the result, make a change and recover from a mistake. The same
answers should be available to an agent reading plain text and to a person
using a browser, a shell or an IDE.

## Give each fact one owner

| Reader's question | Authority | What the SDK manual contributes |
| --- | --- | --- |
| How do I change one shot? | A guide and its executable example | The decision, the edit, the expected change and what stays fixed |
| What can I call here? | Installed Python exports and handles, packaged JS entry points and TS declarations | Searchable signatures, import paths, return values and links to the next operation |
| What does this call do? | Python docstrings and JS or TS declaration comments, checked against consumer tests | The same explanation an author gets at the point of use |
| What survives in a file? | [NCF](../ncf/spec/README.md) and [timeline](../timeline/spec/README.md) | A link to the applicable contract and any limits of this writer |
| What will open or play? | [Nothing contracts](../runtime/spec/README.md) and [native checks](../runtime/docs/tests.md) | Required reader, platform, assets and the result actually verified |
| Which package supports the task? | [Writer profiles](parity/capabilities.md), [semantic checks](parity/semantics.md) and the support decision | Availability and maturity for the specific operation and build |

Write a shared explanation once. Keep language-specific setup, constraints
and recovery beside the affected example or call. Link to the owning
contract when a format rule or engine behavior matters. Keep the SDK
[design history](../runtime/wg/sdk-harness/README.md) available to contributors.

## Teach the edit

- Start a guide with an outcome, prerequisites and the shortest complete
  path to a first result. Name the handle to keep, the revision to try and
  one observation that must remain true. For fallible edits, show a likely
  failure and a retry from the last good state.
- Give an exact frame, interval or value when time matters. For example,
  the [moving light](README.md#make-a-first-cut-and-a-revision) changes
  from x = 80 to x = 60 at frame 6. The first capture still ends at 136.
  The guide can teach this in a few lines. Full films follow the
  [Nothing example standard](../runtime/docs/example-standard.md).
- Use Python and TypeScript for shared manual examples. Run `main.py`
  with Python and `main.ts` with Node. Type-check that same TypeScript file
  in strict mode. Prefer inference unless a type helps explain the edit.
- Use one page for the same task in both SDKs. Pair examples by the
  promised result. Keep idiomatic names, imports, types and errors. Give
  a single-language task an explicit scope and explain its prerequisite
  or limitation. Separate workflows deserve separate guides.
- Keep one runnable source per example and language. Reuse it for display,
  copy, download and tests. Label excerpts and link to the complete
  program. Keep an expected result independent of either implementation.
  A changed output requires review of the intent.

## Make reference useful in place

Derive the signature from the package a consumer installs. Preserve
overloads and optional fields. Document units, constraints and defaults
that affect an edit. Check defaults by omitting the argument. An
optional field alone says nothing about the value selected at runtime.
Explain ownership, side effects, what a failure preserves and the next
useful call where they affect a decision. A type alone cannot establish
all of these facts.

Document a returned handle through the call that produces it. For example,
the handle from `Scene.sequence` takes a source head in seconds for
`slip`. A [composition placement](js/README.md#revise-one-use-of-a-source)
takes whole source frames. Keep these distinct in search, links, examples
and tests. Show how to obtain each handle. Avoid suggesting an import
of a private class or a runtime import of a type-only export.

Use stable, addressable pages and anchors. Make both language variants
available as labeled text, including prerequisites and caveats. Browser
tabs may remember a preference. A direct link, copy action, Markdown
export or offline package must remain useful without that preference.
Preserve the [installed Python guide and starter](python/README.md#make-a-film)
and the [npm entry points](js/README.md).

## Automate everything that follows from the sources

Authors choose the teaching order, wording, examples, expected results
and exceptions. Derive reference pages, language choices, navigation,
search terms, downloads and agent-readable exports from those inputs.
Keep generated output reproducible and traceable to its editable source.
Use one contributor workflow locally and in CI. A failure should identify
the source, the affected operation or example, and the repair.

Review changes in four independent steps.

1. **Discover.** Compare the packaged surface with the reviewed scope.
   Account for additions, changes, removals and retired names. Preserve
   the version distinction between [SDK and format](../runtime/RELEASING.md#libnothing-and-the-runtime-version).
2. **Exercise.** Run the examples with packaged imports. Check each
   promised result and protected observation independently, then compare
   shared behavior using the [parity harness](parity/README.md).
3. **Verify native claims.** Record opening, evaluation, rendering and
   playback separately. Mark unrun checks as unverified. A picture claim
   needs a picture check. Use redistributable inputs with [provenance](../runtime/docs/assets.md).
4. **Check delivery.** Verify what readers receive in the package, HTML,
   plain text and downloads. Follow links, search by exact name and run
   copied examples. Keep private studies and working plans out of delivery.

The [Godot class reference](https://contributing.godotengine.org/en/latest/development/documentation/class_reference.html)
illustrates how to keep API structure and authored explanations together.
[Rerun's snippets](https://github.com/rerun-io/rerun/blob/main/docs/snippets/README.md)
illustrate how to reuse real programs across documentation and SDK checks.
