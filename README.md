# OKLab Picker

[![CI](https://github.com/Apechi/CSP-OKLAB-Color-Picker/actions/workflows/ci.yml/badge.svg)](https://github.com/Apechi/CSP-OKLAB-Color-Picker/actions/workflows/ci.yml)
[![GitHub release](https://img.shields.io/github/v/release/Apechi/CSP-OKLAB-Color-Picker)](https://github.com/Apechi/CSP-OKLAB-Color-Picker/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform: Windows 10 | 11 | Android](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011%20%7C%20Android%208%2B-lightgrey)

OKLab Picker is a color picker for Windows and Android. It has a color wheel
and OKLab sliders. On Windows, it can send colors directly to Clip Studio
Paint and comes as one `.exe` file. On Android, it is a floating overlay app
that stays above other apps. To build and use the Android app, read
[android/README.md](android/README.md).

<p align="center">
  <img src="docs/screenshots/oklab-tab.png" width="270" alt="OKLab Picker with the OKLab tab, three sliders, and recent colors">
  <img src="docs/screenshots/wheel-tab.png" width="270" alt="OKLab Picker with the Wheel tab, hue ring, and color square">
  <img src="docs/screenshots/compact.png" width="185" alt="OKLab Picker compact overlay with the color wheel and Pick from screen button">
</p>

## Why use OKLab Picker?

Most color pickers use HSV or HSL. In those color models, a change to brightness
or saturation can make the hue look different. OKLab is a color model that
agrees with how people see color. When you change the lightness or chroma in
OKLab, the hue stays the same.

Use OKLab Picker to:

- Make color ramps and shade colors. Change Lightness and keep the same hue.
- Change saturation in equal steps. Chroma is separate from Lightness.
- Apply an exact color. Use the sliders, the `L / a / b` values, or the hex
  field.
- Pick a color from the screen with `Ctrl+Alt+C` on Windows, or with **Pick
  from screen** on Android.
- Keep the color in sync with Clip Studio Paint in both directions on Windows.
- Keep the window above other windows. Use the compact overlay when you need
  only the color wheel.

OKLab Picker is for artists. Open the app, pick a color, and use it.

## Features

- **Three tabs**
  - **OKLab**: Change Lightness, Chroma, and Hue with three sliders. The sliders
    show the color result on the track. The tab shows the exact `L / a / b`
    values. You edit colors in OKLCH, a form of OKLab.
  - **Wheel**: Use a hue ring and a square. The square shows Lightness from top
    to bottom and Chroma from left to right.
  - **CSP**: Connect to Clip Studio Paint (CSP). Color changes go to CSP, and
    color changes that you make in CSP update OKLab Picker.
- **Pick from screen**: Click **Pick from screen** or press `Ctrl+Alt+C` in any
  app. Then click a pixel on the screen. OKLab Picker copies the hex value to
  the clipboard and shows the window again. To cancel, right-click or press
  `Esc`. OKLab Picker does not send the mouse click to other apps. Clip Studio
  Paint does not make a brush mark.
- **Copy**: Click **Copy**, press `Ctrl+C`, or click the large color swatch.
- **Hex field**: Type `RRGGBB` or `#RRGGBB` and press `Enter`.
- **Recent colors**: The window shows the last 12 colors that you copied or
  picked. Click a color to apply it and copy it.
- **Compact overlay**: Show only the color wheel and **Pick from screen**. The
  compact overlay is always on top.
- **Always on top**: OKLab Picker keeps the window above other windows. Click
  the pin button to turn this feature on or off.
- **Saved settings**: OKLab Picker saves your color, recent colors, tab, color
  sync setting, compact overlay state, pin state, and window position.
- **One file**: OKLab Picker is one `.exe` file on Windows. It does not have an
  installer, a runtime, or a background service.
- **Android overlay app**: A floating Android app with the OKLab and Wheel tabs,
  hex field, Copy, recent colors, compact mode, and **Pick from screen**. It
  copies hex digits without `#` on Android. It does not include Clip Studio
  Paint sync. See [android/README.md](android/README.md).

## Screenshots

| Full window — CSP tab | Compact overlay |
|---|---|
| <img src="docs/screenshots/csp-tab.png" width="300" alt="OKLab Picker with the CSP tab, color sync switch, and Connect to CSP button"> | <img src="docs/screenshots/compact.png" width="230" alt="OKLab Picker compact overlay with the color wheel and Pick from screen button"> |

## Download

Go to the [Releases](https://github.com/Apechi/CSP-OKLAB-Color-Picker/releases/latest) page.

### Windows

1. Download **`oklab-picker-v0.3.0-windows-x64.zip`**. The file contains
   `oklab-picker.exe`, this README, the license, and the changelog. To download
   only the app, use **`oklab-picker-v0.3.0-windows-x64.exe`**.
2. Extract the `.zip` file. Start **`oklab-picker.exe`**.

OKLab Picker does not use an installer and does not write files to
`Program Files`. When OKLab Picker starts, the window opens near the top-right
corner of the primary monitor. OKLab Picker keeps the window above other
windows by default.

> **Note:** The Windows release file does not have a digital signature. When
> you start the app for the first time, Windows SmartScreen can show the
> message "Windows protected your PC". Click **More info**, then click **Run
> anyway**. If you do not want to use the release file,
> [build from source](#build-from-source).

### Android

1. Download **`oklab-picker-v0.3.0-android.apk`**. It runs on Android 8.0 or
   later.
2. Open the APK on your phone and allow installation from the app that opened
   it. If you installed an earlier debug build, uninstall it first because the
   debug and release builds have different signing keys.
3. Read [android/README.md](android/README.md) for permissions and usage.

Each release has a `SHA256SUMS.txt` file for all downloads. To check a download
in PowerShell, run this command and compare the result with the value in
`SHA256SUMS.txt`:

```powershell
Get-FileHash .\oklab-picker-v0.3.0-windows-x64.zip -Algorithm SHA256
```

## How to use OKLab Picker

### Pick a color

1. Click **Pick from screen**, or press `Ctrl+Alt+C` in any app.
2. Click the pixel that you want. OKLab Picker hides the window while you pick.
   After you click, OKLab Picker applies the color, copies the hex value to the
   clipboard, and shows the window again.
3. To cancel the pick, right-click or press `Esc`.

If another app already uses `Ctrl+Alt+C`, the button does not show the
shortcut. The **Pick from screen** button still works.

### Change a color

- Go to the **OKLab** tab. Move the Lightness, Chroma, and Hue sliders. The
  `L / a / b` values change as you move the sliders.
- Go to the **Wheel** tab. Drag on the hue ring to change Hue. Drag in the
  square to change Lightness and Chroma.
- Type a color in the hex field. OKLab Picker applies a valid hex value as you
  type. Press `Enter` to apply the value and leave the field. Press `Esc` to go
  back to the previous color.
- To copy the hex value, click the large color swatch, click **Copy**, or press
  `Ctrl+C`.

### Use the compact overlay

Click the button with the arrows that point to the center in the title bar.
OKLab Picker shows only the color wheel and **Pick from screen**. To move the
window, drag the background of the card or the empty corners around the wheel.
To show the full window again, click the button with the arrows that point to
the edge. Click `X` to close the app.

You can change from the compact overlay to the full window near an edge of the
screen. OKLab Picker moves the window into the monitor work area. All controls
stay on the screen.

### Shortcut keys

| Shortcut | Action |
|---|---|
| `Ctrl+Alt+C` | Pick a pixel from any app |
| `Ctrl+C` | Copy the current hex value when you do not edit the hex field |
| `Enter` | Apply the hex field |
| `Esc` | Cancel a pick, or go back to the previous hex value |

### Clip Studio Paint

Clip Studio Paint (CSP) plugins can only be filters. Clip Studio Paint does not
have a public method for an app to add a color picker or change the foreground
color. OKLab Picker is a separate window. It uses Companion Mode, the local
connection method of the official CSP mobile companion app.

1. In CSP, click **File** → **Connect to Smartphone**. Keep the QR code on the
   screen.
2. In OKLab Picker, click the **CSP** tab. Click **Connect to CSP**. OKLab
   Picker copies each screen and finds the QR code. Then it connects to CSP and
   saves the connection. OKLab Picker looks for the QR code for 20 seconds.
   Click **Cancel** to stop the search.
3. Make sure that OKLab Picker is connected and **Sync color with CSP** is on.
   Then each color change goes to the active color in CSP, and each color
   change that you make in CSP updates OKLab Picker. The active color can be
   the main color or the sub color. Copy still puts the hex value on the
   clipboard.

Keep **File → Connect to Smartphone** open while you use color sync. When you
start OKLab Picker again, it tries the saved connection one time. If you closed
CSP or if the Companion Mode session changed, connect again with a new QR code.
To close the current connection, click **Disconnect** in the **CSP** tab.

> OKLab Picker uses Companion Mode, but Celsys does not publish the rules of
> Companion Mode. A CSP update can change these rules. Celsys does not endorse
> this project, and this project has no affiliation with Celsys.

### Color model

- The sliders keep the OKLCH values that you select. The swatch, hex field,
  clipboard, and color sync always use a color in the sRGB range. If an OKLCH
  value is outside the sRGB range, OKLab Picker limits the value to the sRGB
  range.
- The hue ring changes Hue. The square changes Lightness from top to bottom and
  Chroma from left to right for the current hue. At the left edge of the square,
  the color has no chroma. At the right edge, the color has the largest chroma
  that sRGB can show for that lightness and hue.

### Settings and saved data

OKLab Picker stores settings and connection data in `%APPDATA%\OKLab Picker`:

- `data\app.ron`: the color, recent colors, tab, color sync setting, pin state,
  compact overlay state, and window position.
- `csp-session.json`: the saved Clip Studio Paint Companion Mode connection.
  OKLab Picker stores this file as plain text. Delete the file to remove the
  saved connection.

## System requirements

- **Operating system**: Windows 10, version 1607 or later, or Windows 11.
  64-bit.
- **Graphics**: a graphics driver that supports OpenGL. OKLab Picker uses
  OpenGL to draw the window.
- **Clip Studio Paint sync (optional)**: Clip Studio Paint for desktop with
  Companion Mode. In CSP, the command is **File → Connect to Smartphone**.
- **Android app (optional)**: Android 8.0 or later. You must allow the app to
  display over other apps. Android asks for screen-capture approval each time
  that you use **Pick from screen**.
- OKLab Picker does not need other software.

The Windows app supports Windows 10 and Windows 11. It does not support macOS
or Linux. The Android app does not include Clip Studio Paint sync, the
`Ctrl+Alt+C` shortcut, or the pin button.

## Build from source

You need [Rust](https://rustup.rs/) 1.88 or later on Windows.

```sh
cargo test --locked
cargo build --release --locked
```

The build writes the app file to `target\release\oklab-picker.exe`. To start
the app from the source directory, run:

```sh
cargo run --release
```

To check the format of the code, run `cargo fmt --check`. The automated check
on GitHub runs the format check, the tests, and a release build when you push
code or open a pull request.

### Android app

You need JDK 17 or later and Android SDK Platform 37. From the `android`
folder, run:

```sh
./gradlew :app:testDebugUnitTest :app:assembleDebug
```

On Windows, use `gradlew.bat`. The APK is written to
`android/app/build/outputs/apk/debug/app-debug.apk`. Read
[android/README.md](android/README.md) for install steps and details.

## Known limitations

- **Desktop platforms.** The Windows app supports Windows 10 and Windows 11
  only. It does not support macOS or Linux.
- **Android app limits.** The Android app does not connect to Clip Studio
  Paint. Android asks for screen-capture approval on each pick. Apps that
  block screen capture show black pixels. Android has no global hotkey, so use
  the **Pick from screen** button or the notification action.
- **sRGB only.** OKLab Picker uses sRGB colors only. It does not support wide
  color ranges or HDR. If an OKLCH value is outside the sRGB range, OKLab
  Picker limits it to the sRGB range.
- **Companion Mode is unofficial.** Celsys does not publish Companion Mode. A
  CSP update can stop the connection or color sync. Keep **File → Connect to
  Smartphone** open while you use color sync.
- **No Windows digital signature.** Windows SmartScreen can show a warning the
  first time that you start the Windows release file.
- **Manual updates.** OKLab Picker does not have an installer or an automatic
  update. To update OKLab Picker, download the new release.
- **Shortcut key conflicts.** If another app uses `Ctrl+Alt+C`, the shortcut
  key does not work. Use the **Pick from screen** button.
- **Screen copy when you connect to CSP.** OKLab Picker copies each screen to
  find the QR code. OKLab Picker does not save or send the copy.

## Contribute

You can help to improve OKLab Picker. Read [CONTRIBUTING.md](CONTRIBUTING.md)
for build steps, the source file layout, and pull request rules. For security
problems, read [SECURITY.md](SECURITY.md). For the change history, read
[CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE) © 2026 Apechi

## Credits

- [OKLab](https://bottosson.github.io/posts/oklab/) by Björn Ottosson. OKLab
  Picker uses this color model.
- [egui / eframe](https://github.com/emilk/egui). OKLab Picker uses egui and
  eframe to draw the window.
- [Jetpack Compose](https://developer.android.com/compose). The Android app uses
  Compose to draw its interface.
- [rqrr](https://github.com/WanzenBug/rqrr). OKLab Picker uses this library to
  find QR codes.
- [qrcode](https://github.com/kennytm/qrcode-rust). The tests use this library
  to make QR codes for the QR decoder.
- Clip Studio Paint is a trademark of Celsys, Inc. This project is an
  independent project. Celsys does not endorse this project, and this project
  has no affiliation with Celsys.
