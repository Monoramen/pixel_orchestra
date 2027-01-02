//! Подпись внизу экрана: какой такт и из каких нот аккорд, который слышно.

use bevy::{math::IRect, prelude::*};

use super::Concert;
use crate::{
    camera::{Corner, Screen, UiCamera},
    groovebox::note_class,
    state::GameState,
    ui::{Canvas, UI_Z, panel, picture, rect, repaint},
};

const AREA: IRect = rect(85, 153, 150, 23);

#[derive(Component)]
struct Caption;

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn_caption)
            .add_systems(PostUpdate, redraw);
    }
}

fn spawn_caption(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let caption = picture(&mut images, Canvas::new(AREA), UI_Z);
    commands.entity(*camera).with_children(|screen| {
        screen
            .spawn(Corner::Bottom)
            .with_child((Caption, caption, Visibility::Hidden));
    });
}

fn redraw(
    (state, screen): (Res<State<GameState>>, Res<Screen>),
    concert: Res<Concert>,
    caption: Option<Single<(&Sprite, &mut Visibility), With<Caption>>>,
    mut images: ResMut<Assets<Image>>,
    mut drawn: Local<Option<((usize, usize), i32)>>,
) {
    let Some((sprite, mut visibility)) = caption.map(Single::into_inner) else {
        return;
    };
    let heard = concert.heard.filter(|_| *state.get() == GameState::Explore);
    visibility.set_if_neq(if heard.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    let unit = screen.density();
    let scene = heard.map(|heard| (heard, unit));
    if scene.is_none() || scene == *drawn {
        return;
    }
    if let (Some((bar, step)), Some(mut image)) = (heard, images.get_mut(&sprite.image)) {
        *drawn = scene;
        repaint(&mut image, draw(&concert, bar, step, unit).into_sheet());
    }
}

pub(super) fn draw(concert: &Concert, bar: usize, step: usize, unit: i32) -> Canvas {
    let chord = concert.score.chord(bar, step);
    let mut canvas = Canvas::dense(AREA, unit);
    panel(&mut canvas, AREA);
    let middle = AREA.center().x;
    let count = concert.score.len();
    let title = format!("Родес, такт {}/{count}", bar % count + 1);
    canvas.text_centered(middle, AREA.min.y + 5, &title, 't');
    let names = std::iter::once(&chord.bass).chain(&chord.voices);
    let names: Vec<_> = names.map(|key| note_class(*key)).collect();
    canvas.text_centered(middle, AREA.min.y + 13, &names.join("  "), 'w');
    canvas
}
