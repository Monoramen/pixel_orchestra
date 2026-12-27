//! Замер плавности: герой сам бежит по миру, а в конце печатается, сколько длились кадры.
//! Настройки игрока не читаются и не меняются.
//!
//!     cargo run --example run_speed            # усадьба
//!     cargo run --example run_speed -- 42      # лес, номер мира
//!     cargo run --example run_speed -- painted # вариант 2

use std::time::Duration;

use bevy::{
    prelude::*,
    window::PresentMode,
    winit::{UpdateMode, WinitSettings},
};
use pixel_orchestra::{
    GamePlugin,
    art::style::Style,
    camera::FullScreen,
    player::Player,
    state::GameState,
    synth::Loudness,
    weather::Weather,
    world::{Ramon, chunk_of, tile_at},
};

/// Первые секунды собираются шейдеры, их не считаем. Потом герой стоит, потом бежит.
const WARM_UP: f32 = 4.0;
const STAND: f32 = 4.0;
const RUN: f32 = 22.0;
/// Кадр длиннее уже виден как рывок при 60 кадрах в секунду.
const SMOOTH: f32 = 1000.0 / 60.0;

#[derive(Resource, Default)]
struct Runner {
    seconds: f32,
    standing: Vec<f32>,
    running: Vec<f32>,
    /// В какую сторону бежит, где был при последней проверке и когда она была.
    way: usize,
    last: (Vec2, f32),
    chunks: std::collections::HashSet<IVec2>,
}

fn main() -> AppExit {
    let word = |wanted: &str| std::env::args().any(|word| word == wanted);
    let number = std::env::args().find_map(|word| word.parse::<u32>().ok());
    let mut app = App::new();
    if number.is_none() {
        app.insert_resource(Ramon);
    }
    let mut quiet = Loudness::default();
    quiet.set(0);
    let window = Window {
        title: "Замер плавности".into(),
        resolution: UVec2::new(1280, 720).into(),
        present_mode: PresentMode::AutoNoVsync,
        ..default()
    };
    app.insert_resource(FullScreen(false))
        .insert_resource(quiet)
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::Continuous,
        })
        .init_resource::<Runner>()
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                }),
        )
        .add_plugins(GamePlugin {
            seed: number.unwrap_or(1),
            all_found: false,
            rhodes: false,
            season: None,
            weather: std::env::args()
                .find_map(|word| Weather::from_word(&word))
                .or(Some(Weather::Clouds)),
            style: Some(if word("painted") {
                Style::Painted
            } else {
                Style::Classic
            }),
            skin: None,
            save_folder: None,
        })
        .add_systems(PreUpdate, run.after(bevy::input::InputSystems))
        .run()
}

fn run(
    time: Res<Time<Real>>,
    state: Res<State<GameState>>,
    player: Option<Single<&Player>>,
    mut next: ResMut<NextState<GameState>>,
    mut keyboard: ResMut<ButtonInput<KeyCode>>,
    mut runner: ResMut<Runner>,
    mut exit: MessageWriter<AppExit>,
) {
    const WAYS: [KeyCode; 4] = [
        KeyCode::ArrowRight,
        KeyCode::ArrowUp,
        KeyCode::ArrowLeft,
        KeyCode::ArrowDown,
    ];
    let Some(player) = player else { return };
    if *state.get() == GameState::Menu {
        next.set(GameState::Explore);
        return;
    }
    let runner = &mut *runner;
    let frame = time.delta().min(Duration::from_secs(1)).as_secs_f32();
    runner.seconds += frame;
    let place = player.pixel_position();
    match runner.seconds - WARM_UP {
        ..0.0 => return,
        seconds if seconds < STAND => {
            runner.standing.push(frame * 1000.0);
            return;
        }
        seconds if seconds > STAND + RUN => {
            println!("чанков пройдено: {}", runner.chunks.len());
            report("стоит", &mut runner.standing);
            report("бежит", &mut runner.running);
            exit.write(AppExit::Success);
            return;
        }
        _ => runner.running.push(frame * 1000.0),
    }
    runner.chunks.insert(chunk_of(tile_at(place)));
    // Упёрся — поворачивает.
    if runner.seconds - runner.last.1 > 0.5 {
        if runner.last.0.distance(place) < 12.0 {
            runner.way = (runner.way + 1) % WAYS.len();
        }
        runner.last = (place, runner.seconds);
    }
    for (index, key) in WAYS.into_iter().enumerate() {
        if index == runner.way {
            keyboard.press(key);
        } else {
            keyboard.release(key);
        }
    }
}

fn report(name: &str, frames: &mut [f32]) {
    frames.sort_by(f32::total_cmp);
    let part = |part: f32| frames[((frames.len() - 1) as f32 * part) as usize];
    let slow = frames.iter().filter(|frame| **frame > SMOOTH).count();
    println!(
        "{name}: кадров {}, середина {:.1} мс, 99 % {:.1} мс, самый долгий {:.1} мс, длиннее {SMOOTH:.1} мс: {slow}",
        frames.len(),
        part(0.5),
        part(0.99),
        part(1.0),
    );
}
