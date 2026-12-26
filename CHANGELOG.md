# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-26

### Added

- Android overlay app in `android/` (package `com.apechi.oklabpicker`). It is
  an overlay-only port with the OKLab and Wheel tabs, hex input, Copy, recent
  colors, compact mode, automatic compact layout on short screens, and **Pick
  from screen** through Android's MediaProjection API. Copied hex values omit
  the leading `#`. It does not include Clip Studio Paint sync. The app saves
  the color, recent colors, tab, compact state, and overlay position.
- JVM unit tests for the ported OKLab/OKLCH color math and hex parsing.
- Android CI job and release-signed Android APK in GitHub Releases, alongside
  the Windows downloads.

## [0.2.0] - 2026-12-26

### Added

- Two-way Clip Studio Paint color sync. CSP color changes now update OKLab
  Picker, including changes to the active main or sub color slot, while local
  picker changes continue to update CSP.

### Fixed

- Pen-display dragging no longer jitters. Pen and touch drags track the
  absolute pointer in screen pixels and move the window synchronously, instead
  of combining window-local coordinates with asynchronous window moves.

## [0.1.2] - 2026-12-25

### Fixed

- Pen and touch drags now follow the pointer's window-local coordinates instead
  of the OS mouse cursor. Dragging with a pen display moves the window smoothly
  instead of teleporting to the mouse cursor position.

## [0.1.1] - 2026-12-24

### Fixed

- Dragging the window with a pen display no longer enters the Windows modal
  move loop, which could leave dragging stuck for mouse input until the app
  restarted.

## [0.1.0] - 2026-12-24

First public release.

### Added

- Compact, always-on-top palette for Windows with a custom-drawn interface.
- **OKLab** tab with gradient Lightness, Chroma, and Hue rails and an exact
  `L / a / b` readout. Colors are edited in OKLCH and converted to sRGB for
  display and output.
- **Wheel** tab with a hue ring and an inner chroma/lightness square that spans
  from neutral to the sRGB gamut boundary at the selected hue.
- **CSP** tab that pairs with Clip Studio Paint through Companion Mode and
  pushes color changes to CSP's active color slot (main or sub).
- Screen color picker with a global `Ctrl+Alt+C` hotkey. Picking swallows the
  click so it does not draw in the drawing app underneath; the picked hex is
  copied to the clipboard automatically.
- Hex input field, Copy button and `Ctrl+C` shortcut, clickable color swatch,
  and a 12-color recent history.
- Compact overlay mode (color wheel + Pick from screen) that can be dragged
  over a CSP workspace and remembers its state.
- Window pin toggle, multi-monitor work-area clamping when resizing, custom
  generated app icon, and persistence of color, recent colors, tab, sync
  preference, compact mode, pin state, and window position.
- Unit tests covering color conversion and 8-bit round trips, hex parsing,
  Companion Mode protocol framing and auth, QR decoding from a generated code,
  and a mock CSP handshake with color-slot tracking and color push.
- GitHub Actions CI (format, tests, release build) and a tag-triggered release
  workflow that packages Windows assets with SHA-256 checksums.

[Unreleased]: https://github.com/Apechi/CSP-OKLAB-Color-Picker/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/Apechi/CSP-OKLAB-Color-Picker/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/Apechi/CSP-OKLAB-Color-Picker/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/Apechi/CSP-OKLAB-Color-Picker/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/Apechi/CSP-OKLAB-Color-Picker/releases/tag/v0.1.0
