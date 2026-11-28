<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# TypeScript rules

- Enable `strict` mode. <!-- starter -->
- No `any`: use `unknown` and narrow it. <!-- starter -->
- No non-null assertions (`!`) unless a comment states the invariant that makes them safe. <!-- starter -->
- Prefer `import type` for type-only imports. <!-- starter -->
- Validate external data at the boundary with zod or similar. <!-- starter -->
- Lint with ESLint and format with Prettier. <!-- starter -->
- Use `bun` for dependencies and scripts unless the project already uses another package manager.
