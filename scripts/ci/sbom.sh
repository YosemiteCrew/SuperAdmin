#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if ! command -v cargo >/dev/null; then
  export PATH="$PATH:${CARGO_HOME:-$HOME/.cargo}/bin:/opt/homebrew/opt/rustup/bin:/usr/local/opt/rustup/bin"
fi
export SBOM_SCRIPT="$0"
if command -v rustup >/dev/null; then
  toolchain="$(cd "$root/apps/admin" && rustup show active-toolchain)"
  export RUSTUP_TOOLCHAIN="${toolchain%% *}"
fi
exec cargo run --quiet --locked --manifest-path "$root/apps/admin/Cargo.toml" --bin sbom -- "$@"
