# Contributing to OKLab Picker

Thanks for your interest in improving OKLab Picker. Bug reports, feature
suggestions, and focused pull requests are welcome.

## Reporting bugs and requesting features

- Search the [existing issues](https://github.com/Apechi/CSP-OKLAB-Color-Picker/issues)
  before opening a new one.
- Use the issue templates. For bug reports, include your Windows version, the
  app version, whether you used a release binary or built from source, and
  clear steps to reproduce.
- If the problem involves Clip Studio Paint, mention your CSP version and
  whether it happens while pairing, while connected, or with direct sync.
- **Never attach `csp-session.json`, a pairing QR code, or screenshots that
  reveal your Companion Mode password.** The session file stores a live local
  pairing credential.
- Report security problems privately as described in [SECURITY.md](SECURITY.md).

## Development setup

OKLab Picker targets Windows 10/11 and requires Rust 1.88 or newer.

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

## Pull request guidelines

- Keep changes focused on one problem or feature.
- Preserve the existing behavior and visual style unless the change is
  explicitly about them.
- Run `cargo fmt --check`, `cargo test --locked`, and `cargo build --release --locked`
  before opening a pull request.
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
