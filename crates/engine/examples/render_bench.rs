//! Draws a busy 4K map: `cargo run --release -p pixeltrail-engine --example render_bench`.

use pixeltrail_core::{Layout, Maps, Metric, Monitor, Sample, Tracker};
use pixeltrail_engine::desk::arrange;
use pixeltrail_engine::map;
use std::time::Instant;

fn main() {
    let layout = Layout::new(vec![Monitor {
        name: "m".into(),
        x: 0.0,
        y: 0.0,
        width: 3840.0,
        height: 2160.0,
        scale: 1.0,
    }])
    .unwrap();
    let mut t = Tracker::new(layout.clone(), Maps::new(&layout));
    for i in 0..200_000u64 {
        let a = i as f64 * 0.013;
        t.motion(Sample {
            time_us: i * 8000,
            x: 1920.0 + 1900.0 * (a * 1.01).sin(),
            y: 1080.0 + 1070.0 * (a * 0.73).cos(),
        });
    }
    let c = &t.maps.coverage;
    time("full resolution with mipmaps", || map::pyramid(c, 0));
    let places = arrange(&layout, &[], false);
    time("panel preview", || map::preview(&places, c, 320).2);
    time("heatmap", || {
        map::heat(&t.maps.heat, Metric::Dwell, 1).concat()
    });
}

fn time(name: &str, draw: impl Fn() -> Vec<u8>) {
    let start = Instant::now();
    for _ in 0..10 {
        std::hint::black_box(draw());
    }
    println!("{name}: {:.2} ms", start.elapsed().as_secs_f64() * 100.0);
}
