# Superadmin Panel

A production-quality, auth-first admin dashboard built on Next.js 16 (App Router) and SuperTokens.

## Stack

- **Framework:** Next.js 16 (App Router, TypeScript strict)
- **Auth:** SuperTokens (EmailPassword + TOTP MFA)
- **Authorization:** a single `superadmin` role, checked directly - no multi-role RBAC recipe or
  tenant plugin yet (see `apps/admin/AGENTS.md`)
- **Styling:** Tailwind CSS 4
- **State:** local React state - no client state library
- **Tests:** Jest + React Testing Library (≥95% coverage), Playwright (E2E)
- **Monorepo:** pnpm workspaces + Turborepo
- **Database:** Postgres via `@superadmin/database` (Prisma, RLS-enforced)

## Getting Started

Install stable Rust with Cargo and a native linker before running the panel or its tests.
The panel uses Rust to prepare dashboard summaries, filter lists, process submissions
and generate downloads. The web application still uses TypeScript to serve pages and
handle browser interactions.

Development, build and test commands compile the native module for the current platform.
Restart the development server after editing Rust source. Finish a build before starting
tests in the same checkout.

Copy `apps/admin/.env.example` to `apps/admin/.env.local` and fill in `SUPERTOKENS_CONNECTION_URI`,
`SUPERTOKENS_API_KEY`, and `DATABASE_URL` first - the app throws on boot without them. For a local
SuperTokens core + Postgres, `docker-compose.dev.yml` at the repo root starts both.

```bash
pnpm install
pnpm dev
```

## Apps & Packages

| Path                | Description                                        |
| ------------------- | -------------------------------------------------- |
| `apps/admin`        | Next.js superadmin dashboard                       |
| `packages/types`    | Shared data types for Rust and TypeScript          |
| `packages/database` | Prisma schema, migrations, RLS policies (Postgres) |

## Documentation

- [`docs/adr/`](./docs/adr/) - architecture decision records.

## Scripts

```bash
pnpm build          # Build all packages
pnpm dev            # Start dev servers
pnpm lint           # Lint all packages
pnpm type-check     # TypeScript check all packages
pnpm test           # Run tests (use --filter for scoped runs)
pnpm format         # Prettier format
pnpm verify         # Full pre-merge gate: lint + type-check + test + build
```
