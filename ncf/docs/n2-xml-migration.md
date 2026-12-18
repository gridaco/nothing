# From .n2.xml to .nothing

New authored scenes use the Level 1 `.nothing` vocabulary and a `scene` root.
The earlier dialect now uses the suffix `.n2.xml` and retains its versioned
`grida` root. The native XML proof opens the supplied path, so existing
`.n0.xml` files still load with their original relative references and media
in place. [Level 1 specification](../spec/README.md) · [Draft 0 XML contract](../../docs/wg/format/n2-xml.md)

## Existing consumers

| Consumer | What it exercises |
| --- | --- |
| [Model parser and writer](../../n2/crates/n2-model/src/scene_xml.rs) | Draft 0 parsing, canonical writing, renderability checks and round trips through the model. |
| [Source linker](../../n2/crates/n2-model/src/scene_xml_source.rs) | Version 1–4 component linkage, scalar arguments, slots, source-relative resource resolution and durable source identities. |
| [Native PNG proof](../../n2/crates/n2/src/bin/scene_xml_render.rs) | Filesystem ingestion, source linking, resource loading and native rendering through the ordinary frame entry. |
| [Effective values demo](../../n2/crates/n2/src/bin/effective_values_demo.rs) | Compiles an authored component occurrence into an engine property target. |
| [Native render tests](../../n2/crates/n2/tests/scene_xml_examples.rs) and [model format tests](../../n2/crates/n2-model/tests/scene_xml_suite.rs) | Exercise the original XML documents, round trips, resource handling and rendering. |

The `n2` Web renderer accepts SVG and HTML inputs. Its format dispatch is independent of the XML proof. For the authored scene draft, `ncf-preview` samples Level 1 scenes to standalone SVG. [Web command](../../n2/crates/n2_cli/README.md) · [NCF preview](../tools/ncf-preview/README.md)

## Fixture provenance

The [legacy fixture corpus](../../fixtures/test-n0-xml/) contains 22
`.n2.xml` files at the same corpus location used by the scoreboard. The
suffix change renamed those files in place and updated six relative component
references to match. The preceding revision
`60877576c0aa3a5dc1148f50c0c76db9eddfe804` contains the corpus with its
original `.n0.xml` paths and bytes, alongside its source-relative assets.

The originals cover fixed scenes, gradients, ordered and per-side strokes,
corner treatments, text and multilayer artwork, including the social-feed
component and its caller-owned media. An earlier format rename dropped 15
duplicate copies from the example set. Each copy differed only in relative
asset paths or reference suffixes and pointed to the same assets.

A compatibility port can materialize component instances, parameters and slots to explicit Level 1 content at a chosen viewport. The original linkage, override ownership, durable per-instance addresses and responsive layout need their own migration decisions. A converted sample needs an explicit account of unsupported render features and any lost editing behavior. [Flattening doctrine](../DOCTRINE.md) · [Legacy source identities](../../docs/wg/format/n2-xml-addressing.md)
