# Working group

This directory holds design decisions, proposals, experiments, and historical results. Use the [documentation index](../docs/README.md) for current usage and the [spec index](../spec/README.md) for supported behavior.

- [Repository topology](topology.md) defines component ownership.
- [RFCs](rfcs/) record decisions and proposals. Read a proposal's status before using it as implementation guidance.
- [Architecture overview](research/video-editor/architecture-overview.md) and [rendering pipeline notes](research/video-editor/rendering-pipeline.md) explain the design.
- [Inspecting motion and editing source footage](research/video-editor/source-footage-inspection.md) records film-review findings and explores a separate toolkit with pixel-based and N4 animation track providers.
- [Backlog](todos/README.md) tracks planned work and open decisions, including the [editor backlog](todos/editor.md).

[Render requests across project sessions](rfcs/0014-render-requests.md) records the design for asynchronous picture requests. [Current render request contract](../spec/render-requests.md)
