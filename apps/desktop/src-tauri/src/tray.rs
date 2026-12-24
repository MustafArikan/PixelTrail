//! The icon next to the clock: today's share on hover, today's map on a click.

use std::thread;
use std::time::Duration;

use pixeltrail_engine::capture;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::webview::PageLoadEvent;
use tauri::{
    AppHandle, Manager, PhysicalPosition, Rect, Result, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};

const POPUP: &str = "menu";
const WIDTH: f64 = 372.0;
const HEIGHT: f64 = 420.0;
const MARGIN: f64 = 8.0;

struct Text {
    open: &'static str,
    start: &'static str,
    stop: &'static str,
    quit: &'static str,
    off: &'static str,
    untouched: &'static str,
}

fn text() -> Text {
    if pixeltrail_platform_windows::turkish() {
        Text {
            open: "Haritayı aç",
            start: "Takibi başlat",
            stop: "Takibi durdur",
            quit: "Takibi durdur ve çık",
            off: "Takip kapalı",
            untouched: "Bugün henüz iz yok",
        }
    } else {
        Text {
            open: "Open the map",
            start: "Start tracking",
            stop: "Stop tracking",
            quit: "Stop tracking and quit",
            off: "Tracking is off",
            untouched: "No tracks yet today",
        }
    }
}

pub fn create(app: &AppHandle) -> Result<()> {
    let t = text();
    let open = MenuItem::with_id(app, "open", t.open, true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", t.start, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", t.quit, true, None::<&str>)?;
    let bright = tauri::include_image!("icons/32x32.png");
    let dim = dimmed(&bright);
    let tray = TrayIconBuilder::new()
        .icon(dim.clone())
        .tooltip(t.off)
        .menu(&Menu::with_items(app, &[&open, &toggle, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let app = app.clone();
            let id = event.id;
            // Starting may wait for the recorder, and this is the main thread.
            thread::spawn(move || match id.as_ref() {
                "open" => open_map(&app),
                "toggle" => toggle_tracking(),
                _ => {
                    if is_tracking() {
                        report(capture::stop());
                    }
                    app.exit(0);
                }
            });
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Enter { .. } => describe(tray),
            TrayIconEvent::Click {
                rect,
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => {
                let app = tray.app_handle().clone();
                thread::spawn(move || report(show_popup(&app, rect)));
            }
            _ => {}
        })
        .build(app)?;

    // The recorder is another process and can also stop by itself.
    thread::spawn(move || {
        let mut shown = false;
        loop {
            let tracking = is_tracking();
            if tracking != shown {
                shown = tracking;
                let icon = if tracking { &bright } else { &dim };
                report(tray.set_icon(Some(icon.clone())));
                report(toggle.set_text(if tracking { t.stop } else { t.start }));
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
    Ok(())
}

pub fn open_map(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || report(crate::open_map(app)));
}

fn is_tracking() -> bool {
    matches!(capture::is_running(), Ok(true))
}

fn toggle_tracking() {
    report(if is_tracking() {
        capture::stop()
    } else {
        crate::recorder::start()
    });
}

fn report<E: std::fmt::Display>(result: std::result::Result<(), E>) {
    if let Err(e) = result {
        eprintln!("PixelTrail: {e}");
    }
}

fn dimmed(icon: &Image) -> Image<'static> {
    let mut rgba = icon.rgba().to_vec();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel[3] = (u16::from(pixel[3]) * 45 / 100) as u8;
    }
    Image::new_owned(rgba, icon.width(), icon.height())
}

/// Puts today's share into the tooltip.
fn describe(tray: &TrayIcon) {
    let tray = tray.clone();
    thread::spawn(move || {
        let menu = tray.app_handle().state::<crate::Menu>();
        let today = menu.0.lock().ok().and_then(|mut h| h.today(0).ok());
        let share = today.and_then(|t| t.share());
        let tip = match share {
            _ if !is_tracking() => text().off.into(),
            Some(share) if pixeltrail_platform_windows::turkish() => {
                format!("Bugün %{} gezdin", percent(share).replace('.', ","))
            }
            Some(share) => format!("{}% explored today", percent(share)),
            None => text().untouched.into(),
        };
        report(tray.set_tooltip(Some(tip)));
    });
}

/// Two significant digits, like everywhere else in the app.
fn percent(share: f64) -> String {
    let percent = share * 100.0;
    let digits = (1.0 - percent.log10().floor()).max(0.0) as usize;
    let text = format!("{percent:.digits$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        text
    }
}

/// Opens above the icon, or below it when the taskbar is at the top.
fn show_popup(app: &AppHandle, icon: Rect) -> Result<()> {
    if app.get_webview_window(POPUP).is_some() {
        return Ok(());
    }
    let window = WebviewWindowBuilder::new(app, POPUP, WebviewUrl::App("index.html#menu".into()))
        .title("PixelTrail")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .on_page_load(|window, page| {
            if page.event() == PageLoadEvent::Finished {
                report(window.show().and_then(|()| window.set_focus()));
            }
        })
        .build()?;
    let popup = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            report(popup.close());
        }
    });

    let corner = icon.position.to_physical::<f64>(1.0);
    let size = icon.size.to_physical::<f64>(1.0);
    let Some(monitor) = app.monitor_from_point(corner.x, corner.y)? else {
        return Ok(());
    };
    let scale = monitor.scale_factor();
    let (width, height, margin) = (WIDTH * scale, HEIGHT * scale, MARGIN * scale);
    let area = monitor.work_area();
    let left = f64::from(area.position.x);
    let top = f64::from(area.position.y);
    let right = left + f64::from(area.size.width);
    let bottom = top + f64::from(area.size.height);
    let x = corner.x + (size.width - width) / 2.0;
    let y = if corner.y > (top + bottom) / 2.0 {
        bottom - height - margin
    } else {
        top + margin
    };
    window.set_position(PhysicalPosition::new(
        x.min(right - width - margin).max(left + margin),
        y,
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn percent_has_two_significant_digits() {
        let shown = [0.00027, 0.0123, 0.1, 0.456, 1.0].map(super::percent);
        assert_eq!(shown, ["0.027", "1.2", "10", "46", "100"]);
    }
}
