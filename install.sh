#!/usr/bin/env bash
# Build agent-init (needs cargo) and symlink it into ~/.local/bin (override with BIN_DIR).
set -euo pipefail
here="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bin_dir="${BIN_DIR:-$HOME/.local/bin}"
command -v cargo >/dev/null 2>&1 || { echo "install.sh: cargo not found; install Rust from https://rustup.rs" >&2; exit 1; }
(cd "$here" && cargo build --release --quiet)
mkdir -p "$bin_dir"
ln -sf "$here/target/release/agent-init" "$bin_dir/agent-init"
echo "Linked $bin_dir/agent-init -> $here/target/release/agent-init"
case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) echo "Note: $bin_dir is not on your PATH. Add: export PATH=\"$bin_dir:\$PATH\"" ;;
esac
