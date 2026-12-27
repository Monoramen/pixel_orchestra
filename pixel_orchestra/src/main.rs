// В релизной сборке не показываем консоль позади игры.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::hash::{BuildHasher, RandomState};

use bevy::prelude::*;
use pixel_orchestra::{
    GamePlugin,
    art::{skin::Skin, style::Style},
    camera::{MIN_WINDOW_SIZE, WINDOW_SIZE},
    save,
    weather::{Season, Weather},
};

fn main() -> AppExit {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Пиксельный Оркестр".into(),
                    resolution: WINDOW_SIZE.into(),
                    resize_constraints: WindowResizeConstraints {
                        min_width: MIN_WINDOW_SIZE.x as f32,
                        min_height: MIN_WINDOW_SIZE.y as f32,
                        ..default()
                    },
                    ..default()
                }),
                ..default()
            }),
    )
    .add_plugins(GamePlugin {
        seed: seed(),
        // `cargo run -- all`
        all_found: std::env::args().any(|word| matches!(word.as_str(), "all" | "ambient")),
        // `cargo run -- rhodes`
        rhodes: std::env::args().any(|word| word == "rhodes"),
        // `cargo run -- rain`
        weather: std::env::args().find_map(|word| Weather::from_word(&word)),
        // `cargo run -- autumn`
        season: std::env::args().find_map(|word| Season::from_word(&word)),
        // `cargo run -- painted`
        style: std::env::args().find_map(|word| Style::from_word(&word)),
        // `cargo run -- minstrel`
        skin: std::env::args().find_map(|word| Skin::from_word(&word)),
        save_folder: save::default_folder(),
    })
    .run()
}

/// Каждый запуск со своим номером.
fn seed() -> u32 {
    (RandomState::new().hash_one(0) % 1_000_000) as u32
}
