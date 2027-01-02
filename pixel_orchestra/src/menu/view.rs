//! Показ главного экрана: картинка во всё окно, герой на ней, буквы названия, над ними кнопки.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{
    Menu,
    layout::{Button, COLUMNS, Cover, LETTERS, Scene, Word, middle},
};
use crate::{
    art::{
        hero::{GROUND_TO_CENTER, HERO_SIZE},
        pixels::PixelSheet,
        skin::Skin,
        sources::decode,
    },
    camera::{CameraFollow, Screen, UI_SIZE, UiCamera},
    player::Conductor,
    state::GameState,
    ui::{
        Canvas, Look, Print, Tone, UI_Z, backdrop, picture, plank, point_at_plank, repaint, spark,
    },
    world::{Biome, noise::chance},
};

/// Выше сетки, прибора и кнопок в углу.
const MENU_Z: f32 = UI_Z + 20.0;
/// Сколько секунд длится прыжок буквы.
const HOP_SECONDS: f32 = 0.35;
/// Светлячков на каждые [`UI_SIZE`] точек ширины.
const FIREFLIES: i32 = 9;
/// Вокруг героя место для палочки и её света.
const AROUND: i32 = 12;
const STAGE_SIDE: i32 = HERO_SIZE as i32 + 2 * AROUND;
/// Вечерний свет на герое: он слабее дневного и чуть сиреневый.
const EVENING: Color = Color::srgb(0.9, 0.82, 0.98);

/// Весь главный экран.
#[derive(Component)]
struct MenuScreen;

#[derive(Component)]
struct ScenePicture;

#[derive(Component)]
struct Hero;

/// Буква названия, от «О» до «Р».
#[derive(Component)]
struct Letter(usize);

/// Кнопки и надписи.
#[derive(Component)]
struct Buttons;

#[derive(Resource)]
struct Stage {
    scenes: [Handle<Image>; Scene::ALL.len()],
    conductor: Conductor,
}

/// Картинки из макета интерфейса. Герой на них не нарисован: он живой.
fn scene_sheet(scene: Scene) -> PixelSheet {
    decode(match scene {
        Scene::Roofs => include_bytes!("../../assets/menu/roofs.png"),
        Scene::Gates => include_bytes!("../../assets/menu/gates.png"),
    })
}

fn word_sheet() -> PixelSheet {
    decode(include_bytes!("../../assets/menu/orchestra.png"))
}

/// Одна буква слова.
fn letter_sheet(word: &PixelSheet, note: usize) -> PixelSheet {
    let (left, right) = COLUMNS[note];
    let (left, right) = (left as usize, right as usize);
    let rows = word.rgba.chunks_exact(word.width * 4);
    PixelSheet {
        width: right - left,
        height: word.height,
        rgba: rows
            .flat_map(|row| row[left * 4..right * 4].to_vec())
            .collect(),
    }
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Menu), show)
            // Под настройками и выбором локации картинка остаётся на экране.
            .add_systems(OnEnter(GameState::Explore), hide)
            .add_systems(
                PostUpdate,
                (advance, place_stage, place_letters, redraw)
                    .chain()
                    .run_if(is_seen)
                    .after(CameraFollow)
                    .before(TransformSystems::Propagate),
            );
    }
}

fn is_seen(
    stage: Option<Res<Stage>>,
    screen: Option<Single<&Visibility, With<MenuScreen>>>,
) -> bool {
    stage.is_some() && screen.is_some_and(|screen| **screen != Visibility::Hidden)
}

fn spawn_view(
    mut commands: Commands,
    screen: Res<Screen>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let scenes = Scene::ALL.map(|scene| images.add(scene_sheet(scene).into_image()));
    let word = word_sheet();
    let hero = Canvas::new(IRect::new(0, 0, STAGE_SIDE, STAGE_SIDE));
    let hero = images.add(hero.into_sheet().into_image());
    commands.entity(*camera).with_children(|parent| {
        parent
            .spawn((
                MenuScreen,
                Transform::from_xyz(0.0, 0.0, MENU_Z),
                Visibility::Hidden,
            ))
            .with_children(|menu| {
                // Пока окно растягивают, картинка отстаёт на кадр: мира не должно быть видно и тогда.
                menu.spawn(backdrop('z', -0.1));
                menu.spawn((ScenePicture, Sprite::from_image(scenes[0].clone())));
                let sprite = Sprite {
                    color: EVENING,
                    ..Sprite::from_image(hero)
                };
                menu.spawn((Hero, sprite));
                for note in 0..LETTERS {
                    let sheet = letter_sheet(&word, note);
                    let sprite = Sprite::from_image(images.add(sheet.into_image()));
                    menu.spawn((Letter(note), sprite));
                }
                menu.spawn((
                    Buttons,
                    picture(&mut images, Canvas::new(screen.area()), 0.3),
                ));
            });
    });
    commands.insert_resource(Stage {
        scenes,
        conductor: Conductor::default(),
    });
}

fn show(mut screen: Single<&mut Visibility, With<MenuScreen>>, mut menu: ResMut<Menu>) {
    *menu = Menu {
        scene: menu.scene,
        ..default()
    };
    **screen = Visibility::Inherited;
}

fn hide(mut screen: Single<&mut Visibility, With<MenuScreen>>) {
    **screen = Visibility::Hidden;
}

/// Под окошком настроек герой и буквы замирают.
fn advance(
    time: Res<Time>,
    state: Res<State<GameState>>,
    mut stage: ResMut<Stage>,
    mut menu: ResMut<Menu>,
) {
    if *state.get() == GameState::Menu {
        menu.advance(time.delta_secs());
        stage.conductor.advance(time.delta_secs());
    }
}

fn beat(menu: &Menu) -> f32 {
    menu.clock * Biome::default().bpm() as f32 / 60.0
}

type OnlyHero = (With<Hero>, Without<ScenePicture>);

fn place_stage(
    screen: Res<Screen>,
    menu: Res<Menu>,
    skin: Res<Skin>,
    stage: Res<Stage>,
    shown: Single<(&mut Sprite, &mut Transform), With<ScenePicture>>,
    hero: Single<(&Sprite, &mut Transform), OnlyHero>,
    mut images: ResMut<Assets<Image>>,
) {
    let cover = Cover::new(screen.window(), menu.scene);
    let scale = cover.dot as f32 / screen.ui() as f32;
    // Место точки картинки относительно середины окна, ось Y вверх.
    let on_screen = |point: Vec2, z: f32| {
        let at = (point - cover.middle.as_vec2()) * scale;
        Transform::from_xyz(at.x, -at.y, z).with_scale(Vec2::splat(scale).extend(1.0))
    };
    let (mut sprite, mut place) = shown.into_inner();
    let scene = &stage.scenes[menu.scene as usize];
    if sprite.image != *scene {
        sprite.image = scene.clone();
    }
    *place = on_screen(Scene::SIZE.as_vec2() / 2.0, 0.0);

    let (sprite, mut place) = hero.into_inner();
    let feet = menu.scene.feet().as_vec2();
    *place = on_screen(feet - Vec2::Y * GROUND_TO_CENTER, 0.1);
    if let Some(mut image) = images.get_mut(&sprite.image) {
        repaint(
            &mut image,
            draw_hero(&stage.conductor, *skin, beat(&menu)).into_sheet(),
        );
    }
}

fn place_letters(
    screen: Res<Screen>,
    menu: Res<Menu>,
    mut letters: Query<(&Letter, &mut Transform)>,
) {
    let word = Word::new(&screen);
    for (Letter(note), mut place) in &mut letters {
        let [from, to] = word.letter(*note);
        let at = (from + to) / 2.0 - middle() - Vec2::Y * lift(&menu, *note) * word.scale();
        *place =
            Transform::from_xyz(at.x, -at.y, 0.2).with_scale(Vec2::splat(word.scale()).extend(1.0));
    }
}

/// На сколько своих точек приподнята буква: по слову бежит волна, тронутая подпрыгивает.
fn lift(menu: &Menu, note: usize) -> f32 {
    let wave = (menu.clock * 2.2 - note as f32 * 0.75).sin();
    (wave * 1.4).round() + hop(menu.since_letter[note] / HOP_SECONDS, 8.0)
}

/// Высота прыжка. `part` — какая его доля прошла.
fn hop(part: f32, height: f32) -> f32 {
    if part < 1.0 {
        ((part * PI).sin() * height).round()
    } else {
        0.0
    }
}

fn redraw(
    screen: Res<Screen>,
    menu: Res<Menu>,
    mut shown: Single<&mut Sprite, With<Buttons>>,
    mut images: ResMut<Assets<Image>>,
) {
    shown.custom_size = Some(screen.area().size().as_vec2());
    if let Some(mut image) = images.get_mut(&shown.image) {
        repaint(&mut image, draw_buttons(&screen, &menu).into_sheet());
    }
}

fn draw_buttons(screen: &Screen, menu: &Menu) -> Canvas {
    let mut canvas = Canvas::dense(screen.area(), screen.density());
    if menu.scene == Scene::Gates {
        draw_fireflies(&mut canvas, menu.clock);
    }
    const NAME: &str = "Пиксельный";
    let top = Word::new(screen).top() - 14;
    Print::Title.write_centered_shaded(&mut canvas, UI_SIZE.x as i32 / 2, top, NAME, 'λ');

    for button in Button::ALL {
        let look = menu.choice.look(*button);
        let (area, name) = (button.rect(), button.name(menu.scene));
        if *button == Button::View {
            draw_view_line(&mut canvas, area, name, look);
        } else {
            plank(&mut canvas, area, name, look, Tone::Usual, 0);
        }
    }
    let focus = menu.choice.focus();
    if focus != Button::View {
        point_at_plank(&mut canvas, focus.rect(), beat(menu));
    }
    draw_version(&mut canvas);
    canvas
}

/// Тихая строка под кнопками: она меняет картинку.
fn draw_view_line(canvas: &mut Canvas, area: IRect, name: &str, look: Look) {
    let half = Print::Text.width(name) / 2;
    let middle = area.center().x;
    let top = area.min.y + 3 + i32::from(look == Look::Pressed);
    let color = if look == Look::Rest { '▇' } else { 'λ' };
    Print::Text.write_centered_shaded(canvas, middle, top, name, color);
    if look == Look::Rest {
        return;
    }
    for side in [-1, 1] {
        let center = IVec2::new(middle + side * (half + 7), top + 3);
        canvas.disc(center, 1, 'μ');
    }
}

/// Герой с палочкой. Середина картинки — середина кадра героя.
fn draw_hero(conductor: &Conductor, skin: Skin, beat: f32) -> Canvas {
    let mut canvas = Canvas::new(IRect::new(0, 0, STAGE_SIDE, STAGE_SIDE));
    let (hero, hand) = conductor.picture(skin, beat);
    // Картинки у героев разной величины, но середина у всех одна.
    let corner = IVec2::splat((STAGE_SIDE - hero.width as i32) / 2);
    canvas.paste(corner, &hero);
    if let Some(hand) = hand {
        draw_baton(&mut canvas, corner + hand);
    }
    canvas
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
            88.0 + random(3) * 75.0,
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

/// В левом нижнем углу окна.
fn draw_version(canvas: &mut Canvas) {
    const VERSION: &str = concat!("Версия ", env!("CARGO_PKG_VERSION"));
    let area = canvas.area();
    let at = IVec2::new(area.min.x + 6, area.max.y - 13);
    Print::Text.write_shaded(canvas, at, VERSION, 'Ψ');
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{super::layout::WORD_SIZE, *};

    #[test]
    fn pictures_have_their_sizes_and_no_holes() {
        for scene in Scene::ALL {
            let sheet = scene_sheet(scene);
            let size = UVec2::new(sheet.width as u32, sheet.height as u32);
            assert_eq!(size, Scene::SIZE);
            assert!(sheet.rgba.chunks(4).all(|dot| dot[3] == 255));
        }
    }

    #[test]
    fn word_is_cut_between_the_letters() {
        let word = word_sheet();
        assert_eq!((word.width as i32, word.height as i32), WORD_SIZE.into());
        let filled = |sheet: &PixelSheet| sheet.rgba.chunks(4).filter(|dot| dot[3] > 0).count();
        let letters = (0..LETTERS).map(|note| filled(&letter_sheet(&word, note)));
        assert_eq!(letters.sum::<usize>(), filled(&word));
    }

    /// Главный экран пикселями окна, как его сложит видеокарта.
    pub(crate) fn whole_screen(window: UVec2, menu: &Menu, skin: Skin) -> PixelSheet {
        let screen = Screen::new(window, GameState::Menu);
        let mut rgba = vec![255; (window.x * window.y * 4) as usize];
        let mut paste = |sheet: &PixelSheet, corner: Vec2, dot: u32, tint: [f32; 3]| {
            let corner = (window / 2).as_vec2() + corner;
            for y in 0..window.y {
                for x in 0..window.x {
                    let at = (Vec2::new(x as f32, y as f32) + 0.5 - corner) / dot as f32;
                    let at = at.floor().as_ivec2();
                    if at.min_element() < 0
                        || at.x >= sheet.width as i32
                        || at.y >= sheet.height as i32
                    {
                        continue;
                    }
                    let from =
                        &sheet.rgba[(at.y as usize * sheet.width + at.x as usize) * 4..][..4];
                    let to = &mut rgba[((y * window.x + x) * 4) as usize..][..3];
                    let alpha = f32::from(from[3]) / 255.0;
                    for part in 0..3 {
                        let new = f32::from(from[part]) * tint[part];
                        to[part] = (new * alpha + f32::from(to[part]) * (1.0 - alpha)) as u8;
                    }
                }
            }
        };
        let plain = [1.0; 3];
        let cover = Cover::new(window, menu.scene);
        let at = |point: Vec2| (point - cover.middle.as_vec2()) * cover.dot as f32;
        paste(&scene_sheet(menu.scene), at(Vec2::ZERO), cover.dot, plain);
        let corner = menu.scene.feet().as_vec2() - Vec2::Y * GROUND_TO_CENTER;
        let corner = corner - STAGE_SIDE as f32 / 2.0;
        let hero = draw_hero(&Conductor::default(), skin, beat(menu)).into_sheet();
        paste(&hero, at(corner), cover.dot, [0.9, 0.82, 0.98]);
        let word = Word::new(&screen);
        for note in 0..LETTERS {
            let corner =
                word.letter(note)[0] - middle() - Vec2::Y * lift(menu, note) * word.scale();
            let dot = (word.scale() * screen.ui() as f32).round() as u32;
            paste(
                &letter_sheet(&word_sheet(), note),
                corner * screen.ui() as f32,
                dot,
                plain,
            );
        }
        let buttons = draw_buttons(&screen, menu);
        let corner = (buttons.area().min.as_vec2() - middle()) * screen.ui() as f32;
        let dot = screen.ui() / screen.density() as u32;
        paste(&buttons.into_sheet(), corner, dot, plain);
        PixelSheet {
            width: window.x as usize,
            height: window.y as usize,
            rgba,
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_menu_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_menu_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/menu");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        let gates = || Menu {
            scene: Scene::Gates,
            ..default()
        };
        let mut later = gates();
        later.choice.press(Button::Exit);
        later.advance(40.0);
        let mut line = Menu::default();
        line.focus_on(Button::View);
        let frames = [
            ("roofs", Menu::default(), (1920, 1080)),
            ("gates", gates(), (1920, 1080)),
            ("later", later, (640, 360)),
            ("laptop", line, (1366, 768)),
            ("wide", Menu::default(), (3440, 1440)),
            ("tall", gates(), (901, 1333)),
        ];
        for (name, menu, window) in frames {
            let skin = match name {
                "gates" | "later" => Skin::Minstrel,
                _ => Skin::Wizard,
            };
            let sheet = whole_screen(window.into(), &menu, skin);
            let mut file = format!("P6\n{} {}\n255\n", sheet.width, sheet.height).into_bytes();
            file.extend(sheet.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
        }
    }
}
