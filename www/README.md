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

The [N4 film authoring guide](https://nothing.graphics/docs/n4) is generated
from [N4's text guide](../n4/llms.txt) and is available in
[plain text](https://nothing.graphics/docs/n4/llms.txt). Development and
production builds stage this guide before loading the docs collection. To
refresh it during a running development session, run `node scripts/prepare-n4.mjs`.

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
