# Working on the N4 engine

Read the [contributor guide](CONTRIBUTING.md) and the affected [contract](spec/README.md). Keep engine behavior and edit state testable through Rust and the headless CLI. Use the Electron harness for host integration. Report the builds and tests you ran and any device or optional SDK they required.

For performance work, load [`render-perf-n4`](../.agents/skills/render-perf-n4/SKILL.md) and start with [L0 performance correctness](docs/performance.md#l0-performance-correctness).

Find the owning component in the [repository topology](wg/topology.md). Start in [format/](format/), [engine/](engine/), [adapters/](adapters/), [cli/](cli/), [hosts/](hosts/), [web/editor-kit/](web/editor-kit/), or [python/](python/).

Track planned work and follow-ups in the [working-group backlog](wg/todos/README.md).

Use [shared fixtures](fixtures/README.md) for reusable test media. Document CC0 provenance for public examples and test media. Keep private studies under `.local/`.

When the task is to **make a film**, start with [llms.txt](llms.txt) and follow the generated film's `AGENTS.md` or the [review frames](examples/route-card/README.md) in your copy of Route Card.
