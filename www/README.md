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
pnpm build
```

Vercel builds from `www/` and reads the shared working-group documents from
`docs/wg/`. The deployment install command uses the pnpm version declared in
this project's package manifest. [Deployment configuration](./vercel.json)
