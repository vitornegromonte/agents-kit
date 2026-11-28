# Helpers for modules/<m>/detect scripts. Sourced; run from the project root.
# Searches the root plus two levels of subdirectories and skips vendored/build dirs.

ak_find() { # ak_find <type f|d> <name-glob>... : print matching paths
  local type="$1"; shift
  local expr=() n
  for n in "$@"; do
    if [ "${#expr[@]}" -gt 0 ]; then expr+=(-o); fi
    expr+=(-name "$n")
  done
  find . -maxdepth 3 \
    \( -name node_modules -o -name .venv -o -name venv -o -name target -o -name build \
       -o -name dist -o -name .git -o -name .agents -o -name .claude -o -name __pycache__ \
       -o -name site-packages \) -prune \
    -o -type "$type" \( "${expr[@]}" \) -print 2>/dev/null
}

ak_any() { [ -n "$(ak_find "$@" | head -n 1)" ]; } # ak_any f 'a' 'b'

ak_files_grep() { # ak_files_grep <regex> <name-glob>... : any matching file contains regex
  local re="$1" f; shift
  while IFS= read -r f; do
    if grep -Eiq -- "$re" "$f" 2>/dev/null; then return 0; fi
  done < <(ak_find f "$@")
  return 1
}

# word-ish match for a Python package name in dependency files
ak_py_dep() { ak_files_grep "(^|[^A-Za-z0-9_])($1)([^A-Za-z0-9_-]|\$)" \
  pyproject.toml 'requirements*.txt' setup.py setup.cfg Pipfile environment.yml; }

ak_pkg_dep() { ak_files_grep "\"($1)\"[[:space:]]*:" package.json; }

ak_python()   { ak_any f pyproject.toml 'requirements*.txt' setup.py uv.lock '*.py'; }
ak_frontend() { ak_pkg_dep 'react|vue|svelte|next|vite|astro' || ak_any f index.html; }
