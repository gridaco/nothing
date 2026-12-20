# Contributing to Nothing

Start from Nothing's `main` branch. Build from `runtime/` on Apple Silicon macOS. Rustup uses the toolchain pinned in `runtime/`. Follow the [first-film setup](README.md#run-the-first-film) for native dependencies.

Record engine and host follow-ups in the [Nothing backlog](wg/todos/README.md). Use the [SDK backlog](../sdk/TODO.md) for Python and TypeScript authoring decisions.

Use the [repository issue and PR templates](../CONTRIBUTING.md#issues-and-pull-requests).
For playback or editing changes, [attach the interaction](../CONTRIBUTING.md#attach-media-with-github-cli)
and give the timeline frame or time to inspect.

## Make a change

Apply the [engine principles](docs/engine.md#review-a-capability-as-it-grows)
when designing a capability. Identify its most frequent operation and the
state it can reuse. For a performance change, name the [level and policy](docs/performance.md),
choose a [workload](docs/performance/workloads.md) and follow the
[verification procedure](docs/performance/verification.md).

1. Find the owning component in the [repository topology](wg/topology.md) and read its [public contract](spec/README.md).
2. Reproduce the behavior through its native entry point. Use a temporary copy or `.local/` for film experiments. Follow the [fixture and provenance policy](docs/assets.md) for redistributable inputs.
3. Add a regression case for a bug and update the affected contract or guide. For a format change, document the compatibility impact and test the affected saved files.
4. Report the commands and outcomes in the pull request. Include any device or optional SDK required. For performance results, record the workload, build profile, and device. For a bug report, identify the expected and observed behavior at a specific edit, frame, or interval.

For new features and examples, follow the [example and documentation standard](docs/example-standard.md). It covers the film, tutorial, gallery, independent author trial and release review.

## Check your work

Set up the [fixture dependencies](fixtures/README.md#prepare-fixtures) before running the editor suite.

```sh
cargo fmt --all --check
cargo test --locked -p nothing-format
just editor-test
```

The format suite is CPU-only. The editor suite uses Metal without opening a window. For host changes, run `just host-test` and the relevant Electron test. For USD or Cycles changes, use the adapter qualification guides. [Test selection](docs/tests.md) · [Performance measurements](docs/performance.md)
