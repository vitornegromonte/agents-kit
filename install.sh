#!/usr/bin/env bash
# Symlink bin/agent-init into ~/.local/bin (override with BIN_DIR).
set -euo pipefail
here="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bin_dir="${BIN_DIR:-$HOME/.local/bin}"
mkdir -p "$bin_dir"
chmod +x "$here/bin/agent-init" "$here"/modules/*/detect
ln -sf "$here/bin/agent-init" "$bin_dir/agent-init"
echo "Linked $bin_dir/agent-init -> $here/bin/agent-init"
case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) echo "Note: $bin_dir is not on your PATH. Add: export PATH=\"$bin_dir:\$PATH\"" ;;
esac
