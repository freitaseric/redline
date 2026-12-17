#!/bin/sh
# RL-004: copies of a built variant with one fault each, for manual browser checks of the loader.
# Development only: build.sh never copies web/test/, and the source build is left untouched.
# Usage: web/test/faults.sh [built dir, default dist/webgl2] [output dir, default dist/faults]
# Then serve the output's parent and open <case>/index.html.
set -eu
cd "$(dirname "$0")/../.."
src=${1:-dist/webgl2}
out=${2:-dist/faults}
[ -f "$src/redline_bg.wasm" ] || { echo "error: $src has no build" >&2; exit 1; }
mkdir -p "$out"

# fault <case> [script injected before the page's own module]
fault() {
    dir=$out/$1
    rm -rf "$dir"
    cp -R "$src" "$dir"
    if [ -n "${2:-}" ]; then
        printf '<script>%s</script>\n' "$2" > "$dir/inject.html"
        sed -i '' -e "/<head>/r $dir/inject.html" "$dir/index.html"
        rm "$dir/inject.html"
    fi
}

# No WebGL2 at all: the constructor is gone, as in browsers without the API.
fault no-webgl2 'delete window.WebGL2RenderingContext;'
# The API exists but every webgl2 context fails (disabled or blocklisted GPU).
fault webgl2-context 'const g = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (t, ...a) { return t === "webgl2" ? null : g.call(this, t, ...a); };'
# The page probe passes; only the game canvas fails, so the runtime itself fails during init.
fault runtime-init 'const g = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (t, ...a) { return this.id === "game" ? null : g.call(this, t, ...a); };'
# Missing and corrupt .wasm, missing JS glue.
fault wasm-404
rm "$out/wasm-404/redline_bg.wasm"
fault wasm-corrupt
head -c 4096 "$src/redline_bg.wasm" > "$out/wasm-corrupt/redline_bg.wasm"
fault js-404
rm "$out/js-404/redline.js"
# The runtime never signals READY (assignments to redlineReady are dropped); stall notice after 3 s.
fault stall 'Object.defineProperty(window, "redlineReady", { set() {}, get() { return () => {}; } });'
sed -i '' -e 's/const STALL_MS = 20000;/const STALL_MS = 3000;/' "$out/stall/index.html"
grep -q 'STALL_MS = 3000;' "$out/stall/index.html"
# The module script fails to parse, as in browsers without modules or top-level await.
fault old-browser
sed -i '' -e 's/<script type="module">/<script type="module">@;/' "$out/old-browser/index.html"
grep -q 'type="module">@;' "$out/old-browser/index.html"
ls "$out"
