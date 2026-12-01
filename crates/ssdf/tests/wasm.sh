#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../../.."
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

SSDF_WASM_FIXTURES="$scratch/fixtures" \
  cargo test -p sousarc-ssdf --test contract write_wasm_fixtures -- --exact
cargo build -p sousarc-ssdf --target wasm32-unknown-unknown \
  --target-dir "$scratch/target"
wasm-bindgen --target nodejs --out-dir "$scratch/bindings" \
  "$scratch/target/wasm32-unknown-unknown/debug/sousarc_ssdf.wasm"
node crates/ssdf/tests/wasm.cjs "$scratch"
node web/tests/editor-wire.ts "$scratch"
