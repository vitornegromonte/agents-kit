<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# Fullstack rules

- Keep each application in its own top-level directory (for example `backend/` and `frontend/`) with its own dependencies and rules.
- Treat the FastAPI OpenAPI schema as the source of truth for the API contract; generate frontend types and clients from it and never hand-duplicate them.
- Ask before changing a shared API contract.
- Normalize API errors in the client into user-facing messages.
- Return one error body shape from every endpoint, for example `{"code", "message", "details"}`. <!-- starter -->
- Use the dev server proxy instead of loosening CORS. <!-- starter -->
- Keep secrets and database access out of browser code; document every environment variable in `.env.example`.
- Run all services with one command (for example `docker compose up`).
- When a change touches the API contract, run the checks of both sides before declaring done. <!-- starter -->
