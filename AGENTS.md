# Working on Nothing

Nothing is a creative engine for graphics, animation, and film. The native
engine works with editable `.nothing` scenes and films arranged through a
separate `.timeline` index. The `libnothing` SDK owns authoring from Python
and JavaScript. Start in the owning project below for build and test
instructions.

| Area | Instructions |
| --- | --- |
| `runtime/` | Nothing’s native scene and film engine, CLI, and desktop hosts. [Native engine instructions](./runtime/AGENTS.md) |
| `sdk/` | The [libnothing checkout SDK](./sdk/README.md) for Python and JavaScript and its [shared tests](./sdk/parity/README.md). [SDK decisions and backlog](./sdk/TODO.md) · [Native engine instructions](./runtime/AGENTS.md) |
| `ncf/` | The `.nothing` specification, examples, and standalone previewer. [Format instructions](./ncf/AGENTS.md) |
| `timeline/` | The `.timeline` composition index specification and conformance cases. [Format instructions](./timeline/AGENTS.md) |
| `n2/` | N2 Web rendering, Grida Canvas WASM compatibility, and reftest tooling. [N2 contributor instructions](./n2/AGENTS.md) |
| `gfbs/` | The `.grida` FlatBuffers schema and bindings contract. [Schema instructions](./gfbs/AGENTS.md) |
| `libs/` | First-party libraries with independent build and test entry points. [cycles-rs instructions](./libs/cycles-rs/AGENTS.md) |
| `www/` | The public site and working-group documentation build. [Website instructions](./www/AGENTS.md) |
| `docs/` and `archive/` | Shared documentation and historical records. [Working-group index](./docs/wg/index.md) · [Archive map](./archive/README.md) |

The Grida product monorepo owns its editor, packages and services. Its
published `@grida/canvas-wasm` dependency is subject to the
[N2 freeze contract](./n2/AGENTS.md#the-freeze-contract-v1).
[Grida product repo](https://github.com/gridaco/grida)

Keep focused demonstrations here. [Grida Examples](https://github.com/gridaco/examples)
owns standalone sample projects. When working across both repositories,
follow each one's contributor instructions and run its checks there.

## Shared rules

- **Issues and pull requests.** Read the [matching templates](./CONTRIBUTING.md#issues-and-pull-requests)
  before writing a body, including with `--body-file`. Show static results
  with stills and motion with an animated WebP, GIF or short video. Prefer
  `gh issue create`, `gh issue edit`, `gh pr create` or `gh pr edit` with
  [`--attach` once per file](./CONTRIBUTING.md#attach-media-with-github-cli).
  Keep review-only captures out of Git.
- **Patrol before drop.** Before deleting, replacing, or resolving a conflict,
  triage the affected material and record what it carries. Re-home load-bearing
  constraints and name deliberate drops in the commit.
- **Preserve published contracts.** Keep public identifiers, file compatibility,
  and publication obligations intact during directory moves. Review legacy
  designations and retirements with the repository owner.
- **CI follows project inputs.** Scope each project's checks to its files and
  declared dependencies. Include changes to shared fixtures or tools in each
  consumer's trigger set. Run the owning project's checks from its workspace.
- **Preserve evidence.** Keep frozen records and source fixtures available.
  The N2 conformance score remains unratified. [FLIP decision](https://github.com/gridaco/nothing/issues/49)

## Shared resources

- `fixtures/` holds shared test corpora. Initialize the pinned fixtures
  submodule and run `bin/check-fixtures` before using shared fonts.
- `third_party/` holds vendored references and pinned submodules.
- `bin/` holds shared tools and existing engine checks. Declare each script
  as a dependency of the projects that run it.
- [Performance measurements](performance/README.md) share reference machine
  identities and comparison rules. Projects own workloads and acceptance.
- `.agents/skills/` holds contributor skills. Apply the project instructions
  and keep skill references current.
- Keep working plans in ignored `*.plan.md` files. File work items in issues
  and durable documentation with its owner.

Use repository-relative links within this repository. Use absolute GitHub
links for other repositories and the published npm README. The Nothing site
publishes `docs/wg/` at `/docs/wg/` and the native film guide at `/docs/film`.
[Link rules](./.agents/skills/links/SKILL.md)

The [cutover plan](https://github.com/gridaco/nothing/issues/150) records
the project boundaries and native engine import. The [cutover archive](./archive/cutover.md) pins the original records and migration instructions.
