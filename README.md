```
                              _            _         _  _
    __ _   __ _   ___  _ __  | |_         (_) _ __  (_)| |_
   / _` | / _` | / _ \| '_ \ | __| _____  | || '_ \ | || __|
  | (_| || (_| ||  __/| | | || |_ |_____| | || | | || || |_
   \__,_| \__, | \___||_| |_| \__|        |_||_| |_||_| \__|
          |___/
```

**Rules and subagents for your AI coding agents, installed per project.**

`agent-init` is a small Rust CLI that works like a cookiecutter for agent instructions. It detects what a project uses, copies the matching rule modules and subagents into it, and writes them in the format each tool reads: Claude Code, Codex, GitHub Copilot, and Cursor. Your own notes are never overwritten, and re-running it is safe.

- **One source, four tools.** Rules live once in `.agents/` and are rendered for `CLAUDE.md`, `AGENTS.md`, Copilot, and Cursor.
- **Composable.** A fullstack project gets `python`, `fastapi`, `typescript`, `frontend`, `react`, and `fullstack` together. Each rule lives in exactly one module.
- **Edit-safe.** A manifest tracks what the kit installed. Your edits are kept, and kit updates are merged into them.
- **Plain files.** The kit is Markdown and TOML. Edit a rule in your editor; nothing to rebuild.
- **Lightweight.** One static binary of about 2.5 MB. Detection takes about 40 ms.

## Contents

[Install](#install) · [Quick start](#quick-start) · [What it writes](#what-it-writes) · [Commands](#commands) · [The picker](#the-picker) · [Modules](#modules) · [Tools](#supported-tools) · [Project settings](#project-settings) · [Skipping items](#skipping-agents-and-skills) · [Edit protection](#how-your-edits-are-protected) · [Authoring modules](#authoring-modules) · [Sources](#sources-and-re-importing) · [Development](#development)

## Install

You need a Rust toolchain to build (`rustup.rs`). Nothing else is required at runtime.

From the repository root:

```bash
./install.sh        # builds the release binary and symlinks it into ~/.local/bin
```

`BIN_DIR=/some/dir ./install.sh` links somewhere else. The binary finds the kit by walking up from its real path, so the symlink works; set `AGENT_KIT_DIR` if you move the binary.

## Quick start

```bash
cd my-project
agent-init                      # terminal: interactive picker. Scripts and CI: detect and install
```

The same, step by step and non-interactively:

```bash
agent-init detect --why         # which modules this project needs, and why
agent-init add python fastapi   # install named modules
agent-init tools all            # also write AGENTS.md, Copilot, and Cursor files
agent-init set python_test 'make test'
agent-init status               # what is installed, outdated, or edited
```

Preview any change first with `--dry-run`.

## What it writes

```
my-project/
├── CLAUDE.md                       managed block + your "Project notes"
├── AGENTS.md                       with tools: codex (rules inlined)
├── .github/copilot-instructions.md with tools: copilot (rules inlined)
├── .cursor/rules/<module>.mdc      with tools: cursor (one file per module)
├── .claude/agents/*.md             subagents shipped by modules
├── .claude/skills/<skill>/         skills shipped by modules
└── .agents/
    ├── <module>/AGENT.md           the rules, one file per module (edit these)
    ├── project/AGENT.md            your project settings, generated
    ├── config.toml                 remembered choices (tools, settings, skipped items)
    ├── .agent-kit-manifest         what the kit installed, with hashes
    └── .base/                      the kit's copy of each file, for merging updates
```

Commit `.agents/` so collaborators get identical behavior. `CLAUDE.md` is the only file the kit creates by default:

```markdown
# Project instructions

<!-- agent-kit:start -->
@.agents/base/AGENT.md
@.agents/python/AGENT.md
<!-- agent-kit:end -->

## Project notes
```

Everything between the markers belongs to the kit. Everything else is yours and is preserved byte for byte.

## Commands

**Install and maintain**

| Command | What it does |
|---|---|
| `agent-init` | Picker in a terminal; detect and install elsewhere. Additive. |
| `add <module>...` | Install the named modules. |
| `remove <module>...` | Unwire a module, delete `.agents/<m>/` and its unedited agents and skills. |
| `update [module...]` | Re-copy from the kit. Your edits are merged with the kit's changes. |
| `edit` | Reopen the picker with your current choices (terminal only). |

**Inspect**

| Command | What it does |
|---|---|
| `list` | Modules, which are installed, and the agents and skills each ships. |
| `detect [--why]` | The modules this project needs, with the reason for each. |
| `status` | Per module: ok, outdated (the kit is newer), modified (you edited it), or missing. |
| `diff [module...]` | How local files differ from the kit. |
| `doctor` | Check the manifest, tools, and managed block. Exits 1 on problems; warns about unset settings. |

**Configure**

| Command | What it does |
|---|---|
| `tools [list]` | Show or set the tools to write for: `claude`, `codex`, `copilot`, `cursor`, `all`. Dropped tools lose their generated files. |
| `set [key value]` | Show or change a project setting such as `python_test`. |
| `skip <module/item>...` | Leave an agent or skill out. |
| `include <module/item>...` | Bring a skipped item back. |
| `subagents [on\|off]` | The generic `code-reviewer` subagent. |

**Options**

| Option | What it does |
|---|---|
| `--dry-run` | Show what would change; change nothing. |
| `--yes` | Never prompt. Edited files are still kept. |
| `--force` | Overwrite edited files. |
| `--skip-existing` | Keep edited files without asking. |
| `--json` | Machine-readable output for `detect`, `list`, and `status`. |
| `-C <dir>` | Run in another directory. |

**Environment:** `AGENT_KIT_DIR` sets the kit location. `NO_COLOR` disables colors. `AGENT_INIT_NO_ART=1` swaps the ASCII-art header for one line.

The older flag forms (`--list`, `--detect`, `--remove`, `--update`, `--targets`, `--agents-md`, `--with-subagents`) still work but are no longer documented.

## The picker

Run `agent-init` in a terminal. **Space ticks or unticks, enter continues, ctrl-c cancels** and writes nothing. Typing filters the list.

1. **Modules.** Every module with its description. Detected ones are pre-ticked with the reason shown. Modules that go together are suggested (`react` suggests `frontend` and `typescript`).
2. **Tools.** Which of Claude, Codex, Copilot, and Cursor to write for.
3. **Settings.** Project values the chosen modules ask for, such as the test command.
4. **Agents and skills.** Optionally pick them one by one.
5. **Review.** A summary of Modules, Remove, Tools, Settings, Skipped, and Subagents, with a menu: Apply, Edit modules, Edit tools, Edit settings, Edit agents and skills, Edit subagents, Cancel. You can change any answer until you apply.

A preview of every file follows, then one confirmation.

**Unticking an installed module removes it**, shown in red under Remove. Unticking a tool removes its generated files. Both keep anything you edited, exactly like `remove`. Outside the picker, runs are additive; `remove` and `tools` are the explicit forms.

## Modules

| Module | Covers | Detected when |
|---|---|---|
| `base` | Small diffs, no secrets, honest reporting, plain-English writing | always |
| `python` | uv, ruff, typing, pytest, hypothesis | Python project files |
| `fastapi` | Thin routers, async discipline, Pydantic, migrations | Python and a `fastapi` dependency |
| `pytorch` | Device and dtype, shapes, autograd, training-loop hygiene | Python and `torch`, `torchvision`, or `torchaudio` |
| `jax` | Pure functions, PRNG keys, `jit`, static shapes | Python and `jax`, `flax`, `equinox`, or `optax` |
| `ml-correctness` | Numerics, correctness tests, distributed hygiene | Python and a deep-learning dependency |
| `ml-research` | Reproducible experiments, 8 agents, 3 skills (below) | Python and ML dependencies, notebooks, or `experiments/`, `configs/`, `notebooks/` |
| `rust` | fmt, clippy, error handling, `unsafe` discipline | `Cargo.toml` |
| `cpp` | Modern C and C++: RAII, warnings, sanitizers | `CMakeLists.txt`, `meson.build`, or a Makefile with C/C++ sources |
| `python-native` | PyO3/maturin, pybind11, nanobind, Cython | Python and one of those |
| `typescript` | strict mode, no `any`, boundary validation | `tsconfig.json` or a `typescript` dependency |
| `frontend` | Accessibility, state, async views | react, vue, svelte, next, vite, or astro, or `index.html` |
| `react` | No `useEffect` for data flow, no timers, small components | `react` or `next` |
| `fullstack` | API contract, error shape, dev proxy, env, one command | Python and a frontend |
| `testing` | Behavior tests, determinism, property-based tests | `tests/`, pytest config, vitest/jest config, or `#[cfg(test)]` |

Detection looks at the project root and two levels below it, so monorepos (`backend/`, `web/`, `apps/*`) work. It skips `node_modules`, `.venv`, `venv`, `target`, `build`, `dist`, `.git`, `.agents`, and `.claude`.

Modules are additive and each rule lives in exactly one: `react` complements `frontend` and `typescript`; `fastapi` complements `python`; `pytorch` and `jax` complement `python` and `ml-research`. `tests/run.sh` fails if one rule line appears in two modules. Lines tagged `<!-- starter -->` are gap-fillers, not taken from the source rule sets; `rust`, `cpp`, and `python-native` are entirely starter content.

### The `ml-research` module

It ships eight subagents and three skills. Subagents cannot start other subagents, so the orchestrator is the `/research` skill, which runs in your main session and dispatches one subagent per stage.

| Stage | Subagent |
|---|---|
| 1 | `scout` expands the question into search plans, including opposing queries |
| 2 | `literature-retriever` fetches sources and assigns evidence levels E0 to E3 |
| 3 | `evidence-auditor` checks each claim against its source |
| 4 | `adversarial-reviewer` looks for prior art and missing controls |
| 5 | `research-strategist` designs experiments with decision rules fixed in advance |
| 5b | `adversarial-reviewer` gates the strategy: `PASS`, `REVISE`, or `STOP` |
| 6a | `experiment-engineer` implements and runs one experiment |
| 6b | `experiment-evaluator` recomputes the metrics and gives a verdict |
| any | `reviewer` reviews a change against the plan and rules |

Skills: `/research`, `/run-experiment`, `/record-experiment`. Three agents (`adversarial-reviewer`, `evidence-auditor`, `experiment-evaluator`) set `omitClaudeMd: true` and therefore do not see the kit's rules; that is deliberate in the originals. The generic `code-reviewer` subagent in `claude-agents/` is opt-in with `subagents on`.

## Supported tools

| Tool | `tools` name | File | How the rules get there |
|---|---|---|---|
| Claude Code | `claude` | `CLAUDE.md` | Managed block of `@.agents/<m>/AGENT.md` imports, or `@AGENTS.md` when `codex` is also on |
| Codex and any AGENTS.md reader | `codex` | `AGENTS.md` | Managed block with the rules inlined |
| GitHub Copilot | `copilot` | `.github/copilot-instructions.md` | Managed block with the rules inlined |
| Cursor | `cursor` | `.cursor/rules/<module>.mdc` | One generated file per module, `alwaysApply: true` |

Only Claude Code expands `@imports`, so the other tools get the text itself. It is read from `.agents/<module>/AGENT.md`, so a local edit to a module reaches every tool on the next run. The choice is stored in `.agents/config.toml`.

Dropping a tool (`agent-init tools claude` after `all`, or unticking it in the picker) cuts its managed block, deletes a file that held nothing else, and deletes unedited generated Cursor files. Edited files and your own notes stay.

> These formats follow each tool's documented convention but have not been tested against the live apps. The Cursor frontmatter is the least certain part.

## Project settings

Some rules refer to values only the project knows, such as "the project's test command". Modules declare these questions; the picker asks them once, and `agent-init set <key> <value>` changes them later. Answers live in `.agents/config.toml` and render into `.agents/project/AGENT.md`, which every tool receives. `agent-init doctor` warns about unset values.

```bash
agent-init set                          # list settings and their values
agent-init set python_test 'make test'
```

Current keys: `python_test`, `js_test`, `library_package`, `remote_host`, `bibliography`.

## Skipping agents and skills

```bash
agent-init skip ml-research/scout                # agent
agent-init skip ml-research/skills/run-experiment
agent-init include ml-research/scout             # bring it back
```

A skipped item is deleted if you never edited it, kept (and untracked) if you did, and stays out on every update. The CLI warns when a skill dispatches an agent you skipped, for example `/research` and `scout`. A name that is both an agent and a skill needs the full form `module/agents/name` or `module/skills/name`.

## How your edits are protected

`.agents/.agent-kit-manifest` records the hash of every file the kit installed. For each destination file:

| State | Result |
|---|---|
| Missing | Installed. |
| Identical to the kit | Nothing to do. |
| Differs, and you never touched it | Updated to the kit version. |
| You edited it, the kit did not change it | Yours is kept. `--force` overwrites. |
| You edited it, the kit changed it, and the edits do not touch the same lines | **Merged.** Three-way merge against the copy in `.agents/.base/`. |
| Overlapping changes, or no stored copy | Never overwritten silently. A diff is shown; `--force` overwrites, `--skip-existing` keeps, a terminal asks (`y / N / a / s`). Non-interactive runs keep your file. |

`status` and `diff` show edited and outdated files at any time. `remove` deletes only files that still match their recorded hash. The managed block is the only region of `CLAUDE.md` the kit rewrites.

## Authoring modules

A module is a directory under `modules/`:

```
modules/<name>/
├── AGENT.md        required: concise, imperative rules; first line is the "managed by agent-kit" comment
├── module.toml     description, order, detection, questions
├── agents/*.md     optional: subagents, installed to .claude/agents/
└── skills/<s>/     optional: skills, installed to .claude/skills/<s>/
```

To add one: create the directory, write `AGENT.md`, add `module.toml`, then run `tests/run.sh` (it checks the header and flags duplicate rules).

### `module.toml`

```toml
description = "Thin routers, async discipline, Pydantic, migrations"
order = 20                      # position in the picker and the block (default 1000)
implies = ["python"]            # suggested in the picker, never forced
always = false                  # true: always installed (only base)

[[detect]]                      # rules are OR-ed; fields inside one rule are AND-ed
requires = ["python"]           # other modules that must be detected
python_deps = ["fastapi"]       # package in pyproject, requirements, setup.py, Pipfile, ...

[[ask]]                         # a project value the rules refer to
key = "python_test"
prompt = "Python test command"
default = "uv run pytest"

[uses]                          # skill -> agents it dispatches (drives skip warnings)
research = ["scout", "literature-retriever"]
```

Detection fields: `requires`, `files` (name globs), `and_files` (a second set that must also match), `dirs`, `python_deps`, `node_deps` (package.json keys), and `grep_files` with `grep` (a case-insensitive regex). Run `agent-init detect --why` to see which rule fired. A module with no rules may ship an executable `detect` script instead: exit 0 if it applies. It runs in the project root with `AGENT_KIT_DIR` set, and `lib/detect-lib.sh` has helpers.

## Sources and re-importing

The shipped rules were merged from three sources. `sources/SOURCES.md` records each one and the commit it was imported at:

| Source | Revision | Feeds |
|---|---|---|
| `sources/tiny-rules.md` | copy | `pytorch`, `react`, `fastapi`, `base` |
| CeetLode | `a90d69a` | `fullstack`, `frontend`, `fastapi`, `python`, `testing`, `base` |
| pretty_duck, branch `feature/domain-compression` | `0ad9c93` | `ml-research` agents, skills, and rules |

To re-import: clone the source again and note `git rev-parse HEAD`; run `git diff <old> <new>` over its rule files (`AGENTS.md`, `backend/AGENTS.md`, `frontend/AGENTS.md` for CeetLode; `.claude/agents`, `.claude/skills`, `.claude/rules` for pretty_duck); apply the changes to the target modules by hand, keeping your wording; update the commit and date in `SOURCES.md`; run `tests/run.sh`. In projects, run `agent-init update`.

## Development

```bash
cargo build --release      # target/release/agent-init
cargo test                 # unit tests for the three-way merge
tests/run.sh               # end-to-end tests; builds the binary if missing
```

```
agent-kit/
├── src/                   Rust source (CLI, detection, merge, rendering, picker)
├── modules/               rule modules (AGENT.md, module.toml, agents/, skills/)
├── claude-agents/         generic subagents, opt-in
├── sources/               provenance of the imported rules
├── lib/detect-lib.sh      helpers for optional detect scripts
├── tests/run.sh           end-to-end tests
└── install.sh             build and symlink into ~/.local/bin
```
