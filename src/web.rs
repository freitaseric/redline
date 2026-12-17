//! Browser-only code: the runtime's calls into the page.

use bevy::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = redlineReady)]
    fn redline_ready();
    #[wasm_bindgen(js_name = redlineBench)]
    fn redline_bench(json: &str);
}

/// Hands the benchmark summary (JSON) to the page once.
pub fn report_bench(json: &str) {
    redline_bench(json);
}

/// Tells the page once that frames are running (third `Update`, so two were rendered).
pub fn report_ready(mut frames: Local<u32>) {
    *frames = frames.saturating_add(1);
    if *frames == 3 {
        redline_ready();
    }
}
