<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# React rules

- Do not use `useEffect` in product code for state synchronization or data flow. Use event handlers, derived state during rendering, or external store subscriptions.
- Confine unavoidable effects for third-party imperative libraries (editors, charts) to one small wrapper hook, never feature components. <!-- starter -->
- Never use `setTimeout`, `requestAnimationFrame`, or `requestIdleCallback` to patch over mismatches between imperative code and React's declarative model; fix the state architecture.
- Write declarative patterns that pass deterministic linting and static analysis without suppressions.
- Use functional components and hooks. Prefer small composable components (about 200 lines at most); extract hooks and presentational pieces.
- Prefer named exports, except where the framework requires a default export (for example Next.js pages).
- Colocate each component with its focused tests.
