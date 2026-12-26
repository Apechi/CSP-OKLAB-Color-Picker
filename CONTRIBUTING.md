# Contributing to OKLab Picker

Thanks for your interest in improving OKLab Picker. Bug reports, feature
suggestions, and focused pull requests are welcome.

## Reporting bugs and requesting features

- Search the [existing issues](https://github.com/Apechi/CSP-OKLAB-Color-Picker/issues)
  before opening a new one.
- Use the issue templates. For bug reports, include your OS and version (for
  example Windows 11 or Android 16 with the device model), the app version,
  whether you used a release or built from source, and clear steps to reproduce.
- If the problem involves Clip Studio Paint, mention your CSP version and
  whether it happens while pairing, while connected, or with direct sync.
- **Never attach `csp-session.json`, a pairing QR code, or screenshots that
  reveal your Companion Mode password.** The session file stores a live local
  pairing credential.
- Report security problems privately as described in [SECURITY.md](SECURITY.md).

## Development setup

The Windows app targets Windows 10/11 and requires Rust 1.88 or newer.

```powershell
# Run the app from source
cargo run --release

# Run the test suite
cargo test --locked

# Check formatting
cargo fmt --check

# Build the portable executable
cargo build --release --locked
```

The binary is written to `target\release\oklab-picker.exe`.

The Android app lives in `android/`. It needs JDK 17 or newer and Android SDK
Platform 37. From the `android` folder:

```sh
# Windows
gradlew.bat :app:testDebugUnitTest :app:assembleDebug

# Linux or macOS
./gradlew :app:testDebugUnitTest :app:assembleDebug
```

The debug APK is written to `android/app/build/outputs/apk/debug/app-debug.apk`.
CI tests the Rust app on Windows and tests/builds the Android app on Ubuntu.
Read `android/README.md` for Android install steps and details.

### Release

Pushing a tag that starts with `v` runs `.github/workflows/release.yml` and
publishes the Windows and Android files on GitHub Releases. Before you push
the tag:

- Update the version in `Cargo.toml`, `Cargo.lock`, and
  `android/app/build.gradle.kts`.
- Move the `CHANGELOG.md` entries into the version section.
- Check that these repository secrets are set:
  - `ANDROID_KEYSTORE_BASE64`: base64 of the release keystore.
  - `ANDROID_KEYSTORE_PASSWORD`: keystore password.
  - `ANDROID_KEY_ALIAS`: key alias.
  - `ANDROID_KEY_PASSWORD`: key password.

Keep a backup of the release keystore and passwords outside the repository.
If you lose the keystore, existing Android installations cannot receive signed
updates.

### Project layout

| Path | Purpose |
|---|---|
| `src/main.rs` | Entry point, window options, generated app icon |
| `src/app.rs` | UI layout, tabs, color wheel, compact overlay, persistence |
| `src/color.rs` | OKLab/OKLCH conversions, sRGB gamut clipping, hex parsing |
| `src/platform.rs` | Win32 screen picking, clipboard, global hotkey, window placement |
| `src/csp/protocol.rs` | Companion Mode framing, QR payload decoding, auth helpers |
| `src/csp/scan.rs` | GDI screen capture and QR detection |
| `src/csp/worker.rs` | Background connection worker, pairing, heartbeats, color push |
| `android/app/.../color/Color.kt` | Android port of the OKLab/OKLCH color math and hex parsing |
| `android/app/.../overlay/` | Compose overlay UI, wheel rendering, theme |
| `android/app/.../state/PickerController.kt` | Saved color, recent colors, tab, compact state |
| `android/app/.../OverlayService.kt` | Android foreground service, overlay window, clipboard, notification, pick flow |
| `android/app/.../pick/` | MediaProjection consent, capture, fullscreen loupe picker |
| `android/app/.../MainActivity.kt` | Android launcher, permissions, start/stop controls |
| `android/app/src/test/.../ColorTest.kt` | JVM tests for the Android color math port |

## Pull request guidelines

- Keep changes focused on one problem or feature.
- Preserve the existing behavior and visual style unless the change is
  explicitly about them.
- Run `cargo fmt --check`, `cargo test --locked`, and `cargo build --release --locked`
  before opening a pull request. For Android changes, also run
  `gradlew.bat :app:testDebugUnitTest :app:assembleDebug` (or
  `./gradlew` on Linux and macOS). Note that Android overlay, clipboard, IME,
  and screen-capture behavior needs a device or emulator check in addition to
  the JVM unit tests.
- Add or update tests when you change color conversion, protocol handling, or
  QR decoding logic.
- Include before/after screenshots for UI changes.
- Use clear, imperative commit messages (for example `fix: keep picker window
  on screen when expanding` or `docs: clarify pairing steps`).
- Do not commit build output, `dist/`, saved settings, pairing sessions, or
  machine-specific paths.

Changes to the Clip Studio Paint integration cannot be fully verified by the
automated tests. If you touch `src/csp/`, describe how you tested against a real
CSP installation (version, steps, result) in the pull request.

## License

By contributing, you agree that your contributions will be licensed under the
[MIT License](LICENSE).
