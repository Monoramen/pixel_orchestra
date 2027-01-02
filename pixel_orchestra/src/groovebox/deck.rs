//! Дорожки на прогулке: все партии сразу внизу экрана, и поверх них можно дозаписать свою.
//! Играют теми же клавишами, что в приборе, а герой в это время ходит стрелками.

mod layout;
mod view;

use bevy::{ecs::system::SystemParam, input::InputSystems, prelude::*, window::PrimaryWindow};
use bevy_seedling::prelude::{Audio, AudioTime};

use super::{
    Groovebox,
    input::{PAD_KEYS, PIANO, PlayLive, use_piano},
};
use crate::{
    camera::{Corner, cursor_in_corner},
    controls::{Action, Controls, Input},
    hud::OpenPanels,
    sequencer::Sequencer,
    song::{Song, TRACKS},
    state::GameState,
    synth::Output,
};
use layout::Target;

/// Открыты ли дорожки и что под курсором.
#[derive(Resource, Debug, Default)]
pub struct Deck {
    is_open: bool,
    hover: Option<Target>,
    /// Кнопка внизу экрана просит открыть или закрыть дорожки.
    is_asked: bool,
}

impl Deck {
    pub fn ask_to_toggle(&mut self) {
        self.is_asked = true;
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Клавиши, занятые нотами, пока дорожки открыты. Действия мира на них молчат.
    /// `W` и `A` заняты за компанию с `S` и `D`: иначе герой ходил бы только в две стороны.
    pub fn uses(&self, input: Input) -> bool {
        let Input::Key(key) = input else {
            return false;
        };
        let tools = [
            KeyCode::KeyW,
            KeyCode::KeyA,
            KeyCode::KeyR,
            KeyCode::BracketLeft,
            KeyCode::BracketRight,
            KeyCode::Backspace,
            KeyCode::Delete,
        ];
        self.is_open
            && (PIANO.contains(&key) || PAD_KEYS[..TRACKS].contains(&key) || tools.contains(&key))
    }
}

/// Дорожки открыты, и герой на прогулке.
pub fn is_open(state: Res<State<GameState>>, deck: Res<Deck>) -> bool {
    deck.is_open && *state.get() == GameState::Explore
}

/// Всё, что меняет нажатие.
#[derive(SystemParam)]
struct Studio<'w> {
    clock: Res<'w, Time<Audio>>,
    deck: ResMut<'w, Deck>,
    groovebox: ResMut<'w, Groovebox>,
    song: ResMut<'w, Song>,
    sequencer: ResMut<'w, Sequencer>,
    output: ResMut<'w, Output>,
}

impl Studio<'_> {
    fn toggle(&mut self) {
        self.deck.is_open = !self.deck.is_open;
        if self.deck.is_open {
            self.groovebox.leave_closed_pad(&self.song);
        } else {
            self.groovebox.recording = false;
            self.groovebox.release_all();
        }
    }

    fn press(&mut self, target: Target) {
        self.song.finish_turn();
        let now = self.clock.now().0;
        match target {
            Target::Close => self.toggle(),
            Target::Record => {
                self.groovebox.toggle_recording(&mut self.song);
                // Записывать можно только под музыку: по ней ноты ложатся в шаги.
                if self.groovebox.recording {
                    self.sequencer.play(now);
                }
            }
            Target::PlayStop => self.sequencer.toggle_play(now),
            Target::Undo => self.song.undo(),
            Target::Clear => {
                if self.groovebox.has_steps(&self.song) {
                    self.song.clear_track(self.groovebox.pad);
                }
            }
            Target::Octave(up) => self.groovebox.shift_octave(up),
            Target::Output => self.output.ask_next(),
            Target::Fast => self.output.switch_speed(),
            Target::Lane(track) => self.groovebox.select(&self.song, track),
            Target::Estate(track) => self.song.toggle_estate_part(track),
            Target::Panel => {}
        }
    }
}

pub struct DeckPlugin;

impl Plugin for DeckPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Deck>()
            .init_resource::<Output>()
            .add_plugins(view::ViewPlugin)
            // Раньше мира: нажатие по дорожкам до него не доходит.
            .add_systems(
                PreUpdate,
                (use_keys, use_mouse)
                    .chain()
                    .in_set(PlayLive)
                    .in_set(OpenPanels)
                    .after(InputSystems)
                    .before(use_piano)
                    .run_if(in_state(GameState::Explore)),
            )
            .add_systems(OnExit(GameState::Explore), let_go);
    }
}

fn use_keys(
    keyboard: Res<ButtonInput<KeyCode>>,
    // `Controls` тоже смотрит, открыты ли дорожки.
    mut params: ParamSet<(Controls, Studio)>,
) {
    let is_toggled = params.p0().just_pressed(Action::Deck);
    let mut studio = params.p1();
    if is_toggled || studio.deck.is_asked {
        studio.deck.is_asked = false;
        studio.toggle();
        return;
    }
    if !studio.deck.is_open {
        return;
    }
    let tools = [
        (KeyCode::KeyR, Target::Record),
        (KeyCode::Backspace, Target::Undo),
        (KeyCode::Delete, Target::Clear),
        (KeyCode::BracketLeft, Target::Octave(false)),
        (KeyCode::BracketRight, Target::Octave(true)),
    ];
    let lanes = (0..TRACKS).map(|track| (PAD_KEYS[track], Target::Lane(track)));
    for (key, target) in tools.into_iter().chain(lanes) {
        if keyboard.just_pressed(key) {
            studio.press(target);
        }
    }
}

fn use_mouse(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    state: Res<State<GameState>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut studio: Studio,
) {
    let point = window.and_then(|window| cursor_in_corner(&window, *state.get(), Corner::Bottom));
    let target = point.and_then(|point| Target::at(point, studio.deck.is_open));
    if studio.deck.hover != target {
        studio.deck.hover = target;
    }
    if let Some(target) = target
        && mouse.just_pressed(MouseButton::Left)
    {
        // Иначе герой махнул бы топором.
        mouse.reset(MouseButton::Left);
        studio.press(target);
    }
}

/// Открыли сетку, прибор или паузу: клавиши отпущены, а запись закончена.
fn let_go(deck: Res<Deck>, mut groovebox: ResMut<Groovebox>) {
    if deck.is_open {
        groovebox.recording = false;
        groovebox.release_all();
    }
}
