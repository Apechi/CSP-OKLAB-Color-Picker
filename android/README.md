# OKLab Picker for Android

OKLab Picker for Android is a floating overlay color picker. It shows the same
OKLab sliders and color wheel as the Windows app over other apps. It has no
Clip Studio Paint sync.

The app package is `com.apechi.oklabpicker`. The app is an overlay-only build.

<p align="center">
  <img src="../docs/screenshots/android-portrait.png" width="270" alt="OKLab Picker Android overlay in portrait mode with the OKLab tab, sliders, and recent colors">
  <img src="../docs/screenshots/android-landscape.png" width="420" alt="OKLab Picker Android overlay in landscape mode showing the compact wheel">
</p>

## Features

- **Floating overlay**: The card stays above other apps. Drag the title bar to
  move it. The app remembers the position.
- **OKLab tab**: Change Lightness, Chroma, and Hue with three gradient sliders.
  The tab shows the exact `L / a / b` values.
- **Wheel tab**: Use a hue ring and a square. The square shows Lightness from
  top to bottom and Chroma from left to right.
- **Copy**: Tap the color swatch, **Copy**, or a recent color. The clipboard
  gets bare hex digits without `#` (for example `3F6DE8`). The hex field still
  shows `#3F6DE8`.
- **Hex field**: Tap the hex field, type `RRGGBB` or `#RRGGBB`, then tap the
  keyboard's Done key. To cancel, tap another control or leave the field.
- **Recent colors**: The card shows the last 12 colors that you copied or
  picked. Tap one to apply it and copy it.
- **Pick from screen**: The card hides and Android asks for screen-capture
  permission. Drag to aim the crosshair and loupe. Lift your finger to pick the
  pixel. The hex value without `#` is copied automatically. Press Back to
  cancel.
- **Compact mode**: The compact button shows only the color wheel and **Pick
  from screen**. Drag the card background around the wheel to move it.
- **Landscape**: When the screen is too short for the full card, the overlay
  uses the compact layout until you rotate back to portrait.
- **Notification controls**: The ongoing notification has **Pick from screen**,
  **Hide**/**Show**, and **Stop** actions.
- **Saved state**: The app saves the color, recent colors, tab, compact state,
  and card position.

## Requirements

- Android 8.0 (API 26) or later.
- **Display over other apps** permission. The launcher screen helps you turn
  this on.
- Android 13 or later: notification permission is optional. Without it, the
  overlay still runs, but the notification is not shown.
- Screen capture approval each time that you use **Pick from screen**.

## Build

You need:

- JDK 17 or later. The JetBrains Runtime that comes with Android Studio works.
- Android SDK with Platform 37.

From this `android` folder:

```sh
# Windows
gradlew.bat :app:testDebugUnitTest :app:assembleDebug

# Linux or macOS
./gradlew :app:testDebugUnitTest :app:assembleDebug
```

If `JAVA_HOME` is not set, point it at your JDK first, for example:

```powershell
$env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr"
```

The debug APK is written to
`app/build/outputs/apk/debug/app-debug.apk`. The file `local.properties` must
point to your Android SDK. The repository's `android/.gitignore` excludes it.

The JVM unit tests cover the OKLab/OKLCH conversion port, 8-bit sRGB round
trips, gamut clipping, and hex parsing.

To build a signed release APK locally, set `ANDROID_KEYSTORE_PATH`,
`ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, and
`ANDROID_KEY_PASSWORD`, then run:

```sh
./gradlew :app:assembleRelease
```

The APK is written to
`app/build/outputs/apk/release/app-release.apk`. Without those variables,
Gradle produces an unsigned release APK.

## Install

### Release APK

Download **`oklab-picker-v0.3.0-android.apk`** from the
[Releases](https://github.com/Apechi/CSP-OKLAB-Color-Picker/releases/latest)
page. Open it on your phone and allow installation from the app that opened
it. If you have a debug build installed, uninstall it first:

```sh
adb uninstall com.apechi.oklabpicker
adb install -r oklab-picker-v0.3.0-android.apk
```

Debug and release builds have different signing keys, so Android rejects an
update from one to the other.

### Debug APK

```sh
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

The repository does not currently have a release signing setup or a published
APK. To make a release build, configure your own keystore.

For emulator testing, the overlay permission can also be granted with:

```sh
adb shell appops set com.apechi.oklabpicker SYSTEM_ALERT_WINDOW allow
adb shell pm grant com.apechi.oklabpicker android.permission.POST_NOTIFICATIONS
```

## How to use

1. Open **OKLab Picker**.
2. Turn on **Overlay permission**. On Android 13 or later, turn on
   **Notifications** if you want the notification controls.
3. Tap **Show overlay**. The card opens near the top-right corner of the
   screen.
4. Use the sliders or the wheel. Tap the hex field to type a color, or tap
   **Copy** or the swatch to copy the current hex digits without `#`.
5. Tap **Pick from screen**:
   - Android asks for screen-capture permission. On Android 14 and later,
     choose **Share entire screen** to pick from any app, or **Share one app**
     to limit the capture to one app.
   - The overlay hides. Drag to aim the crosshair and loupe, then lift your
     finger. The color is applied, copied without `#`, and added to **Recent**.
   - Press Back or the system back gesture to cancel.
6. Tap the compact button to show only the wheel and **Pick from screen**. On
   a short screen, such as landscape, the app selects the compact layout
   automatically.
7. To stop the overlay, use **Stop** on the notification or **Stop overlay**
   in the launcher.

The launcher also has **Pick from screen**. You can use it when the overlay is
stopped. A successful pick shows the overlay with the picked color.

## Permissions and privacy

The app declares these permissions:

- `SYSTEM_ALERT_WINDOW` for the floating overlay.
- `POST_NOTIFICATIONS` for the overlay notification.
- `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_SPECIAL_USE`, and
  `FOREGROUND_SERVICE_MEDIA_PROJECTION` for the overlay and one-shot screen
  capture.

The app does not request the `INTERNET` permission. Screen captures are
processed in memory and are not saved or sent. The app keeps only the values
that you copy or pick in its recent list and settings.

## Known limitations

- No Clip Studio Paint sync on Android. The mobile CSP app does not host
  Companion Mode, and another app cannot change its active color.
- No global hotkey. Use the overlay button, the launcher button, or the
  notification action.
- The overlay has no pin button because overlay windows are always above other
  apps.
- Android asks for screen-capture approval on each pick. There is no quiet
  background capture.
- Apps that block screen capture (for example some DRM and secure apps) show
  black pixels in the capture.
- The foreground service is required to keep the overlay alive. Some device
  makers add extra battery or autostart controls; allow the app to keep
  running if the overlay closes by itself.
- The full card is tall. In landscape or other short displays the app uses the
  compact layout automatically.
- The app is not on Google Play. Install the signed APK from GitHub Releases
  and allow installation from unknown sources.

## License

[MIT](../LICENSE) © 2026 Apechi
