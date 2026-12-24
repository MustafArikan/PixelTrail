#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod history;
mod live;
mod recorder;
#[cfg(windows)]
mod tray;

use std::sync::{Mutex, MutexGuard};

use history::{History, Snapshot, Today};
use pixeltrail_core::Metric;
use pixeltrail_storage::Deletion;
use tauri::ipc::{Channel, InvokeResponseBody, Response};
use tauri::{AppHandle, Manager, State, WebviewWindowBuilder};

type Shared<'a> = State<'a, Mutex<History>>;

/// Its own view, because the window may be showing another day.
#[derive(Default)]
struct Menu(Mutex<History>);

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
fn today(menu: State<'_, Menu>, width: u32) -> Result<Today, String> {
    menu.0.lock().map_err(text)?.today(width).map_err(text)
}

/// Shows the window, which may have been closed. Not for the main thread, where building one hangs.
#[tauri::command(async)]
fn open_map(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window.unminimize().map_err(text)?;
        return window.set_focus().map_err(text);
    }
    let config = &app.config().app.windows[0];
    let window = WebviewWindowBuilder::from_config(&app, config).and_then(|b| b.build());
    window.map(drop).map_err(text)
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
fn delete_history(state: Shared<'_>, menu: State<'_, Menu>, what: &str) -> Result<(), String> {
    let what = match what {
        "replay" => Deletion::Replay,
        "everything" => Deletion::Everything,
        day => Deletion::Day(day),
    };
    let mut history = lock(&state)?;
    // Drops the open connections and every cached map.
    *history = History::default();
    *menu.0.lock().map_err(text)? = History::default();
    recorder::while_stopped(|storage| storage.delete(what)).map_err(text)
}

#[tauri::command]
fn watch_live(app: AppHandle, channel: Channel<InvokeResponseBody>) {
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
    let builder = tauri::Builder::default();
    #[cfg(windows)]
    let builder = builder
        // Opening the app again shows the window of the one next to the clock.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::open_map(app);
        }))
        .setup(|app| Ok(tray::create(app.handle())?));
    builder
        .manage(Mutex::new(History::default()))
        .manage(Menu::default())
        .invoke_handler(tauri::generate_handler![
            snapshot,
            today,
            open_map,
            tracks,
            heat,
            trail,
            set_replay,
            delete_history,
            watch_live,
            start_tracking,
            stop_tracking
        ])
        .build(tauri::generate_context!())
        .expect("cannot open the PixelTrail window")
        .run(|_app, _event| {
            // Without windows the app lives on next to the clock, until it is told to quit.
            #[cfg(windows)]
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = _event
            {
                api.prevent_exit();
            }
        });
}
