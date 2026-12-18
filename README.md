<p align="center"><img src="docs/icon.png" width="128" alt="Dots & Boxes icon"></p>

# Dots & Boxes

Dots & Boxes on **[Lglass](https://github.com/Ezmanw/Lglass)**, a from-scratch Rust liquid-glass renderer. On Apple's design
language the dots, strings and controls are real refracting glass driven by springs; on Windows, Linux and Android the game
looks like a native app of that platform instead.

![menu](docs/menu_apple.png)
![game](docs/game_apple.png)

## Features
* **Native look per platform (default = your OS):** Apple *Liquid Glass* on solid black or cream (macOS, iOS), *Fluent* / WinUI 3
  on Mica grey (Windows), *libadwaita* with a header bar, pills and toggle groups (Linux/GTK), and *Material 3* tonal surfaces
  (Android). Only the Apple theme uses glass; the others are flat and tonal with hairline borders, as those systems draw
  themselves. Switch in Settings. Light, dark or follow the system.
* **Your colours:** pick an accent and both player colours. On Liquid Glass they are a subtle tint; on Material 3 the accent is
  a *seed* and the whole tonal palette (surfaces, containers, text, strings) is regenerated from it, like Material You.
* **Gravity droop:** the strings are Bézier "ropes" that sag with the device's gravity (gyro/accelerometer) and swing on springs.
* **Shake to launch:** a shake or flick flings the pieces in that direction and they spring back.
* **Glass controls:** the switch thumb pops out and can be dragged; the slider thumb becomes a magnifying lens over the real
  track, so the green fill is seen *through* the glass.
* **Haptics:** a light tap for each line, a firmer one for each box and a heavy one for the end of a game or a shake
  (Android, iOS and phone browsers; a switch in Settings, hidden where the device can't do it).
* **Game:** 3×3 to 6×6 boards, vs computer (Easy / Medium / Hard; Hard solves the endgame exactly) or pass-and-play, undo,
  a game-over sheet, a Resume button if you leave a game, and a How to play sheet. Your choices are remembered between launches (app-data folder on desktop and phones, `localStorage` on the web).

## Controls
Mouse or touch to play. **Arrows / WASD** or **right-drag** tilt (desktops have no gyro); **Space** or the ⌁ button shakes;
**Esc** goes back. On phones the real sensors are used (web `DeviceMotion`, Android NDK sensors, iOS CoreMotion).

## Build
```
git clone https://github.com/Ezmanw/Lglass && git clone https://github.com/Ezmanw/LBoxes
cd LBoxes && cargo run --release
```
Web: `cargo build --release --target wasm32-unknown-unknown`, then serve `web/` with `lboxes.wasm` next to `index.html`.
Android: `cargo quad-apk build --release` (the package id must end in `lboxes`; see `Cargo.toml`).

Headless screenshots (used for everything in `docs/`):
```
xvfb-run ./target/release/lboxes --shot out.png --scene menu|game|over|icon --theme apple|fluent|gnome|m3 \
    [--light] [--sheet setup|settings] [--tilt x,y] [--colors accent,you,opponent] [--size WxH]
```
`--hold name,dx` holds a control (try `--hold t_tint,95`), `--click name` clicks one and lets the UI settle, `--tap` taps the
first free edge like a finger would, and `--use-saved` loads the settings file as a normal launch does.
The icon is rendered by the game itself: `--scene icon --size 1024x1024`, then `python3 tools/make_icons.py` writes every size.

## CI and releases
`.github/workflows/build.yml` builds **Linux (x86_64 + aarch64), Windows, macOS (universal .app), Web (+ GitHub Pages), Android
(APK) and iOS (unsigned .app)**, runs the tests, checks the arm64 library inside the APK (aarch64, exports, 16 KB page
alignment) and boots the APK on an emulator, keeping logcat and a screenshot. Pushing a `v*` tag attaches the builds to a
release. It checks out Lglass next to this repo (same branch name if it exists, else `main`).

## Status
Run and checked: Linux (software GL), headless Chromium on WebGL1, the Android x86_64 emulator, the game logic (rules, AI,
undo, settings, themes) under `cargo test`. Built in CI but not run on hardware: Windows, macOS, iOS, and the arm64 Android
libraries. The mobile sensor bridges, and the iOS safe-area (notch), are the least tested parts.

## Screens
| | |
|---|---|
| ![](docs/game_fluent.png) | ![](docs/game_gnome.png) |
| ![](docs/game_m3.png) | ![](docs/game_apple_light.png) |
| ![](docs/game_m3_green.png) | ![](docs/game_apple_green_pink.png) |
| ![](docs/settings_apple.png) | ![](docs/over_fluent.png) |
| ![](docs/slider_0.png) | ![](docs/slider_100.png) |

Fonts: Inter (OFL), Roboto (Apache-2.0).
