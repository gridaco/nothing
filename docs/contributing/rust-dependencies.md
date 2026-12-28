# Rust dependency follow-up · 2026-12-28

At `1a7c2324`, 17 of 38 direct registry dependencies in runtime, 14 of 25 in
NCF and 48 of 59 in N2 had a newer stable release. The only direct dependency
of cycles-rs, `anyhow` 1.0.105, was current. N2 also uses six packages from
one Git revision. Its two direct `zip` versions count as one package.

This snapshot compares each first-party member's normal, build, dev, optional
and target-specific dependencies with its workspace's lockfile and the
[crates.io index](https://doc.rust-lang.org/cargo/reference/registry-index.html).
It excludes local paths, vendored code, prereleases and yanked upgrade targets.
The arrows show locked → candidate versions, omitting build metadata. Candidates
satisfying [Cargo requirements](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#default-requirements)
still need resolution and tests in each workspace.

## 1. Address the yanked version first

Runtime locks [`serde` 1.0.229](https://index.crates.io/se/rd/serde), now
yanked. Update to 1.0.230 separately, review `serde_core` and `serde_derive`
together and run format round trips. The existing lockfile still permits
[locked builds](https://doc.rust-lang.org/cargo/commands/cargo-yank.html).

## 2. Refresh within current requirements

Cargo flagged `grida`'s `async-trait` and `json-patch` and `grida_dev`'s
`zip` and local `fonts` dependencies as unused in a native build. Verify
their consumers across targets and features before updating or removing
them. Run N2's [lockfile gate](../../bin/check-cargo-lock-additions-only)
on any resolution changes.

Start with small patch sets. Check text boundaries, color and decoding output
for data-sensitive changes. Exercise shared NCF crates with both NCF and
runtime lockfiles.

| Workspace | Patch upgrades |
| --- | --- |
| Runtime | `clap` 4.6.9 → 4.6.10, `getrandom` 0.4.3 → 0.4.4, `libc` 0.2.191 → 0.2.192, `serde_json` 1.0.154 → 1.0.157, `yoke` 0.8.3 → 0.8.4 |
| Runtime and NCF | `moxcms` 0.8.1 → 0.8.2, `unicode-script` 0.5.7 → 0.5.9 |
| NCF | `unicode-ident` 1.0.18 → 1.0.27, `zune-core` 0.5.4 → 0.5.6, `zune-jpeg` 0.5.15 → 0.5.19 |
| NCF and N2 | `num-bigint` 0.4.6 → 0.4.8 |
| N2 | `anyhow` 1.0.100 → 1.0.105, `async-trait` 0.1.88 → 0.1.95, `atomic_refcell` 0.1.13 → 0.1.14, `futures` 0.3.31 → 0.3.34, `glob` 0.3.3 → 0.3.4, `rustc-hash` 2.1.1 → 2.1.5 |
| N2 | `image` 0.25.8 → 0.25.10, `imgref` 1.12.0 → 1.12.3, `kurbo` 0.13.1 → 0.13.2, `rendiff` 0.2.1 → 0.2.2, `svgtypes` 0.16.0 → 0.16.2 |
| N2 | `pulldown-cmark` 0.13.0 → 0.13.6, `reqwest` 0.12.19 → 0.12.28, `serde` 1.0.228 → 1.0.230, `serde_json` 1.0.140 → 1.0.157, `toml` 0.9.8 → 0.9.12, `url` 2.5.4 → 2.5.9 |

| Workspace | Compatible minor upgrades |
| --- | --- |
| Runtime | `cc` 1.11.3 → 1.16.0 |
| Runtime and N2 | `unicode-segmentation` 1.13.3 → 1.14.0 |
| NCF and N2 | `clap` 4.5.39 → 4.6.10, `tempfile` 3.20.0 → 3.27.0 |
| N2 | `arboard` 3.6.1 → 3.7.0, `fixed` 1.29.0 → 1.30.0, `json-patch` 4.1.0 → 4.2.0, `tokio` 1.45.1 → 1.55.1 |
| N2 | `zip` 2.4.2 → 2.6.1 in `grida` and 8.2.0 → 8.6.0 in `grida_dev` |

## 3. Review pins and coupled versions separately

- **WASM compiler.** The canvas target depends on [`fixed`](https://index.crates.io/fi/xe/fixed).
  Version 1.30.0 is the last candidate for Rust 1.92. Releases 1.31.0
  and 1.32.0 require Rust 1.93 and 1.97 respectively.
- **N2 cascade.** [Decision D-L](../wg/consolidation/charter.md) prefers the first
  release carrying [servo/stylo#383](https://github.com/servo/stylo/pull/383).
  All 11 affected SVG declarations in [Stylo 0.20.0](https://static.crates.io/crates/stylo/stylo-0.20.0.crate)
  match `a64923b5`. Qualify `stylo`, `stylo_atoms`, `stylo_dom`, `stylo_static_prefs`
  and `stylo_traits` together at 0.20.0 with `selectors` 0.40.0. Latest is
  0.26.0 with `selectors` 0.44.0 and `cssparser` 0.37.0 → 0.38.0.
- **Text.** Runtime and NCF pin `icu_segmenter` 2.0.1 → 2.4.0. Check line
  breaks in both. N2 pins `regex-syntax` 0.8.11 → 0.8.12 for Unicode case
  folding. Revalidate the [text oracle](../../n2/crates/textlayout/Cargo.toml)
  before changing it. The paired `rustybuzz` 0.20.1 pin is current.
- **Graphics and formats.** Runtime's exact `wgpu` 31.0.1 and Apple framework
  pins are current. Test N2 `skia-safe` 0.158.0 → 0.159.0 across native and
  Emscripten development builds, preserving the [published freeze](../../n2/AGENTS.md#the-freeze-contract-v1).
  Both versions of the prebuilt Emscripten archive reference
  `emscripten_longjmp` and `invoke_*`. This upgrade alone cannot retire
  the [WASM toolchain exception](setup.md#emscripten).
  Coordinate `flatbuffers` 25.12.19 → 26.12.11 with [flatc and generated bindings](../../gfbs/README.md).
- **Shared geometry and time.** Runtime and NCF `kurbo` 0.12.0 → 0.13.2 pairs
  with NCF's exact `linesweeper` 0.1.2 → 0.5.0, which requires kurbo 0.13.
  Defer `num-bigint` 0.4.8 (runtime) and 0.4.6 (NCF and N2) → 0.5.1 while
  [`num-rational` 0.4.2](https://index.crates.io/nu/m-/num-rational) expects 0.4 types.
- **Hosts.** Runtime pins optional `egui` 0.33.3 → 0.38.1. In N2 migrate
  `egui`, `egui-winit` and `egui_glow` 0.35.0 → 0.38.1 together. Keep
  `glow` 0.17.0 while [`egui_glow`](https://index.crates.io/eg/ui/egui_glow)
  requires 0.17, even though 0.18.0 is available.

## 4. Schedule other breaking migrations by consumer

| Consumer | Outside current requirements |
| --- | --- |
| Runtime native hosts | `sdl2` 0.38.1 → 0.39.0, `windows` and `windows-core` 0.62.2 → 0.101.0 |
| Runtime and NCF color | `moxcms` 0.8.1 → 0.9.3 |
| NCF images and preview | `base64` 0.22.1 → 0.23.1, `fontdb` 0.23.0 → 0.24.0, `resvg` 0.46.0 → 0.51.0 |
| N2 parsing | `html5ever` 0.36.1 → 0.40.1, `markup5ever` and `xml5ever` 0.36.1 → 0.40.0, `tendril` 0.4.3 → 0.5.1, `quick-xml` 0.37.5 → 0.43.0 |
| N2 layout and editor | `taffy` 0.9.2 → 0.17.0, `rstar` 0.12.2 → 0.14.0, `muda` 0.19.3 → 0.22.3, `rfd` 0.15.4 → 0.18.0 |
| N2 I/O | `json-patch` 4.1.0 → 6.0.0, `reqwest` 0.12.19 → 0.13.5, `ureq` 2.12.1 → 3.6.1, `sha2` 0.10.9 → 0.11.3, `zip` 2.4.2 and 8.2.0 → 9.10.1 |
| N2 tooling | `criterion` 0.5.1 → 0.8.2, `dify` 0.7.4 → 0.8.0, `indicatif` 0.17.11 → 0.18.6, `toml` 0.9.8 → 1.2.3 |

The separate [swing-pair experiment](../../sdk/python/experiments/swing_pair/Cargo.toml)
had no tracked lockfile at this baseline. Its `sha2` 0.10 requirement excludes
0.11.3. Its `anyhow`, `serde_json` and `tempfile` ranges admit current releases.
