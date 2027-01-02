//! Показ выбора прогулки: окошко с карточками поверх главного экрана, перерисовывается каждый кадр.

use bevy::prelude::*;

use super::{
    Places,
    layout::{ABOUT_Y, Button, NAME_Y, PICTURE, Place, TITLE, moved},
};
use crate::{
    art::{pixels::PixelSheet, sources::decode},
    camera::{Screen, UiCamera},
    state::GameState,
    ui::{
        Canvas, Print, Tone, UI_Z, card_plate, draw_close, picture, rect, repaint, shade,
        small_plank, window,
    },
    world::Location,
};

/// Выше главного экрана, как и настройки.
const PLACES_Z: f32 = UI_Z + 30.0;

#[derive(Component)]
struct PlacesScreen;

#[derive(Component)]
struct PlacesPicture;

/// Открытки, по одной на место из [`Cards::all`].
#[derive(Resource)]
struct Stage([PixelSheet; 2]);

fn postcard(place: Place) -> PixelSheet {
    decode(match place {
        Place::Free(Location::Ramon) => include_bytes!("../../assets/places/estate.png"),
        Place::Windows => include_bytes!("../../assets/places/windows.png"),
    })
}

impl Stage {
    fn new() -> Self {
        Self([Place::Free(Location::Ramon), Place::Windows].map(postcard))
    }
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Places), show)
            .add_systems(OnExit(GameState::Places), hide)
            .add_systems(PostUpdate, redraw.run_if(in_state(GameState::Places)));
    }
}

fn spawn_view(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    commands.insert_resource(Stage::new());
    commands.entity(*camera).with_children(|parent| {
        parent
            .spawn((
                PlacesScreen,
                Transform::from_xyz(0.0, 0.0, PLACES_Z),
                Visibility::Hidden,
            ))
            .with_children(|screen| {
                screen.spawn(shade(-0.5));
                let empty = Canvas::new(rect(0, 0, 320, 180));
                screen.spawn((PlacesPicture, picture(&mut images, empty, 0.0)));
            });
    });
}

fn show(mut screen: Single<&mut Visibility, With<PlacesScreen>>) {
    **screen = Visibility::Inherited;
}

fn hide(mut screen: Single<&mut Visibility, With<PlacesScreen>>) {
    **screen = Visibility::Hidden;
}

fn redraw(
    time: Res<Time<Real>>,
    stage: Res<Stage>,
    mut places: ResMut<Places>,
    screen: Res<Screen>,
    shown: Single<&Sprite, With<PlacesPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    places.clock += time.delta_secs();
    if let Some(mut image) = images.get_mut(&shown.image) {
        repaint(
            &mut image,
            draw(&stage, &places, screen.density()).into_sheet(),
        );
    }
}

fn draw(stage: &Stage, places: &Places, unit: i32) -> Canvas {
    let mut canvas = Canvas::dense(rect(0, 0, 320, 180), unit);
    let cards = places.cards;
    window(&mut canvas, cards.window(), TITLE);
    for (place, postcard) in cards.all().iter().zip(&stage.0) {
        draw_card(&mut canvas, places, *place, postcard);
    }
    for button in cards.buttons() {
        let look = places.choice.look(button);
        let area = button.rect(cards);
        match button {
            Button::Close => draw_close(&mut canvas, cards.window(), look),
            _ => {
                small_plank(&mut canvas, area, button.name(cards), look, Tone::Usual);
            }
        }
    }
    canvas
}

fn draw_card(canvas: &mut Canvas, places: &Places, place: Place, postcard: &PixelSheet) {
    let card = places.cards.card(place);
    // Карточка загорается вместе со своей кнопкой.
    let is_open = match places.choice.focus() {
        Button::Go(_) => place != Place::Windows,
        Button::Continue | Button::New => place == Place::Windows,
        Button::Close => false,
    };
    card_plate(canvas, card, is_open);
    let frame = moved(PICTURE, card.min);
    canvas.frame(frame.inflate(1), if is_open { 'σ' } else { 'ε' });
    // Картинка чуть больше рамки, видна её середина.
    let size = IVec2::new(postcard.width as i32, postcard.height as i32);
    let mut part = Canvas::new(frame);
    part.paste(frame.min - (size - frame.size()) / 2, postcard);
    canvas.paste(frame.min, &part.into_sheet());
    let [name, about] = place.names();
    let middle = card.center().x;
    let color = if is_open { 'λ' } else { '▇' };
    Print::Title.write_centered_shaded(canvas, middle, card.min.y + NAME_Y, name, color);
    Print::Text.write_centered(canvas, middle, card.min.y + ABOUT_Y, about, 'Ψ');
}

#[cfg(test)]
mod tests {
    use super::{super::layout::Cards, *};
    use crate::ui::snapshot;
    use crate::ui::{Choice, Look};

    #[test]
    fn every_postcard_fills_its_frame() {
        for card in Stage::new().0 {
            let size = IVec2::new(card.width as i32, card.height as i32);
            assert!(size.cmpge(PICTURE.size()).all());
            assert!(card.rgba.chunks(4).all(|dot| dot[3] == 255));
        }
    }

    #[test]
    fn chosen_button_is_seen() {
        let stage = Stage::new();
        let cards = Cards::Walk { saved: true };
        let mut seen = Vec::new();
        for button in cards.buttons() {
            let choice = Choice::new(button);
            let places = Places {
                cards,
                choice,
                ..default()
            };
            let picture = draw(&stage, &places, 1).rgba;
            assert!(!seen.contains(&picture) && !picture.is_empty());
            assert!(look_is_selected(&places, button));
            seen.push(picture);
        }
    }

    fn look_is_selected(places: &Places, button: Button) -> bool {
        matches!(places.choice.look(button), Look::Selected)
    }

    /// Кадры для просмотра глазами: `cargo test save_places_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_places_pictures() {
        let stage = Stage::new();
        let walk = |saved, focus| Places {
            cards: Cards::Walk { saved },
            choice: Choice::new(focus),
            ..default()
        };
        let mut pressed = walk(true, Button::New);
        pressed.choice.press(Button::New);
        let frames = [
            ("free", Places::default()),
            ("first", walk(false, Button::Go(Location::Ramon))),
            ("saved", walk(true, Button::Continue)),
            ("cross", walk(true, Button::Close)),
            ("pressed", pressed),
        ];
        for (name, places) in frames {
            // Фон темнее окна, как главный экран под ним.
            let picture = draw(&stage, &places, snapshot::UNIT);
            snapshot::save(&format!("places/{name}"), picture.area(), 'Q', &[picture]);
        }
    }
}
