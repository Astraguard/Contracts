#!/usr/bin/env bash
set -euo pipefail

# Builds and optimizes every contract in the workspace for wasm32v1-none.
#
# Requires stellar-cli at the version pinned in README.md and in the
# `stellar/stellar-cli@v<version>` step of .github/workflows/contract-ci.yml.
# With that version, `stellar contract build` optimizes by default, so the
# files in WASM_DIR are already the optimized artifacts scripts/deploy.sh
# uploads.

cd "$(dirname "$0")/.."

WASM_DIR="target/wasm32v1-none/release"

echo "Building and optimizing all contracts..."
stellar contract build

for wasm in "$WASM_DIR"/*.wasm; do
  printf '%-40s %8d bytes\n' "$wasm" "$(wc -c < "$wasm")"
done

echo "Done. Optimized wasm files are in ${WASM_DIR}."
