# Timeline conformance cases

These cases give expected results for readers of the [timeline specification](../spec/README.md). Use each listed `composition.timeline` as the entry point. Nothing runs the cases in the table through its project loader in the [index integration tests](../../runtime/engine/tests/index.rs).

| Case | Expected observation |
| --- | --- |
| [Signature 0.9](signature/composition.timeline) | Read format 0.9 at line one. The composition is 64 × 36 at 24/1 fps. It holds one V1 placement of `../card.nothing` over `[0,24)` with an in-point of zero. |
| [Unsupported signature](unsupported-signature/composition.timeline) | Reject format 2.0 at line one, before interpreting the composition settings or its row. The rest of the file is identical to the 0.9 case. |
| [Legacy unversioned](legacy-unversioned/composition.timeline) | Read the original unsigned header with 0.9 semantics. The initial comment precedes the header. The settings and placement match the signed case. |
| [Quoted hash](quoted-hash/composition.timeline) | The V1 row resolves the file whose name is exactly `take #2.nothing`. The ruler marker has the label `Take #2`. Each trailing comment starts at the first unquoted hash. |
| [Nested in-point](nested-in-point/composition.timeline) | Parent frames `[10,16)` sample child frames `[4,10)`. The [child index](nested-in-point/reprise/composition.timeline) places the shared card over `[2,12)` with an in-point of 6. At parent frame 10 the child is at frame 4, so the card receives `(4 - 2 + 6) / 24 = 1/3` second, which is frame 10 at the card's authored rate of 30 fps. At parent frame 15 the child is at frame 9 and the card receives `13/24` second. Parent frame 16 is outside the composition. |

## Composition names

The [index integration tests](../../runtime/engine/tests/index.rs) also cover the
composition header's `name` field.

- Open the [parent timeline](composition-name/composition.timeline). The
  project name is `Opening Titles`. The placement `[0,24) V1 reprise`
  resolves the child by its folder path.
- Open the [child timeline](composition-name/reprise/composition.timeline)
  directly. The project name is `Reprise "B" #2`. The hash inside the name is
  literal. The hash after the closing quote begins a comment.
- Open the [unnamed parent](composition-name/unnamed/composition.timeline).
  Its project name is `unnamed`, the name of its folder. It places the same
  named child.

All fixture timelines and the two solid-color NCF scenes were authored for these cases by Nothing contributors and are dedicated to the public domain under CC0 1.0. [CC0 dedication](../../runtime/LICENSES/CC0-1.0.txt)
