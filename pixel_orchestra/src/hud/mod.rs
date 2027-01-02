//! Кнопки на прогулке: ряд внизу открывает сочинителя, грувбокс, сетку и дорожки,
//! столбик справа — настройку мира, звук и паузу. Под мини-картой табличка с именем места.

mod layout;
mod view;

use bevy::{ecs::system::SystemParam, input::InputSystems, prelude::*, window::PrimaryWindow};

use crate::{
    camera::{Corner, cursor_in_corner},
    controls::{Bindings, key_label},
    groovebox::Deck,
    scene::Walk,
    sidebar::Sidebar,
    song::ramon::Arrangement,
    state::GameState,
    studio::Studio,
    synth::Mute,
    ui::contains,
};
use layout::{Button, Plank, column_at, row};

/// Панели, которые выезжают поверх кнопок: они забирают нажатие первыми.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct OpenPanels;

/// Кнопка под курсором.
#[derive(Resource, Debug, Default)]
struct Hover(Option<Button>);

/// Идёт ли что-то, под чем ряд внизу не нужен: открыты дорожки, задание прогулки или концерт.
pub fn is_bottom_free(deck: Option<&Deck>, walk: Option<&Walk>) -> bool {
    !deck.is_some_and(Deck::is_open) && !walk.is_some_and(Walk::is_busy)
}

/// Что сейчас открыто и какие кнопки видны.
#[derive(SystemParam)]
struct Shown<'w> {
    bindings: Res<'w, Bindings>,
    deck: Option<Res<'w, Deck>>,
    walk: Option<Res<'w, Walk>>,
    score: Option<Res<'w, Arrangement>>,
}

impl Shown<'_> {
    fn row(&self) -> Vec<Plank> {
        if !is_bottom_free(self.deck.as_deref(), self.walk.as_deref()) {
            return Vec::new();
        }
        // Сочинителя нет, пока музыку пишет не он.
        let has_studio = self.score.as_ref().is_some_and(|score| !score.is_silent());
        let buttons = Button::ROW.into_iter();
        row(
            buttons.filter(|button| has_studio || *button != Button::Studio),
            |action| key_label(self.bindings.key(action)).unwrap_or("-"),
        )
    }

    /// На концерте и в задании паузы нет: `Esc` там закрывает само задание.
    fn has_column(&self) -> bool {
        !self.walk.as_ref().is_some_and(|walk| walk.is_busy())
    }
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hover>()
            .init_resource::<Bindings>()
            .init_resource::<Studio>()
            .init_resource::<Sidebar>()
            .init_resource::<Deck>()
            .init_resource::<Mute>()
            .add_plugins(view::ViewPlugin)
            // Раньше мира: нажатие по кнопке до него не доходит.
            .add_systems(
                PreUpdate,
                use_mouse
                    .after(InputSystems)
                    .after(OpenPanels)
                    .run_if(in_state(GameState::Explore)),
            )
            .add_systems(OnExit(GameState::Explore), |mut hover: ResMut<Hover>| {
                hover.0 = None;
            });
    }
}

/// Всё, что открывают кнопки.
#[derive(SystemParam)]
struct Desk<'w> {
    studio: ResMut<'w, Studio>,
    sidebar: ResMut<'w, Sidebar>,
    deck: ResMut<'w, Deck>,
    mute: ResMut<'w, Mute>,
    next: ResMut<'w, NextState<GameState>>,
}

impl Desk<'_> {
    fn press(&mut self, button: Button) {
        match button {
            Button::Studio => self.studio.toggle(),
            Button::World => self.sidebar.toggle(),
            Button::Deck => self.deck.ask_to_toggle(),
            Button::Sound => self.mute.0 = !self.mute.0,
            Button::Groovebox => self.next.set(GameState::Groovebox),
            Button::Grid => self.next.set(GameState::Sequencer),
            Button::Pause => self.next.set(GameState::Paused),
        }
    }
}

fn use_mouse(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    state: Res<State<GameState>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut params: ParamSet<(Shown, Desk)>,
    mut hover: ResMut<Hover>,
) {
    let Some(window) = window else {
        return;
    };
    let at = |corner| cursor_in_corner(&window, *state.get(), corner);
    let shown = params.p0();
    let in_row = at(Corner::Bottom).and_then(|point| {
        let mut planks = shown.row().into_iter();
        planks
            .find(|plank| contains(plank.area, point))
            .map(|plank| plank.button)
    });
    let in_column = at(Corner::TopRight)
        .filter(|_| shown.has_column())
        .and_then(column_at);
    let button = in_column.or(in_row);
    if hover.0 != button {
        hover.0 = button;
    }
    if let Some(button) = button
        && mouse.just_pressed(MouseButton::Left)
    {
        // Иначе герой махнул бы топором.
        mouse.reset(MouseButton::Left);
        params.p1().press(button);
    }
}

#[cfg(test)]
mod tests;
