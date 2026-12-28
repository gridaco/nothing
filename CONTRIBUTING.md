# Contributing to Nothing

Start in the [project that owns the change](AGENTS.md). Each project has
its own build and test commands. For bugs in the Grida product editor or
services, use [gridaco/grida](https://github.com/gridaco/grida/issues).

## Rust toolchains

Use the latest [stable Rust release](https://blog.rust-lang.org/releases/latest/)
and pin its exact patch version. Keep the [repository default](rust-toolchain.toml)
and the independent [runtime](runtime/rust-toolchain.toml),
[cycles-rs](libs/cycles-rs/rust-toolchain.toml), [NCF](ncf/rust-toolchain.toml)
and [N2](n2/rust-toolchain.toml) pins in sync. Preserve each workspace's
lockfile and run its checks separately. Document any older toolchain next
to its pin with the incompatibility and the check needed to retire it.

Use [rustup](https://rustup.rs/) and start Cargo in the owning directory.
Rustup selects a toolchain from the working directory, even when Cargo
takes a different `--manifest-path`. The root default covers repository
commands and the standalone SDK experiment. If a version differs, check
`rustup show active-toolchain`, `rustc --version`, `cargo --version`,
`PATH`, `RUSTUP_TOOLCHAIN`, `RUSTC` and `CARGO_BUILD_RUSTC`.
CI uses the same files. Native packaging checks both tool versions before
building its dependencies.

The [canvas WASM build](docs/contributing/setup.md#emscripten) needs its
own compiler for the prebuilt Skia archives. Run native checks from `n2/`.
See the [direct dependency review](docs/contributing/rust-dependencies.md)
before refreshing lockfiles.

## Where examples belong

Keep a focused demonstration with the engine or format it exercises. If you
expand it into a standalone project, develop that sample in
[Grida Examples](https://github.com/gridaco/examples) and link back to the
original. If a sample reveals a bug, bring the smallest reproducible case
back here with the expected result.

## Issues and pull requests

[Open an issue](https://github.com/gridaco/nothing/issues/new/choose) using
the pair that fits the change. Use the same sections in the pull request.
Carry over the example and expected result, then show what the implementation
actually does. Link the issue if one exists.

| Choose by effect | Issue | Pull request |
| --- | --- | --- |
| **General** for builds, infrastructure, internal refactors and contributor docs | [General](.github/ISSUE_TEMPLATE/general.md) | [Default](.github/pull_request_template.md) |
| **Rendering and behavior** for pixels, motion, interactions, CLI or SDK behavior and the website | [Behavior issue](.github/ISSUE_TEMPLATE/behavior.md) | [Behavior PR](.github/PULL_REQUEST_TEMPLATE/behavior.md) |
| **File formats** for the meaning of a saved file, its schema or its compatibility rules | [Format issue](.github/ISSUE_TEMPLATE/format.md) | [Format PR](.github/PULL_REQUEST_TEMPLATE/format.md) |

For example, if a placed SVG looks blurry in one renderer, use **Rendering
and behavior**. If the question is how every reader should size an SVG
without dimensions, use **File formats**. If the rule and the renderer
change together, use one format PR and include the visual comparison.

On GitHub, start a [behavior PR](https://github.com/gridaco/nothing/compare?expand=1&template=behavior.md)
or a [format PR](https://github.com/gridaco/nothing/compare?expand=1&template=format.md)
and select the branches. If you already have a compare URL, add
`template=behavior.md` or `template=format.md` to its query before writing.

## Evidence for review

- **Rendering and motion.** Use the same source, viewport and settings on
  both sides. Point to a detail a reviewer can recognize. Attach matched
  stills for a static difference. For movement, attach a looping animated
  WebP, GIF or short video. Give a frame or time and say whether to play,
  scrub or seek there.
- **Commands and APIs.** Give the working directory, the smallest runnable
  command or call, and what the caller gets back. Include the next step
  when an exit status, error or output file changes it. Label illustrative
  output in proposals.
- **Formats.** Show the smallest file that distinguishes the rules. Derive
  the expected result from the contract, then report each reader's result
  separately. Include a refusal or round trip when it matters. Identify
  proposals still awaiting a decision.

Run the owning project's checks and report results and gaps. Include the
device, backend and build profile when they matter. For performance claims,
compare the same workload and verify the output. Follow the project's
documentation and changelog conventions.

## Attach media with GitHub CLI

Use [GitHub CLI 2.99 or newer](https://github.blog/changelog/2026-09-01-github-cli-media-in-issues-pull-requests-and-comments/)
with repository write access. Check `gh pr edit --help` for `--attach`
before opening a browser. Use GitHub's web uploader if CLI uploads are
unavailable. Issue templates use the display name and PR templates use
the filename.

```sh
gh issue create --template "Rendering and behavior" --attach ./problem.webp
gh pr create --draft --template behavior.md --attach ./demo.webp
gh pr create --draft --template format.md
```

When using `--body` or `--body-file`, read the matching template first and
keep its headings. Omit issue front matter and instruction comments.
To edit the PR for the current branch, start from its latest description
in a new file.

```sh
gh pr view --json body --jq .body > review.md
```

In `review.md`, add the comparison under **Evidence** for a behavior PR
or **Minimal example** for a format PR. Use the same paths in the Markdown
and the upload command.

```md
| Before | After |
| --- | --- |
| ![Sun with a blurred edge](./before.png) | ![Sun with a sharp edge](./after.png) |
```

```sh
gh pr edit --body-file review.md --attach ./before.png --attach ./after.png
```

This replaces the description. The CLI rewrites matching image paths in
place and appends other attachments. To append a clip without replacing
the text, run `gh pr edit --attach ./demo.webp`. The same flag works on
`gh issue edit NUMBER`. Check the result before retrying a failed upload.
Some files may already be attached.

Keep review-only files out of Git. Remove secrets, private paths and
artwork you cannot share. Preserve the source fixtures, conformance cases
and reviewed documentation media that belong in the project. See the
[Nothing asset policy](runtime/docs/assets.md) and [NCF media workflow](ncf/CONTRIBUTING.md#updating-documentation-and-example-media).
