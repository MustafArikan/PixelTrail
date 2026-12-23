#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod history;
mod live;
mod recorder;

use std::sync::{Mutex, MutexGuard};

use history::{History, Snapshot};
use pixeltrail_core::Metric;
use pixeltrail_storage::Deletion;
use tauri::State;
use tauri::ipc::{Channel, InvokeResponseBody, Response};

type Shared<'a> = State<'a, Mutex<History>>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn lock<'a>(state: &'a Shared<'_>) -> Result<MutexGuard<'a, History>, String> {
    state.lock().map_err(text)
}

/// `period` is a day as YYYY-MM-DD, or nothing for all days. Later calls refer to it.
#[tauri::command(async)]
fn snapshot(state: Shared<'_>, period: Option<String>) -> Result<Snapshot, String> {
    lock(&state)?.snapshot(period).map_err(text)
}

#[tauri::command(async)]
fn tracks(state: Shared<'_>, monitor: usize) -> Result<Response, String> {
    let map = lock(&state)?.tracks(monitor).ok_or("no such monitor")?;
    Ok(Response::new(map))
}

#[tauri::command(async)]
fn heat(state: Shared<'_>, metric: &str) -> Result<Response, String> {
    let metric = match metric {
        "dwell" => Metric::Dwell,
        "distance" => Metric::Distance,
        _ => return Err("unknown metric".into()),
    };
    let map = lock(&state)?.heat(metric).ok_or("no history yet")?;
    Ok(Response::new(map))
}

#[tauri::command(async)]
fn trail(state: Shared<'_>, day: &str) -> Result<Response, String> {
    lock(&state)?.trail(day).map(Response::new).map_err(text)
}

#[tauri::command(async)]
fn set_replay(state: Shared<'_>, enabled: bool) -> Result<(), String> {
    lock(&state)?.set_replay(enabled).map_err(text)
}

/// `what` is "replay", "everything" or a day.
#[tauri::command(async)]
fn delete_history(state: Shared<'_>, what: &str) -> Result<(), String> {
    let what = match what {
        "replay" => Deletion::Replay,
        "everything" => Deletion::Everything,
        day => Deletion::Day(day),
    };
    let mut history = lock(&state)?;
    // Drops the open connection and every cached map.
    *history = History::default();
    recorder::while_stopped(|storage| storage.delete(what)).map_err(text)
}

#[tauri::command]
fn watch_live(app: tauri::AppHandle, channel: Channel<InvokeResponseBody>) {
    live::watch(app, channel);
}

#[tauri::command(async)]
fn start_tracking() -> Result<(), String> {
    recorder::start().map_err(text)
}

#[tauri::command(async)]
fn stop_tracking() -> Result<(), String> {
    pixeltrail_engine::capture::stop().map_err(text)
}

fn main() {
    // The recorder is this same program without a window, so it outlives the interface.
    if std::env::args().nth(1).as_deref() == Some(recorder::ARGUMENT) {
        if let Err(e) = pixeltrail_engine::track() {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    tauri::Builder::default()
        .manage(Mutex::new(History::default()))
        .invoke_handler(tauri::generate_handler![
            snapshot,
            tracks,
            heat,
            trail,
            set_replay,
            delete_history,
            watch_live,
            start_tracking,
            stop_tracking
        ])
        .run(tauri::generate_context!())
        .expect("cannot open the PixelTrail window");
}
