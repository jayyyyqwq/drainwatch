#!/usr/bin/env bash
# Install everything drainwatch needs and make sure it builds.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null || { echo "Rust is required: https://rustup.rs" >&2; exit 1; }
echo "installing dependencies"
cargo fetch
echo "checking the build"
cargo build

echo "setup done. next: ./run.sh"
