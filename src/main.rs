#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

pub mod app;
pub mod board;
pub mod game;
pub mod haptics;
pub mod sensors;
mod store;
pub mod theme;
pub mod ui;

use lglass::miniquad::{conf, start};

/// Parse `--shot file.png --scene menu|game|over|setup|settings --theme apple|fluent|gnome|m3 --light --size WxH --tilt x,y`
fn parse_args() -> app::ShotCfg {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|s| s == k).and_then(|i| a.get(i + 1).cloned());
    let mut cfg = app::ShotCfg { frames: 150, size: (1100, 760), ..Default::default() };
    cfg.path = get("--shot");
    if let Some(f) = get("--frames").and_then(|x| x.parse().ok()) {
        cfg.frames = f;
    }
    cfg.scene = get("--scene").unwrap_or_default();
    cfg.sheet = get("--sheet").unwrap_or_default();
    cfg.light = a.iter().any(|s| s == "--light");
    cfg.tap = a.iter().any(|s| s == "--tap");
    cfg.click = get("--click");
    cfg.use_saved = a.iter().any(|s| s == "--use-saved");
    if let Some(h) = get("--hold") {
        let mut it = h.split(',');
        if let (Some(n), Some(dx)) = (it.next(), it.next().and_then(|x| x.parse::<f32>().ok())) {
            cfg.hold = Some((n.to_string(), dx));
        }
    }
    cfg.theme = get("--theme").and_then(|t| match t.as_str() {
        "apple" | "glass" => Some(lglass::Platform::Apple),
        "fluent" => Some(lglass::Platform::Fluent),
        "gnome" | "gtk" => Some(lglass::Platform::Gnome),
        "m3" | "material" => Some(lglass::Platform::Material3),
        _ => None,
    });
    if let Some(sz) = get("--size") {
        let mut it = sz.split('x');
        if let (Some(w), Some(h)) = (it.next().and_then(|x| x.parse().ok()), it.next().and_then(|x| x.parse().ok())) {
            cfg.size = (w, h);
        }
    }
    if let Some(c) = get("--colors") {
        let v: Vec<Option<usize>> = c.split(',').map(|x| x.parse::<usize>().ok()).collect();
        if v.len() == 3 {
            cfg.colors = Some([v[0], v[1], v[2]]);
        }
    }
    if let Some(t) = get("--tilt") {
        let v: Vec<f32> = t.split(',').filter_map(|x| x.parse().ok()).collect();
        if v.len() == 2 {
            cfg.tilt = Some([v[0], v[1]]);
        }
    }
    cfg
}

fn run() {
    let cfg = parse_args();
    let conf = conf::Conf {
        window_title: "Dots & Boxes".into(),
        window_width: cfg.size.0,
        window_height: cfg.size.1,
        high_dpi: true,
        sample_count: 1,
        window_resizable: true,
        platform: conf::Platform { apple_gfx_api: conf::AppleGfxApi::OpenGl, ..Default::default() },
        icon: Some(conf::Icon {
            small: *include_bytes!("../assets/icon/rgba16.bin"),
            medium: *include_bytes!("../assets/icon/rgba32.bin"),
            big: *include_bytes!("../assets/icon/rgba64.bin"),
        }),
        ..Default::default()
    };
    start(conf, move || Box::new(app::App::new(cfg.clone())));
}

fn main() {
    run();
}
