#!/bin/sh
# Builds the web version into dist/. Serve with: python3 -m http.server 8080 -d dist
set -eu
cd "$(dirname "$0")/.."

# Keep this machine's absolute paths out of the artifacts. When several prefixes match,
# rustc applies the last one, so HOME (the catch-all) comes first.
root=$(pwd -P)
target=${CARGO_TARGET_DIR:-target}
cargo_home=${CARGO_HOME:-$HOME/.cargo}
sysroot=$(rustc --print sysroot)
commit=$(rustc -vV | sed -n 's/^commit-hash: //p')
# \037 separates flags, so paths with spaces work. Existing RUSTFLAGS are kept.
sep=$(printf '\037')
# shortcut: this overrides rustflags from .cargo/config.toml (none today), merge them here if one is added.
flags=${CARGO_ENCODED_RUSTFLAGS:-}
if [ -z "$flags" ]; then
    # Word splitting drops the empty arguments that stray spaces would create.
    set -f
    for flag in ${RUSTFLAGS:-}; do flags="${flags:+$flags$sep}$flag"; done
    set +f
fi
for map in "$HOME=/home" "$cargo_home=/cargo" "$sysroot/lib/rustlib/src/rust=/rustc/$commit" "$root=/redline"; do
    flags="${flags:+$flags$sep}--remap-path-prefix=$map"
done
# An absolute target dir outside the project would leak through generated sources.
case $target in /*) flags="$flags$sep--remap-path-prefix=$target=/target" ;; esac
export CARGO_ENCODED_RUSTFLAGS="$flags"

cargo build --locked --release --target wasm32-unknown-unknown
rm -rf dist
wasm-bindgen --target web --no-typescript --out-dir dist --out-name redline --remove-name-section --remove-producers-section \
    "$target/wasm32-unknown-unknown/release/redline.wasm"
wc -c dist/redline_bg.wasm
# Post-MVP features that rustc 1.99 emits by default.
wasm-opt -Os \
    --enable-bulk-memory --enable-bulk-memory-opt --enable-multivalue --enable-mutable-globals \
    --enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext \
    dist/redline_bg.wasm -o dist/redline_bg.wasm
wc -c dist/redline_bg.wasm
cp web/index.html dist/

# Check the artifacts themselves: the flags above do not cover strings taken from env!().
if grep -aqF -e "$HOME/" -e "$cargo_home/" -e "$sysroot/" -e "$root/" dist/*; then
    echo "error: local paths found in dist/" >&2
    rm -rf dist
    exit 1
fi
