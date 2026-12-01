# NCF in the N4 editor

NCF owns scene artwork, ordered paint and appearance, camera views and keys,
and the timing of sequences inside a scene. A `composition.timeline` row
owns the in-point, interval and track of an editorial use. A standalone
master owns its cuts in its NCF source. Converting the artwork or changing a
view should never silently rewrite a placement. The traceable cutover is
dated in the release record. [Project format](../format/spec/project-format.md) · [NCF scenes](../../ncf/spec/README.md)

The accepted document retains exact authored bytes. The renderer prepares
scene resources and samples them on the requested clock. Source edits use a
revision-scoped element path to identify what changes. The occurrence that
provided the selection determines the context and time of that edit. It can
share the same source with other occurrences. Inspection and picture reuse
can compare evaluated meaning while undo and conflict checks compare authored
bytes. JSON native renderer studies sit outside this authoring boundary.

## Capabilities awaiting editor design

| What the format and engine can express | What the editor needs |
| --- | --- |
| One shape fill contains ordered paints. Each independent stroke has its own paint stack, width, caps, joins and optional trim. | Select one paint or stroke, edit its fields, and reorder or duplicate it without touching geometry. Keep paint-stack blend controls at the paint level. |
| Exact frame- and second-addressed keys support hold, linear and spline interpolation for supported properties. Tracks can repeat, freeze or release. | Show authored units in the ruler and graph. Add typed key insertion, movement, deletion and easing handles. Show a shared definition's keys through the chosen occurrence's in-point. |
| Geometry, alpha and luminance masks, editable boolean operands, ordered source filters and rectangle shadows change the sampled result. | Let each operand and mask be picked and edited independently. Add a stack UI for effect order and owner-specific parameters. |
| Bound fonts and wrapped Latin text support editable literal copy and authored span fills. | Add a project font panel, copy editing with shaping-derived selection, and independent inline span paint controls. |
| Bounds, contour and vertex attachments follow supported sampled hosts. | Select which geometry owns the attachment. Manipulate the locator in its own coordinates and preview facing during a drag. |
| Named 2D cameras frame a scene. Held selector keys cut between views, and scalar tracks animate the selected view. | Choose framing and edit camera handles separately from object transforms. Expose camera selection keys in the scene's own timeline. |
| A nested scene samples with exact begin, duration and source start. Reusing a scene shares its artwork. | Distinguish editing the definition, the inner cut and the outer occurrence. Expose standalone nested cuts and source slip in the timeline. |

The current inspector exposes rectangle geometry and opacity, and the source
edit command can patch an existing paint, camera or key value by owner.
These entry points provide useful editing evidence for a typed inspector.
[Editor session](../spec/editor-session.md) · [Headless checks](../engine/tests/ncf_cutover.rs) · [Backlog](todos/ncf.md)
