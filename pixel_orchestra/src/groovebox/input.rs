//! Управление прибором: мышь, клавиатура и геймпад.

use bevy::{
    input::{InputSystems, mouse::AccumulatedMouseScroll},
    prelude::*,
    window::PrimaryWindow,
};
use bevy_seedling::prelude::{Audio, AudioTime};
use synth_engine::ParamId;

use super::{
    Finger, Groovebox, deck,
    layout::{Button, Page, SLIDER, TOGGLE, Target},
};
use crate::{
    camera::{Corner, cursor_in_corner},
    controls::{Action, Bindings, Controls, Input},
    items::Backpack,
    sequencer::{Sequencer, StepAt, step_seconds},
    song::{Song, TRACKS},
    state::{GameState, in_world},
    synth::Delay,
    ui::contains,
};

/// На столько пикселей холста надо провести мышью, чтобы пройти всю ручку.
const FULL_TURN: f32 = 70.0;

/// Последняя — для гостя.
pub const PAD_KEYS: [KeyCode; TRACKS + 1] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
];

/// Клавиши компьютера как пианино: нижний ряд — белые, над ним чёрные. Место — номер клавиши.
pub const PIANO: [KeyCode; 17] = [
    KeyCode::KeyZ,
    KeyCode::KeyS,
    KeyCode::KeyX,
    KeyCode::KeyD,
    KeyCode::KeyC,
    KeyCode::KeyV,
    KeyCode::KeyG,
    KeyCode::KeyB,
    KeyCode::KeyH,
    KeyCode::KeyN,
    KeyCode::KeyJ,
    KeyCode::KeyM,
    KeyCode::Comma,
    KeyCode::KeyL,
    KeyCode::Period,
    KeyCode::Semicolon,
    KeyCode::Slash,
];

/// Место, выбранное стрелками или геймпадом. Для мыши рамка не нужна.
#[derive(Resource)]
pub struct Focus {
    pub target: Target,
    pub visible: bool,
    /// Ручку «взяли»: стрелки крутят её, а не двигают рамку.
    pub holding: bool,
    /// Что сейчас под курсором мыши: о нём рассказывает подсказка.
    pub hover: Option<Target>,
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct HandleInput;

/// Игра вживую: раньше всего остального в кадре.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlayLive;

/// Клавиши, занятые в приборе, кроме общих для всех экранов. Действия мира на них молчат.
pub fn uses(input: Input) -> bool {
    match input {
        Input::Key(key) => {
            let tools = [KeyCode::KeyR, KeyCode::BracketLeft, KeyCode::BracketRight];
            PIANO.contains(&key) || PAD_KEYS.contains(&key) || tools.contains(&key)
        }
        Input::Pad(_) => false,
    }
}

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bindings>()
            .insert_resource(Focus {
                target: Target::Pad(0),
                visible: false,
                holding: false,
                hover: None,
            })
            .add_systems(
                Update,
                (
                    (use_mouse, use_wheel, use_buttons).run_if(in_state(GameState::Groovebox)),
                    toggle.run_if(in_world),
                )
                    .chain()
                    .in_set(HandleInput),
            )
            .add_systems(
                PreUpdate,
                use_piano
                    .in_set(PlayLive)
                    .after(InputSystems)
                    .run_if(in_state(GameState::Groovebox).or_else(deck::is_open)),
            )
            .add_systems(OnEnter(GameState::Groovebox), pick_up)
            .add_systems(OnExit(GameState::Groovebox), let_go);
    }
}

fn toggle(
    controls: Controls,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    state: Res<State<GameState>>,
    mut next: ResMut<NextState<GameState>>,
) {
    let is_open = *state.get() == GameState::Groovebox;
    // Кнопки в углу видны, пока открыта сетка или прибор, а с прогулки их открывает `hud`.
    let clicked = matches!(state.get(), GameState::Sequencer | GameState::Groovebox)
        && mouse.just_pressed(MouseButton::Left)
        && cursor_in_corner(&window, *state.get(), Corner::TopRight)
            .is_some_and(|point| contains(TOGGLE, point));
    let pressed = controls.just_pressed(Action::Groovebox) || (is_open && controls.back_pressed());
    if clicked || pressed {
        next.set(if is_open {
            GameState::Explore
        } else {
            GameState::Groovebox
        });
    }
}

fn pick_up(
    song: Res<Song>,
    mut sequencer: ResMut<Sequencer>,
    mut groovebox: ResMut<Groovebox>,
    mut focus: ResMut<Focus>,
) {
    // Карандаш в сетке открывает прибор на своей дорожке.
    if let Some(track) = sequencer.take_edited() {
        groovebox.select_silently(track);
        groovebox.open_page(Page::Sound);
        focus.target = Target::Pad(track);
    }
    groovebox.leave_closed_pad(&song);
}

fn let_go(mut song: ResMut<Song>, mut groovebox: ResMut<Groovebox>, mut focus: ResMut<Focus>) {
    song.finish_turn();
    groovebox.stroke = None;
    groovebox.release_all();
    focus.holding = false;
}

/// Слышимый шаг и сколько его уже прошло. `heard` — момент, который слышен сейчас.
pub fn current_step(sequencer: &Sequencer, heard: f64) -> Option<(StepAt, f64)> {
    let step = sequencer.current()?;
    let passed = (heard - step.seconds) / step_seconds(step.bpm);
    Some((step, passed))
}

/// Нажатие на всё, кроме ручек: их крутят, а не нажимают.
fn press(
    target: Target,
    groovebox: &mut Groovebox,
    song: &mut Song,
    sequencer: &mut Sequencer,
    backpack: &Backpack,
    now: f64,
    heard: f64,
) {
    song.finish_turn();
    match target {
        Target::Knob(slot) => groovebox.show(groovebox.page.params()[slot]),
        Target::Volume => groovebox.show(ParamId::Level),
        Target::Tab(page) => groovebox.open_page(page),
        Target::Machine(forward) => {
            groovebox.change_machine(song, forward, sequencer.is_playing());
        }
        Target::Sound(forward) => {
            groovebox.change_sound(song, backpack, forward, sequencer.is_playing());
        }
        Target::Family(family) => groovebox.open_family(song, family),
        Target::Key(_) | Target::Fret(..) => {
            press_note(target, groovebox, song, current_step(sequencer, heard));
        }
        Target::Model(index) => {
            groovebox.press_model(song, index, current_step(sequencer, heard));
        }
        Target::Chord(root) => groovebox.choose_chord(song, root, sequencer.is_playing()),
        Target::Quality => groovebox.change_quality(song, sequencer.is_playing()),
        Target::Strum(up) => groovebox.strum(song, groovebox.pad, up),
        Target::PutGuitar => groovebox.put_guitar(song, sequencer.is_playing()),
        Target::Octave(up) => groovebox.shift_octave(up),
        Target::Pad(pad) => groovebox.press_pad(song, backpack, pad, sequencer.is_playing()),
        Target::Step(step) => groovebox.start_stroke(song, step, sequencer.is_playing()),
        Target::Button(Button::PlayStop) => sequencer.toggle_play(now),
        Target::Button(Button::Slower) => sequencer.slower(),
        Target::Button(Button::Faster) => sequencer.faster(),
        Target::Button(Button::Undo) => song.undo(),
        Target::Button(Button::Clear) => song.clear_track(groovebox.pad),
        Target::Button(Button::Record) => groovebox.toggle_recording(song),
    }
}

/// Клавиша пианино или лад под мышью.
fn press_note(
    target: Target,
    groovebox: &mut Groovebox,
    song: &mut Song,
    current: Option<(StepAt, f64)>,
) {
    match target {
        Target::Key(key) => groovebox.press_key(song, Finger::Mouse, key, current),
        Target::Fret(string, fret) => groovebox.press_fret(song, string, fret, current),
        _ => {}
    }
}

/// Положение ползунка громкости под курсором.
fn slide(point: IVec2) -> f32 {
    (point.x - SLIDER.min.x) as f32 / (SLIDER.width() - 1) as f32
}

/// Ручка, которую тянут мышью.
struct Drag {
    param: ParamId,
    from_y: i32,
    from_position: f32,
}

/// Что было с мышью в прошлом кадре.
#[derive(Default)]
struct Hand {
    drag: Option<Drag>,
    point: Option<IVec2>,
    /// Клавиша или лад под курсором.
    note: Option<Target>,
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn use_mouse(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    state: Res<State<GameState>>,
    clock: Res<Time<Audio>>,
    delay: Res<Delay>,
    backpack: Res<Backpack>,
    mut groovebox: ResMut<Groovebox>,
    mut song: ResMut<Song>,
    mut sequencer: ResMut<Sequencer>,
    mut focus: ResMut<Focus>,
    mut hand: Local<Hand>,
) {
    let point = cursor_in_corner(&window, *state.get(), Corner::Panel);
    let target = point.and_then(|point| Target::at(point, groovebox.panel(&song)));
    let playing = sequencer.is_playing();
    if focus.hover != target {
        focus.hover = target;
    }

    if !mouse.pressed(MouseButton::Left) {
        hand.drag = None;
        groovebox.stroke = None;
        groovebox.release_key(Finger::Mouse);
    }
    if mouse.just_pressed(MouseButton::Left) {
        focus.visible = false;
        focus.holding = false;
        if let (Some(target), Some(point)) = (target, point) {
            press(
                target,
                &mut groovebox,
                &mut song,
                &mut sequencer,
                &backpack,
                clock.now().0,
                delay.heard(&clock),
            );
            hand.drag = target.param(groovebox.page).map(|param| Drag {
                param,
                from_y: point.y,
                from_position: groovebox.position(&song, param),
            });
        }
    } else if let (Some(drag), Some(point)) = (&hand.drag, point) {
        let position = if drag.param == ParamId::Level {
            slide(point)
        } else {
            drag.from_position + (drag.from_y - point.y) as f32 / FULL_TURN
        };
        groovebox.turn(&mut song, drag.param, position, playing);
    } else if groovebox.held.iter().any(|h| h.finger == Finger::Mouse) {
        // Мышь скользит по клавишам и струнам, не отпуская кнопку.
        if let Some(note) = target.filter(|target| target.is_note())
            && hand.note != target
        {
            let now = current_step(&sequencer, delay.heard(&clock));
            press_note(note, &mut groovebox, &mut song, now);
        }
    } else if let (Some(_), Some(to)) = (groovebox.stroke, point) {
        // Быстрое движение не должно перепрыгивать шаги.
        let from = hand.point.unwrap_or(to);
        let panel = groovebox.panel(&song);
        let count = (to - from).abs().max_element().max(1);
        for index in 1..=count {
            let point = from + (to - from) * index / count;
            if let Some(Target::Step(step)) = Target::at(point, panel) {
                groovebox.paint(&mut song, step);
            }
        }
    }
    hand.point = point;
    hand.note = target.filter(|target| target.is_note());
}

/// Колесо крутит ручку под курсором, правая кнопка возвращает её на место.
fn use_wheel(
    mouse: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Single<&Window, With<PrimaryWindow>>,
    state: Res<State<GameState>>,
    mut groovebox: ResMut<Groovebox>,
    mut song: ResMut<Song>,
    sequencer: Res<Sequencer>,
) {
    let panel = groovebox.panel(&song);
    let target = cursor_in_corner(&window, *state.get(), Corner::Panel)
        .and_then(|point| Target::at(point, panel));
    let page = groovebox.page;
    let Some(param) = target.and_then(|target| target.param(page)) else {
        return;
    };
    if scroll.delta.y != 0.0 {
        groovebox.nudge(
            &mut song,
            param,
            scroll.delta.y.signum(),
            sequencer.is_playing(),
        );
    }
    if mouse.just_pressed(MouseButton::Right) {
        groovebox.reset(&mut song, param, sequencer.is_playing());
    }
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn use_buttons(
    keyboard: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    clock: Res<Time<Audio>>,
    delay: Res<Delay>,
    backpack: Res<Backpack>,
    mut groovebox: ResMut<Groovebox>,
    mut song: ResMut<Song>,
    mut sequencer: ResMut<Sequencer>,
    mut focus: ResMut<Focus>,
) {
    for (pad, key) in PAD_KEYS.into_iter().enumerate() {
        if keyboard.just_pressed(key) {
            groovebox.select(&song, pad);
        }
    }

    if keyboard.just_pressed(KeyCode::KeyR) {
        groovebox.toggle_recording(&mut song);
    }
    for (key, up) in [(KeyCode::BracketLeft, false), (KeyCode::BracketRight, true)] {
        if keyboard.just_pressed(key) {
            groovebox.shift_octave(up);
        }
    }

    // Буквы пианино играют ноты, а не двигают рамку.
    let panel = groovebox.panel(&song);
    let pressed = |keys: [KeyCode; 2], button: GamepadButton| {
        let letter = PIANO.contains(&keys[1]);
        let keys = if letter { [keys[0]; 2] } else { keys };
        keyboard.any_just_pressed(keys) || gamepads.iter().any(|pad| pad.just_pressed(button))
    };
    let moves = [
        (
            [KeyCode::ArrowLeft, KeyCode::KeyA],
            GamepadButton::DPadLeft,
            IVec2::NEG_X,
        ),
        (
            [KeyCode::ArrowRight, KeyCode::KeyD],
            GamepadButton::DPadRight,
            IVec2::X,
        ),
        (
            [KeyCode::ArrowUp, KeyCode::KeyW],
            GamepadButton::DPadUp,
            IVec2::NEG_Y,
        ),
        (
            [KeyCode::ArrowDown, KeyCode::KeyS],
            GamepadButton::DPadDown,
            IVec2::Y,
        ),
    ];
    for (keys, button, direction) in moves {
        if !pressed(keys, button) {
            continue;
        }
        if let (true, Some(param)) = (focus.holding, focus.target.param(groovebox.page)) {
            let up = (direction.x - direction.y) as f32;
            groovebox.nudge(&mut song, param, up, sequencer.is_playing());
        } else if focus.visible {
            focus.target = focus.target.neighbor(direction, panel);
        }
        // Первое нажатие только показывает рамку.
        focus.visible = true;
    }

    // Вкладки меняют середину прибора, рамка не должна остаться на том, чего уже нет.
    if !Target::all(panel).any(|target| target == focus.target) {
        focus.target = Target::Family(panel.family);
    }

    if pressed([KeyCode::Space, KeyCode::Enter], GamepadButton::South) {
        if !focus.visible {
            focus.visible = true;
            return;
        }
        focus.holding = !focus.holding && focus.target.param(groovebox.page).is_some();
        press(
            focus.target,
            &mut groovebox,
            &mut song,
            &mut sequencer,
            &backpack,
            clock.now().0,
            delay.heard(&clock),
        );
        groovebox.stroke = None;
    }
}

/// Ноты с клавиатуры компьютера. Клавиша звучит, пока её держат.
pub fn use_piano(
    keyboard: Res<ButtonInput<KeyCode>>,
    clock: Res<Time<Audio>>,
    delay: Res<Delay>,
    mut groovebox: ResMut<Groovebox>,
    mut song: ResMut<Song>,
    sequencer: Res<Sequencer>,
) {
    for (index, key) in PIANO.into_iter().enumerate() {
        if keyboard.just_pressed(key) {
            let now = current_step(&sequencer, delay.heard(&clock));
            groovebox.press_key(&mut song, Finger::Keyboard(key), index, now);
        }
        if keyboard.just_released(key) {
            groovebox.release_key(Finger::Keyboard(key));
        }
    }
}
