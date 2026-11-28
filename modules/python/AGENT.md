<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# Python rules

- Use `uv` for virtual environments, dependency resolution, locked dependencies, and running scripts and tools.
- Keep `pyproject.toml` and `uv.lock` as the single source of Python dependency and tool configuration.
- Format and lint with `ruff`; type-check with `ty` or `mypy`. <!-- starter -->
- Add type annotations to public functions, service methods, and Pydantic models.
- Fix the underlying mismatch so `ruff` and `ty` pass cleanly; do not add `# type: ignore` or `# noqa`.
- Test with `pytest`; write property-based tests with `hypothesis`.
- Prefer small pure functions and dependency injection over module-level mutable state.
- Use `pathlib` instead of `os.path`; use dataclasses or pydantic for structured data. <!-- starter -->
- No bare `except`; no mutable default arguments. <!-- starter -->
- Use `logging`, not `print`, in library code. <!-- starter -->
- Use a `src/` layout for packages. <!-- starter -->
