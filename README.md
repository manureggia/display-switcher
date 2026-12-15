# Display Switcher

Lightweight native display-profile switcher (a DisplayMagician-style tool) written in Rust.
Save your monitor layout as a profile and restore it with one click from the system tray —
e.g. *Desk* (two monitors, headphones) ↔ *TV* (TV only, TV speakers).

Audio switching is **optional per profile**: a profile without audio settings never touches your audio devices.

## Features
- Capture/apply the full Windows display topology (enabled monitors, resolution, refresh rate, position, primary).
- Optional default playback / recording device per profile (retries while the new monitor's HDMI/DP audio endpoint appears).
- Tray menu (one click applies), manager window, "Start with Windows", single instance.
- `ds` command line for scripts and desktop shortcuts.

## Layout
| Path | Purpose |
|---|---|
| `crates/core` | Platform-independent models, JSON store, backend traits, service (tested) |
| `crates/platform-windows` | Windows backends: CCD API (display), MMDevice + `IPolicyConfig` (audio) |
| `crates/cli` | `ds` command |
| `app/src-tauri`, `app/ui` | Tauri v2 tray app and UI |
| `docs/` | Downloaded reference documentation (see `docs/README.md`) |

Profiles are stored in `%APPDATA%\display-switcher\profiles.json`.

## Build
```
cargo build --release            # target/release/display-switcher.exe and ds.exe
cargo test --workspace
```
Requires Rust and the WebView2 runtime (present on Windows 11).

## CLI
```
ds status                  # monitors, audio devices and their ids
ds save desk --audio       # save current layout (+ current default audio)
ds apply tv
ds list | rename | delete
```

## Notes / limitations
- Setting the default audio device uses the undocumented `IPolicyConfig` COM interface (same approach as DisplayMagician); it could change in a future Windows release.
- Applying a profile requires its monitors to be connected and powered on; otherwise a clear error is shown and nothing is changed.
- Linux: `core` is platform independent; display/audio backends for X11/Wayland and PipeWire/PulseAudio are still to be written.
