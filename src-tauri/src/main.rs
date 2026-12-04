// The app around the core: a tray icon, one small window, and a loop that keeps looking.
// Everything that reads the PC or OBS lives in `livecanary-core`. This file only shows it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chrono::Local;
use livecanary_core::facts::FactSheet;
use livecanary_core::monitor::Monitor;
use livecanary_core::probe::{self, Depth};
use livecanary_core::report::{self, Report, State};
use livecanary_core::rules::{self, Rule};
use livecanary_core::statusfile::{self, WriteLog};
use livecanary_core::timeline::{self, Event};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;

const TRAY_ID: &str = "livecanary";

/// How often to look. Listing devices starts another program, so it is done less often, and
/// even less often while a stream is live.
const TICK: Duration = Duration::from_secs(5);
const DEVICES_EVERY_TICKS: u64 = 3;
const DEVICES_EVERY_TICKS_LIVE: u64 = 6;
const FULL_EVERY_TICKS: u64 = 360;

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Settings {
    language: String,
    /// False until a language has been chosen, so the window can pick the system's on first run.
    #[serde(default)]
    language_chosen: bool,
    show_alerts_while_live: bool,
    autostart: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { language: "en".into(), language_chosen: false, show_alerts_while_live: false, autostart: true }
    }
}

struct Inner {
    dir: PathBuf,
    rules: Vec<Rule>,
    settings: Settings,
    sheet: Option<FactSheet>,
    report: Option<Report>,
    baseline: Option<FactSheet>,
    events: Vec<Event>,
    monitor: Monitor,
    ticks: u64,
    /// Whether the last write of `status.json` worked.
    status_log: WriteLog,
    /// Problems with Livecanary's own files, shown instead of being swallowed.
    trouble: Option<String>,
}

struct Shared(Mutex<Inner>);

fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> Result<Option<T>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| format!("{} could not be read: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{} could not be opened: {e}", path.display())),
    }
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("could not write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("could not save {}: {e}", path.display()))
}

fn tray_image(state: State) -> Result<Image<'static>, String> {
    let bytes: &'static [u8] = match state {
        State::Clear => include_bytes!("../icons/tray-clear.png"),
        State::Check => include_bytes!("../icons/tray-check.png"),
        State::Alert => include_bytes!("../icons/tray-alert.png"),
        State::Waiting => include_bytes!("../icons/tray-waiting.png"),
    };
    Image::from_bytes(bytes).map_err(|e| e.to_string())
}

fn tray_tooltip(state: State) -> &'static str {
    match state {
        State::Clear => "Livecanary: clear so far",
        State::Check => "Livecanary: something to check",
        State::Alert => "Livecanary: a problem right now",
        State::Waiting => "Livecanary: waiting for OBS",
    }
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn rank(state: State) -> u8 {
    match state {
        State::Waiting | State::Clear => 0,
        State::Check => 1,
        State::Alert => 2,
    }
}

/// Looks once, updates the record and the tray, and tells the window.
fn tick(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let (report, worse, may_show) = {
        let mut inner = shared.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Local::now();
        let live = inner.report.as_ref().is_some_and(|r| r.live);
        let every = if live { DEVICES_EVERY_TICKS_LIVE } else { DEVICES_EVERY_TICKS };
        let depth = if inner.ticks % FULL_EVERY_TICKS == 0 {
            Depth::Full
        } else if inner.ticks % every == 0 {
            Depth::Devices
        } else {
            Depth::Log
        };
        inner.ticks += 1;

        let (sheet, log) = probe::take_with(now, depth, inner.sheet.as_ref());
        let history = inner.events.clone();
        let new_events = inner.monitor.observe(&sheet, log.as_ref(), now, &history);
        if !new_events.is_empty() {
            inner.events.extend(new_events);
            timeline::prune(&mut inner.events, now);
            if let Err(why) = timeline::save(&inner.dir.join("timeline.json"), &inner.events) {
                inner.trouble = Some(why);
            }
        }

        let report = report::build(&sheet, &inner.rules, inner.baseline.as_ref(), &inner.events, now);

        // The same result, in a fixed shape, for other programs on this PC. If it cannot be
        // written, Livecanary carries on and puts the reason into its own record.
        let status = statusfile::build(&report, &sheet, &inner.rules, env!("CARGO_PKG_VERSION"), Local::now());
        let outcome = statusfile::write(&inner.dir, &status);
        if let Some(event) = inner.status_log.note(outcome, now) {
            inner.events.push(event);
            timeline::prune(&mut inner.events, now);
            if let Err(why) = timeline::save(&inner.dir.join("timeline.json"), &inner.events) {
                inner.trouble = Some(why);
            }
        }

        let before = inner.report.as_ref().map(|r| rank(r.state)).unwrap_or(0);
        let worse = rank(report.state) > before;
        // While a stream is live nothing may appear on screen, unless the user asked for alerts.
        let may_show = !report.live || (report.state == State::Alert && inner.settings.show_alerts_while_live);
        inner.sheet = Some(sheet);
        inner.report = Some(report.clone());
        (report, worse, may_show)
    };

    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(image) = tray_image(report.state) {
            let _ = tray.set_icon(Some(image));
        }
        let _ = tray.set_tooltip(Some(tray_tooltip(report.state)));
    }
    let _ = app.emit("report", &report);
    if worse && may_show {
        show_window(app);
    }
}

#[tauri::command]
fn get_report(shared: tauri::State<Shared>) -> Result<Report, String> {
    let inner = shared.0.lock().map_err(|_| "Livecanary's state is unavailable".to_string())?;
    if let Some(why) = &inner.trouble {
        return Err(why.clone());
    }
    inner.report.clone().ok_or_else(|| "still reading this PC".to_string())
}

#[tauri::command]
fn get_timeline(shared: tauri::State<Shared>) -> Result<Vec<Event>, String> {
    let inner = shared.0.lock().map_err(|_| "Livecanary's state is unavailable".to_string())?;
    Ok(inner.events.clone())
}

#[tauri::command]
fn save_baseline(shared: tauri::State<Shared>) -> Result<Report, String> {
    let mut inner = shared.0.lock().map_err(|_| "Livecanary's state is unavailable".to_string())?;
    let sheet = inner.sheet.clone().ok_or_else(|| "still reading this PC".to_string())?;
    write_json(&inner.dir.join("baseline.json"), &sheet)?;
    let report = report::build(&sheet, &inner.rules, Some(&sheet), &inner.events, Local::now());
    inner.baseline = Some(sheet);
    inner.report = Some(report.clone());
    Ok(report)
}

#[tauri::command]
fn get_settings(shared: tauri::State<Shared>) -> Result<Settings, String> {
    let inner = shared.0.lock().map_err(|_| "Livecanary's state is unavailable".to_string())?;
    Ok(inner.settings.clone())
}

#[tauri::command]
fn set_settings(app: AppHandle, shared: tauri::State<Shared>, settings: Settings) -> Result<Settings, String> {
    if !matches!(settings.language.as_str(), "en" | "ja") {
        return Err("language must be en or ja".to_string());
    }
    let launcher = app.autolaunch();
    let result = if settings.autostart { launcher.enable() } else { launcher.disable() };
    result.map_err(|e| format!("could not change start-up: {e}"))?;
    let mut inner = shared.0.lock().map_err(|_| "Livecanary's state is unavailable".to_string())?;
    write_json(&inner.dir.join("settings.json"), &settings)?;
    inner.settings = settings.clone();
    Ok(settings)
}

/// Opens one of a fixed list of settings screens. This opens a screen; it never changes a setting.
#[tauri::command]
fn open_target(name: String) -> Result<(), String> {
    match name.as_str() {
        #[cfg(windows)]
        "windows-power-options" => std::process::Command::new("control.exe")
            .arg("powercfg.cpl")
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not open Power Options: {e}")),
        // The Sound page of Windows Settings, by its documented address
        // (https://learn.microsoft.com/windows/apps/develop/launch/launch-settings).
        #[cfg(windows)]
        "windows-sound-settings" => std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", "ms-settings:sound"])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not open Sound settings: {e}")),
        _ => Err(format!("{name} cannot be opened on this system")),
    }
}

/// Opens a rule's source in the browser. Only addresses that appear in a bundled rule are allowed.
#[tauri::command]
fn open_source(shared: tauri::State<Shared>, url: String) -> Result<(), String> {
    let known = {
        let inner = shared.0.lock().map_err(|_| "Livecanary's state is unavailable".to_string())?;
        inner.rules.iter().any(|r| r.sources.iter().any(|s| s == &url))
    };
    if !known || !url.starts_with("https://") {
        return Err("that address is not a source of any rule".to_string());
    }
    #[cfg(windows)]
    let mut command = {
        let mut c = std::process::Command::new("rundll32.exe");
        c.args(["url.dll,FileProtocolHandler", &url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = std::process::Command::new("open");
        c.arg(&url);
        c
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut command = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&url);
        c
    };
    command.spawn().map(|_| ()).map_err(|e| format!("could not open the browser: {e}"))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_window(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            get_report,
            get_timeline,
            save_baseline,
            get_settings,
            set_settings,
            open_target,
            open_source
        ])
        .on_window_event(|window, event| {
            // Closing the window keeps Livecanary in the tray.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;

            // A damaged file of our own is reported in the window, never silently replaced.
            let mut trouble: Option<String> = None;
            let first_run = !dir.join("settings.json").exists();
            let settings: Settings = match read_json(&dir.join("settings.json")) {
                Ok(found) => found.unwrap_or_default(),
                Err(why) => {
                    trouble.get_or_insert(why);
                    Settings::default()
                }
            };
            let baseline: Option<FactSheet> = match read_json(&dir.join("baseline.json")) {
                Ok(found) => found,
                Err(why) => {
                    trouble.get_or_insert(why);
                    None
                }
            };
            let events = match timeline::load(&dir.join("timeline.json")) {
                Ok(events) => events,
                Err(why) => {
                    trouble.get_or_insert(why);
                    Vec::new()
                }
            };

            if first_run && settings.autostart {
                // Start with the PC by default; it can be turned off in Settings.
                if let Err(e) = app.autolaunch().enable() {
                    trouble.get_or_insert(format!("could not set Livecanary to start with this PC: {e}"));
                }
            }

            app.manage(Shared(Mutex::new(Inner {
                dir,
                rules: rules::bundled(),
                settings,
                sheet: None,
                report: None,
                baseline,
                events,
                monitor: Monitor::default(),
                ticks: 0,
                status_log: WriteLog::default(),
                trouble,
            })));

            let open = MenuItem::with_id(app, "open", "Open Livecanary", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::with_id(TRAY_ID)
                .icon(tray_image(State::Waiting)?)
                .tooltip(tray_tooltip(State::Waiting))
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_window(tray.app_handle());
                    }
                })
                .build(app)?;

            // The first look happens before the window can ask for it.
            let handle = app.handle().clone();
            tick(&handle);
            std::thread::spawn(move || loop {
                std::thread::sleep(TICK);
                tick(&handle);
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Livecanary could not start");
}
