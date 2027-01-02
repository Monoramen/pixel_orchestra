//! Меню сочинителя слева: перемотка треков, схема нынешнего, квинтовый круг, темп и стиль.
//! Открывается на прогулке кнопкой внизу или клавишей, мир и музыка при этом не останавливаются.

mod layout;
mod view;

use bevy::{
    input::{
        InputSystems,
        mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    },
    prelude::*,
    window::PrimaryWindow,
};
use bevy_seedling::prelude::{Audio, AudioTime};

use crate::{
    camera::{Corner, cursor_in_corner},
    controls::{Action, Controls},
    hud::OpenPanels,
    sequencer::Sequencer,
    song::ramon::{
        Arrangement, Tune,
        composer::{Key, Scale, Wishes},
    },
    state::GameState,
};
use layout::{PANEL, Target};

/// За столько секунд меню выезжает.
const SLIDE_SECONDS: f32 = 0.18;

#[derive(Resource, Debug, Default)]
pub struct Studio {
    is_open: bool,
    /// Насколько оно выехало, от 0 до 1.
    shown: f32,
    /// Что под курсором.
    hover: Option<Target>,
}

impl Studio {
    pub fn toggle(&mut self) {
        self.is_open = !self.is_open;
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    fn advance(&mut self, seconds: f32) {
        let step = seconds / SLIDE_SECONDS;
        let goal = f32::from(u8::from(self.is_open));
        self.shown += (goal - self.shown).clamp(-step, step);
    }

    /// На сколько точек меню ещё спрятано за левым краем окна.
    fn slide(&self) -> i32 {
        let left = 1.0 - self.shown;
        (left * left * PANEL.width() as f32).round() as i32
    }
}

/// Что нажатие меняет в выборе игрока.
fn press(target: Target, wishes: &mut Wishes) {
    match target {
        Target::Track(forward) => wishes.turn(forward),
        Target::Key(fifths, is_minor) => {
            let scale = if is_minor { Scale::Minor } else { Scale::Major };
            wishes.key = Some(Key { fifths, scale });
        }
        Target::AnyKey => wishes.key = None,
        Target::Tempo(faster) => wishes.change_tempo(faster),
        Target::AnyTempo => wishes.bpm = None,
        Target::Genre(genre) => wishes.genre = genre,
        Target::Close | Target::Panel => {}
    }
}

pub struct StudioPlugin;

impl Plugin for StudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Studio>()
            .init_resource::<Wishes>()
            .init_resource::<AccumulatedMouseScroll>()
            .add_plugins(view::ViewPlugin)
            // Раньше мира: нажатие по меню до него не доходит.
            .add_systems(
                PreUpdate,
                (use_key, use_mouse)
                    .chain()
                    .in_set(OpenPanels)
                    .after(InputSystems)
                    .run_if(in_state(GameState::Explore).and_then(has_score)),
            );
    }
}

/// Есть ли что менять. Со словами `all` и `rhodes` и на прогулке-сценарии музыка своя.
fn has_score(score: Option<Res<Arrangement>>) -> bool {
    score.is_some_and(|score| !score.is_silent())
}

fn use_key(time: Res<Time>, controls: Controls, mut studio: ResMut<Studio>) {
    if controls.just_pressed(Action::Studio) {
        studio.is_open = !studio.is_open;
    }
    studio.advance(time.delta_secs());
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn use_mouse(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    state: Res<State<GameState>>,
    scroll: Res<AccumulatedMouseScroll>,
    clock: Res<Time<Audio>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut studio: ResMut<Studio>,
    mut wishes: ResMut<Wishes>,
    mut score: ResMut<Arrangement>,
    mut sequencer: ResMut<Sequencer>,
) {
    let point = window.and_then(|window| cursor_in_corner(&window, *state.get(), Corner::TopLeft));
    let target = point.and_then(|point| Target::at(point, studio.slide()));
    studio.hover = target;
    let Some(target) = target else {
        return;
    };
    let mut pressed = None;
    if mouse.just_pressed(MouseButton::Left) {
        // Иначе герой махнул бы топором.
        mouse.reset(MouseButton::Left);
        if target == Target::Close {
            studio.is_open = !studio.is_open;
        } else {
            pressed = Some(target);
        }
    }
    // Колесо над треком или темпом крутит их. Тачпад присылает доли точек, по ним всё мелькало бы.
    if scroll.unit == MouseScrollUnit::Line && scroll.delta.y != 0.0 {
        let up = scroll.delta.y > 0.0;
        pressed = match target {
            Target::Track(_) => Some(Target::Track(up)),
            Target::Tempo(_) => Some(Target::Tempo(up)),
            _ => pressed,
        };
    }
    if let Some(target) = pressed.filter(|target| *target != Target::Panel) {
        press(target, &mut wishes);
        // Меняют сочинителя — значит, хотят его услышать.
        score.choose(Some(Tune::Composer));
        sequencer.play(clock.now().0);
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::{controls::Bindings, song::ramon::composer::Genre, state::StatePlugin};

    #[test]
    fn every_button_changes_its_own_wish() {
        let mut wishes = Wishes::default();
        press(Target::Track(true), &mut wishes);
        assert_eq!(wishes.track, 2);
        press(Target::Key(3, true), &mut wishes);
        assert_eq!(wishes.key.unwrap().letter(), "F#");
        press(Target::Genre(Some(Genre::Idm)), &mut wishes);
        press(Target::Tempo(true), &mut wishes);
        assert_eq!(wishes.genre, Some(Genre::Idm));
        assert!(wishes.bpm.is_some());
        for target in [Target::AnyKey, Target::AnyTempo, Target::Genre(None)] {
            press(target, &mut wishes);
        }
        assert_eq!(
            wishes,
            Wishes {
                track: 2,
                ..default()
            }
        );
    }

    #[test]
    fn click_starts_the_composer_and_never_reaches_the_world() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin))
            .init_resource::<Time<Audio>>()
            .init_resource::<Bindings>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Arrangement>()
            .init_resource::<Sequencer>()
            .init_resource::<Wishes>()
            .insert_resource(Studio {
                is_open: true,
                shown: 1.0,
                hover: None,
            })
            .add_systems(PreUpdate, (use_key, use_mouse).chain());
        let mut window = Window {
            resolution: crate::camera::WINDOW_SIZE.into(),
            ..default()
        };
        // В окне 1280×720 точка интерфейса — два пикселя, меню стоит у левого верхнего угла.
        let at = Target::Track(true).rect().center() * 2;
        window.set_physical_cursor_position(Some(at.as_dvec2()));
        app.world_mut().spawn((window, PrimaryWindow));
        app.insert_state(GameState::Explore);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.press(MouseButton::Left);
        app.update();
        assert_eq!(app.world().resource::<Wishes>().track, 2);
        let score = app.world().resource::<Arrangement>();
        assert_eq!(score.choice(), Some(Tune::Composer));
        assert!(app.world().resource::<Sequencer>().is_playing());
        let mouse = app.world().resource::<ButtonInput<MouseButton>>();
        assert!(!mouse.pressed(MouseButton::Left));
    }
}
