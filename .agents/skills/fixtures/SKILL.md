---
name: fixtures
description: Author and organize engine-owned fixtures in gridaco/nothing. Use for renderer probes and reftests, Grida format cases, N0 replays, or tests that consume local or shared fixture data.
---

# Engine fixtures

Keep inputs and expectations with the engine or contract that owns them. Use
`fixtures/test-grida/` for canonical `.grida` format and codec cases. The Grida
product repo takes deliberate snapshots when its own tests need these cases.
`fixtures/web-first/` keeps its sources, Chromium references, manifests, refusal
cases and bake tools together. `fixtures/test-html/` and `fixtures/test-svg/`
hold legacy renderer suites. `fixtures/n0-replay/` belongs with the N0 replay
gate. Product agent prompts belong with the workflows they exercise.

## Author a case

- Isolate one behavior, format variant or edge case. Include expected refusals
  when testing a feature the engine cannot render. Search for a case covering
  the same behavior before adding one.
- Bundle the inputs a case needs and avoid network dependencies or scripts in
  specimens. Name cases `<domain>-<property>[-<descriptor>].<ext>`.
- For pixel probes, favor high contrast, integer coordinates and three colors
  or fewer. Label specimens when labels aid diagnosis. Give containers with
  labels explicit dimensions to avoid font metrics shifting test geometry. Use
  the suite's text-neutralizing stylesheet where available.
- In the legacy HTML refbrowser suite, size paint fixtures to a preset
  viewport so the engine cull and Chromium capture agree. Keep layout fixture
  body size unconstrained when the resulting dimensions are under test. Use
  the suite's viewport workflow for per-case overrides. [HTML fixture guide](../../../fixtures/test-html/README.md)

## Local downloads

`fixtures/local/` is ignored. It holds optional downloads such as the W3C SVG
suite, resvg tests, Oxygen icons, refig and performance scenes. Describe them
as local-only in documentation. CI tests and examples must work without them.
Gate a test that needs one of these datasets, for example with `#[ignore]`
and a comment explaining how to obtain the input.

## Shared corpus

The shared `fonts/` corpus is pinned at `third_party/externals/fixtures/`.
In this repo, open or embed fonts using the compatibility path
`fixtures/fonts/`. Keep suite-specific inputs such as the Ahem oracle
fonts with their suite. The next candidate is `fixtures/images/`. Keep
the editor-specific command cases at `fixtures/text-editor/`. [Contributor setup](../../../docs/contributing/setup.md#base)

The [shared-fixtures skill](https://github.com/gridaco/fixtures/blob/main/.agents/skills/shared-fixtures/SKILL.md)
owns corpus inclusion, provenance and downstream compatibility. This skill
owns engine test behavior and layout. When changing an ownership boundary,
shared path, or compatibility rule, check both skills and link the counterpart
change if its guidance also needs updating.
