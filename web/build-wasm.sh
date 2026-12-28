#!/usr/bin/env sh
set -eu
wasm-pack build --target web --features wasm-api --out-dir web/pkg --out-name creative_studio_engine
