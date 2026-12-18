//! Browser-only code: the runtime's calls into the page (RL-004 loader contract).

use bevy::prelude::*;
use bevy::render::error_handler::{RenderError, RenderErrorHandler, RenderErrorPolicy};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = redlineReady)]
    fn redline_ready(bench: bool);
    #[wasm_bindgen(js_name = redlineFail)]
    fn redline_fail(kind: &str);
    #[cfg(feature = "bench")]
    #[wasm_bindgen(js_name = redlineBench)]
    fn redline_bench(json: &str);
    #[cfg(feature = "bench")]
    #[wasm_bindgen(js_name = redlineBenchProgress)]
    fn redline_bench_progress(json: &str);
    #[cfg(feature = "telemetry")]
    #[wasm_bindgen(js_name = redlineTelemetry)]
    fn redline_telemetry(json: &str);
}

/// Hands one driving snapshot (JSON) to the page.
#[cfg(feature = "telemetry")]
pub fn report_telemetry(json: &str) {
    redline_telemetry(json);
}

/// Hands the benchmark summary (JSON) to the page once.
#[cfg(feature = "bench")]
pub fn report_bench(json: &str) {
    redline_bench(json);
}

/// Hands the stats of the last second (JSON) to the benchmark panel (RL-010).
#[cfg(feature = "bench")]
pub fn report_bench_progress(json: &str) {
    redline_bench_progress(json);
}

/// Size of the linear memory. It only grows: memory reserved by the allocator, not memory in use.
#[cfg(feature = "bench")]
pub fn linear_memory_bytes() -> usize {
    core::arch::wasm32::memory_size::<0>() * 65536
}

/// Tells the page once that frames are running (third `Update`, so two frames were rendered).
pub fn report_ready(mut frames: Local<u32>) {
    *frames = frames.saturating_add(1);
    if *frames == 3 {
        redline_ready(cfg!(feature = "bench"));
    }
}

/// Wires the failures that never reach JS on their own into `redlineFail`.
/// Call after `DefaultPlugins`, which install their own panic hook and render error handler.
pub fn report_failures(app: &mut App) {
    // The previous hook (console_error_panic_hook) logs the message; the page only gets a category.
    // With panic = "abort" the hook still runs before the trap.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        redline_fail("panic");
    }));
    // Bevy's default handler logs and sends AppExit::error() without panicking: the loop just stops.
    app.insert_resource(RenderErrorHandler(on_render_error));
}

fn on_render_error(error: &RenderError, main: &mut World, render: &mut World) -> RenderErrorPolicy {
    redline_fail("render");
    (RenderErrorHandler::default().0)(error, main, render)
}
