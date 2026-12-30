# Native application shells

The same Rust/WASM-backed editor in `web/` is packaged by two thin native shells.

## Android

Open `android/` in Android Studio or run:

```sh
cd android
gradle :app:assembleDebug
```

The Gradle pre-build task runs `web/build-wasm.sh`, stages the complete web editor into the app's generated assets, and packages it. The activity serves those assets through AndroidX `WebViewAssetLoader` at the secure appassets origin; it deliberately does not use `file://` access. Output: `android/app/build/outputs/apk/debug/app-debug.apk`.

Requirements: JDK 17, Android SDK 35, Android Gradle Plugin 8.7.3, Rust and wasm-pack 0.13.1 on PATH.

## Desktop

Install Rust, Node.js 20+, the platform Tauri prerequisites, then:

```sh
cd desktop
npm install
npm run dev
npm run build
```

Tauri 2 hosts the same web frontend. Build output is platform-specific and is written under `desktop/src-tauri/target/release/bundle/`.

## Scope and verification

These are packaging shells, not separate editor implementations. Both use the same WASM runtime and web UI. CI can compile the Android debug APK and validate the desktop Tauri configuration; interactive acceptance still requires installing/running the generated app on a real Android device and desktop OS. No device acceptance is claimed by a successful compile alone.
