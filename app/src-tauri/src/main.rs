#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ds_core::{
    default_store_path, AudioBackend, AudioDevice, AudioKind, AudioSettings, AvailableMonitor,
    DisplayBackend, MonitorModes, MonitorSummary, Profile, ProfileStore, Service,
};
use ds_platform_windows::{WindowsAudio, WindowsDisplay};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_updater::UpdaterExt;

mod toast;

const TRAY_ID: &str = "main";

fn service() -> Service<WindowsDisplay, WindowsAudio> {
    let mut svc = Service::new(WindowsDisplay, WindowsAudio);
    // Only wait ~2s inline; a late audio device is handled by the watcher.
    svc.audio_retries = 4;
    svc
}

fn store() -> ProfileStore {
    ProfileStore::new(default_store_path())
}

fn s<E: ToString>(e: E) -> String {
    e.to_string()
}

/// The app's own texts exist in Italian and English; Windows' display
/// language picks one. Technical errors from the backends stay English.
fn italian() -> bool {
    static IT: OnceLock<bool> = OnceLock::new();
    *IT.get_or_init(|| ds_platform_windows::ui_language() == "it")
}

fn t(en: &'static str, it: &'static str) -> &'static str {
    if italian() {
        it
    } else {
        en
    }
}

/// Same, for texts with values: build both variants, keep one.
fn tr(en: String, it: String) -> String {
    if italian() {
        it
    } else {
        en
    }
}

#[tauri::command]
fn get_lang() -> &'static str {
    if italian() {
        "it"
    } else {
        "en"
    }
}

/// Result of applying a profile, shown in the window. `warning` marks
/// partial success (e.g. an audio problem) or failure.
#[derive(Serialize, Clone)]
struct Outcome {
    message: String,
    warning: bool,
}

#[derive(Serialize)]
struct Status {
    monitors: Vec<MonitorSummary>,
    available: Vec<AvailableMonitor>,
    playback: Vec<AudioDevice>,
    recording: Vec<AudioDevice>,
    /// Supported modes of every monitor seen active so far (cached, because a
    /// monitor's modes can only be read while it is on).
    modes: Vec<MonitorModes>,
}

fn modes_cache_path() -> std::path::PathBuf {
    default_store_path().with_file_name("modes.json")
}

/// Merge the modes of the monitors that are active now into the cache.
fn update_modes_cache(fresh: Vec<MonitorModes>) -> Vec<MonitorModes> {
    let mut all: Vec<MonitorModes> = std::fs::read_to_string(modes_cache_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut changed = false;
    for f in fresh {
        match all.iter_mut().find(|m| m.id == f.id) {
            Some(slot) if *slot != f => {
                *slot = f;
                changed = true;
            }
            Some(_) => {}
            None => {
                all.push(f);
                changed = true;
            }
        }
    }
    if changed {
        if let Ok(text) = serde_json::to_string(&all) {
            let _ = std::fs::write(modes_cache_path(), text);
        }
    }
    all
}

#[tauri::command]
fn status() -> Result<Status, String> {
    let svc = service();
    Ok(Status {
        monitors: svc.display.monitors().map_err(s)?,
        modes: update_modes_cache(svc.display.monitor_modes().map_err(s)?),
        available: svc.display.available_monitors().map_err(s)?,
        playback: svc.audio.devices(AudioKind::Playback).map_err(s)?,
        recording: svc.audio.devices(AudioKind::Recording).map_err(s)?,
    })
}

#[tauri::command]
fn list_profiles() -> Result<Vec<Profile>, String> {
    store().load().map_err(s)
}

#[tauri::command]
fn save_profile(app: AppHandle, name: String, with_audio: bool) -> Result<(), String> {
    let p = service().capture(name.trim(), with_audio).map_err(s)?;
    store().upsert(p).map_err(s)?;
    refresh_tray(&app);
    Ok(())
}

/// Replace a profile's display part with the layout that is active right now
/// (exact resolution, refresh rate and arrangement). Audio, shortcut and name
/// are kept. Use after fixing things in the Windows display settings.
#[tauri::command]
fn recapture_profile(name: String) -> Result<(), String> {
    let st = store();
    let mut p = st.get(&name).map_err(s)?;
    p.display = Some(service().display.capture().map_err(s)?);
    p.selection = None;
    st.upsert(p).map_err(s)
}

#[tauri::command]
fn open_display_settings() -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg("ms-settings:display")
        .spawn()
        .map(|_| ())
        .map_err(s)
}

/// Create or update a profile from the editor. `old_name` is the name it had
/// before (for renames). Returns hotkey registration problems, if any.
#[tauri::command]
fn save_edited(
    app: AppHandle,
    old_name: Option<String>,
    mut profile: Profile,
) -> Result<Vec<String>, String> {
    profile.name = profile.name.trim().to_string();
    profile.hotkey = profile.hotkey.filter(|h| !h.trim().is_empty());
    let st = store();
    if let Some(old) = old_name.filter(|o| !o.eq_ignore_ascii_case(&profile.name)) {
        if st.get(&profile.name).is_ok() {
            return Err(tr(
                format!("a profile named '{}' already exists", profile.name),
                format!("esiste già un profilo chiamato '{}'", profile.name),
            ));
        }
        st.remove(&old).map_err(s)?;
    }
    st.upsert(profile).map_err(s)?;
    refresh_tray(&app);
    Ok(register_hotkeys(&app))
}

/// Replace (or clear, with `None`) the audio part of a profile.
#[tauri::command]
fn set_profile_audio(name: String, audio: Option<AudioSettings>) -> Result<(), String> {
    let st = store();
    let mut p = st.get(&name).map_err(s)?;
    p.audio = audio;
    st.upsert(p).map_err(s)
}

#[tauri::command]
fn delete_profile(app: AppHandle, name: String) -> Result<(), String> {
    store().remove(&name).map_err(s)?;
    refresh_tray(&app);
    register_hotkeys(&app);
    Ok(())
}

#[tauri::command]
fn rename_profile(app: AppHandle, old: String, new: String) -> Result<(), String> {
    store().rename(&old, new.trim()).map_err(s)?;
    refresh_tray(&app);
    register_hotkeys(&app);
    Ok(())
}

/// Applies a profile and returns a message for the user. Audio devices that
/// Windows does not list yet are not an error: a background watcher switches
/// to them as soon as they appear.
#[tauri::command]
fn apply_profile(app: AppHandle, name: String) -> Result<Outcome, String> {
    apply_named(&app, &name)
}

/// Passed by the Windows login entry so the app can tell it was not launched
/// by the user.
const AUTOSTART_ARG: &str = "--autostart";

#[derive(Serialize, Deserialize, Clone)]
struct Settings {
    /// Open the window when the exe is launched by the user.
    #[serde(default = "yes")]
    show_on_launch: bool,
    /// Show Windows notifications for applied profiles and audio events.
    #[serde(default = "yes")]
    notifications: bool,
    /// Check for a new version at startup and install it without asking.
    /// Off by default: installing code from the internet is opt-in.
    #[serde(default)]
    auto_update: bool,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_on_launch: true,
            notifications: true,
            auto_update: false,
        }
    }
}

fn settings_path() -> std::path::PathBuf {
    default_store_path().with_file_name("settings.json")
}

fn load_settings() -> Settings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

#[tauri::command]
fn get_settings() -> Settings {
    load_settings()
}

#[tauri::command]
fn set_settings(settings: Settings) -> Result<(), String> {
    let path = settings_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(s)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(&settings).map_err(s)?).map_err(s)
}

#[tauri::command]
fn get_autostart(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(s)
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let al = app.autolaunch();
    if enabled { al.enable() } else { al.disable() }.map_err(s)
}

/// What the window needs to know after looking for a new version.
#[derive(Serialize)]
struct UpdateInfo {
    current: String,
    /// `Some(version)` when a newer release exists.
    available: Option<String>,
    notes: Option<String>,
}

/// Updates need the signing public key and the release URL set in
/// `tauri.conf.json` (plugins.updater); until then the feature stays off
/// instead of failing at startup.
fn updater_configured(app: &AppHandle) -> bool {
    let cfg = app.config().plugins.0.get("updater");
    let pubkey = cfg
        .and_then(|c| c.get("pubkey"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let urls = cfg
        .and_then(|c| c.get("endpoints"))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|u| u.as_str()).collect::<Vec<_>>())
        .unwrap_or_default();
    !pubkey.trim().is_empty() && !urls.is_empty() && !urls.iter().any(|u| u.contains("OWNER/REPO"))
}

fn not_configured() -> String {
    t(
        "Updates are not set up in this build",
        "Gli aggiornamenti non sono configurati in questa versione",
    )
    .to_string()
}

async fn find_update(app: &AppHandle) -> Result<Option<tauri_plugin_updater::Update>, String> {
    if !updater_configured(app) {
        return Err(not_configured());
    }
    app.updater().map_err(s)?.check().await.map_err(s)
}

#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<UpdateInfo, String> {
    let update = find_update(&app).await?;
    Ok(UpdateInfo {
        current: app.package_info().version.to_string(),
        available: update.as_ref().map(|u| u.version.clone()),
        notes: update.and_then(|u| u.body),
    })
}

/// Download, verify (signature) and install the newest release, then restart.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    let Some(update) = find_update(&app).await? else {
        return Ok(());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(s)?;
    // On Windows the installer closes the app itself; elsewhere restart.
    app.restart()
}

/// Startup check when the user turned automatic updates on. Failures (offline,
/// rate limit...) are silent: nobody asked for this check right now.
async fn auto_update(app: AppHandle) {
    tokio_sleep(Duration::from_secs(20)).await;
    if !load_settings().auto_update {
        return;
    }
    let Ok(Some(update)) = find_update(&app).await else {
        return;
    };
    notify(
        t(
            "Updating Display Switcher",
            "Aggiornamento di Display Switcher",
        ),
        &tr(
            format!("Installing version {}…", update.version),
            format!("Installo la versione {}…", update.version),
        ),
        "",
    );
    if update.download_and_install(|_, _| {}, || {}).await.is_ok() {
        app.restart();
    }
}

async fn tokio_sleep(d: Duration) {
    // tauri's async runtime is tokio; avoid a direct dependency on it.
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    let profiles = store().load().unwrap_or_default();
    if profiles.is_empty() {
        menu.append(&MenuItem::with_id(
            app,
            "none",
            t("No profiles yet", "Nessun profilo"),
            false,
            None::<&str>,
        )?)?;
    }
    for p in &profiles {
        menu.append(&MenuItem::with_id(
            app,
            format!("p:{}", p.name),
            &p.name,
            true,
            None::<&str>,
        )?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        "open",
        t("Manage profiles…", "Gestisci profili…"),
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "quit",
        t("Quit", "Esci"),
        true,
        None::<&str>,
    )?)?;
    Ok(menu)
}

fn refresh_tray(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Apply from the tray or a hotkey. Runs off the UI thread (applying can wait
/// seconds for the audio endpoint) and reports the outcome in the tray tooltip
/// and as an `applied` event for the window.
fn apply_in_background(app: &AppHandle, name: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        let outcome = apply_named(&app, &name).unwrap_or_else(|e| {
            notify(
                &tr(
                    format!("Could not apply \"{name}\""),
                    format!("Impossibile applicare “{name}”"),
                ),
                &e,
                "",
            );
            Outcome {
                message: tr(
                    format!("Could not apply \"{name}\": {e}"),
                    format!("Impossibile applicare “{name}”: {e}"),
                ),
                warning: true,
            }
        });
        report(&app, outcome);
    });
}

/// Tray tooltip + `applied` event for the window.
fn report(app: &AppHandle, outcome: Outcome) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(format!("Display Switcher — {}", outcome.message)));
    }
    let _ = app.emit("applied", outcome);
}

/// Bumped on every apply so an older audio watcher stops when a newer
/// profile is applied.
static APPLY_GEN: AtomicU64 = AtomicU64::new(0);
const AUDIO_WAIT: Duration = Duration::from_secs(30 * 60);
const AUDIO_POLL: Duration = Duration::from_secs(1);

/// Toast, if the user has not turned notifications off.
fn notify(title: &str, line1: &str, line2: &str) {
    if load_settings().notifications {
        toast::show(title, line1, line2);
    }
}

/// "U34G2G4R3 3440×1440 @144Hz · PHL 273V7 1920×1080 @75Hz" for what is on now.
fn describe_monitors() -> String {
    service()
        .display
        .monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            if m.width > 0 {
                format!("{} {}×{} @{}Hz", m.name, m.width, m.height, m.refresh_hz)
            } else {
                m.name.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn apply_named(app: &AppHandle, name: &str) -> Result<Outcome, String> {
    let gen = APPLY_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let profile = store().get(name).map_err(s)?;
    let r = service().apply(&profile).map_err(s)?;
    // Keep the saved audio ids/names current (best effort).
    let _ = service().refresh_audio_refs(&store(), name);
    let mut msg = tr(format!("Applied \"{name}\""), format!("Applicato “{name}”"));
    let mut warning = false;
    if !r.audio_errors.is_empty() {
        warning = true;
        let e = r.audio_errors.join("; ");
        msg += &tr(format!(", but: {e}"), format!(", ma: {e}"));
    }
    let monitors = if profile.selection.is_some() || profile.display.is_some() {
        describe_monitors()
    } else {
        String::new()
    };
    let audio_line = match (
        &profile.audio,
        r.pending.is_empty(),
        r.audio_errors.is_empty(),
    ) {
        (None, ..) => String::new(),
        (Some(_), _, false) => {
            let e = r.audio_errors.join("; ");
            tr(
                format!("Audio problem: {e}"),
                format!("Problema audio: {e}"),
            )
        }
        (Some(_), false, true) => {
            let names = r
                .pending
                .iter()
                .map(|p| p.device.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            tr(
                format!("Waiting for audio: {names}"),
                format!("In attesa dell'audio: {names}"),
            )
        }
        (Some(a), true, true) => a
            .playback
            .as_ref()
            .map(|d| format!("Audio: {}", d.name))
            .unwrap_or_default(),
    };
    notify(
        &tr(
            format!("Profile \"{name}\" applied"),
            format!("Profilo “{name}” applicato"),
        ),
        &monitors,
        &audio_line,
    );
    if !r.pending.is_empty() {
        let names: Vec<_> = r.pending.iter().map(|p| p.device.name.clone()).collect();
        let list = names.join(", ");
        msg += &tr(
            format!(". Waiting for audio device {list} — it will be selected as soon as Windows lists it"),
            format!(". In attesa del dispositivo audio {list} — sarà selezionato appena Windows lo vede"),
        );
        let app = app.clone();
        let name = name.to_string();
        std::thread::spawn(move || {
            let left = service().wait_for_audio(
                r.pending,
                AUDIO_WAIT,
                AUDIO_POLL,
                &|| APPLY_GEN.load(Ordering::SeqCst) != gen,
                &mut |p| {
                    report(
                        &app,
                        Outcome {
                            message: tr(
                                format!("Audio switched to \"{}\" ({name})", p.device.name),
                                format!("Audio passato a “{}” ({name})", p.device.name),
                            ),
                            warning: false,
                        },
                    );
                    notify(
                        t("Audio switched", "Audio cambiato"),
                        &p.device.name,
                        &tr(format!("Profile \"{name}\""), format!("Profilo “{name}”")),
                    );
                },
            );
            let _ = service().refresh_audio_refs(&store(), &name);
            // Not reported when superseded by a newer apply.
            if !left.is_empty() && APPLY_GEN.load(Ordering::SeqCst) == gen {
                let names: Vec<_> = left.iter().map(|p| p.device.name.clone()).collect();
                let list = names.join(", ");
                notify(
                    t("Audio device not found", "Dispositivo audio non trovato"),
                    &list,
                    &tr(
                        format!("Gave up waiting (profile \"{name}\")"),
                        format!("Attesa interrotta (profilo “{name}”)"),
                    ),
                );
                report(
                    &app,
                    Outcome {
                        message: tr(
                            format!("Gave up waiting for audio device {list} ({name})"),
                            format!("Attesa interrotta per il dispositivo audio {list} ({name})"),
                        ),
                        warning: true,
                    },
                );
            }
        });
    }
    Ok(Outcome {
        message: msg,
        warning,
    })
}

/// (Re)register every profile's global shortcut. Returns one message per
/// shortcut that could not be registered (invalid, or taken by another app).
fn register_hotkeys(app: &AppHandle) -> Vec<String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut errors = Vec::new();
    for p in store().load().unwrap_or_default() {
        let Some(hk) = p.hotkey.clone().filter(|h| !h.trim().is_empty()) else {
            continue;
        };
        let name = p.name.clone();
        let res = gs.on_shortcut(hk.as_str(), move |app, _sc, event| {
            // The handler fires on press and on release: act on press only.
            if event.state() == ShortcutState::Pressed {
                apply_in_background(app, name.clone());
            }
        });
        if let Err(e) = res {
            errors.push(tr(
                format!("{}: shortcut \"{hk}\" unavailable ({e})", p.name),
                format!("{}: scorciatoia \"{hk}\" non disponibile ({e})", p.name),
            ));
        }
    }
    errors
}

#[tauri::command]
fn refresh_hotkeys(app: AppHandle) -> Vec<String> {
    register_hotkeys(&app)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_window(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            status,
            get_lang,
            list_profiles,
            save_profile,
            save_edited,
            recapture_profile,
            open_display_settings,
            refresh_hotkeys,
            set_profile_audio,
            delete_profile,
            rename_profile,
            apply_profile,
            get_autostart,
            set_autostart,
            get_settings,
            set_settings,
            check_update,
            app_version,
            install_update
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let menu = build_menu(&handle)?;
            TrayIconBuilder::with_id(TRAY_ID)
                .icon(app.default_window_icon().expect("window icon").clone())
                .tooltip("Display Switcher")
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_window(app),
                    "quit" => app.exit(0),
                    id => {
                        if let Some(name) = id.strip_prefix("p:") {
                            apply_in_background(app, name.to_string());
                        }
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } = event
                    {
                        show_window(tray.app_handle());
                    }
                })
                .build(app)?;
            toast::register();
            if std::env::args().any(|a| a == "--test-toast") {
                toast::show(
                    "Display Switcher",
                    "Notification test: U34G2G4R3 3440×1440 @144Hz",
                    "Audio: example",
                );
            }
            tauri::async_runtime::spawn(auto_update(handle.clone()));
            for e in register_hotkeys(&handle) {
                eprintln!("{e}");
            }
            // Re-write the autostart entry so it carries AUTOSTART_ARG even
            // if it was created by an older version without it.
            if handle.autolaunch().is_enabled().unwrap_or(false) {
                let _ = handle.autolaunch().enable();
            }
            // Started by Windows at login: stay in the tray. Started by the
            // user: open the window (unless turned off), and always on the
            // very first run without profiles.
            let autostarted = std::env::args().any(|a| a == AUTOSTART_ARG);
            let first_run = store().load().map(|p| p.is_empty()).unwrap_or(true);
            if !autostarted && (load_settings().show_on_launch || first_run) {
                show_window(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the app alive in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Display Switcher");
}
