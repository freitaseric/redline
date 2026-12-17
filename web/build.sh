#!/bin/sh
# Builds the web version into dist/. Serve with: python3 -m http.server 8080 -d dist
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release --target wasm32-unknown-unknown
rm -rf dist
wasm-bindgen --target web --no-typescript --out-dir dist --out-name redline --remove-name-section --remove-producers-section \
    target/wasm32-unknown-unknown/release/redline.wasm
wc -c dist/redline_bg.wasm
# Post-MVP features that rustc 1.99 emits by default.
wasm-opt -Os \
    --enable-bulk-memory --enable-bulk-memory-opt --enable-multivalue --enable-mutable-globals \
    --enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext \
    dist/redline_bg.wasm -o dist/redline_bg.wasm
wc -c dist/redline_bg.wasm
cp web/index.html dist/
