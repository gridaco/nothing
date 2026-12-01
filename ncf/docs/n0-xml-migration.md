# From .n0.xml to .nothing

New authored scenes use the Level 1 `.nothing` vocabulary and a `scene` root. The earlier `.n0.xml` dialect uses a versioned `grida` root. Changing the suffix leaves its grammar and behavior intact. [Level 1 specification](../spec/README.md) · [Draft 0 XML contract](../../docs/wg/format/n0-xml.md)

## Existing consumers

| Consumer | What it exercises |
| --- | --- |
| [Model parser and writer](../../n2/crates/n0-model/src/n0_xml.rs) | Draft 0 parsing, canonical writing, renderability checks and round trips through the model. |
| [Source linker](../../n2/crates/n0-model/src/n0_xml_source.rs) | Version 1–4 component linkage, scalar arguments, slots, source-relative resource resolution and durable source identities. |
| [Native PNG proof](../../n2/crates/n0/src/bin/n0_xml_render.rs) | Filesystem ingestion, source linking, resource loading and native rendering through the ordinary frame entry. |
| [Effective values demo](../../n2/crates/n0/src/bin/effective_values_demo.rs) | Compiles an authored component occurrence into an engine property target. |
| [Native render tests](../../n2/crates/n0/tests/n0_xml_examples.rs) and [model format tests](../../n2/crates/n0-model/tests/n0_xml_suite.rs) | Exercise the original XML documents, round trips, resource handling and rendering. |

The public Web-oriented `n0` command accepts SVG and HTML inputs. Its format dispatch is independent of the XML proof. For the authored scene draft, `ncf-preview` samples Level 1 scenes to standalone SVG. [File command](../../n2/crates/n0_cli/README.md) · [NCF preview](../tools/ncf-preview/README.md)

## Fixture provenance

All 22 original `.n0.xml` files and their assets live in the [legacy fixture corpus](../../fixtures/test-n0-xml/). The originals cover fixed scenes, gradients, ordered and per-side strokes, corner treatments, text and multilayer artwork, including the social-feed component and its caller-owned media. The format rename dropped 15 duplicate copies from the example set. Each copy differed only in relative asset paths or reference suffixes and pointed to the same assets.

A compatibility port can materialize component instances, parameters and slots to explicit Level 1 content at a chosen viewport. The original linkage, override ownership, durable per-instance addresses and responsive layout need their own migration decisions. A converted sample needs an explicit account of unsupported render features and any lost editing behavior. [Flattening doctrine](../DOCTRINE.md) · [Legacy source identities](../../docs/wg/format/n0-xml-addressing.md)
