# Changelog

All notable changes to this project are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [0.1.1] - 2026-12-19

### Added
- Uninstaller (Settings > Apps) that also removes the start-with-Windows entry and,
  on request, the saved profiles and settings. Updates never delete them.

### Fixed
- A saved audio device is still found when Windows changes its endpoint id or
  the port number in the name of HDMI/DisplayPort devices ("4 - Fire TV"). The profile then
  stores the new id and name, so later changes keep being recognised.

## [0.1.0]

First public version.

### Added
- Display profiles: capture the current layout, or pick monitors, resolution,
  refresh rate and arrangement in the editor.
- Optional default playback / recording device per profile, applied as soon as
  Windows lists a late device (e.g. a TV that just turned on).
- Tray menu, global keyboard shortcuts, Windows notifications, start with Windows.
- Italian and English interface (follows the Windows display language).
- In-app updates (manual check, or automatic check and install).
- `ds` command line.
