# .timeline

A `.timeline` file places scenes, media and other compositions on tracks. Each
composition has its own frame rate and canvas size. Save its index as
`composition.timeline` beside the files it references.

```text
#timeline 0.9
composition fps 24/1 size 960x540
[0,48) V1 opening.nothing
```

This index places `opening.nothing` on the base picture track for two seconds.
The scene supplies the artwork and the index supplies the placement.
[Timeline format specification](spec/README.md) · [NCF scene specification](../ncf/spec/README.md)

Version 0.9 is the current timeline rehearsal format. The companion NCF
readiness work tracks scene-format evolution and conformance. [NCF 1.0 readiness epic](https://github.com/gridaco/nothing/issues/162)

Nothing reads and writes `#timeline 0.9`. The conformance cases cover the accepted
signature, unknown versions, legacy files, comments and nested placement.
[Conformance cases](conformance/README.md) · [Nothing film authoring](../runtime/format/spec/project-format.md)

The composition design record covers folder references, shared definitions
and the migration from earlier layouts. [Compositions RFC](../runtime/wg/rfcs/0011-compositions.md)
