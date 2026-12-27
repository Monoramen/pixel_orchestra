//! Показ выбора локации: окошко поверх поляны, перерисовывается каждый кадр.

use bevy::prelude::*;

use super::{
    Places,
    layout::{ABOUT, Button, PANEL, PICTURE, TITLE, names},
};
use crate::{
    art::{GameArt, icons::Icon, pixels::PixelSheet, sources::decode},
    camera::UiCamera,
    state::GameState,
    ui::{
        Canvas, ICON_ROOM, Look, Tone, UI_Z, big_text_centered, board, draw_icon, icon_sheet,
        picture, plank, play_sign, point_at_plank, shade,
    },
    world::{Biome, Location},
};

/// Выше поляны, как и настройки.
const PLACES_Z: f32 = UI_Z + 30.0;

#[derive(Component)]
struct PlacesScreen;

#[derive(Component)]
struct PlacesPicture;

/// То, из чего рисуется каждый кадр и что не меняется.
#[derive(Resource)]
struct Stage {
    /// Окошко с открыткой.
    board: Canvas,
    icons: PixelSheet,
}

/// Открытка локации, её собирает `tools/place_previews.py`.
fn postcard(location: Location) -> PixelSheet {
    decode(match location {
        Location::Ramon => include_bytes!("../../assets/places/ramon.png"),
    })
}

impl Stage {
    fn new(icons: PixelSheet) -> Self {
        let mut canvas = Canvas::new(PANEL);
        board(&mut canvas, PANEL);
        big_text_centered(&mut canvas, TITLE.x, TITLE.y, "КУДА ПОЙДЁМ", '|');
        for location in Location::ALL {
            canvas.paste(PICTURE.min, &postcard(*location));
            let [_, about] = names(*location);
            canvas.text_centered(ABOUT.x, ABOUT.y, about, 'w');
        }
        Self {
            board: canvas,
            icons,
        }
    }
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Places), show)
            .add_systems(OnExit(GameState::Places), hide)
            .add_systems(PostUpdate, redraw.run_if(in_state(GameState::Places)));
    }
}

fn spawn_view(
    mut commands: Commands,
    art: Res<GameArt>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let stage = Stage::new(icon_sheet(&art, &images));
    commands.entity(*camera).with_children(|parent| {
        parent
            .spawn((
                PlacesScreen,
                Transform::from_xyz(0.0, 0.0, PLACES_Z),
                Visibility::Hidden,
            ))
            .with_children(|screen| {
                screen.spawn(shade(-0.5));
                screen.spawn((
                    PlacesPicture,
                    picture(&mut images, stage.board.clone(), 0.0),
                ));
            });
    });
    commands.insert_resource(stage);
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
    shown: Single<&Sprite, With<PlacesPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    places.clock += time.delta_secs();
    if let Some(mut image) = images.get_mut(&shown.image) {
        image.data = Some(draw(&stage, &places).rgba);
    }
}

fn draw(stage: &Stage, places: &Places) -> Canvas {
    let mut canvas = stage.board.clone();
    for button in Button::all() {
        let look = places.choice.look(button, places.clock);
        let place = plank(
            &mut canvas,
            button.rect(),
            button.name(),
            look,
            Tone::Usual,
            ICON_ROOM,
        );
        let corner = place.min + IVec2::new(4, 1);
        match button {
            Button::Go(_) => {
                play_sign(&mut canvas, corner + 8);
                // Рамка открытки загорается вместе с плашкой.
                let gold = if look == Look::Rest { ']' } else { '|' };
                canvas.frame(PICTURE.inflate(2), 'k');
                canvas.frame(PICTURE.inflate(1), gold);
            }
            Button::Back => draw_icon(&mut canvas, &stage.icons, Icon::Home, true, corner, 1.0),
        }
    }
    let beat = places.clock * Biome::default().bpm() as f32 / 60.0;
    point_at_plank(&mut canvas, places.choice.focus().rect(), beat);
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::{icons, pixels::with_silhouettes},
        ui::rect,
    };

    #[test]
    fn every_postcard_fills_its_frame() {
        for location in Location::ALL {
            let card = postcard(*location);
            let size = IVec2::new(card.width as i32, card.height as i32);
            assert_eq!(size, PICTURE.size());
            assert!(card.rgba.chunks(4).all(|dot| dot[3] == 255));
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_places_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_places_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/places");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        let stage = Stage::new(with_silhouettes(icons::sheet()));
        let mut back = Places::default();
        back.focus_on(Button::Back);
        let mut pressed = Places::default();
        pressed.choice.press(Button::Go(Location::Ramon));
        let frames = [
            ("ramon", Places::default()),
            ("back", back),
            ("pressed", pressed),
        ];
        for (name, places) in frames {
            // Фон темнее панели, как поляна под ней.
            let mut canvas = Canvas::new(rect(0, 0, 320, 180));
            canvas.fill(canvas.area(), 'T');
            let picture = draw(&stage, &places);
            let corner = picture.area().min;
            canvas.paste(corner, &picture.into_sheet());
            let mut file = b"P6\n320 180\n255\n".to_vec();
            file.extend(canvas.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
        }
    }
}
