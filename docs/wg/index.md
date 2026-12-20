---
title: Working Group
description: Specifications and research for Nothing’s scene and film formats and the N2 Web renderer.
tags:
  - internal
  - wg
format: md
---

# Working Group

The working-group tree is the engine's source of truth for domain-level
specifications and research. It defines what the system must mean and why,
independently of any one implementation.

## Programs

- Nothing’s native engine works with the canonical editable
  [`.nothing` scene format](../../ncf/spec/README.md) and the separate
  [`.timeline` film composition index](../../timeline/spec/README.md).
- [The N2 Consolidation Program](./consolidation/index.md) covers the Web
  renderer and Grida compatibility work. Read the [N2 contributor guide](../../n2/AGENTS.md),
  the destination ([goal](./consolidation/goal.md),
  [topology](./consolidation/topology.md)), the
  [method](./consolidation/method.md), the
  [glossary](./consolidation/glossary.md), and the ratified
  [charter](./consolidation/charter.md) (phases, gates, decision
  registry).

## Areas

- [Canvas](./canvas/index.md)
- [Format and import mapping](./format/index.md)
- [CRDT](./feat-crdt/index.md)
- [History](./feat-history/index.md)
- [Layout](./feat-layout/index.md)
- [Text editing](./feat-text-editing/index.md)
- [SVG research](./research/chromium/svg/index.md)
