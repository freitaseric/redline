//! Browser-only code: the runtime's single call into the page.

use bevy::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = redlineReady)]
    fn redline_ready();
}

/// Tells the page once that frames are running (third `Update`, so two were rendered).
pub fn report_ready(mut frames: Local<u32>) {
    *frames = frames.saturating_add(1);
    if *frames == 3 {
        redline_ready();
    }
}
