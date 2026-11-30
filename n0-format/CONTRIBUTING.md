# Contributing to the n0 format

Start with the format layout and repository instructions. [README.md](README.md) · [AGENTS.md](AGENTS.md)

For a format change, describe the contract in the specification and record
the rationale in the supporting docs. Use conformance cases to check the
observable behavior once the contract is defined. [Specifications](spec/README.md) · [Documentation](docs/README.md) · [Conformance](conformance/README.md)

Update the compact guide together with each change to the working authoring contract. Aim for roughly 10,000 tokens or fewer. Keep idea-stage syntax in the RFCs. [Authoring guide](llms.txt)

When accepting a core keyword, owner, or named value, update the [inventory](spec/vocabulary.tsv) in the same change. From the repository root, run `python3 n0-format/tools/vocabulary.py` to regenerate the [keyword table](docs/vocabulary.md). CI checks freshness and compares the canonical examples and authoring snippets against the inventory.

Track work in the engine repository's issue tracker. [Issues](ISSUES.md)

When an edit affects several primitives, exercise it in a complete scene.
Run `python3 n0-format/conformance/check_composition.py` to check the two
placements, span keys, stroke trim and group fade in the [moving card](conformance/composition-card.md).
