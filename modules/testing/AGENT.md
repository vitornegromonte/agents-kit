<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# Testing rules

- Name tests after the behavior they check. <!-- starter -->
- Test behavior, not implementation. <!-- starter -->
- Do not mock what you own. <!-- starter -->
- Make tests deterministic: seed randomness and freeze time. <!-- starter -->
- Write a failing test first when fixing a bug. <!-- starter -->
- Use Vitest and Testing Library for component behavior, and Playwright for critical browser workflows.
- Use property-based tests (`fast-check` for JS and TS) for domain rules and pure helpers: assert invariants under meaningful preconditions, bound example counts, fix the seed in CI, and turn important counterexamples into regression tests.
