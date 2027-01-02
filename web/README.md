# Creative Studio Web Editor

A lightweight, responsive browser editor shipped inside the Creative Studio Engine repository.

## Run locally

Build the Rust/WASM runtime once with the checked-in script (Rust, the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` are required), then serve this directory from localhost (ES modules and WebAssembly are not available from `file://` URLs):

```sh
# From the repository root
sh web/build-wasm.sh
python -m http.server 8080 --directory web
```

Then visit `http://localhost:8080`.

No JavaScript package manager, API key, account or backend is required. The Rust/WASM build is required for engine-backed editing.

## Included in this first application slice

- Responsive dark editor shell with canvas, tool rail, layers and inspector.
- Rectangle, ellipse, text and local image placement.
- Select and drag objects; edit names, fill, text, font size, position, size and opacity.
- Layer visibility, ordering, deletion and selection.
- Undo/redo, zoom, background colour, native `.nvcs` save/open, legacy `.novaris.json` import and PNG export.
- All project data is local to the browser unless the user exports a file.

## Rust runtime integration

The browser editor loads the generated `wasm-api` package through `engine-bridge.js`. Shape, ellipse, text and image creation; transforms; geometry; text content and size; fill; layer names; visibility; selection; ordering; deletion; and native project persistence are routed to the revisioned Rust `StudioRuntime`. The browser keeps transient pointer/history state for responsive interaction and reconciles committed edits into the runtime. Native `.nvcs` files use the engine's versioned archive; legacy `.novaris.json` files can still be imported.

The browser app intentionally has no remote upload, tracking or account dependency. Google Fonts are an optional visual enhancement; system fonts are used if unavailable.


## Installable browser app

The app includes a web manifest and a small same-origin service worker. On supported browsers it can be installed as a PWA on Android and desktop, and the editor shell is cached for offline launch after the first successful visit. This is a browser/PWA delivery path, not a native Android APK or native desktop package.

## Rust runtime bridge

The repository now exposes an optional `wasm-api` feature through `src/wasm_api.rs`, plus a typed browser adapter in `engine-bridge.js`. Build the generated package from the repository root:

```sh
sh web/build-wasm.sh
```

This requires `wasm-pack` and a Rust toolchain with the `wasm32-unknown-unknown` target. The facade exposes revision-checked scene creation, selection, transforms, visibility/lock/opacity, text/fill/geometry edits, resource access and the native versioned project archive.

The Web UI-to-runtime command path is implemented. Full browser interaction tests, Android/Desktop native packaging, and physical-device acceptance remain open Stage 4 release checks.


Canvas selection supports corner resizing with pointer drag or keyboard arrow keys; hold Shift for larger keyboard steps. Layer selection is keyboard operable with Enter or Space. The browser CI smoke test covers these interactions alongside native project image round-tripping.
