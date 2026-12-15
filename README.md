# Display Switcher

Switch your whole display setup with one click from the system tray — e.g. **Desk**
(two monitors, headset) ↔ **TV** (TV only, TV speakers) — and, optionally, the default
audio devices too. A lightweight, native Windows app written in Rust (Tauri v2 for the window).

Inspired by [DisplayMagician](https://github.com/terrymacdonald/DisplayMagician); no code is shared with it.

## Features
- **Profiles** built in the app: choose which monitors are on, which is primary, resolution
  and refresh rate for each, and where they sit on the desktop — or just save what you have now.
- **Optional audio per profile**: default playback and/or recording device. A profile without
  audio settings never touches your audio. A device Windows lists late (a TV that has just
  turned on) is selected as soon as it appears.
- **Tray icon and global keyboard shortcuts** to apply a profile without opening anything.
- **Windows notifications** ("Profile TV applied", "Waiting for audio…").
- Closing the window keeps the app in the tray; optional start with Windows.
- **Updates** from Settings (⚙): check manually, or let the app check and install on startup.
- Interface in **English and Italian** (follows the Windows display language).
- `ds` command line for scripts.

## Install
Download the installer (`Display Switcher_x.y.z_x64-setup.exe`) from the
[Releases](../../releases) page and run it. It installs for the current user, no administrator
rights needed. Developed and tested on Windows 11; needs the WebView2 runtime (included in Windows 11, free for Windows 10).

> The installer is not code-signed with a paid certificate, so Windows SmartScreen may warn on
> first run ("More info" → "Run anyway"). Updates are verified with a separate signature.

## Using it
1. **New profile** → name it, tick the monitors that should be on, pick the primary, and
   (optionally) a resolution/refresh rate per monitor.
2. With two or more monitors, arrange them in Windows (**Windows display settings** button),
   then press **Use current arrangement** in the editor so each switch restores that exact layout.
3. Optionally switch on **Switch default audio devices** and pick them, and set a shortcut.
4. Click **Apply**, use the tray menu, or press the shortcut.

**Save current** stores exactly what is active now (monitors, modes, positions, optionally audio).
Resolutions of a monitor can only be listed while it is on; switch to it once, then **Rescan**.

Settings (⚙): start with Windows, open the window on launch, notifications, updates.

Data lives in `%APPDATA%\display-switcher` (`profiles.json`, `settings.json`).

## Command line
```
ds status                       # monitors, audio devices and their ids
ds save desk --audio            # save the current layout (+ current default audio)
ds create tv --monitor "Fire TV"  # profile from a monitor selection
ds create desk --monitor "U34=3440x1440@144" --monitor "PHL=1920x1080@75+-1920,136"
ds apply tv [--wait 30]         # --wait: keep waiting for a late audio device
ds list | rename | delete
```

## Build from source
Requires Rust (stable) and the WebView2 runtime.
```
cargo build --release          # target/release/display-switcher.exe and ds.exe
cargo test --workspace
```
| Path | Purpose |
|---|---|
| `crates/core` | Platform-independent models, JSON store, backend traits, service (unit-tested) |
| `crates/platform-windows` | Windows backends: CCD API (display), GDI (modes), MMDevice + `IPolicyConfig` (audio) |
| `crates/cli` | the `ds` command |
| `app/src-tauri`, `app/ui` | Tauri v2 tray app and its UI |
| `docs/` | Reference links; how to publish a release ([RELEASING.md](docs/RELEASING.md)) |

## Limitations
- Setting the default audio device uses the undocumented `IPolicyConfig` COM interface (the same
  approach as other tools); it could change in a future Windows release.
- A profile can only turn on monitors that are connected and powered on; otherwise it reports an
  error and changes nothing.
- Linux: `ds-core` is platform independent, but the display and audio backends do not exist yet.

## Contributing
Issues and pull requests are welcome. Before sending a change run
`cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.

## License
[MIT](LICENSE) © 2026 manureggia
