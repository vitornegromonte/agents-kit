<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# Frontend rules

- Use semantic HTML, associate labels with form controls, and make every interaction work by keyboard.
- Do not rely on color alone to convey status; maintain contrast.
- Check layouts at 320px, 768px, 1024px, and 1440px.
- Build loading, empty, and error states for every async view.
- Use component-local state first, URL state for filters and navigation, a query library (for example TanStack Query) for server state and caching, and a global store only when state is shared across unrelated parts.
- Keep API calls in the API client and query hooks, not in components.
- Keep business logic out of components; move it into pure functions or hooks. <!-- starter -->
- Cancel or disable duplicate submissions while a request is in progress.
- Use one styling convention per project (utility classes or CSS modules); no ad-hoc inline styles. <!-- starter -->
