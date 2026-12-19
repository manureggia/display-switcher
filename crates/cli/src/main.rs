use clap::{Parser, Subcommand};
use ds_core::{default_store_path, AudioKind, ProfileStore, Result, Service};

#[cfg(windows)]
use ds_core::{AudioBackend, DisplayBackend};
#[cfg(windows)]
use ds_platform_windows::{WindowsAudio, WindowsDisplay};

#[derive(Parser)]
#[command(
    name = "ds",
    version,
    about = "Switch display (and optionally audio) profiles"
)]
struct Cli {
    /// Use a different profiles file
    #[arg(long, global = true)]
    store: Option<std::path::PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show current monitors and audio devices
    Status,
    /// List saved profiles
    List,
    /// Save the current setup as a profile
    Save {
        name: String,
        /// Also store the current default audio devices
        #[arg(long)]
        audio: bool,
    },
    /// Apply a saved profile
    Apply {
        name: String,
        /// Keep waiting up to this many seconds for audio devices that Windows
        /// does not list yet (e.g. a TV that was just switched on)
        #[arg(long, default_value_t = 0)]
        wait: u64,
    },
    /// Delete a profile
    Delete { name: String },
    /// List every connected monitor (active or not)
    Monitors,
    /// Show the resolutions and refresh rates of the active monitors
    Modes,
    /// Create a profile from chosen monitors, without capturing the current
    /// layout. The first --monitor is the primary one.
    Create {
        name: String,
        /// Part of the monitor name (case-insensitive); repeatable.
        /// Optional suffixes: `=WIDTHxHEIGHT@HZ` and `+X,Y` (position relative
        /// to the primary monitor, e.g. "PHL=1920x1080@75+-1920,136")
        #[arg(long = "monitor", required = true)]
        monitors: Vec<String>,
    },
    /// Rename a profile
    Rename { old: String, new: String },
}

#[cfg(windows)]
fn run(cli: Cli) -> Result<()> {
    let store = ProfileStore::new(cli.store.unwrap_or_else(default_store_path));
    let svc = Service::new(WindowsDisplay, WindowsAudio);
    match cli.cmd {
        Cmd::Status => {
            println!("Monitors:");
            for m in svc.display.monitors()? {
                println!(
                    "  {}{}  {}x{} @{}Hz  at ({},{})",
                    m.name,
                    if m.primary { " [primary]" } else { "" },
                    m.width,
                    m.height,
                    m.refresh_hz,
                    m.x,
                    m.y
                );
            }
            for (kind, label) in [
                (AudioKind::Playback, "Playback"),
                (AudioKind::Recording, "Recording"),
            ] {
                println!("{label} devices:");
                for d in svc.audio.devices(kind)? {
                    println!(
                        "  {}{}  {}",
                        d.name,
                        if d.is_default { " [default]" } else { "" },
                        d.id
                    );
                }
            }
        }
        Cmd::List => {
            let all = store.load()?;
            if all.is_empty() {
                println!("No profiles saved ({}).", store.path().display());
            }
            for p in all {
                let mons = p.monitor_names();
                let audio = match &p.audio {
                    Some(a) => a
                        .playback
                        .as_ref()
                        .map(|d| d.name.clone())
                        .unwrap_or_else(|| "-".into()),
                    None => "(not managed)".into(),
                };
                println!(
                    "{}: monitors [{}], audio: {}",
                    p.name,
                    mons.join(", "),
                    audio
                );
            }
        }
        Cmd::Save { name, audio } => {
            store.upsert(svc.capture(&name, audio)?)?;
            println!(
                "Saved profile '{name}'{}.",
                if audio { " with audio" } else { "" }
            );
        }
        Cmd::Apply { name, wait } => {
            let report = svc.apply(&store.get(&name)?)?;
            println!("Applied '{name}'.");
            for e in &report.audio_errors {
                eprintln!("warning: {e}");
            }
            let mut missing = report.pending;
            if !missing.is_empty() && wait > 0 {
                println!("Waiting up to {wait}s for audio devices...");
                missing = svc.wait_for_audio(
                    missing,
                    std::time::Duration::from_secs(wait),
                    std::time::Duration::from_secs(1),
                    &|| false,
                    &mut |p| println!("Audio switched to '{}'.", p.device.name),
                );
            }
            // Keep the saved ids/names current (best effort).
            let _ = svc.refresh_audio_refs(&store, &name);
            for p in &missing {
                eprintln!("warning: audio device '{}' not available", p.device.name);
            }
            if !report.audio_errors.is_empty() || !missing.is_empty() {
                std::process::exit(2);
            }
        }
        Cmd::Modes => {
            for m in svc.display.monitor_modes()? {
                let cur = m.current.map(|c| (c.width, c.height, c.refresh_hz));
                println!("{} (now {:?})", m.name, cur);
                for d in &m.modes {
                    println!("  {}x{} @{}Hz", d.width, d.height, d.refresh_hz);
                }
            }
        }
        Cmd::Monitors => {
            for m in svc.display.available_monitors()? {
                println!(
                    "{}{}  {}",
                    m.name,
                    if m.active { " [on]" } else { "" },
                    m.id
                );
            }
        }
        Cmd::Create { name, monitors } => {
            let avail = svc.display.available_monitors()?;
            let mut selected = Vec::new();
            for (i, q) in monitors.iter().enumerate() {
                // "name", "name=WIDTHxHEIGHT@HZ", optionally followed by "+X,Y"
                let (q, position) = match q.rsplit_once('+') {
                    Some((rest, xy)) => (rest.to_string(), Some(parse_position(xy)?)),
                    None => (q.clone(), None),
                };
                let (q, mode) = match q.split_once('=') {
                    Some((n, m)) => (n.to_lowercase(), Some(parse_mode(m)?)),
                    None => (q.to_lowercase(), None),
                };
                let m = avail
                    .iter()
                    .find(|m| m.name.to_lowercase().contains(&q))
                    .ok_or_else(|| {
                        ds_core::Error::Display(format!("no connected monitor matches '{q}'"))
                    })?;
                selected.push(ds_core::SelectedMonitor {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    primary: i == 0,
                    mode,
                    position,
                });
            }
            let mut p = svc.capture(&name, false)?;
            p.display = None;
            p.selection = Some(ds_core::DisplaySelection { monitors: selected });
            store.upsert(p)?;
            println!("Created profile '{name}'.");
        }
        Cmd::Delete { name } => {
            store.remove(&name)?;
            println!("Deleted '{name}'.");
        }
        Cmd::Rename { old, new } => {
            store.rename(&old, &new)?;
            println!("Renamed '{old}' to '{new}'.");
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn run(_cli: Cli) -> Result<()> {
    Err(ds_core::Error::Display(
        "no backend for this platform yet".into(),
    ))
}

fn main() {
    if let Err(e) = run(Cli::parse()) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn parse_mode(s: &str) -> Result<ds_core::DisplayMode> {
    let bad = || ds_core::Error::Display(format!("invalid mode '{s}', expected WIDTHxHEIGHT@HZ"));
    let (size, hz) = s.split_once('@').ok_or_else(bad)?;
    let (w, h) = size.split_once('x').ok_or_else(bad)?;
    Ok(ds_core::DisplayMode {
        width: w.trim().parse().map_err(|_| bad())?,
        height: h.trim().parse().map_err(|_| bad())?,
        refresh_hz: hz.trim().parse().map_err(|_| bad())?,
    })
}

fn parse_position(s: &str) -> Result<ds_core::Position> {
    let bad = || ds_core::Error::Display(format!("invalid position '{s}', expected X,Y"));
    let (x, y) = s.split_once(',').ok_or_else(bad)?;
    Ok(ds_core::Position {
        x: x.trim().parse().map_err(|_| bad())?,
        y: y.trim().parse().map_err(|_| bad())?,
    })
}
