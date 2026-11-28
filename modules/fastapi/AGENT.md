<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# FastAPI rules

- Never call blocking I/O inside `async def` route handlers: no `requests`, synchronous DB drivers, heavy file I/O, or `time.sleep()`.
- Inside `async def`, use async-native clients (`httpx`, async SQLAlchemy, `aiofiles`); use `async def` only when the underlying stack is async.
- Use a standard `def` endpoint for blocking work so FastAPI runs it on a threadpool.
- Routers only validate requests, serialize Pydantic responses, and delegate to services. Never put queries, raw SQL, or business or ML pipeline logic in a handler.
- Router modules import only service interfaces and Pydantic schemas from the project; never database sessions, ML model definitions, or worker scripts.
- Validate request bodies and query parameters with Pydantic. Never return ORM models directly; keep persistence models and API schemas separate.
- Return documented HTTP status codes and structured error bodies; never leak stack traces or database errors.
- Store configuration in environment variables and validate it with Pydantic settings.
- Define every schema change in a migration (Alembic) and smoke-test upgrade and downgrade.
- Use transactions for operations that must be atomic; avoid N+1 queries and unbounded list queries.
- Test route behavior, validation, transactions, and migrations. Never test against a production database; isolate fixtures and reset state between tests.
