# Creative Studio Web Editor

A lightweight, responsive browser editor shipped inside the Creative Studio Engine repository.

## Run locally

Open `index.html` in a modern browser, or serve this directory with any static HTTP server:

```sh
python -m http.server 8080 --directory web
```

Then visit `http://localhost:8080`.

No package install, API key, account, backend, or build step is required.

## Included in this first application slice

- Responsive dark editor shell with canvas, tool rail, layers and inspector.
- Rectangle, ellipse, text and local image placement.
- Select and drag objects; edit names, fill, text, font size, position, size and opacity.
- Layer visibility, ordering, deletion and selection.
- Undo/redo, zoom, background colour, project JSON save/open and PNG export.
- All project data is local to the browser unless the user exports a file.

## Engine integration boundary

This first browser application slice is a working standalone UI and local SVG-backed editor. It does **not** yet call the Rust `StudioRuntime` or `SceneCanvasAdapter`: the repository does not currently expose those APIs as a browser/WASM package. The next integration change must add a versioned WASM/host bridge and route document mutations through the engine's revision-checked runtime rather than claiming this local UI state is already engine-authoritative.

The browser app intentionally has no remote upload, tracking, account or network dependency. Google Fonts are an optional visual enhancement; system fonts are used if unavailable.


## Installable browser app

The app includes a web manifest and a small same-origin service worker. On supported browsers it can be installed as a PWA on Android and desktop, and the editor shell is cached for offline launch after the first successful visit. This is a browser/PWA delivery path, not a native Android APK or native desktop package.
