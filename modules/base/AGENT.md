<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# Base rules

- Read the relevant files before editing; follow the conventions already in the code. <!-- starter -->
- Keep diffs small and focused. No drive-by edits. <!-- starter -->
- Ask before large refactors, new dependencies, schema changes, or shared API contract changes.
- One logical change per commit, with an imperative subject that says why. <!-- starter -->
- Never commit secrets, `.env` files (commit `.env.example`), data, or checkpoints.
- Say when you are uncertain. Do not guess APIs, paths, or results. <!-- starter -->
- Run the smallest relevant tests and lint before reporting a change complete; report failures as they are.
- Never remove a failing test or weaken validation to get to green.
- Comments state intent, invariants, and contracts. Never write comments that justify a workaround, quick fix, or hack: resolve the root issue in code.
- Never use suppressions (`# type: ignore`, `# noqa`, `eslint-disable`, `@ts-ignore`) as a substitute for correct types or architecture.
- Write comments, docs, commit messages, and replies in ASD-STE100 style: short sentences, simple words, active voice, one idea per sentence.
