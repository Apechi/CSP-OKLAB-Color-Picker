# OKLab Picker

[![CI](https://github.com/Apechi/CSP-OKLAB-Color-Picker/actions/workflows/ci.yml/badge.svg)](https://github.com/Apechi/CSP-OKLAB-Color-Picker/actions/workflows/ci.yml)
[![GitHub release](https://img.shields.io/github/v/release/Apechi/CSP-OKLAB-Color-Picker)](https://github.com/Apechi/CSP-OKLAB-Color-Picker/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform: Windows](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-lightgrey)

A compact, always-on-top **OKLab color picker for Windows** with a color wheel
and direct **Clip Studio Paint** color sync. Built in Rust, shipped as a single
portable executable — no installer or runtime needed.

<p align="center">
  <img src="docs/screenshots/oklab-tab.png" width="270" alt="OKLab Picker on the OKLab tab, showing lightness, chroma and hue sliders with a recent-colors grid">
  <img src="docs/screenshots/wheel-tab.png" width="270" alt="OKLab Picker on the Wheel tab, showing a hue ring around a chroma and lightness square">
  <img src="docs/screenshots/compact.png" width="185" alt="OKLab Picker in compact overlay mode, showing only the color wheel and the Pick from screen button">
</p>

## Why OKLab Picker?

Most color pickers work in HSV or HSL, where changing brightness or saturation
can make a color appear to shift hue. OKLab is a perceptual color space designed
so that equal numeric steps look like equal visual changes. That makes OKLab
Picker useful for:

- **Clean ramps and shading** — adjusting Lightness keeps the hue stable, so
  shadows and highlights look natural.
- **Predictable saturation** — Chroma is separated from Lightness, so you can
  tone a color down without it turning gray or changing character.
- **Precise control when you need it** — sliders for artists, plus an exact
  `L / a / b` readout and hex input for people who want numbers.
- **Staying out of the way** — a tiny always-on-top palette, screen picking with
  a global hotkey, and a compact overlay that sits over your drawing workspace.
- **Fast Clip Studio Paint workflow** — pair once, then pick or adjust a color
  and have CSP's active color follow along automatically.

It is designed for ordinary artists first: open it, pick a color, use it.

## Features

- **Three tabs**
  - **OKLab** — gradient Lightness, Chroma, and Hue sliders plus an exact
    `L / a / b` readout. Colors are edited in OKLCH (the cylindrical form of
    OKLab).
  - **Wheel** — a hue ring around a chroma/lightness square, like a
    conventional color picker. The square runs from neutral to the sRGB gamut
    boundary at the selected hue.
  - **CSP** — pair with Clip Studio Paint and mirror the current color into
    CSP's active color slot (main or sub).
- **Pick from screen** — click **Pick from screen** or press `Ctrl+Alt+C` from
  anywhere, then click any pixel on screen. The hex value is copied to the
  clipboard and the palette returns. Right-click or `Esc` cancels. The pick
  click is swallowed, so it will not leave a brush mark in CSP.
- **Copy in one click** — click **Copy**, `Ctrl+C`, or click the large color
  swatch.
- **Hex input** — type `RRGGBB` or `#RRGGBB` and press `Enter`.
- **Recent colors** — the last 12 copied/picked colors appear below the tabs.
  Click a chip to apply and copy it.
- **Compact overlay** — shrink the picker to just the color wheel and
  **Pick from screen**. Drag it by its background or the empty corners of the
  wheel, and keep it over a CSP workspace.
- **Always on top** — pinned by default; toggle it with the pin button. Compact
  mode always stays on top.
- **Remembers your setup** — color, recent colors, active tab, sync preference,
  compact mode, pin state, and window position are restored next launch.
- **Lightweight and portable** — a single `.exe` with no installer, runtime, or
  background service.

## Screenshots

| Full picker — CSP tab | Compact overlay |
|---|---|
| <img src="docs/screenshots/csp-tab.png" width="300" alt="CSP tab showing connection status, sync toggle, and Connect to CSP button"> | <img src="docs/screenshots/compact.png" width="230" alt="Compact overlay with color wheel and Pick from screen button"> |

## Download and install

1. Open the [Releases](https://github.com/Apechi/CSP-OKLAB-Color-Picker/releases/latest) page.
2. Download **`oklab-picker-v0.1.0-windows-x64.zip`** (recommended) or the
   standalone **`oklab-picker-v0.1.0-windows-x64.exe`**.
3. Unzip the archive somewhere you like and run **`oklab-picker.exe`**.

No installer is used and nothing is written to Program Files. The app starts
pinned near the top-right of your primary monitor.

> **Note:** Release binaries are not code-signed. On first launch Windows
> SmartScreen may show "Windows protected your PC". Choose **More info** →
> **Run anyway**, or [build from source](#build-from-source) if you prefer.

Each release includes a `SHA256SUMS.txt`. To verify a download in PowerShell:

```powershell
Get-FileHash .\oklab-picker-v0.1.0-windows-x64.zip -Algorithm SHA256
```

## Usage

### Pick a color

1. Click **Pick from screen**, or press `Ctrl+Alt+C` from any application.
2. Click the pixel you want. The palette hides while you pick, the color is
   applied, its hex is copied to the clipboard, and the palette returns.
3. Right-click or press `Esc` to cancel a pick.

If another application already owns `Ctrl+Alt+C`, the shortcut hint disappears
from the button, but **Pick from screen** still works.

### Adjust a color

- Use the **OKLab** tab to edit Lightness, Chroma, and Hue directly, watching
  the exact `L / a / b` readout update.
- Use the **Wheel** tab to drag around the hue ring and inside the
  chroma/lightness square.
- Type into the hex field to set a color directly. It updates as you type valid
  hex and applies on `Enter`; `Esc` reverts your edit.
- Click the big color swatch, the **Copy** button, or press `Ctrl+C` to copy the
  current hex.

### Compact overlay

Click the inward-arrows button in the title bar to shrink the palette to just
the color wheel and **Pick from screen**. Drag the card background or the empty
corners outside the wheel to move it anywhere, including over Clip Studio
Paint. Use the outward-arrows button to return to the full picker, or the `X`
to close. Expanding near a screen edge shifts the window back inside the
monitor's work area so nothing is cut off.

### Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+Alt+C` | Pick a pixel from anywhere (global hotkey) |
| `Ctrl+C` | Copy the current hex (when not editing the hex field) |
| `Enter` | Apply the hex field |
| `Esc` | Cancel a pick, or revert the hex field |

### Clip Studio Paint integration

Clip Studio Paint's public SDK only supports filter plugins; it does not expose
a docked-palette or foreground-color API. OKLab Picker therefore runs as a
floating companion and talks to CSP through the same local **Companion Mode**
protocol used by the official mobile companion app.

1. In Clip Studio Paint, open **File → Connect to Smartphone** and keep the QR
   code visible on screen.
2. In OKLab Picker, open the **CSP** tab and click **Connect to CSP**. The app
   captures each monitor once per scan pass, finds the QR code, pairs, and
   saves the session.
3. While connected and **Sync color to CSP** is on, every color change is sent
   directly to CSP's currently active color slot (main or sub). Clipboard copy
   continues to work as usual.

Keep **File → Connect to Smartphone** open while using direct sync. On the next
launch the app tries the saved pairing once automatically. If CSP was restarted
or the Companion Mode session changed, pair again with a fresh QR code. Use
**Disconnect** on the CSP tab to close the current connection.

> This integration uses an unofficial protocol based on observed Companion Mode
> behaviour. It is not affiliated with or endorsed by Celsys, and it may need
> updating if CSP changes Companion Mode.

### About the color model

- Sliders keep the requested OKLCH values. The swatch, hex field, clipboard,
  and CSP sync always use a real displayable sRGB color; out-of-gamut OKLCH
  requests are clipped to sRGB.
- The wheel's hue ring controls Hue. Its inner square controls Lightness
  (vertical) and Chroma (horizontal) for the selected hue.

### Where settings are stored

Settings and the saved pairing live in `%APPDATA%\OKLab Picker`:

- `data\app.ron` — color, recent colors, tab, pin/compact state, and window
  position (managed by the UI framework).
- `csp-session.json` — the saved Clip Studio Paint Companion Mode pairing. This
  file is not encrypted; delete it to forget the pairing.

## System requirements

- **OS:** Windows 10 (version 1607 or newer) or Windows 11, 64-bit.
- **Graphics:** an OpenGL-capable graphics driver (standard on Windows 10/11).
- **Clip Studio Paint sync (optional):** desktop Clip Studio Paint with
  Companion Mode available under **File → Connect to Smartphone**.
- No runtime, installer, or additional downloads are required.

Other platforms are not supported. The code contains non-Windows stubs so it
can compile for tests, but screen picking, the global hotkey, clipboard copy,
and CSP integration are Windows-only.

## Build from source

Requires [Rust](https://rustup.rs/) 1.88 or newer on Windows.

```sh
cargo test --locked
cargo build --release --locked
```

The release binary is written to `target\release\oklab-picker.exe`. To run it
straight from the source tree during development:

```sh
cargo run --release
```

`cargo fmt --check` checks formatting. The GitHub Actions CI workflow runs
formatting, tests, and a release build on pushes and pull requests.

## Known limitations

- **Windows only.** macOS and Linux are not supported.
- **sRGB only.** The picker targets standard sRGB; wide-gamut and HDR color
  spaces are not supported. Out-of-gamut OKLCH requests are clipped to sRGB.
- **Unofficial CSP integration.** Companion Mode is not a public API. CSP
  updates can break pairing or sync, and **File → Connect to Smartphone** must
  stay open while using direct sync.
- **Unsigned builds.** Release executables are not code-signed, so SmartScreen
  may warn on first launch.
- **No installer or auto-update.** Updates are manual downloads from the
  Releases page.
- **Global hotkey conflicts.** If another app owns `Ctrl+Alt+C`, the hotkey is
  unavailable and the **Pick from screen** button must be used instead.
- **QR scanning captures the screen.** While pairing, the app captures each
  monitor locally to find the CSP QR code. Nothing is stored or transmitted.

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for
development setup, project layout, and pull request guidelines. For security
issues, please follow [SECURITY.md](SECURITY.md). Changes are tracked in
[CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE) © 2026 Apechi

## Acknowledgments

- [OKLab](https://bottosson.github.io/posts/oklab/) by Björn Ottosson — the
  perceptual color space this picker is built around.
- [egui / eframe](https://github.com/emilk/egui) — the immediate-mode GUI
  framework used for the interface.
- [rqrr](https://github.com/WanzenBug/rqrr) — QR code detection for pairing.
- [qrcode](https://github.com/kennytm/qrcode-rust) — used in tests to generate
  QR codes for decoder coverage.
- Clip Studio Paint is a trademark of Celsys, Inc. This project is an
  independent, unofficial companion and is not affiliated with or endorsed by
  Celsys.
