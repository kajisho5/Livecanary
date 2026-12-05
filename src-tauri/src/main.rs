// The app around the core: a tray icon, one small window, and a loop that keeps looking.
// Everything that reads the PC or OBS lives in `livecanary-core`. This file only shows it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chrono::Local;
use livecanary_core::crash::{self, CrashList, Stage};
use livecanary_core::facts::FactSheet;
use livecanary_core::load::{Load, LoadView};
use livecanary_core::monitor::Monitor;
use livecanary_core::osprobe::load::{LoadReader, MEMORY_APPROXIMATE};
use livecanary_core::probe::{self, Depth};
use livecanary_core::release::{self, Looked, Os, Outcome};
use livecanary_core::report::{self, Report, State};
use livecanary_core::rules::{self, Rule};
use livecanary_core::selfcheck::{self, Notice, SelfCheck};
use livecanary_core::statusfile::{self, WriteLog};
use livecanary_core::store::{self, FileState};
use livecanary_core::timeline::{self, Event};
use livecanary_core::update::{self, Consent, HeldBack, Look, LookInputs, OnAir, Why};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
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

/// The shapes of Livecanary's own files. Raise a number whenever a field is removed, renamed
/// or changes meaning, and add the step that reads the older shape in the same change.
const SETTINGS_FORMAT: u32 = 1;
const BASELINE_FORMAT: u32 = 1;
const TIMELINE_FORMAT: u32 = 1;
const SEEN_FORMAT: u32 = 1;
const UPDATES_FORMAT: u32 = 1;

/// Making the window can fail for a while: on Windows, when an earlier Livecanary was ended
/// by force, its window processes (WebView2) stay for some tens of seconds and hold the
/// window's folder, and a new window cannot be made until they are gone ("The requested
/// resource is in use"; about 36 seconds on GitHub's Windows machine). Livecanary starts
/// anyway, keeps looking at the PC, and tries the window again this often, this many times.
const WINDOW_RETRY: Duration = Duration::from_secs(2);
const WINDOW_TRIES: u32 = 60;

/// The built-in font files the window is expected to load (3 weights, Latin and Japanese).
const FONTS: u32 = 6;

/// What the user has already been shown, so that it is not shown again.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct Seen {
    /// The time of the newest crash record the user has looked at.
    #[serde(default)]
    crash: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Settings {
    language: String,
    /// False until a language has been chosen, so the window can pick the system's on first run.
    #[serde(default)]
    language_chosen: bool,
    show_alerts_while_live: bool,
    /// Keep the window down and ask nothing while OBS is open, live or not: a stream from a
    /// plugin does not show in OBS's log. On unless the user turns it off.
    #[serde(default = "on")]
    quiet_while_obs_open: bool,
    autostart: bool,
    /// Whether Livecanary may ask GitHub once a day for a new version. Nothing is asked until
    /// the user allows it.
    #[serde(default)]
    updates: Consent,
}

fn on() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "en".into(),
            language_chosen: false,
            show_alerts_while_live: false,
            quiet_while_obs_open: true,
            autostart: true,
            updates: Consent::NotAsked,
        }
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
    /// What Livecanary found about its own parts and files. Shown in the self-check; a part
    /// that failed does not stop the rest.
    health: selfcheck::Inputs,
    seen: Seen,
    /// What the PC sends and how busy it is, for the graphs. Read on every look, also while a
    /// stream is live (nothing is shown then), and kept in memory only.
    load_reader: LoadReader,
    load: Load,
    /// Whether a stream is live or being recorded, from the newest look.
    on_air: OnAir,
    /// Whether the window was kept down while OBS was open and has not been seen since.
    held_back: HeldBack,
    /// The last question to GitHub about a new version (`updates.json`).
    looked: Option<Looked>,
    /// True while a question to GitHub is on its way.
    looking: bool,
}

struct Shared(Mutex<Inner>);

/// The state, also after a part stopped while holding it. One failed look must not make every
/// later look, and the window, fail too.
fn lock(shared: &Shared) -> MutexGuard<'_, Inner> {
    shared.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Saves the timeline and notes in the self-check whether that worked.
fn save_timeline(inner: &mut Inner) {
    crash::set_stage(Stage::Saving);
    match store::save(&inner.dir.join("timeline.json"), TIMELINE_FORMAT, &inner.events) {
        Ok(()) => {
            inner.health.timeline_not_saved = None;
            inner.health.timeline = FileState::Ok;
        }
        Err(why) => inner.health.timeline_not_saved = Some(why),
    }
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

/// Until the first look is done.
const READING_TOOLTIP: &str = "Livecanary: reading this PC";

fn tray_tooltip(state: State) -> &'static str {
    match state {
        State::Clear => "Livecanary: clear so far",
        State::Check => "Livecanary: something to check",
        State::Alert => "Livecanary: a problem right now",
        State::Waiting => "Livecanary: waiting for OBS",
    }
}

/// Makes the window (hidden) from its settings in `tauri.conf.json`.
fn make_window(app: &AppHandle) -> Result<(), String> {
    let config = app.config().app.windows.iter().find(|w| w.label == "main").ok_or_else(|| "the window has no settings".to_string())?;
    let made = tauri::WebviewWindowBuilder::from_config(app, config).and_then(|builder| builder.build());
    made.map(|_| ()).map_err(|e| e.to_string())
}

/// Makes the window, and if that fails keeps trying for a while, away from the rest of the
/// start-up: the tray and the looking do not wait for the window. What happened is kept for
/// the self-check; a failure is never hidden.
fn make_window_when_possible(app: AppHandle) {
    std::thread::spawn(move || {
        for attempt in 1..=WINDOW_TRIES {
            let outcome = make_window(&app);
            let made = outcome.is_ok();
            {
                let shared = app.state::<Shared>();
                let mut inner = lock(&shared);
                inner.health.window_not_made = outcome.err().map(|why| (attempt, why));
            }
            if made {
                return;
            }
            // A window that was only half made must not stay behind.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.destroy();
            }
            std::thread::sleep(WINDOW_RETRY);
        }
    });
}

/// The user opened the window: what was kept down while OBS was open has been seen.
fn open_by_hand(app: &AppHandle) {
    lock(&app.state::<Shared>()).held_back.seen();
    show_window(app);
}

/// Brings the window up. False when there is no window to bring up (it could not be made).
fn show_window(app: &AppHandle) -> bool {
    let Some(window) = app.get_webview_window("main") else {
        return false;
    };
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
    true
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
    let now = Local::now();
    let (depth, previous) = {
        let mut inner = lock(&shared);
        // Not known counts as live: devices are then listed at the slower rate.
        let live = inner.on_air != OnAir::No;
        let every = if live { DEVICES_EVERY_TICKS_LIVE } else { DEVICES_EVERY_TICKS };
        let depth = if inner.ticks.is_multiple_of(FULL_EVERY_TICKS) {
            Depth::Full
        } else if inner.ticks.is_multiple_of(every) {
            Depth::Devices
        } else {
            Depth::Log
        };
        inner.ticks += 1;
        (depth, inner.sheet.clone())
    };

    // Reading can take tens of seconds (a full look starts other programs). The state is not
    // held meanwhile, so the window and the tray keep answering. Only this loop looks, so the
    // previous look cannot change under it.
    crash::set_stage(Stage::Reading);
    let (sheet, log) = probe::take_with(now, depth, previous.as_ref());
    // A window that is on screen shows each look as it comes: nothing is held back from it.
    // Asked before the state is held, as the window answers on another thread.
    let on_screen = app.get_webview_window("main").and_then(|w| w.is_visible().ok()).unwrap_or(false);

    let (report, show) = {
        let mut inner = lock(&shared);
        let reading = inner.load_reader.read();
        inner.load.add(reading);
        crash::set_stage(Stage::Judging);
        let history = inner.events.clone();
        let new_events = inner.monitor.observe(&sheet, log.as_ref(), now, &history);
        if !new_events.is_empty() {
            inner.events.extend(new_events);
            timeline::prune(&mut inner.events, now);
            save_timeline(&mut inner);
        }

        crash::set_stage(Stage::Judging);
        let mut report = report::build(&sheet, &inner.rules, inner.baseline.as_ref(), &inner.events, now);
        selfcheck::note_baseline(&mut report, &inner.health.baseline);

        // The same result, in a fixed shape, for other programs on this PC. If it cannot be
        // written, Livecanary carries on and puts the reason into its own record.
        let status = statusfile::build(&report, &sheet, &inner.rules, env!("CARGO_PKG_VERSION"), Local::now());
        crash::set_stage(Stage::Saving);
        let outcome = statusfile::write(&inner.dir, &status);
        if let Some(event) = inner.status_log.note(outcome, now) {
            inner.events.push(event);
            timeline::prune(&mut inner.events, now);
            save_timeline(&mut inner);
        }
        crash::set_stage(Stage::Other);

        // The first look of a start only sets the tray: the window does not come up by itself
        // each time the PC starts. Later looks bring it up when the state gets worse.
        let worse = inner.report.as_ref().is_some_and(|r| rank(report.state) > rank(r.state));
        let settings = &inner.settings;
        let may_show = update::may_pop_up(&sheet, report.state == State::Alert, settings.show_alerts_while_live, settings.quiet_while_obs_open);
        // Kept down while OBS is open, it comes up once when OBS is closed.
        let show = inner.held_back.after_look(&sheet, worse, may_show);
        if on_screen {
            inner.held_back.seen();
        }
        inner.on_air = update::on_air(&sheet);
        inner.sheet = Some(sheet);
        inner.report = Some(report.clone());
        inner.health.look_failures = 0;
        (report, show)
    };
    if update::may_look(&look_inputs(&lock(&shared))) == Look::Go {
        start_looking(app);
    }

    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(image) = tray_image(report.state) {
            let _ = tray.set_icon(Some(image));
        }
        let _ = tray.set_tooltip(Some(tray_tooltip(report.state)));
    }
    let _ = app.emit("report", &report);
    if show && !show_window(app) {
        lock(&shared).held_back.not_shown();
    }
}

fn settings_from_copy(health: &selfcheck::Inputs) -> bool {
    matches!(health.settings, FileState::UsedCopy { .. } | FileState::Newer { used_copy: true, .. })
}

fn look_inputs(inner: &Inner) -> LookInputs {
    LookInputs {
        consent: inner.settings.updates,
        on_air: inner.on_air,
        settings_from_copy: settings_from_copy(&inner.health),
        obs_open: inner.sheet.as_ref().and_then(|s| s.get_bool("obs.running")),
        quiet_while_obs_open: inner.settings.quiet_while_obs_open,
        last_looked: inner.looked.as_ref().and_then(Looked::at_time),
        now: Local::now(),
    }
}

/// Asks GitHub once for the latest version, away from the looking loop, keeps the answer in
/// `updates.json`, and tells the window. Downloads nothing.
fn start_looking(app: &AppHandle) {
    {
        let shared = app.state::<Shared>();
        let mut inner = lock(&shared);
        if inner.looking {
            return;
        }
        inner.looking = true;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let found = std::panic::catch_unwind(|| release::ask(Os::this())).unwrap_or_else(|_| release::Found::Failed { why: "the question stopped unexpectedly".into() });
        let shared = app.state::<Shared>();
        {
            let mut inner = lock(&shared);
            let looked = Looked { at: Local::now().to_rfc3339(), found };
            // If it cannot be saved, it is kept in memory and Livecanary asks again after the
            // next start; the self-check reports the folder.
            let _ = store::save(&inner.dir.join("updates.json"), UPDATES_FORMAT, &looked);
            inner.looked = Some(looked);
            inner.looking = false;
        }
        let _ = app.emit("update", ());
    });
}

/// One look, kept apart from the rest: if it stops part-way, a record is written (by the hook
/// set at start-up), the failure is counted, and the next look is tried as usual. After three
/// failures in a row, other programs are told that the result is not known.
fn guarded_tick(app: &AppHandle) {
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tick(app)));
    if outcome.is_ok() {
        return;
    }
    crash::set_stage(Stage::Other);
    let shared = app.state::<Shared>();
    let nothing_yet = {
        let mut inner = lock(&shared);
        inner.health.look_failures = inner.health.look_failures.saturating_add(1);
        if inner.health.look_failures >= selfcheck::LOOK_FAILURES_TO_TELL {
            let now = Local::now();
            let checked_at = inner.report.as_ref().map(|r| r.generated_at.clone()).unwrap_or_else(|| now.to_rfc3339());
            let _ = statusfile::write(&inner.dir, &statusfile::unknown(env!("CARGO_PKG_VERSION"), &checked_at, now));
        }
        inner.report.is_none()
    };
    // With no look done yet, the window would say "Reading…" for ever: it is told instead.
    if nothing_yet {
        let _ = app.emit("look-failed", ());
    }
}

/// None while the first look is running; the report then arrives as the "report" event. An
/// error when no look has worked yet: Livecanary keeps trying, and the window says so.
#[tauri::command]
fn get_report(shared: tauri::State<Shared>) -> Result<Option<Report>, String> {
    let inner = lock(&shared);
    match (&inner.report, inner.health.look_failures) {
        (None, failures) if failures > 0 => Err(format!("looking at this PC stopped unexpectedly {failures} time(s); Livecanary keeps trying every few seconds")),
        (report, _) => Ok(report.clone()),
    }
}

/// The last 30 minutes of what the PC sent and how busy it was.
#[tauri::command]
fn get_load(shared: tauri::State<Shared>) -> LoadView {
    lock(&shared).load.view()
}

#[tauri::command]
fn get_timeline(shared: tauri::State<Shared>) -> Vec<Event> {
    lock(&shared).events.clone()
}

#[tauri::command]
fn save_baseline(shared: tauri::State<Shared>) -> Result<Report, String> {
    let mut inner = lock(&shared);
    let sheet = inner.sheet.clone().ok_or_else(|| "still reading this PC".to_string())?;
    store::save(&inner.dir.join("baseline.json"), BASELINE_FORMAT, &sheet)?;
    inner.health.baseline = FileState::Ok;
    let report = report::build(&sheet, &inner.rules, Some(&sheet), &inner.events, Local::now());
    inner.baseline = Some(sheet);
    inner.report = Some(report.clone());
    Ok(report)
}

#[tauri::command]
fn get_settings(shared: tauri::State<Shared>) -> Settings {
    lock(&shared).settings.clone()
}

/// What the window shows about Livecanary itself.
#[derive(Serialize)]
struct SelfReport {
    check: SelfCheck,
    /// Shown first on the checklist. Empty while a stream is live or being recorded.
    notices: Vec<Notice>,
    crash_records: usize,
}

#[tauri::command]
fn get_self(shared: tauri::State<Shared>) -> SelfReport {
    let inner = lock(&shared);
    let crashes = crash::list(&inner.dir);
    // Not known counts as on air: Livecanary's own notices wait.
    let on_air = inner.on_air != OnAir::No;
    SelfReport {
        check: selfcheck::build(&inner.health, Local::now()),
        notices: selfcheck::notices(&inner.health, crash::unseen(&crashes, inner.seen.crash.as_deref()), on_air),
        crash_records: crashes.records.len(),
    }
}

/// The window says how many of the built-in fonts it could load.
#[tauri::command]
fn report_fonts(shared: tauri::State<Shared>, loaded: u32) {
    lock(&shared).health.fonts = Some((loaded.min(FONTS), FONTS));
}

#[tauri::command]
fn get_crashes(shared: tauri::State<Shared>) -> CrashList {
    crash::list(&lock(&shared).dir)
}

/// The user has opened the crash records: the newest one is not announced again.
#[tauri::command]
fn mark_crashes_seen(shared: tauri::State<Shared>) -> Result<(), String> {
    let mut inner = lock(&shared);
    let Some(newest) = crash::list(&inner.dir).records.first().map(|r| r.at.clone()) else { return Ok(()) };
    if inner.seen.crash.as_deref() == Some(newest.as_str()) {
        return Ok(());
    }
    inner.seen.crash = Some(newest);
    store::save(&inner.dir.join("seen.json"), SEEN_FORMAT, &inner.seen)
}

/// Puts the crash records and the self-check into one text file in Livecanary's own `exports`
/// folder and opens that folder. Nothing is sent: what happens to the file is up to the user.
/// Returns the name of the file.
#[tauri::command]
fn export_records(shared: tauri::State<Shared>) -> Result<String, String> {
    let (path, folder) = {
        let inner = lock(&shared);
        let now = Local::now();
        let text = crash::export_text(&crash::list(&inner.dir), &selfcheck::build(&inner.health, now), env!("CARGO_PKG_VERSION"), now);
        (crash::export(&inner.dir, &text, now)?, inner.dir.join(crash::EXPORT_FOLDER))
    };
    #[cfg(windows)]
    let mut command = std::process::Command::new("explorer.exe");
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // The file is written either way. If the folder cannot be opened, the window still says
    // where the file is.
    let _ = command.arg(&folder).spawn();
    Ok(name)
}

/// What the window shows about new versions.
#[derive(Serialize)]
struct UpdateView {
    consent: Consent,
    current: String,
    os: Os,
    looking: bool,
    /// When GitHub was last asked.
    last_at: Option<String>,
    outcome: Outcome,
    /// True while a stream is live or being recorded, or while that is not known: the checklist
    /// then shows nothing about updates.
    quiet: bool,
    /// Why "Look now" cannot ask now, if it cannot.
    wait: Option<Why>,
}

fn update_view(inner: &Inner) -> UpdateView {
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("the program's own version");
    UpdateView {
        consent: inner.settings.updates,
        current: current.to_string(),
        os: Os::this(),
        looking: inner.looking,
        last_at: inner.looked.as_ref().map(|l| l.at.clone()),
        outcome: release::outcome(inner.looked.as_ref(), &current),
        quiet: inner.on_air != OnAir::No,
        wait: match update::may_look_now(&look_inputs(inner)) {
            Look::Go => None,
            Look::Wait(why) => Some(why),
        },
    }
}

#[tauri::command]
fn get_update(shared: tauri::State<Shared>) -> UpdateView {
    update_view(&lock(&shared))
}

/// The user pressed "Look now". Asks only when it is allowed now; the answer arrives as the
/// "update" event.
#[tauri::command]
fn look_now(app: AppHandle, shared: tauri::State<Shared>) -> Result<UpdateView, String> {
    if let Look::Wait(why) = update::may_look_now(&look_inputs(&lock(&shared))) {
        return Err(format!("cannot ask now: {why:?}"));
    }
    start_looking(&app);
    Ok(update_view(&lock(&shared)))
}

/// Opens the release page of the newer version. Only the page GitHub named in its last answer,
/// and only on Livecanary's own GitHub.
#[tauri::command]
fn open_release(shared: tauri::State<Shared>, url: String) -> Result<(), String> {
    let view = update_view(&lock(&shared));
    let named = matches!(&view.outcome, Outcome::Newer { release, .. } if release.page == url);
    if !named || !url.starts_with(release::PAGE_PREFIX) {
        return Err("that address is not the page of a newer version".to_string());
    }
    open_in_browser(&url)
}

#[tauri::command]
fn set_settings(app: AppHandle, shared: tauri::State<Shared>, settings: Settings) -> Result<Settings, String> {
    if !matches!(settings.language.as_str(), "en" | "ja") {
        return Err("language must be en or ja".to_string());
    }
    let launcher = app.autolaunch();
    let result = if settings.autostart { launcher.enable() } else { launcher.disable() };
    result.map_err(|e| format!("could not change start-up: {e}"))?;
    let mut inner = lock(&shared);
    store::save(&inner.dir.join("settings.json"), SETTINGS_FORMAT, &settings)?;
    inner.health.settings = FileState::Ok;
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
        // The Sound control panel, where the exclusive mode and Communications settings are
        // (https://learn.microsoft.com/windows/win32/coreaudio/exclusive-mode-streams names Mmsys.cpl).
        #[cfg(windows)]
        "windows-sound-control-panel" => std::process::Command::new("control.exe")
            .arg("mmsys.cpl")
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not open the Sound control panel: {e}")),
        // The Windows Update page of Windows Settings, by its documented address
        // (https://learn.microsoft.com/windows/apps/develop/launch/launch-settings).
        #[cfg(windows)]
        "windows-update-settings" => std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", "ms-settings:windowsupdate"])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not open Windows Update settings: {e}")),
        _ => Err(format!("{name} cannot be opened on this system")),
    }
}

/// Opens a rule's source in the browser. Only addresses that appear in a bundled rule are allowed.
#[tauri::command]
fn open_source(shared: tauri::State<Shared>, url: String) -> Result<(), String> {
    let known = lock(&shared).rules.iter().any(|r| r.sources.iter().any(|s| s == &url));
    if !known || !url.starts_with("https://") {
        return Err("that address is not a source of any rule".to_string());
    }
    open_in_browser(&url)
}

/// Opens an https address in the user's browser.
fn open_in_browser(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    let mut command = {
        let mut c = std::process::Command::new("rundll32.exe");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut command = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    command.spawn().map(|_| ()).map_err(|e| format!("could not open the browser: {e}"))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| open_by_hand(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            get_report,
            get_load,
            get_timeline,
            save_baseline,
            get_settings,
            set_settings,
            open_target,
            open_source,
            get_self,
            report_fonts,
            get_crashes,
            mark_crashes_seen,
            export_records,
            get_update,
            look_now,
            open_release
        ])
        .on_window_event(|window, event| {
            // Closing the window keeps Livecanary in the tray.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            crash::set_stage(Stage::Starting);
            let dir = app.path().app_data_dir()?;
            // A folder that cannot be made or written does not stop Livecanary: it looks at
            // the PC as usual, saves nothing, and says so in the self-check.
            let folder = std::fs::create_dir_all(&dir).map_err(|e| format!("could not make the folder: {e}")).and_then(|()| store::can_write(&dir));

            // From here on, a part that stops unexpectedly leaves a record on this PC.
            let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok();
            crash::record_panics(dir.clone(), env!("CARGO_PKG_VERSION"), home);
            crash::prune(&dir, Local::now());

            // A file of our own that cannot be read is set aside and reported, never silently
            // replaced. The last good copy is used if there is one.
            let first_run = !dir.join("settings.json").exists() && !store::copy_path(&dir.join("settings.json")).exists();
            let settings = store::load::<Settings>(&dir.join("settings.json"), SETTINGS_FORMAT);
            let baseline = store::load::<FactSheet>(&dir.join("baseline.json"), BASELINE_FORMAT);
            let events = store::load::<Vec<Event>>(&dir.join("timeline.json"), TIMELINE_FORMAT);
            let seen = store::load::<Seen>(&dir.join("seen.json"), SEEN_FORMAT);
            // The last question about a new version. If it cannot be read, Livecanary only asks
            // again sooner; it is not shown in the self-check.
            let looked = store::load::<Looked>(&dir.join("updates.json"), UPDATES_FORMAT).value;
            // The rules are inside the program and are checked when it is built. If they still
            // cannot be read, Livecanary starts without them and says that nothing is judged.
            let rules = std::panic::catch_unwind(rules::bundled).unwrap_or_default();

            let health = selfcheck::Inputs {
                fonts: None,
                rules_loaded: rules.len(),
                settings: settings.state,
                baseline: baseline.state,
                timeline: events.state,
                timeline_not_saved: None,
                folder,
                look_failures: 0,
                window_not_made: None,
            };
            let settings = settings.value.unwrap_or_default();

            if first_run && settings.autostart {
                // Start with the PC by default; it can be turned off in Settings. If that
                // cannot be set, Livecanary still runs; Settings shows the reason when the
                // user changes the choice there.
                let _ = app.autolaunch().enable();
            }

            app.manage(Shared(Mutex::new(Inner {
                dir,
                rules,
                settings,
                sheet: None,
                report: None,
                baseline: baseline.value,
                events: events.value.unwrap_or_default(),
                monitor: Monitor::default(),
                ticks: 0,
                status_log: WriteLog::default(),
                health,
                seen: seen.value.unwrap_or_default(),
                load_reader: LoadReader::new(),
                load: Load::new(MEMORY_APPROXIMATE),
                on_air: OnAir::Unknown,
                held_back: HeldBack::default(),
                looked,
                looking: false,
            })));

            let open = MenuItem::with_id(app, "open", "Open Livecanary", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::with_id(TRAY_ID)
                .icon(tray_image(State::Waiting)?)
                .tooltip(READING_TOOLTIP)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => open_by_hand(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        open_by_hand(tray.app_handle());
                    }
                })
                .build(app)?;

            make_window_when_possible(app.handle().clone());

            // The first look starts at once, away from the start-up: it can take tens of
            // seconds, and the tray and the window must answer meanwhile. Until it is done the
            // window says it is reading, and other programs find no result file.
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                guarded_tick(&handle);
                std::thread::sleep(TICK);
            });
            crash::set_stage(Stage::Other);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Livecanary could not start");
}
