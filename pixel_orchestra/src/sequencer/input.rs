//! Управление сеткой: мышь, клавиатура и геймпад.

use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};
use bevy_seedling::prelude::{Audio, AudioTime};

use super::{
    Finds, Sequencer, Stroke,
    layout::{Button, TOGGLE, Target, View, step_at},
};
use crate::{
    camera::{Corner, cursor_in_corner},
    controls::{Action, Bindings, Controls, Input},
    items::Backpack,
    phrases::Phrases,
    song::{Heard, Song},
    state::{GameState, in_world},
    synth::Sounds,
    ui::contains,
};

/// Клетка, выбранная стрелками или геймпадом. Для мыши рамка не нужна.
#[derive(Resource)]
pub struct Focus {
    pub target: Target,
    pub visible: bool,
    /// Что под мышью: об этом рассказывает строка подсказки.
    pub hover: Option<Target>,
}

impl Focus {
    /// Когда дорожки сменились высотами или наоборот, рамка переходит на похожее место.
    fn follow(&mut self, view: View, track: usize) {
        self.target = match (view, self.target) {
            (View::Notes, Target::Track(_) | Target::Estate(_)) => Target::Rung(0),
            (View::Notes, Target::Cell { step, .. }) => Target::Note { rung: 0, step },
            (View::Tracks, Target::Rung(_) | Target::Button(Button::Done)) => Target::Track(track),
            (View::Tracks, Target::Note { step, .. }) => Target::Cell { track, step },
            (_, target) => target,
        };
    }
}

/// Всё, что меняет нажатие.
#[derive(SystemParam)]
struct Desk<'w> {
    clock: Res<'w, Time<Audio>>,
    backpack: Res<'w, Backpack>,
    phrases: Res<'w, Phrases>,
    sounds: ResMut<'w, Sounds>,
    song: ResMut<'w, Song>,
    sequencer: ResMut<'w, Sequencer>,
    next: ResMut<'w, NextState<GameState>>,
}

impl Desk<'_> {
    fn press(&mut self, target: Target) {
        if target == Target::Button(Button::Close) {
            self.next.set(GameState::Explore);
            return;
        }
        let finds = Finds {
            backpack: &self.backpack,
            phrases: &self.phrases,
        };
        let now = self.clock.now().0;
        let heard = self.sequencer.press(target, &mut self.song, finds, now);
        self.preview(heard);
        if self.sequencer.edited.is_some() {
            self.next.set(GameState::Groovebox);
        }
    }

    fn release(&mut self) {
        self.sequencer.release(&mut self.song);
    }

    fn toggle_loud(&mut self, target: Target) {
        let heard = self.sequencer.toggle_loud(target, &mut self.song);
        self.preview(heard);
    }

    fn preview(&mut self, heard: impl IntoIterator<Item = Heard>) {
        for heard in heard {
            self.song.preview(&heard, &mut self.sounds);
        }
    }

    /// Движение мыши с зажатой кнопкой.
    fn drag(&mut self, from: IVec2, to: IVec2) {
        match self.sequencer.stroke {
            Some(Stroke::Pull { .. }) => self.sequencer.pull(step_at(to.x), &mut self.song),
            Some(Stroke::Paint(_)) => {
                let mut heard = Vec::new();
                // Быстрое движение не должно перепрыгивать клетки.
                let steps = (to - from).abs().max_element().max(1);
                for index in 1..=steps {
                    let point = from + (to - from) * index / steps;
                    if let Some(Target::Cell { track, step }) = Target::at(point, View::Tracks) {
                        let hit = self.sequencer.paint(track, step, &mut self.song);
                        // Один и тот же звук за кадр играем один раз, иначе он прозвучит громче.
                        heard.extend(hit.filter(|hit| !heard.contains(hit)));
                    }
                }
                self.preview(heard);
            }
            None => {}
        }
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct HandleInput;

/// Кнопки, занятые в сетке, кроме общих для всех экранов. Действия мира на них молчат.
pub fn uses(input: Input) -> bool {
    match input {
        Input::Key(key) => matches!(
            key,
            KeyCode::KeyQ | KeyCode::ShiftLeft | KeyCode::ShiftRight
        ),
        Input::Pad(button) => matches!(
            button,
            GamepadButton::LeftTrigger | GamepadButton::RightTrigger | GamepadButton::RightThumb
        ),
    }
}

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bindings>()
            .insert_resource(Focus {
                target: Target::Cell { track: 0, step: 0 },
                visible: false,
                hover: None,
            })
            .add_systems(
                Update,
                (
                    (use_mouse, use_buttons, keep_focus)
                        .chain()
                        .run_if(in_state(GameState::Sequencer)),
                    toggle_grid.run_if(in_world),
                )
                    .chain()
                    .in_set(HandleInput),
            )
            .add_systems(OnEnter(GameState::Sequencer), start_editing)
            .add_systems(OnExit(GameState::Sequencer), finish_editing);
    }
}

fn toggle_grid(
    controls: Controls,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    state: Res<State<GameState>>,
    mut sequencer: ResMut<Sequencer>,
    mut next: ResMut<NextState<GameState>>,
) {
    let is_open = *state.get() == GameState::Sequencer;
    // От восьми высот `Esc` возвращает к дорожкам, а не в мир.
    if is_open && sequencer.view == View::Notes && controls.back_pressed() {
        sequencer.show_tracks();
        return;
    }
    // Кнопки в углу видны, пока открыта сетка или прибор, а с прогулки их открывает `hud`.
    let clicked = matches!(state.get(), GameState::Sequencer | GameState::Groovebox)
        && mouse.just_pressed(MouseButton::Left)
        && cursor_in_corner(&window, *state.get(), Corner::TopRight)
            .is_some_and(|point| contains(TOGGLE, point));
    let pressed = controls.just_pressed(Action::Grid) || (is_open && controls.back_pressed());
    if clicked || pressed {
        next.set(if is_open {
            GameState::Explore
        } else {
            GameState::Sequencer
        });
    }
}

fn start_editing(song: Res<Song>, mut sequencer: ResMut<Sequencer>) {
    sequencer.open(&song);
}

fn finish_editing(mut sequencer: ResMut<Sequencer>) {
    sequencer.close();
}

fn keep_focus(sequencer: Res<Sequencer>, mut focus: ResMut<Focus>) {
    focus.follow(sequencer.view, sequencer.track);
}

fn use_mouse(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    state: Res<State<GameState>>,
    mut desk: Desk,
    mut focus: ResMut<Focus>,
    mut last_point: Local<Option<IVec2>>,
) {
    let point = cursor_in_corner(&window, *state.get(), Corner::Panel);
    let target = point.and_then(|point| Target::at(point, desk.sequencer.view));
    focus.hover = target;

    if mouse.just_pressed(MouseButton::Left) {
        focus.visible = false;
        if let Some(target) = target {
            desk.press(target);
        }
    } else if mouse.pressed(MouseButton::Left)
        && let Some(to) = point
    {
        desk.drag(last_point.unwrap_or(to), to);
    }
    if mouse.just_released(MouseButton::Left) {
        desk.release();
    }
    if mouse.just_pressed(MouseButton::Right)
        && !mouse.pressed(MouseButton::Left)
        && let Some(target) = target
    {
        focus.visible = false;
        desk.toggle_loud(target);
    }
    *last_point = point;
}

fn use_buttons(
    keyboard: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut desk: Desk,
    mut focus: ResMut<Focus>,
) {
    let on_pad = |button| gamepads.iter().any(|pad| pad.just_pressed(button));
    let pressed = |keys: [KeyCode; 2], button| keyboard.any_just_pressed(keys) || on_pad(button);

    if focus.visible {
        let shift = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
            && matches!(focus.target, Target::Note { .. });
        for (keys, button, longer) in [
            (
                [KeyCode::ArrowRight, KeyCode::KeyD],
                GamepadButton::RightTrigger,
                true,
            ),
            (
                [KeyCode::ArrowLeft, KeyCode::KeyA],
                GamepadButton::LeftTrigger,
                false,
            ),
        ] {
            let by_keys = shift && keyboard.any_just_pressed(keys);
            if by_keys || on_pad(button) {
                let Desk {
                    sequencer, song, ..
                } = &mut desk;
                sequencer.stretch(focus.target, longer, song);
            }
            // Рамка остаётся на ноте, которую тянут.
            if by_keys {
                return;
            }
        }
        if keyboard.just_pressed(KeyCode::KeyQ) || on_pad(GamepadButton::RightThumb) {
            desk.toggle_loud(focus.target);
        }
    }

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
        if pressed(keys, button) {
            // Первое нажатие только показывает рамку.
            if focus.visible {
                focus.target = focus.target.neighbor(direction, desk.sequencer.view);
            }
            focus.visible = true;
        }
    }

    if pressed([KeyCode::Space, KeyCode::Enter], GamepadButton::South) {
        if !focus.visible {
            focus.visible = true;
            return;
        }
        desk.press(focus.target);
        desk.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_stays_on_what_is_shown() {
        for (from, to) in [(View::Tracks, View::Notes), (View::Notes, View::Tracks)] {
            for target in Target::all(from) {
                let mut focus = Focus {
                    target,
                    visible: true,
                    hover: None,
                };
                focus.follow(to, 4);
                assert!(Target::all(to).any(|shown| shown == focus.target));
                let now = focus.target;
                focus.follow(to, 4);
                assert_eq!(focus.target, now);
            }
        }
    }
}
