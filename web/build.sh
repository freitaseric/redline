#!/bin/sh
# Builds the web version into dist/. Serve with: python3 -m http.server 8080 -d dist
set -eu
cd "$(dirname "$0")/.."

# Keep this machine's absolute paths out of the artifacts. When several prefixes match,
# rustc applies the last one, so HOME (the catch-all) comes first.
root=$(pwd -P)
home=${HOME%/}
cargo_home=${CARGO_HOME:-$home/.cargo}
cargo_home=${cargo_home%/}
target=target
# Resolved, so that cargo and the remap below see the same path.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    mkdir -p "$CARGO_TARGET_DIR"
    target=$(cd "$CARGO_TARGET_DIR" && pwd -P)
    export CARGO_TARGET_DIR="$target"
fi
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
set -- "$home=/home" "$cargo_home=/cargo" "$sysroot/lib/rustlib/src/rust=/rustc/$commit" "$root=/redline"
# A target dir outside the project would leak through generated sources.
case $target/ in "$root"/* | target/) ;; *) set -- "$@" "$target=/target" ;; esac
for map; do
    # An empty prefix (HOME=/) would match every path.
    [ -n "${map%=*}" ] || continue
    flags="${flags:+$flags$sep}--remap-path-prefix=$map"
done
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
for map; do
    from=${map%=*}
    # A prefix equal to its replacement (CARGO_HOME=/cargo) is not a leak.
    if [ -z "$from" ] || [ "$from" = "${map##*=}" ]; then continue; fi
    status=0
    grep -raqF -e "$from/" dist || status=$?
    if [ "$status" -ne 1 ]; then
        echo "error: local path $from found in dist/, or the check failed" >&2
        rm -rf dist
        exit 1
    fi
done
