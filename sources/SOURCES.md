# Sources

Provenance of the rules and agents imported into `modules/`. Update this file on every re-import.

| Source | Location | Revision | Imported | Feeds |
|---|---|---|---|---|
| tiny-rules.md | `sources/tiny-rules.md` (copy) | n/a | 2026-11-28 | pytorch, react, fastapi, base |
| CeetLode | github.com/vitornegromonte/ceetlode | `a90d69adb383fddc2e20d05433be6f8b3f00f9c4` | 2026-11-28 | fullstack, frontend, fastapi, python, testing, base |
| pretty_duck | github.com/vitornegromonte/pretty_duck, branch `feature/domain-compression` | `0ad9c9315be3f8c0fbf188c0f0563ccb1a68d643` | 2026-11-28 | ml-research (8 agents, 3 skills, rules) |

Notes:
- pretty_duck has 8 agents (no `supervisor`); orchestration is the `/research` skill, shipped in `modules/ml-research/skills/`.
- Project-specific names, paths, and hosts were replaced with pointers to `CLAUDE.md`.
- Not imported: pretty_duck hooks (`protect_paths.py`, `run_tests.py`) and the `sync-remote` skill (machine-specific); CeetLode project specs (`docs/`).
- Lines tagged `<!-- starter -->` in modules are not from these sources.
