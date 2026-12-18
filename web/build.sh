#!/bin/sh
# Builds one backend of the web version into dist/<backend>/ (RL-003: one backend per build).
# Usage: web/build.sh [webgl2|webgpu] [bench] [telemetry]. Serve with: python3 -m http.server 8080 -d dist
# Production is webgl2 without bench (D-03, RL-004). "bench" compiles the frame-time measurement
# (feature bench, src/bench.rs) into dist/<backend>-bench/; open that build with ?bench.
# "telemetry" (RL-006, D-24) adds the driving panel: dist/<backend>-telemetry/, and with both -telemetry-bench/.
# DIST_DIR (default dist) changes the output root.
set -eu
cd "$(dirname "$0")/.."

usage="usage: $0 [webgl2|webgpu] [bench] [telemetry]"
backend=${1:-webgl2}
case $backend in
    webgl2) features= ;;
    webgpu) features="--no-default-features --features webgpu" ;;
    *) echo "$usage" >&2; exit 2 ;;
esac
variant=$backend
# Extras in a fixed order (telemetry, then bench) so the directory name does not depend on the arguments.
want_bench=0
want_telemetry=0
if [ $# -gt 0 ]; then shift; fi
for extra; do
    case $extra in
        bench) want_bench=1 ;;
        telemetry) want_telemetry=1 ;;
        *) echo "$usage" >&2; exit 2 ;;
    esac
done
if [ $want_telemetry = 1 ]; then features="$features --features telemetry"; variant=$variant-telemetry; fi
if [ $want_bench = 1 ]; then features="$features --features bench"; variant=$variant-bench; fi
out=${DIST_DIR:-dist}/$variant

# Keep this machine's absolute paths out of the artifacts. When several prefixes match,
# rustc applies the last one, so HOME (the catch-all) comes first.
root=$(pwd -P)
home=${HOME%/}
cargo_home=${CARGO_HOME:-$home/.cargo}
cargo_home=${cargo_home%/}
# One target dir per variant keeps each raw .wasm. Resolved, so that cargo and the remap below see the same path.
mkdir -p "${CARGO_TARGET_DIR:-target}/$variant"
target=$(cd "${CARGO_TARGET_DIR:-target}/$variant" && pwd -P)
export CARGO_TARGET_DIR="$target"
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
case $target/ in "$root"/*) ;; *) set -- "$@" "$target=/target" ;; esac
for map; do
    # An empty prefix (HOME=/) would match every path.
    [ -n "${map%=*}" ] || continue
    flags="${flags:+$flags$sep}--remap-path-prefix=$map"
done
export CARGO_ENCODED_RUSTFLAGS="$flags"

# $features is split into words on purpose.
# shellcheck disable=SC2086
cargo build --locked --release --target wasm32-unknown-unknown $features
rm -rf "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" --out-name redline --remove-name-section --remove-producers-section \
    "$target/wasm32-unknown-unknown/release/redline.wasm"
wc -c "$out/redline_bg.wasm"
# Post-MVP features that rustc 1.99 emits by default.
wasm-opt -Os \
    --enable-bulk-memory --enable-bulk-memory-opt --enable-multivalue --enable-mutable-globals \
    --enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext \
    "$out/redline_bg.wasm" -o "$out/redline_bg.wasm"
wc -c "$out/redline_bg.wasm"
# The page is the same for every variant except the telemetry panel (D-24, D-22): production gets
# the marker removed, so it carries no panel, no activation code and no redlineTelemetry.
if [ $want_telemetry = 1 ]; then
    [ -f web/telemetry.html ] || { echo "error: web/telemetry.html is missing" >&2; rm -rf "$out"; exit 1; }
    awk '/<!--@extras-->/ { while ((getline line < "web/telemetry.html") > 0) print line; next } { print }' web/index.html > "$out/index.html"
else
    grep -v '<!--@extras-->' web/index.html > "$out/index.html"
fi
if [ $want_telemetry = 0 ]; then
    status=0
    grep -rqi "telemetry" "$out" || status=$?
    if [ "$status" -ne 1 ]; then
        echo "error: telemetry symbols found in the non-telemetry build $out/, or the check failed" >&2
        rm -rf "$out"
        exit 1
    fi
fi

# Check the artifacts themselves: the flags above do not cover strings taken from env!().
for map; do
    from=${map%=*}
    # A prefix equal to its replacement (CARGO_HOME=/cargo) is not a leak.
    if [ -z "$from" ] || [ "$from" = "${map##*=}" ]; then continue; fi
    status=0
    grep -raqF -e "$from/" "$out" || status=$?
    if [ "$status" -ne 1 ]; then
        echo "error: local path $from found in $out/, or the check failed" >&2
        rm -rf "$out"
        exit 1
    fi
done
shasum -a 256 "$target/wasm32-unknown-unknown/release/redline.wasm" "$out"/*
