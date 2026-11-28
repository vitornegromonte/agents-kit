# agent-kit

A cookiecutter for agent instructions. One command copies the right rule modules into a project, installs the subagents and skills those modules ship, and wires everything into `CLAUDE.md` without touching your own notes. Needs bash and python3 (stdlib only); works on macOS and Linux.

## Quick start

```bash
./install.sh                  # symlinks bin/agent-init into ~/.local/bin
cd my-project
agent-init --detect           # which modules would be chosen
agent-init --dry-run          # what would change
agent-init                    # detect and install
agent-init python fastapi     # or name modules explicitly
```

Result in the project:

```
.agents/<module>/AGENT.md     rules, one file per module
.agents/.agent-kit-manifest   what the kit installed, with hashes
.claude/agents/*.md           subagents shipped by modules
.claude/skills/*/SKILL.md     skills shipped by modules
CLAUDE.md                     managed block + your "Project notes"
```

`CLAUDE.md` looks like this; edit anything outside the markers freely:

```
# Project instructions

<!-- agent-kit:start -->
@.agents/base/AGENT.md
@.agents/python/AGENT.md
<!-- agent-kit:end -->

## Project notes
```

## Options

| Option | Effect |
|---|---|
| `--list` | modules, which are installed here, agents and skills each ships |
| `--detect` | print the modules auto-detection would choose |
| `--dry-run` | print what would change; change nothing |
| `--update` | re-copy installed modules from the kit; diffs for files you edited |
| `--remove <m>` | unwire, delete `.agents/<m>/`, delete its unmodified agents and skills |
| `--with-subagents` | also install `claude-agents/*` (generic `code-reviewer`) |
| `--agents-md` | write the block to `AGENTS.md`; `CLAUDE.md` just imports `@AGENTS.md` (sticky on later runs) |
| `--force` / `--skip-existing` | overwrite or keep locally modified files without asking |
| `-C <dir>` | run in another directory |

`AGENT_KIT_DIR` overrides the kit location (otherwise the script's real path, following symlinks).

## Modules

```
modules/<name>/
  AGENT.md        required: concise imperative rules, starting with the "managed by agent-kit" comment
  detect          optional executable: exit 0 if the module applies
  agents/*.md     optional: subagents, installed to .claude/agents/
  skills/<s>/     optional: skills (SKILL.md and files), installed to .claude/skills/<s>/
```

Modules are additive and each rule lives in exactly one module: `react` complements `frontend` and `typescript`; `fastapi` complements `python`; `pytorch` and `jax` complement `python` and `ml-research`; `ml-correctness` holds framework-agnostic numerics, correctness-test, and distributed rules; `fullstack` holds only the rules about the seam between a Python backend and a JS/TS frontend. A fullstack project gets `python typescript frontend fastapi react fullstack` together. `tests/run.sh` fails if the same rule line appears in two modules.

Lines tagged `<!-- starter -->` are not from your own rules (tiny-rules.md, CeetLode, pretty_duck); they are gap-fillers. Rust, C/C++ and python-native are entirely starter content.

`ml-research` ships 8 agents (scout, literature-retriever, evidence-auditor, adversarial-reviewer, research-strategist, experiment-engineer, experiment-evaluator, reviewer) and three skills. Subagents cannot spawn subagents, so the orchestrator is the `/research` skill running in the main session. Project names, paths and hosts were replaced by pointers to `CLAUDE.md` ("the project's test command", "the library package"); put those values under Project notes. Note that three of the agents (adversarial-reviewer, evidence-auditor, experiment-evaluator) set `omitClaudeMd: true`, so they will not see the kit's rules; that is intentional in your originals.

### Add a module

1. `mkdir modules/<name>` and write `AGENT.md` (header comment, then bullets).
2. Add a `detect` script if it can be auto-detected (`chmod +x`).
3. Optionally add `agents/` and `skills/`.
4. Optionally list it in `ORDER` in `bin/agent-init` to control its place in the block; unlisted modules come last.
5. Run `tests/run.sh`.

### Write a `detect` script

Run from the project root; exit 0 if the module applies. Source the helper library and use its checks, which look at the root plus two levels of subdirectories and skip `node_modules`, `.venv`, `target`, `build`, `dist`, `.git`:

```bash
#!/usr/bin/env bash
set -euo pipefail
. "${AGENT_KIT_DIR:?}/lib/detect-lib.sh"
ak_python && ak_py_dep 'fastapi'
```

Helpers: `ak_any f|d <glob>...` (files or dirs exist), `ak_files_grep <regex> <glob>...`, `ak_py_dep <regex>` (Python dependency files), `ak_pkg_dep <regex>` (package.json keys), `ak_python`, `ak_frontend`.

## How your local edits are protected

`.agents/.agent-kit-manifest` records `hash<TAB>path<TAB>module` for every file the kit installed, using the hash of the kit version at install time. For each destination:

- missing: installed;
- identical to the kit: nothing to do;
- differs, but still matches its manifest hash (you never touched it): updated to the kit version;
- differs and does not match (you edited it): never overwritten silently. A diff is shown, then `--force` overwrites, `--skip-existing` keeps, and an interactive terminal asks. Non-interactive runs keep your file.

`--remove` deletes only files that still match their manifest hash; edited agents and skills stay. Files in `.agents/<module>/` are removed with the module. The managed block in `CLAUDE.md` is the only region the kit rewrites; everything outside the markers is preserved byte for byte, and the module list is merged additively.

## Re-importing sources

`sources/SOURCES.md` records where the rules came from and at which commit (CeetLode `a90d69a`, pretty_duck `0ad9c93` on `feature/domain-compression`), plus `sources/tiny-rules.md`. To re-import:

1. Clone the repo again and note `git rev-parse HEAD`.
2. `git diff <old-commit> <new-commit> -- AGENTS.md backend/AGENTS.md frontend/AGENTS.md` (CeetLode) or `-- .claude/agents .claude/skills .claude/rules` (pretty_duck).
3. Apply the changes to the target modules by hand, reapplying the generic replacements described in `sources/SOURCES.md`; keep your wording.
4. Update the commit hash and date in `sources/SOURCES.md`, run `tests/run.sh`.
5. In projects: `agent-init --update`.

## Tests

```bash
tests/run.sh
```
