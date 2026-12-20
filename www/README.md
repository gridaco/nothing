# nothing.graphics

The public website and documentation workspace for the Nothing graphics engine.

## Development

From `www/`:

```bash
pnpm install --frozen-lockfile
pnpm dev
```

Production checks:

```bash
pnpm fmt:check
pnpm types:check
pnpm lint
pnpm test:format
pnpm build
```

After the production build, start `pnpm start --hostname 127.0.0.1 --port 3419`
in one terminal and run `pnpm smoke:format` in another. The check crawls the
manual, verifies canonical and Markdown delivery, exercises exact-name
search and checks the source and image bytes for published visual examples.

Run `FORMAT_SMOKE_ORIGIN=https://nothing.graphics pnpm smoke:format` to
include the hosted response-header checks. Vercel appends `Accept` to the
framework's `Vary` header for negotiated documentation URLs. Successful
Vercel deployments also run the focused GET and HEAD check.

The [scene format manual](https://nothing.graphics/docs/format) has a
[compact authoring guide](https://nothing.graphics/docs/format/llms.txt)
and a [complete scene format text export](https://nothing.graphics/docs/format/llms-full.txt).

The [film authoring guide](https://nothing.graphics/docs/film) is generated
from [the native workspace's text guide](../runtime/llms.txt) and is available in
[plain text](https://nothing.graphics/docs/film/llms.txt). Development and
production builds stage this guide before loading the docs collection. To
refresh it during a running development session, run `node scripts/prepare-films.mjs`.

The site publishes the canonical [.timeline specification](../timeline/spec/README.md)
at [/docs/timeline](https://nothing.graphics/docs/timeline).

Edit the [repository-root text index](../llms.txt) to update the
[published index](https://nothing.graphics/llms.txt). The website serves its
bytes directly in development and prerenders them during production builds.
The [detailed documentation index](https://nothing.graphics/docs/llms.txt)
lists individual published pages with descriptions from the docs collections.

Vercel builds from `www/` and reads working-group documents from `docs/wg/`,
selected contracts from `ncf/spec/`, guides from `ncf/docs/guides/` and
generated articles from `ncf/docs/reference/`. The compact guide, changelog and
implementation evidence come from `ncf/`. Development and production builds
copy checked scene sources and frame samples from `ncf/docs/media/` into the
generated `www/public/format/` directory for delivery at `/format/`. Restart
the dev server after regenerating the media. The deployment install command
uses the pnpm version declared in this project's package manifest. [Deployment configuration](./vercel.json)

## Preview the SDK manual

Use the [SDK contributor commands](../sdk/tools/README.md) for live editing.
The site consumes the checked-in [API extract](../sdk/docs/generated/api.json),
guides and runnable files with Node alone. The website never runs SDK code.
The [Python package guide](../sdk/python/README.md) supplies the cookbook.
Multi-file Python examples name their scripts and helpers in an
[example manifest](../sdk/docs/examples/peach/example.json). Each script
is available separately and in a reproducible ZIP. Both language variants
of the [bird guide](../sdk/docs/guides/bird-pair.md) use a separate copy
of the [original drawing](../ncf/docs/media/bird-pair/bird-hop.nothing).

From this directory run `pnpm test:sdk`, then
`SDK_DOCS_PREVIEW=1 pnpm build`. Start the local server on port 3419
as above and run `SDK_DOCS_PREVIEW=1 pnpm smoke:sdk`. This checks
the pages at `/docs/sdk`, paired and Python-only examples in Markdown,
downloads, ZIP contents, search by member or alias, reference links,
the sitemap and the cookbook code in the full text export.

Stop the server, run `pnpm build` and start it again. Run `pnpm smoke:sdk`
without the preview variable to verify that SDK pages and downloads
are absent. Ordinary site builds and Vercel deployments clear any local
SDK preview before collecting pages.

## Publishing film examples

The [Film example standard](../runtime/docs/example-standard.md) covers
the film, teaching edit, public assets and independent authoring checks.
The [publication list](lib/film-examples.ts) maps source files to stable page
URLs, timing, preview descriptions and the two values in each comparison.
The [public gallery](../runtime/examples/gallery.md) helps visitors pick and edit
a film. Keep the [full project catalog](../runtime/examples/README.md) and its
build instructions in the repository. Teach edge cases with a minimal
example beside the relevant specification rule.
The pages at `/docs/film/examples` and `/docs/film/character-motion` use the
same source files as the repository. The website serves their combined
text at `/docs/film/llms-full.txt`. Keep the short guide at `/docs/film/llms.txt`.

Run `node scripts/prepare-films.mjs` to refresh the generated film docs and assets. The
script reads the named project folders, guides, trial submissions, rendered
media and Arcade's shared PNGs. It writes only under generated directories
in `www/`. It bundles the relative resources for an editable copy, checks
the comparison value and extracts the Pip project from the guide's code
blocks. ZIPs at `/film/<id>.zip` contain regular files. The proof images in
each film download live in `review/`.

For each new example, update the [workflow inputs](../.github/workflows/node.yml)
and [deployment allowlist](../.vercelignore). Run the production checks above
and open the site at desktop and phone widths. The smoke suite covers the
film URLs, negotiated Markdown, sitemap, search order, text exports, share
cards, previews, source bindings and downloads. Unzip each film outside the
checkout and compare its documented frames in a compatible Nothing build.
