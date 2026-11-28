#!/usr/bin/env bash
# agent-kit tests. Usage: tests/run.sh
set -euo pipefail

KIT="$(cd -P "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CLI="${AGENT_INIT:-$KIT/target/release/agent-init}"
[ -x "$CLI" ] || (cd "$KIT" && cargo build --release >/dev/null 2>&1) || { echo "build failed: cargo build --release"; exit 1; }
export AGENT_KIT_DIR="$KIT"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
PASS=0 FAIL=0

ok()   { PASS=$((PASS + 1)); echo "  ok   $1"; }
bad()  { FAIL=$((FAIL + 1)); echo "  FAIL $1"; }
check() { # check <name> <command...>
  local name="$1"; shift
  if "$@" >/dev/null 2>&1; then ok "$name"; else bad "$name"; fi
}
has()  { grep -Fq -- "$2" "$1"; }
lacks() { ! grep -Fq -- "$2" "$1"; }

new() { # new <name>: fresh project dir, cd into it
  local d="$TMP/$1"; rm -rf "$d"; mkdir -p "$d"; cd "$d"
}
snapshot() { # hash of every file (path + content) under cwd
  find . -type f | LC_ALL=C sort | while IFS= read -r f; do
    printf '%s %s\n' "$f" "$(cksum <"$f")"
  done
}
detected() { "$CLI" --detect | tr '\n' ' ' | sed 's/ $//'; }
set_eq() { # set_eq "<space list>" "<space list>" : same elements ignoring order
  [ "$(printf '%s\n' $1 | LC_ALL=C sort | tr '\n' ' ')" = "$(printf '%s\n' $2 | LC_ALL=C sort | tr '\n' ' ')" ]
}

echo "install and wiring"
new fresh
"$CLI" base python >/dev/null
check "fresh install creates .agents/*" test -f .agents/base/AGENT.md -a -f .agents/python/AGENT.md
check "CLAUDE.md has header and managed block" has CLAUDE.md "# Project instructions"
check "block lists base" has CLAUDE.md "@.agents/base/AGENT.md"
check "block lists python" has CLAUDE.md "@.agents/python/AGENT.md"
check "CLAUDE.md has Project notes section" has CLAUDE.md "## Project notes"
check "manifest exists" test -s .agents/.agent-kit-manifest
before="$(snapshot)"
"$CLI" base python >/dev/null
check "second run changes nothing" test "$before" = "$(snapshot)"
out="$("$CLI" base python)"
check "second run says nothing to change" grep -q "nothing to change" <<<"$out"

new custom
printf '# Mine\n\nSome text without trailing newline\n\n## Notes\n- keep me' > CLAUDE.md
cp CLAUDE.md "$TMP/orig.md"
"$CLI" base >/dev/null
check "existing CLAUDE.md: original bytes preserved as prefix" cmp -s "$TMP/orig.md" <(head -c "$(wc -c <"$TMP/orig.md")" CLAUDE.md)
"$CLI" base python >/dev/null
# change the block again; content outside the markers must stay identical
awk '/agent-kit:start/{f=1} !f{print} /agent-kit:end/{f=0}' CLAUDE.md >"$TMP/outside1"
printf '\nTRAILING TEXT\n' >>CLAUDE.md
"$CLI" react >/dev/null
awk '/agent-kit:start/{f=1} !f{print} /agent-kit:end/{f=0}' CLAUDE.md >"$TMP/outside2"
check "text outside the block is byte-identical after a change" test "$(cat "$TMP/outside1"; printf '\nTRAILING TEXT\n')" = "$(cat "$TMP/outside2")"
check "text after the block survives" has CLAUDE.md "TRAILING TEXT"

new extend
"$CLI" base python >/dev/null
"$CLI" python fastapi >/dev/null
check "adding a module extends the block" has CLAUDE.md "@.agents/fastapi/AGENT.md"
check "no duplicate block lines" test "$(grep -c '@.agents/python/AGENT.md' CLAUDE.md)" = 1
check "base kept after adding modules" has CLAUDE.md "@.agents/base/AGENT.md"
"$CLI" --remove fastapi >/dev/null
check "--remove unwires the module" lacks CLAUDE.md "fastapi"
check "--remove deletes .agents/<module>" test ! -e .agents/fastapi
check "--remove keeps other modules" has CLAUDE.md "@.agents/python/AGENT.md"
check "--remove drops manifest entries" lacks .agents/.agent-kit-manifest ".agents/fastapi/"

echo "dry run"
new dry
printf '[project]\ndependencies=["torch"]\n' >pyproject.toml
before="$(snapshot)"
"$CLI" --dry-run >"$TMP/dry.out"
check "--dry-run creates nothing (incl. agents)" test "$before" = "$(snapshot)"
check "--dry-run reports planned changes" grep -q "would install" "$TMP/dry.out"
"$CLI" >/dev/null
before="$(snapshot)"
"$CLI" --dry-run --remove ml-research >/dev/null
check "--dry-run --remove changes nothing" test "$before" = "$(snapshot)"

echo "detection"
new d_torch; printf '[project]\ndependencies=["torch>=2"]\n' >pyproject.toml
set_eq "$(detected)" "base python pytorch ml-correctness ml-research" && ok "pyproject + torch" || bad "pyproject + torch: $(detected)"
new d_jax; printf '[project]\ndependencies=["jax","optax"]\n' >pyproject.toml
set_eq "$(detected)" "base python jax ml-correctness ml-research" && ok "pyproject + jax" || bad "pyproject + jax: $(detected)"
new d_fastapi; printf '[project]\ndependencies=["fastapi"]\n' >pyproject.toml
set_eq "$(detected)" "base python fastapi" && ok "pyproject + fastapi" || bad "pyproject + fastapi: $(detected)"
new d_react; printf '{"dependencies":{"react":"18"}}\n' >package.json
set_eq "$(detected)" "base frontend react" && ok "package.json + react" || bad "package.json + react: $(detected)"
new d_rust; printf '[package]\nname="x"\n' >Cargo.toml
set_eq "$(detected)" "base rust" && ok "Cargo.toml" || bad "Cargo.toml: $(detected)"
new d_cpp; : >CMakeLists.txt
set_eq "$(detected)" "base cpp" && ok "CMakeLists.txt" || bad "CMakeLists.txt: $(detected)"
new d_mono
mkdir -p backend web
printf '[project]\ndependencies=["fastapi"]\n' >backend/pyproject.toml
printf '{"dependencies":{"react":"18"},"devDependencies":{"typescript":"5"}}\n' >web/package.json
set_eq "$(detected)" "base python fastapi typescript frontend react fullstack" && ok "monorepo backend/ + web/" || bad "monorepo: $(detected)"
new d_nm
mkdir -p node_modules/react .venv/lib target build dist
printf '{"dependencies":{"react":"18"}}\n' >node_modules/react/package.json
printf 'x=1\n' >.venv/lib/a.py
printf '[package]\n' >target/Cargo.toml
: >build/CMakeLists.txt
set_eq "$(detected)" "base" && ok "node_modules, .venv, target, build ignored" || bad "ignored dirs: $(detected)"
new d_native; printf '[build-system]\nrequires=["maturin"]\n' >pyproject.toml; printf '[dependencies]\npyo3="0.22"\n' >Cargo.toml
detected | grep -qw python-native && ok "maturin + pyo3 -> python-native" || bad "python-native: $(detected)"
new d_testing; mkdir tests; detected | grep -qw testing && ok "tests/ -> testing" || bad "testing: $(detected)"
new d_nb; : >a.ipynb; printf 'x=1\n' >a.py; detected | grep -qw ml-research && ok "*.ipynb -> ml-research" || bad "ipynb: $(detected)"

echo "agents-md"
new am
"$CLI" base python --agents-md >/dev/null
check "AGENTS.md has the rules inlined" has AGENTS.md "# Python rules"
check "CLAUDE.md imports AGENTS.md" has CLAUDE.md "@AGENTS.md"
check "CLAUDE.md has no module lines" lacks CLAUDE.md "@.agents/"
before="$(snapshot)"
"$CLI" base python --agents-md >/dev/null
check "agents-md is idempotent" test "$before" = "$(snapshot)"
"$CLI" react >/dev/null
check "agents-md mode is sticky on later runs" has AGENTS.md "# React rules"

echo "agents"
new mlr
"$CLI" ml-research >/dev/null
all=1
for f in "$KIT"/modules/ml-research/agents/*.md; do
  n="$(basename "$f")"
  [ -f ".claude/agents/$n" ] && has .agents/.agent-kit-manifest ".claude/agents/$n" || all=0
done
check "ml-research installs every agent and records it" test "$all" = 1
check "ml-research ships 8 agents" test "$(ls .claude/agents | wc -l | tr -d ' ')" = 8
check "ml-research installs the research skill" test -f .claude/skills/research/SKILL.md
before="$(snapshot)"
"$CLI" ml-research >/dev/null
check "re-running ml-research is a no-op" test "$before" = "$(snapshot)"

echo "edited agents"
new edit
"$CLI" ml-research >/dev/null
printf '\nLOCAL EDIT\n' >>.claude/agents/scout.md
"$CLI" ml-research >/dev/null
check "edited agent is not overwritten" has .claude/agents/scout.md "LOCAL EDIT"
"$CLI" --update >"$TMP/upd.out" 2>&1 || true
check "--update leaves the edit in place" has .claude/agents/scout.md "LOCAL EDIT"
check "--update shows a diff for the edited agent" grep -q "LOCAL EDIT" "$TMP/upd.out"
"$CLI" --force ml-research >/dev/null
check "--force overwrites the edit" lacks .claude/agents/scout.md "LOCAL EDIT"
printf '\nLOCAL EDIT\n' >>.claude/agents/scout.md
"$CLI" ml-research --skip-existing >/dev/null
check "--skip-existing keeps the edit" has .claude/agents/scout.md "LOCAL EDIT"

echo "update from a newer kit"
new upd
cp -R "$KIT" "$TMP/kit2"
AGENT_KIT_DIR="$TMP/kit2" "$CLI" ml-research >/dev/null
printf '\nNEWER KIT LINE\n' >>"$TMP/kit2/modules/ml-research/agents/reviewer.md"
AGENT_KIT_DIR="$TMP/kit2" "$CLI" --update >/dev/null
check "--update refreshes an unmodified agent" has .claude/agents/reviewer.md "NEWER KIT LINE"
rm -rf "$TMP/kit2"

echo "remove with edited agents"
new rm
"$CLI" ml-research >/dev/null
printf '\nLOCAL EDIT\n' >>.claude/agents/scout.md
"$CLI" --remove ml-research >/dev/null
check "--remove deletes unmodified agents" test ! -e .claude/agents/reviewer.md
check "--remove keeps the edited agent" has .claude/agents/scout.md "LOCAL EDIT"
check "--remove deletes the module dir" test ! -e .agents/ml-research

echo "subagents"
new sub
"$CLI" base --with-subagents >/dev/null
check "--with-subagents installs code-reviewer" test -f .claude/agents/code-reviewer.md
before="$(snapshot)"
"$CLI" base --with-subagents >/dev/null
check "--with-subagents is idempotent" test "$before" = "$(snapshot)"

echo "cli behavior"
new cli
check "unknown module fails" bash -c "! '$CLI' nosuchmodule"
check "missing kit dir fails" bash -c "! AGENT_KIT_DIR=/nonexistent '$CLI' --list"
"$CLI" --list >"$TMP/list.out"
check "--list shows agents shipped by ml-research" grep -q "scout" "$TMP/list.out"
ln -s "$CLI" "$TMP/agent-init-link"
check "works through a symlink" env -u AGENT_KIT_DIR "$TMP/agent-init-link" --detect

echo "targets: claude, codex, copilot, cursor"
new tg
"$CLI" base python --targets all >/dev/null
check "AGENTS.md has inlined rules and module markers" has AGENTS.md "<!-- agent-kit:module python -->"
check "AGENTS.md has no managed header comment" lacks AGENTS.md "Managed by agent-kit"
check "CLAUDE.md imports AGENTS.md when the agents target is on" has CLAUDE.md "@AGENTS.md"
check "copilot instructions are written" has .github/copilot-instructions.md "# Python rules"
check "cursor rule file has alwaysApply" has .cursor/rules/python.mdc "alwaysApply: true"
check "cursor rule file carries the rules" has .cursor/rules/base.mdc "# Base rules"
check "config remembers targets" has .agents/config.toml "cursor"
before="$(snapshot)"
"$CLI" base python >/dev/null
check "targets are idempotent and remembered on a bare re-run" test "$before" = "$(snapshot)"
printf -- '- LOCAL RULE\n' >>.agents/python/AGENT.md
"$CLI" >/dev/null
check "a local edit to a module flows into AGENTS.md" has AGENTS.md "LOCAL RULE"
check "a local edit flows into the cursor rule" has .cursor/rules/python.mdc "LOCAL RULE"
check "a local edit flows into copilot instructions" has .github/copilot-instructions.md "LOCAL RULE"
"$CLI" --remove python >/dev/null
check "--remove drops the module from AGENTS.md" lacks AGENTS.md "# Python rules"
check "--remove deletes its cursor rule" test ! -e .cursor/rules/python.mdc
check "bad target fails" bash -c "! '$CLI' --targets nosuch base"

new codex_only
"$CLI" base --targets codex >/dev/null
check "codex-only writes AGENTS.md" test -f AGENTS.md
check "codex-only leaves CLAUDE.md alone" test ! -e CLAUDE.md

echo "three-way merge on update"
new merge
cp -R "$KIT" "$TMP/kit3"
AGENT_KIT_DIR="$TMP/kit3" "$CLI" ml-research >/dev/null
sed -i.bak '1a\
LOCAL TOP LINE' .claude/agents/reviewer.md && rm .claude/agents/reviewer.md.bak
printf '\nKIT APPENDED LINE\n' >>"$TMP/kit3/modules/ml-research/agents/reviewer.md"
AGENT_KIT_DIR="$TMP/kit3" "$CLI" --update >"$TMP/merge.out"
check "update merges kit changes with local edits" has .claude/agents/reviewer.md "KIT APPENDED LINE"
check "update keeps the local edit" has .claude/agents/reviewer.md "LOCAL TOP LINE"
check "update reports the merge" grep -q "merge" "$TMP/merge.out"
printf '\nKIT SECOND\n' >>"$TMP/kit3/modules/ml-research/agents/reviewer.md"
AGENT_KIT_DIR="$TMP/kit3" "$CLI" --update >/dev/null
check "a second kit change merges again" has .claude/agents/reviewer.md "KIT SECOND"
sed -i.bak 's/^name: scout/name: scout-local/' .claude/agents/scout.md && rm .claude/agents/scout.md.bak
sed -i.bak 's/^name: scout/name: scout-kit/' "$TMP/kit3/modules/ml-research/agents/scout.md" && rm "$TMP/kit3/modules/ml-research/agents/scout.md.bak"
AGENT_KIT_DIR="$TMP/kit3" "$CLI" --update >/dev/null
check "overlapping edits are kept, not clobbered" has .claude/agents/scout.md "name: scout-local"
check "overlapping edits do not leave conflict markers" lacks .claude/agents/scout.md "<<<<<<<"
rm -rf "$TMP/kit3"

echo "project settings"
new proj
"$CLI" python >/dev/null
"$CLI" doctor >"$TMP/doc1.out" || true
check "doctor warns about unset settings without failing" grep -q "python_test" "$TMP/doc1.out"
"$CLI" set python_test "make test" >/dev/null
check "set writes the project settings module" has .agents/project/AGENT.md "make test"
check "project settings are wired into CLAUDE.md" has CLAUDE.md "@.agents/project/AGENT.md"
check "set is remembered in config" has .agents/config.toml "make test"
"$CLI" set >"$TMP/set.out"
check "set with no args lists settings" grep -q "python_test" "$TMP/set.out"
check "set rejects unknown keys" bash -c "! '$CLI' set nosuchkey v"
before="$(snapshot)"
"$CLI" >/dev/null
check "project settings survive a bare re-run" test -n "$(grep 'make test' .agents/project/AGENT.md)"
"$CLI" --targets agents python >/dev/null
check "project settings are inlined for other targets" has AGENTS.md "make test"

echo "skip and include agents and skills"
new skipt
"$CLI" ml-research >/dev/null
"$CLI" skip ml-research/scout >"$TMP/skip.out"
check "skip removes an unedited agent" test ! -e .claude/agents/scout.md
check "skip is remembered in config" has .agents/config.toml "ml-research/agents/scout"
check "skip warns when a skill dispatches the skipped agent" grep -q "dispatches agent 'scout'" "$TMP/skip.out"
"$CLI" ml-research >/dev/null
check "a re-run does not bring a skipped agent back" test ! -e .claude/agents/scout.md
"$CLI" --update >/dev/null
check "--update does not bring a skipped agent back" test ! -e .claude/agents/scout.md
check "other agents are untouched" test -f .claude/agents/reviewer.md
"$CLI" --list >"$TMP/ls.out"
check "--list marks skipped items" grep -q "scout (skipped)" "$TMP/ls.out"
"$CLI" include ml-research/scout >/dev/null
check "include brings the agent back" test -f .claude/agents/scout.md
check "include clears the config entry" lacks .agents/config.toml "ml-research/agents/scout"
"$CLI" skip ml-research/run-experiment >/dev/null
check "skip removes a skill folder" test ! -e .claude/skills/run-experiment
printf '\nLOCAL EDIT\n' >>.claude/agents/reviewer.md
"$CLI" skip ml-research/reviewer >"$TMP/skip2.out"
check "skip keeps an edited agent" has .claude/agents/reviewer.md "LOCAL EDIT"
check "skip says it kept the edited file" grep -q "edited locally" "$TMP/skip2.out"
check "skip rejects an unknown item" bash -c "! '$CLI' skip ml-research/nosuch"
check "skip needs an installed module" bash -c "! '$CLI' skip rust/anything"
before="$(snapshot)"
"$CLI" skip ml-research/run-experiment >/dev/null
check "skipping twice changes nothing" test "$before" = "$(snapshot)"

echo "dropping a target"
new drop
"$CLI" base python --targets all >/dev/null
printf '\nMY NOTES\n' >>.github/copilot-instructions.md
printf -- '- mine\n' >>.cursor/rules/python.mdc
"$CLI" --targets claude >"$TMP/drop.out"
check "dropping agents deletes a file that only held the block" test ! -e AGENTS.md
check "dropping copilot keeps the file with your notes" has .github/copilot-instructions.md "MY NOTES"
check "dropping copilot cuts the managed block" lacks .github/copilot-instructions.md "agent-kit:start"
check "dropping cursor deletes unedited rule files" test ! -e .cursor/rules/base.mdc
check "dropping cursor keeps an edited rule file" has .cursor/rules/python.mdc "- mine"
check "claude goes back to direct imports" has CLAUDE.md "@.agents/python/AGENT.md"
check "claude no longer imports AGENTS.md" lacks CLAUDE.md "@AGENTS.md"
check "config follows the new targets" lacks .agents/config.toml "cursor"
before="$(snapshot)"
"$CLI" --targets claude >/dev/null
check "dropping again changes nothing" test "$before" = "$(snapshot)"

echo "clean verbs"
new verbs
printf '[project]\ndependencies=["fastapi"]\n' >pyproject.toml
"$CLI" add base python >/dev/null
check "add installs the named modules" test -f .agents/python/AGENT.md
check "add does not detect extras" test ! -e .agents/fastapi
"$CLI" add fastapi >/dev/null
check "add extends an existing install" has CLAUDE.md "@.agents/fastapi/AGENT.md"
"$CLI" remove fastapi >/dev/null
check "remove drops the module" test ! -e .agents/fastapi
check "remove needs a module" bash -c "! '$CLI' remove"
check "add needs a module" bash -c "! '$CLI' add"
"$CLI" detect --why >"$TMP/dv.out"
check "detect --why works as a verb" grep -q "fastapi" "$TMP/dv.out"
"$CLI" list >"$TMP/lv.out"
check "list works as a verb" grep -q "python" "$TMP/lv.out"
"$CLI" tools >"$TMP/tv.out"
check "tools shows the current tools" grep -q "claude" "$TMP/tv.out"
"$CLI" tools codex,cursor >/dev/null
check "tools sets and writes the new tools" test -f AGENTS.md -a -f .cursor/rules/python.mdc
"$CLI" tools claude >/dev/null
check "tools drops the others" test ! -e AGENTS.md -a ! -e .cursor/rules/python.mdc
check "tools rejects an unknown tool" bash -c "! '$CLI' tools nosuch"
"$CLI" subagents on >/dev/null
check "subagents on installs code-reviewer" test -f .claude/agents/code-reviewer.md
"$CLI" subagents off >/dev/null
check "subagents off removes it" test ! -e .claude/agents/code-reviewer.md
check "subagents off is remembered" has .agents/config.toml "subagents = false"
"$CLI" update >/dev/null && ok "update works as a verb" || bad "update verb"
check "edit refuses without a terminal" bash -c "! '$CLI' edit"
check "help lists the verbs" bash -c "'$CLI' --help | grep -q 'agent-init add'"

echo "status, diff, doctor, detect --why, json"
new inspect
"$CLI" ml-research >/dev/null
"$CLI" status >"$TMP/st.out"
check "status: clean install is ok" grep -q "ok" "$TMP/st.out"
check "status: no attention needed" bash -c "! grep -q attention '$TMP/st.out'"
printf '\nLOCAL EDIT\n' >>.claude/agents/scout.md
"$CLI" status >"$TMP/st.out"
check "status flags a modified file" grep -q "modified  *.claude/agents/scout.md" "$TMP/st.out"
"$CLI" diff >"$TMP/df.out"
check "diff shows the local edit" grep -q "LOCAL EDIT" "$TMP/df.out"
"$CLI" doctor >/dev/null && ok "doctor passes on a healthy project" || bad "doctor on healthy project"
rm .agents/ml-research/AGENT.md
"$CLI" doctor >"$TMP/doc.out" && bad "doctor should fail on a missing AGENT.md" || ok "doctor fails on a missing AGENT.md"
check "doctor names the problem" grep -q "AGENT.md" "$TMP/doc.out"
new why; printf '[project]\ndependencies=["fastapi"]\n' >pyproject.toml
"$CLI" --detect --why >"$TMP/why.out"
check "--detect --why gives the reason" grep -q "fastapi in pyproject.toml" "$TMP/why.out"
"$CLI" --detect --json >"$TMP/dj.out"
check "--detect --json has modules" grep -q '"module": "fastapi"' "$TMP/dj.out"
"$CLI" --list --json >"$TMP/lj.out"
check "--list --json lists modules" grep -q '"module": "base"' "$TMP/lj.out"

echo "module hygiene"
dups="$(cat "$KIT"/modules/*/AGENT.md | grep -v '^<!--' | grep -v '^#' | grep -v '^$' | sed 's/ *<!-- starter -->$//' | LC_ALL=C sort | uniq -d || true)"
if [ -z "$dups" ]; then ok "no rule text appears in two modules"; else bad "duplicate lines across modules:"; echo "$dups"; fi
miss=""
for f in "$KIT"/modules/*/AGENT.md; do
  head -n 1 "$f" | grep -q "Managed by agent-kit" || miss="$miss $f"
done
if [ -z "$miss" ]; then ok "every AGENT.md has the managed header"; else bad "missing header:$miss"; fi
long=""
for f in "$KIT"/modules/*/AGENT.md; do
  [ "$(wc -l <"$f")" -le 60 ] || long="$long $f"
done
if [ -z "$long" ]; then ok "every AGENT.md is at most 60 lines"; else bad "too long:$long"; fi

echo
echo "$PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ]
