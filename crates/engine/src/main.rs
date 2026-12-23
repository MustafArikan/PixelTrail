use std::path::Path;
use std::process::ExitCode;

use pixeltrail_core::Layer;
use pixeltrail_engine::{Result, capture, map, open_existing, track};
use pixeltrail_storage::Period;

const USAGE: &str = "\
Usage:
  pixeltrail track        record cursor positions until Ctrl+C
  pixeltrail stop         stop a running recording
  pixeltrail status       show explored share per monitor
  pixeltrail map <dir>    write one PNG map per monitor";

const NO_HISTORY: &str = "no history yet; run `pixeltrail track` first";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["track"] => track(),
        ["stop"] => capture::stop(),
        ["status"] => status(),
        ["map", dir] => write_maps(Path::new(dir)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn status() -> Result<()> {
    let storage = open_existing()?.ok_or(NO_HISTORY)?;
    let Some((id, layout)) = storage.latest_layout()? else {
        println!("No display recorded yet.");
        return Ok(());
    };
    let all = storage.load(id, &layout, Period::All)?.coverage;
    let today = storage.today()?;
    let today = storage.load(id, &layout, Period::Day(&today))?.coverage;
    for (i, m) in layout.monitors().iter().enumerate() {
        println!("{} ({}x{})", m.name, m.width_px(), m.height_px());
        for (label, c) in [("all days", &all), ("today", &today)] {
            println!(
                "  {label:<9} {:>8.4}% observed ({} px), {:>8.4}% estimated path",
                100.0 * c.ratio(Layer::Observed, i),
                c.count(Layer::Observed, i),
                100.0 * c.ratio(Layer::Estimated, i),
            );
        }
    }
    let gaps = storage.gaps()?;
    println!(
        "Gaps: {} (at least {} samples lost)",
        gaps.count, gaps.known_lost
    );
    Ok(())
}

fn write_maps(dir: &Path) -> Result<()> {
    let storage = open_existing()?.ok_or(NO_HISTORY)?;
    let (id, layout) = storage.latest_layout()?.ok_or("no display recorded yet")?;
    let coverage = storage.load(id, &layout, Period::All)?.coverage;
    std::fs::create_dir_all(dir)?;
    for i in 0..layout.monitors().len() {
        let path = dir.join(format!("pixeltrail-monitor-{}.png", i + 1));
        map::write_png(&path, &coverage, i)?;
        println!("{}", path.display());
    }
    Ok(())
}
