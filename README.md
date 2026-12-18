# Dots & Boxes — liquid glass edition

Dots & Boxes built on **[Lglass](https://github.com/Ezmanw/Lglass)**, a from-scratch Rust liquid-glass renderer.
Every dot, line, tile, button, toggle, slider and sheet is a real piece of refracting glass driven by springs.

![menu](docs/menu_apple.png)
![game](docs/game_apple.png)

## Features
* **Each platform looks like itself (default = your OS):** Apple *Liquid Glass* on solid black / cream (macOS, iOS),
  *Fluent* / WinUI 3 on Mica grey (Windows), *libadwaita* with a header bar, pills and toggle groups (Linux/GTK),
  *Material 3* tonal surfaces with pill buttons (Android). Only the Apple theme uses glass; the others are drawn the way
  those systems draw themselves — flat, hairline borders, almost no shadow. Switch in Settings. Light / dark / system.
* **Liquid Glass replica:** SDF bezel, convex-squircle surface, Snell's-law refraction, `|n·L|` rim light with saturated highlight —
  following the publicly documented models (kube.io, others). Apple's shader itself is not public.
* **Gravity droop:** the lines are Bézier "ropes" that sag with the device's gravity (gyro/accelerometer) and swing on springs.
* **Shake to launch:** a shake/flick flings tiles, dots and lines in that direction and they spring back.
* **Springs everywhere:** press-grow, velocity stretch on the segmented thumb / turn bubble, bouncy tile pops, M3 shape morph.
* **Game:** 3×3 – 6×6 boards, vs computer (Easy / Medium / Hard — Hard solves the endgame exactly) or pass-and-play, undo, game-over sheet.

## Controls
mouse / touch to play · **arrows / WASD** or **right-drag** = virtual tilt (desktop has no gyro) · **Space** or the ⌁ button = shake · **Esc** = back.
On phones the real sensors are used (web `DeviceMotion`, Android NDK sensors, iOS CoreMotion).

## Build
```
git clone https://github.com/Ezmanw/Lglass && git clone https://github.com/Ezmanw/LBoxes
cd LBoxes && cargo run --release
```
Web: `cargo build --release --target wasm32-unknown-unknown`, then serve `web/` with `lboxes.wasm` next to `index.html`.
Headless screenshots: `xvfb-run ./target/release/lboxes --shot out.png --scene menu|game|over --theme apple|fluent|gnome|m3 [--light] [--sheet setup|settings] [--tilt x,y] [--size WxH]`.

## CI / releases
`.github/workflows/build.yml` builds **Linux (x86_64 + aarch64), Windows, macOS (universal .app), Web (+GitHub Pages), Android (APK), iOS (unsigned .app)**
and attaches them to a GitHub Release on `v*` tags. It checks out Lglass next to this repo (same branch name if it exists, else `main`).

## Status
Verified locally: Linux native (software GL), web build running in headless Chromium/WebGL1, game-logic tests.
Written but not yet run on real hardware/CI: Windows, macOS, Android and iOS builds, and the mobile sensor bridges.

## Screens
| | |
|---|---|
| ![](docs/game_fluent.png) | ![](docs/game_gnome.png) |
| ![](docs/game_m3.png) | ![](docs/game_apple_light.png) |
| ![](docs/settings_apple.png) | ![](docs/settings_gnome.png) |
| ![](docs/over_fluent.png) | ![](docs/phone_apple.png) |

Fonts: Inter (OFL), Roboto (Apache-2.0).
