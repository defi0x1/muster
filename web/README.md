# Muster web

- `pnpm install` once.
- `pnpm dev` serves the site on Vite and proxies `/api`, `/worker` and `/git` to the broker on 127.0.0.1:7777.
- `pnpm build` writes `dist/`, which the broker embeds.
- `pnpm test` runs the Vitest tests; `pnpm typecheck` runs tsc.
