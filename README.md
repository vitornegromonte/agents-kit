# agent-kit

A cookiecutter for agent instructions. One command copies the right rule modules into a project, installs the subagents and skills those modules ship, and wires everything into `CLAUDE.md` without touching your own notes. `agent-init` is a single Rust binary (about 2.4 MB, detection in about 40 ms). The kit itself stays plain files, so you edit rules in a text editor and never rebuild.

## Quick start

```bash
./install.sh                  # cargo build --release, symlink into ~/.local/bin
cd my-project
agent-init                    # in a terminal: interactive picker with detected modules pre-selected
agent-init --detect --why     # which modules, and why
agent-init --dry-run          # what would change
agent-init python fastapi     # name modules explicitly (no prompts)
agent-init --yes              # detect and install without any prompt (CI, scripts)
agent-init status             # what is installed, outdated, or edited
```

Requires a Rust toolchain only to build. Tests: `tests/run.sh` (builds the binary if missing).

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

## Commands and options

| Command | Effect |
|---|---|
| `agent-init` | picker (terminal) or detect-and-install (non-interactive) |
| `agent-init status` | per module: ok, outdated (kit is newer), modified (you edited it), missing |
| `agent-init diff [module...]` | how local files differ from the kit |
| `agent-init doctor` | check manifest and block; exit 1 on problems |

| Option | Effect |
|---|---|
| `--list` | modules, which are installed here, agents and skills each ships |
| `--detect` | print the modules auto-detection would choose; `--why` adds the reason |
| `--dry-run` | print what would change; change nothing |
| `--update` | re-copy installed modules from the kit; diffs for files you edited |
| `--remove <m>` | unwire, delete `.agents/<m>/`, delete its unmodified agents and skills |
| `--with-subagents` | also install `claude-agents/*` (generic `code-reviewer`) |
| `--agents-md` | write the block to `AGENTS.md`; `CLAUDE.md` just imports `@AGENTS.md` (sticky on later runs) |
| `--force` / `--skip-existing` | overwrite or keep locally modified files without asking |
| `--yes` | never open the picker or prompt (local edits are still kept) |
| `--json` | machine-readable output for `--detect`, `--list`, `status` |
| `-C <dir>` | run in another directory |

The picker shows every module with its description and, for detected ones, the reason. It suggests modules that go with your choice (`react` suggests `frontend` and `typescript`), previews the plan, and asks once before writing. Conflicts with edited files are shown as colored diffs, with `y / N / a(ll) / s(kip all)`. `NO_COLOR` disables colors.

`AGENT_KIT_DIR` overrides the kit location; otherwise the binary looks for `modules/` above its real path, following symlinks.

## Modules

```
modules/<name>/
  AGENT.md        required: concise imperative rules, starting with the "managed by agent-kit" comment
  module.toml     optional: description, order, implies, detect rules
  detect          optional executable fallback when module.toml has no rules
  agents/*.md     optional: subagents, installed to .claude/agents/
  skills/<s>/     optional: skills (SKILL.md and files), installed to .claude/skills/<s>/
```

Modules are additive and each rule lives in exactly one module: `react` complements `frontend` and `typescript`; `fastapi` complements `python`; `pytorch` and `jax` complement `python` and `ml-research`; `ml-correctness` holds framework-agnostic numerics, correctness-test, and distributed rules; `fullstack` holds only the rules about the seam between a Python backend and a JS/TS frontend. A fullstack project gets `python typescript frontend fastapi react fullstack` together. `tests/run.sh` fails if the same rule line appears in two modules.

Lines tagged `<!-- starter -->` are not from your own rules (tiny-rules.md, CeetLode, pretty_duck); they are gap-fillers. Rust, C/C++ and python-native are entirely starter content.

`ml-research` ships 8 agents (scout, literature-retriever, evidence-auditor, adversarial-reviewer, research-strategist, experiment-engineer, experiment-evaluator, reviewer) and three skills. Subagents cannot spawn subagents, so the orchestrator is the `/research` skill running in the main session. Project names, paths and hosts were replaced by pointers to `CLAUDE.md` ("the project's test command", "the library package"); put those values under Project notes. Note that three of the agents (adversarial-reviewer, evidence-auditor, experiment-evaluator) set `omitClaudeMd: true`, so they will not see the kit's rules; that is intentional in your originals.

### Add a module

1. `mkdir modules/<name>` and write `AGENT.md` (header comment, then bullets).
2. Add `module.toml` with a description, an order, and detect rules.
3. Optionally add `agents/` and `skills/`.
4. Run `tests/run.sh`.

### Describe a module: `module.toml`

```toml
description = "Thin routers, async discipline, Pydantic, migrations"
order = 20                       # position in the block and the picker (default 1000)
implies = ["python"]             # suggested in the picker, never forced
always = false                   # true: always included (base)

[[detect]]                       # rules are OR-ed; fields inside one rule are AND-ed
requires = ["python"]            # other modules that must be detected
python_deps = ["fastapi"]        # package in pyproject/requirements/setup.py/Pipfile/...
```

Rule fields: `requires`, `files` (name globs), `and_files` (a second set that must also match), `dirs`, `python_deps`, `node_deps` (package.json keys), and `grep_files` + `grep` (regex, case-insensitive). The project scan covers the root plus two levels of subdirectories and skips `node_modules`, `.venv`, `venv`, `target`, `build`, `dist`, `.git`, `.agents`, `.claude`. Run `agent-init --detect --why` to see which rule fired. A module with no `[[detect]]` rules can ship an executable `detect` script instead (exit 0 if it applies; it runs in the project root with `AGENT_KIT_DIR` set; `lib/detect-lib.sh` has helpers).

## How your local edits are protected

`.agents/.agent-kit-manifest` records `hash<TAB>path<TAB>module` for every file the kit installed, using the hash of the kit version at install time. For each destination:

- missing: installed;
- identical to the kit: nothing to do;
- differs, but still matches its manifest hash (you never touched it): updated to the kit version;
- differs and does not match (you edited it): never overwritten silently. A diff is shown, then `--force` overwrites, `--skip-existing` keeps, and an interactive terminal asks. Non-interactive runs keep your file. `agent-init status` and `diff` show these at any time.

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
