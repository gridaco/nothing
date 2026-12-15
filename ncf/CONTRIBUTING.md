# Contributing to the .nothing format

Start with the format layout and repository instructions. [README.md](README.md) · [AGENTS.md](AGENTS.md)

For a format change, describe the contract in the specification and record
the rationale in the supporting docs. Use conformance cases to check the
observable behavior once the contract is defined. [Specifications](spec/README.md) · [Documentation](docs/README.md) · [Conformance](conformance/README.md)

Update the compact guide together with each change to the working authoring contract. Aim for roughly 10,000 tokens or fewer. Keep idea-stage syntax in the RFCs. [Authoring guide](llms.txt)

When accepting a core keyword, owner or named value, update the [shared inventory](spec/vocabulary.tsv) and the [structural model](spec/scene.webidl) together. The [type model](spec/type-model.md) explains how to document ownership, defaults and keyability. For rig changes, check both active rigs and older documents that use the same names for [host metadata](spec/README.md#rig-syntax-and-host-attributes).

From the repository root, run `python3 ncf/tools/vocabulary.py` to regenerate the [keyword table](docs/vocabulary.md). CI runs the same command with `--check` to check freshness, canonical examples and XML snippets in the compact guide and specification. Pass one or more scene paths to check their spellings without writing the table.

## Writing reference pages

Start with what the feature does and name the XML element that owns it. Give the reader enough context to use the page from a direct link. Keep the syntax, defaults, and keyability in the [type model](spec/type-model.md), then link to the specification for evaluation details.

Name each example for the edit it demonstrates. Briefly say what to change, show the smallest complete element excerpt that preserves the context, and describe the result in terms a reader can check at a stated frame or position. Extract the XML from a runnable scene and link to its source. Use rendered frames when they help the reader see the change. [Example definitions](tools/reference/examples.json) · [Published reference examples and checks](conformance/README.md#published-reference-examples) · [MDN reference page template](https://developer.mozilla.org/en-US/docs/MDN/Writing_guidelines/Page_structures/Page_types/CSS_property_page_template)

## Updating documentation and example media

Update normative prose for behavior changes, and update the structural model and vocabulary inventory when XML ownership or spelling changes. Edit walkthrough prose in the guides. [Format contracts](spec/README.md) · [Structural model](spec/scene.webidl) · [Guides](docs/guides/index.md)

1. Author the original scene in `ncf/examples/` for a format specimen or in `ncf/conformance/` for a test case. Record the description, sample addresses, scene-relative resources, font bindings, and independently derived pixel observations. [Media manifest](conformance/reference-examples.json)
2. Initialize the pinned fixtures and regenerate media with the pinned renderer and encoder. Run the media verifier and its failure checks. Keep the reviewed generated bundle under `ncf/docs/media/`. [Commands and verification](conformance/README.md#published-reference-examples)
3. Set `referenceExample` to the media manifest ID in guide frontmatter or in the reference article’s example mapping. The generator fills the guide preview between `<!-- ncf-example -->` and `<!-- /ncf-example -->`. Change its scene or sample text in the original scene and media manifest. [Reference example mappings](tools/reference/examples.json)
4. From `ncf/tools/reference`, run `npm ci`, `npm run generate`, `npm run check`, and `npm test`. The freshness check covers generated reference pages and the bounded guide previews. Commit the reviewed outputs with their inputs.
5. Preview the page in the website’s dev server or production build. Both stage the reviewed bundle at `/format/`. Check the rendered preview and its source download. [Website commands](../www/README.md) · [Ownership and lifecycle](README.md#layout)

## Tracking and checking changes

Track work in the engine repository's issue tracker. [Issues](ISSUES.md)

When an edit affects several primitives, exercise it in a complete scene.
Run `python3 ncf/conformance/check_composition.py` to check the two
placements, span keys, stroke trim and group fade in the [moving card](conformance/composition-card.md).
