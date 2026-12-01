# Host labels

This placement of the moving card carries a display label and a host color tag.
The host defines both. Renaming or removing either attribute leaves every
sample unchanged. A second host can use the same scene with its own
metadata list.

Run from the repository root.

```sh
python3 ncf/tools/vocabulary.py --host-attributes ncf/examples/host-labels/attributes.txt ncf/examples/host-labels/card.nothing
cargo run --locked --manifest-path ncf/Cargo.toml -p ncf-preview -- ncf/examples/host-labels/card.nothing --frame 24 -o ncf/target/host-card.svg
```

The spelling checker accepts one attribute name per line, including
`{namespace-URI}local-name` for qualified attributes. Blank lines and lines
beginning with `#` are ignored. With no list it flags metadata alongside
other unfamiliar spellings. Rendering works independently of the list.
