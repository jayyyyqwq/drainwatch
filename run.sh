#!/usr/bin/env bash
# One command to check and run drainwatch.
#   ./run.sh                 # checks, then the default demo
#   SKIP_CHECKS=1 ./run.sh   # demo only
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

if [ "${SKIP_CHECKS:-0}" != "1" ]; then
  echo "== checks"
  cargo fmt --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo test --locked
fi

echo "== run"
cargo run --locked --quiet -- demo
