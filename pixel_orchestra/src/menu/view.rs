//! Сцена на берегу. Партитура, дворец и инструменты сохраняют разрешение своих рисунков.

use std::f32::consts::{PI, TAU};

use bevy::{image::ImageSampler, prelude::*};

use super::{
    Menu, is_found,
    layout::{self, Button, EDGES, LETTERS, MUSICIANS, STAGE_SHIFT, TITLE},
    scene::{self, Backdrop, PODIUM},
};
use crate::{
    art::{
        GameArt,
        hero::{GROUND_TO_CENTER, HERO_SIZE},
        pixels::PixelSheet,
        skin::Skin,
        sources::{self, View},
    },
    camera::{CameraFollow, Screen, UI_SIZE, UiCamera},
    items::Backpack,
    player::Conductor,
    state::GameState,
    synth::SOURCES,
    ui::{Canvas, UI_Z, backdrop, draw_icon, icon_sheet, picture, place, rect, repaint, spark},
    world::{Biome, CurrentBiome, menu_palace, noise::chance},
};

/// Выше сетки, прибора и кнопок в углу.
const MENU_Z: f32 = UI_Z + 20.0;
/// Сколько секунд длится прыжок буквы или музыканта.
const HOP_SECONDS: f32 = 0.35;
/// Светлячков на каждые [`UI_SIZE`] точек ширины.
const FIREFLIES: i32 = 9;

#[derive(Component)]
struct Glade;

/// Всё для рисования, что не меняется, и дышащий герой.
#[derive(Resource)]
struct Stage {
    area: IRect,
    backdrop: Option<Backdrop>,
    note_y: f32,
    /// Цветные значки и под ними силуэты.
    icons: PixelSheet,
    conductor: Conductor,
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Menu), show)
            // Под настройками и выбором локации поляна остаётся на экране.
            .add_systems(OnEnter(GameState::Explore), hide)
            .add_systems(
                PostUpdate,
                redraw
                    .run_if(in_state(GameState::Menu).or_else(no_longer_fits))
                    .after(CameraFollow),
            );
    }
}

/// Под окошком поляна не движется, но окно могли растянуть.
fn no_longer_fits(
    state: Res<State<GameState>>,
    screen: Res<Screen>,
    stage: Option<Res<Stage>>,
) -> bool {
    matches!(state.get(), GameState::Settings | GameState::Places)
        && stage.is_some_and(|stage| stage.area != screen.area())
}

fn spawn_view(
    mut commands: Commands,
    art: Res<GameArt>,
    screen: Res<Screen>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    commands.insert_resource(Stage {
        area: screen.area(),
        backdrop: scenery(screen.area()),
        note_y: Button::Play.rect().center().y as f32,
        icons: icon_sheet(&art, &images),
        conductor: Conductor::default(),
    });
    let (sprite, place) = picture(&mut images, Canvas::new(screen.area()), MENU_Z);
    let root = commands
        .spawn((Glade, sprite, place, Visibility::Hidden, ChildOf(*camera)))
        .with_child(backdrop('z', -3.0))
        .id();
    spawn_layers(&mut commands, &mut images, root);
}

/// На сильно вытянутых экранах рисуем края процедурно, как раньше.
fn scenery(area: IRect) -> Option<Backdrop> {
    let covered = UI_SIZE.as_vec2() * layout::scale(area);
    (covered + 0.5)
        .cmplt(area.size().as_vec2())
        .any()
        .then(|| Backdrop::new(scene::seen(area)))
}

#[derive(Component)]
enum Layer {
    Letter(usize),
    Button(Button),
    Note,
    Instrument(usize),
}

fn smooth(images: &mut Assets<Image>, sheet: PixelSheet) -> Handle<Image> {
    let mut image = sheet.into_image();
    image.sampler = ImageSampler::linear();
    images.add(image)
}

fn spawn_layers(commands: &mut Commands, images: &mut Assets<Image>, root: Entity) {
    let mut add =
        |image: &Handle<Image>, area: IRect, z: f32, crop: Option<Rect>, layer: Option<Layer>| {
            let sprite = Sprite {
                custom_size: Some(area.size().as_vec2()),
                rect: crop,
                ..Sprite::from_image(image.clone())
            };
            let mut part = commands.spawn((sprite, place(area, z), ChildOf(root)));
            if let Some(layer) = layer {
                part.insert(layer);
            }
        };

    let shore = smooth(
        images,
        sources::decode(include_bytes!("../../assets/menu/shore.png")),
    );
    add(&shore, rect(0, 0, 320, 180), -2.0, None, None);
    let palace = menu_palace();
    let height = (104.0 * palace.height as f32 / palace.width as f32).round() as i32;
    let palace = smooth(images, palace);
    add(
        &palace,
        rect(198, 88 - height, 104, height),
        -1.0,
        None,
        None,
    );
    let stand = smooth(
        images,
        sources::decode(include_bytes!("../../assets/menu/stand.png")),
    );
    add(&stand, rect(5, 52, 120, 130), 1.0, None, None);

    let ink = smooth(
        images,
        sources::decode(include_bytes!("../../assets/menu/menu.png")),
    );
    for note in 0..LETTERS {
        let x = EDGES[note];
        let end = EDGES[note + 1];
        let crop = Rect::new(x as f32, 0.0, end as f32, 255.0);
        add(
            &ink,
            rect(0, 0, 1, 1),
            2.0,
            Some(crop),
            Some(Layer::Letter(note)),
        );
    }
    add(
        &ink,
        rect(TITLE.x + 35, TITLE.y + 43, 150, 16),
        2.0,
        Some(Rect::new(210.0, 258.0, 1110.0, 354.0)),
        None,
    );
    for button in Button::ALL {
        add(&ink, button.rect(), 2.0, None, Some(Layer::Button(*button)));
    }
    add(
        &ink,
        rect(99, 0, 12, 12),
        3.0,
        Some(Rect::new(1140.0, 264.0, 1236.0, 360.0)),
        Some(Layer::Note),
    );

    let instruments = smooth(images, sources::painted_sheet());
    let side = (sources::SOURCE_SIZE * 2) as f32;
    for (kind, center) in MUSICIANS.into_iter().enumerate() {
        let Some(frame) = sources::frame(SOURCES[kind].icon, View::Rest) else {
            continue;
        };
        let y = (frame / sources::SOURCE_COLUMNS) as f32 * side;
        add(
            &instruments,
            rect(center.x - 12, center.y - 12, 24, 24),
            0.5,
            Some(Rect::new(0.0, y, side, y + side)),
            Some(Layer::Instrument(kind)),
        );
    }
}

impl Layer {
    fn update(
        &self,
        sprite: &mut Sprite,
        transform: &mut Transform,
        stage: &Stage,
        menu: &Menu,
        bag: &Backpack,
        beat: f32,
    ) {
        let at = &mut transform.translation;
        match *self {
            Self::Letter(note) => {
                let left = EDGES[note] as f32 / 6.0;
                let right = EDGES[note + 1] as f32 / 6.0;
                sprite.custom_size = Some(Vec2::new(right - left, 42.5));
                at.x = TITLE.x as f32 + (left + right) * 0.5 - 160.0;
                at.y = 90.0 - TITLE.y as f32 - 21.25
                    + hop(menu.since_letter[note] / HOP_SECONDS, 4.0) as f32;
            }
            Self::Button(button) => {
                let x = if button == menu.choice.focus() {
                    660.0
                } else {
                    0.0
                };
                let y = 360.0 + button as usize as f32 * 132.0;
                sprite.rect = Some(Rect::new(x, y, x + 660.0, y + 132.0));
                at.y = place(button.rect(), 0.0).translation.y
                    - f32::from(menu.choice.pressed() == Some(button));
            }
            Self::Note => {
                let bounce = (beat.fract() * PI).sin();
                at.y = 90.0 - stage.note_y
                    + bounce
                        * if menu.choice.pressed().is_some() {
                            3.0
                        } else {
                            1.0
                        };
            }
            Self::Instrument(kind) => {
                let found = is_found(kind, bag);
                sprite.color = if stage.backdrop.is_some() {
                    Color::NONE
                } else if found {
                    Color::WHITE
                } else {
                    Color::srgba(0.32, 0.55, 0.7, 0.88)
                };
                at.y =
                    90.0 - MUSICIANS[kind].y as f32 + 2.0 + musician_jump(menu, beat, kind, found);
            }
        }
    }
}

fn show(mut glade: Single<&mut Visibility, With<Glade>>, mut menu: ResMut<Menu>) {
    *menu = Menu::default();
    **glade = Visibility::Inherited;
}

fn hide(mut glade: Single<&mut Visibility, With<Glade>>) {
    **glade = Visibility::Hidden;
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn redraw(
    time: Res<Time>,
    screen: Res<Screen>,
    backpack: Res<Backpack>,
    biome: Res<CurrentBiome>,
    skin: Res<Skin>,
    mut stage: ResMut<Stage>,
    mut menu: ResMut<Menu>,
    glade: Single<(&Sprite, &mut Transform), With<Glade>>,
    mut layers: Query<(&Layer, &mut Sprite, &mut Transform), Without<Glade>>,
    mut images: ResMut<Assets<Image>>,
) {
    if stage.area != screen.area() {
        stage.area = screen.area();
        stage.backdrop = scenery(stage.area);
    }
    let (glade, mut root) = glade.into_inner();
    root.scale = layout::scale(stage.area).extend(1.0);
    menu.advance(time.delta_secs());
    stage.conductor.advance(time.delta_secs());
    let target = menu.choice.focus().rect().center().y as f32;
    stage.note_y += (target - stage.note_y) * (1.0 - (-22.0 * time.delta_secs()).exp());
    let beat = menu.clock * biome.0.bpm() as f32 / 60.0;
    for (layer, mut sprite, mut transform) in &mut layers {
        layer.update(&mut sprite, &mut transform, &stage, &menu, &backpack, beat);
    }
    if let Some(mut image) = images.get_mut(&glade.image) {
        let glade = draw(&stage, &menu, &backpack, biome.0, *skin);
        repaint(&mut image, glade.into_sheet());
    }
}

fn draw(stage: &Stage, menu: &Menu, backpack: &Backpack, biome: Biome, skin: Skin) -> Canvas {
    let clock = menu.clock;
    let beat = clock * biome.bpm() as f32 / 60.0;
    let mut canvas = if let Some(backdrop) = &stage.backdrop {
        let mut sky = backdrop.sky.clone();
        scene::draw_clouds(&mut sky, (clock / 2.0) as i32);
        sky.paste(sky.area().min, &backdrop.land);
        scene::draw_glints(&mut sky, (clock * 1.5) as i32 % 2);
        sky.moved(STAGE_SHIFT)
    } else {
        Canvas::new(stage.area)
    };
    for (kind, center) in MUSICIANS.into_iter().enumerate() {
        let found = is_found(kind, backpack);
        let jump = musician_jump(menu, beat, kind, found);
        for (down, half) in [(7, 7), (8, 6), (9, 5), (10, 3)] {
            for x in -half..half {
                canvas.blend(center + IVec2::new(x, down), 'z', 0.42);
            }
        }
        // Для фонаря нет крупного рисунка. В узких окнах вся поляна пиксельная.
        if stage.backdrop.is_none() && !SOURCES[kind].is_lantern() {
            continue;
        }
        let corner = center - IVec2::new(8, 8 + jump.round() as i32);
        draw_icon(
            &mut canvas,
            &stage.icons,
            SOURCES[kind].icon,
            found,
            corner,
            1.0,
        );
    }

    let (hero, hand) = stage.conductor.picture(skin, beat);
    let half = HERO_SIZE as i32 / 2;
    let corner = PODIUM + STAGE_SHIFT - IVec2::new(half, half + GROUND_TO_CENTER as i32);
    canvas.paste(corner, &hero);
    if let Some(hand) = hand {
        draw_baton(&mut canvas, corner + hand);
    }

    draw_fireflies(&mut canvas, clock);
    if let Some(backdrop) = &stage.backdrop {
        let sway = ((clock * 0.9).sin() * 1.2) as i32;
        backdrop.draw_front(&mut canvas, sway);
    }
    draw_version(&mut canvas);
    canvas
}

/// Высота прыжка. `part` — какая его доля прошла.
fn hop(part: f32, height: f32) -> i32 {
    if part < 1.0 {
        ((part * PI).sin() * height).round() as i32
    } else {
        0
    }
}

fn musician_jump(menu: &Menu, beat: f32, kind: usize, found: bool) -> f32 {
    let turn = found && beat as usize % MUSICIANS.len() == kind;
    let idle = if turn { hop(beat.fract(), 2.0) } else { 0 };
    idle.max(hop(menu.since_musician[kind] / HOP_SECONDS, 6.0)) as f32
}

fn draw_baton(canvas: &mut Canvas, hand: IVec2) {
    let tip = hand + IVec2::new(6, -9);
    canvas.line(hand + IVec2::X, tip + IVec2::X, 'k');
    canvas.line(hand, tip, 'S');
    canvas.halo(tip.as_vec2() + 0.5, Vec2::splat(6.0), 'y', 0.5);
    spark(canvas, tip);
}

fn draw_fireflies(canvas: &mut Canvas, clock: f32) {
    let (left, width) = (canvas.area().min.x, canvas.area().width());
    for index in 0..FIREFLIES * width / UI_SIZE.x as i32 {
        let random = |salt| chance(3, salt, IVec2::new(index, 0));
        let phase = random(1) * TAU;
        // Каждый кружит у своего места и разгорается в своё время.
        let home = Vec2::new(
            (left + 20) as f32 + random(2) * (width - 40) as f32,
            88.0 + random(3) * 55.0,
        );
        let drift = Vec2::new(
            (clock * 0.5 + phase).sin() * 7.0,
            (clock * 0.8 + phase).cos() * 4.0,
        );
        if (clock * 1.3 + phase).sin() > -0.4 {
            let at = (home + drift).floor();
            canvas.halo(at + 0.5, Vec2::splat(3.5), 'y', 0.5);
            canvas.dot(at.as_ivec2(), 's');
        }
    }
}

fn draw_version(canvas: &mut Canvas) {
    const VERSION: &str = concat!("V", env!("CARGO_PKG_VERSION"));
    let at = IVec2::new(315 - crate::ui::font::width(VERSION), 169);
    canvas.text(at + 1, VERSION, 'k');
    canvas.text(at, VERSION, 'l');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::{icons, pixels::with_silhouettes},
        ui::{contains, rect},
    };

    fn stage() -> Stage {
        stage_in(UI_SIZE)
    }

    /// Поляна в окне такого размера.
    fn stage_in(window: UVec2) -> Stage {
        Stage {
            area: Screen::new(window, GameState::Menu).area(),
            backdrop: Some(Backdrop::new(scene::seen(
                Screen::new(window, GameState::Menu).area(),
            ))),
            note_y: 0.0,
            icons: with_silhouettes(icons::sheet()),
            conductor: Conductor::default(),
        }
    }

    #[test]
    fn picture_has_no_holes_and_hides_the_world() {
        let windows = [
            (320, 180),
            (1280, 720),
            (1920, 1080),
            (3440, 1440),
            (901, 1333),
        ];
        for window in windows.map(UVec2::from) {
            let stage = stage_in(window);
            let mut menu = Menu::default();
            // Ветер качает ветки в обе стороны, у края не должно появляться щели.
            for _ in 0..3 {
                menu.advance(1.7);
                let bag = Backpack::default();
                let canvas = draw(&stage, &menu, &bag, Biome::Forest, Skin::Wizard);
                assert_eq!(
                    scene::seen(canvas.area()),
                    stage.backdrop.as_ref().unwrap().area
                );
                assert!(canvas.rgba.chunks(4).all(|dot| dot[3] == 255), "{window}");
            }
        }
    }

    #[test]
    fn found_musicians_are_colored_and_others_are_not() {
        let stage = stage();
        let mut backpack = Backpack::default();
        let before = draw(
            &stage,
            &Menu::default(),
            &backpack,
            Biome::Forest,
            Skin::Wizard,
        );
        backpack.add(1, 0);
        let after = draw(
            &stage,
            &Menu::default(),
            &backpack,
            Biome::Forest,
            Skin::Wizard,
        );
        let place = MUSICIANS[1] - 8;
        let changed: Vec<_> = (0..320 * 180)
            .filter(|dot| before.rgba[dot * 4..][..4] != after.rgba[dot * 4..][..4])
            .map(|dot| IVec2::new(dot as i32 % 320, dot as i32 / 320))
            .collect();
        assert!(changed.len() > 50);
        let around = rect(place.x, place.y, 16, 16);
        assert!(changed.iter().all(|dot| contains(around, *dot)));
    }

    /// Кадры для просмотра глазами: `cargo test save_menu_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_menu_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/menu");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        let mut later = Menu::default();
        later.choice.press(Button::Exit);
        later.advance(40.0);
        let frames = [
            ("first", Menu::default(), Backpack::default(), (1920, 1080)),
            ("full", Menu::default(), Backpack::full(), (1280, 720)),
            ("later", later, Backpack::default(), (320, 180)),
            ("wide", Menu::default(), Backpack::full(), (3440, 1440)),
            ("tall", Menu::default(), Backpack::full(), (901, 1333)),
        ];
        for (name, menu, backpack, window) in frames {
            let skin = match name {
                "full" | "later" => Skin::Minstrel,
                _ => Skin::Wizard,
            };
            let stage = stage_in(window.into());
            let canvas = draw(&stage, &menu, &backpack, Biome::Forest, skin);
            let size = canvas.area().size();
            let mut file = format!("P6\n{} {}\n255\n", size.x, size.y).into_bytes();
            file.extend(canvas.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
        }
    }
}
