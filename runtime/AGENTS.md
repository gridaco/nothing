# Working on the Nothing runtime

Read the [contributor guide](CONTRIBUTING.md) and the affected [contract](spec/README.md). Keep engine behavior and edit state testable through Rust and the headless CLI. Use the Electron harness for host integration. Report the builds and tests you ran and any device or optional SDK they required.

Apply the [engine and runtime principles](docs/engine.md) when adding or changing a capability. Account for the repeated operation, its dependencies and its verification.

For performance work across the editor, engine and hosts, load [`render-perf-runtime`](../.agents/skills/render-perf-runtime/SKILL.md). Start at [L0](docs/performance.md#l0-performance-correctness), follow the task's [scope](docs/performance.md#scope-and-authority) for L1 and L2, and verify the consumer's [delivery and fidelity policy](docs/performance.md#execution-and-fidelity-policy) independently.

Find the owning component in the [repository topology](wg/topology.md). Start in [format/](format/), [engine/](engine/), [adapters/](adapters/), [cli/](cli/), [hosts/](hosts/), [web/editor-kit/](web/editor-kit/), [sdk/js/](../sdk/js/), or [sdk/python/](../sdk/python/).

Track engine and host work in the [runtime backlog](wg/todos/README.md) and authoring decisions in the [SDK backlog](../sdk/TODO.md).

Use [shared fixtures](fixtures/README.md) for reusable test media. Document CC0 provenance for public examples and test media. Keep private studies under `.local/`.

When the task is to **make a film**, start with [llms.txt](llms.txt) and follow the generated film's `AGENTS.md` or the [review frames](examples/route-card/README.md) in your copy of Route Card.
