#!/usr/bin/env sh
set -eu

# Resolve paths from the repository root so callers can invoke this script
# from web/, android/, or desktop/ without changing the artifact location.
SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
cd "$REPO_ROOT"

cargo build --lib --release --target wasm32-unknown-unknown --features wasm-api
wasm-bindgen \
  target/wasm32-unknown-unknown/release/creative_studio_engine.wasm \
  --target web \
  --out-dir web/pkg \
  --out-name creative_studio_engine
