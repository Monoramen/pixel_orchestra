//! Показ поляны: одна непрозрачная картинка поверх мира, перерисовывается каждый кадр.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{
    Menu, is_found,
    layout::{Button, LETTERS, MUSICIANS, letter_corner},
    scene::{self, Backdrop, PODIUM},
};
use crate::{
    art::{
        GameArt,
        hero::{GROUND_TO_CENTER, HERO_SIZE},
        icons::Icon,
        pixels::PixelSheet,
        skin::Skin,
    },
    camera::{CameraFollow, Screen, UI_SIZE, UiCamera},
    items::Backpack,
    player::Conductor,
    state::GameState,
    synth::SOURCES,
    ui::{
        Canvas, Medallion, UI_Z, backdrop, draw_icon, flourish, icon_sheet, letter, picture,
        play_sign, repaint, spark,
    },
    world::{Biome, CurrentBiome, noise::chance},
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
    backdrop: Backdrop,
    /// Цветные значки и под ними силуэты.
    icons: PixelSheet,
    conductor: Conductor,
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn_view)
            .add_systems(OnEnter(GameState::Menu), show)
            // Под настройками поляна остаётся на экране.
            .add_systems(OnEnter(GameState::Explore), hide)
            .add_systems(
                PostUpdate,
                redraw
                    .run_if(in_state(GameState::Menu).or_else(no_longer_fits))
                    .after(CameraFollow),
            );
    }
}

/// Под настройками поляна не движется, но окно могли растянуть.
fn no_longer_fits(
    state: Res<State<GameState>>,
    screen: Res<Screen>,
    stage: Option<Res<Stage>>,
) -> bool {
    *state.get() == GameState::Settings
        && stage.is_some_and(|stage| stage.backdrop.area != screen.area())
}

fn spawn_view(
    mut commands: Commands,
    art: Res<GameArt>,
    screen: Res<Screen>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    commands.insert_resource(Stage {
        backdrop: Backdrop::new(screen.area()),
        icons: icon_sheet(&art, &images),
        conductor: Conductor::default(),
    });
    let (sprite, place) = picture(&mut images, Canvas::new(screen.area()), MENU_Z);
    commands.entity(*camera).with_children(|parent| {
        parent
            .spawn((Glade, sprite, place, Visibility::Hidden))
            // Пока окно растягивают, поляна отстаёт на кадр: мира не должно быть видно и тогда.
            .with_child(backdrop('z', -0.1));
    });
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
    glade: Single<&Sprite, With<Glade>>,
    mut images: ResMut<Assets<Image>>,
) {
    if stage.backdrop.area != screen.area() {
        stage.backdrop = Backdrop::new(screen.area());
    }
    menu.advance(time.delta_secs());
    stage.conductor.advance(time.delta_secs());
    if let Some(mut image) = images.get_mut(&glade.image) {
        let glade = draw(&stage, &menu, &backpack, biome.0, *skin);
        repaint(&mut image, glade.into_sheet());
    }
}

fn draw(stage: &Stage, menu: &Menu, backpack: &Backpack, biome: Biome, skin: Skin) -> Canvas {
    let clock = menu.clock;
    let beat = clock * biome.bpm() as f32 / 60.0;
    // Нижний слой непрозрачный только в небе, остальное закрывает земля.
    let mut canvas = stage.backdrop.sky.clone();
    let corner = canvas.area().min;
    scene::draw_clouds(&mut canvas, (clock / 2.0) as i32);
    canvas.paste(corner, &stage.backdrop.land);
    scene::draw_glints(&mut canvas, (clock * 1.5) as i32 % 2);

    draw_title(&mut canvas, menu);
    for (kind, center) in MUSICIANS.into_iter().enumerate() {
        let found = is_found(kind, backpack);
        // Найденные подпрыгивают по очереди в такт, силуэты ждут.
        let turn = found && beat as usize % MUSICIANS.len() == kind;
        let idle = if turn { hop(beat.fract(), 2.0) } else { 0 };
        let jump = idle.max(hop(menu.since_musician[kind] / HOP_SECONDS, 6.0));
        for (down, half) in [(7, 7), (8, 6), (9, 5), (10, 3)] {
            for x in -half..half {
                canvas.blend(center + IVec2::new(x, down), 'z', 0.42);
            }
        }
        let corner = center - IVec2::new(8, 8 + jump);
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
    let corner = PODIUM - IVec2::new(half, half + GROUND_TO_CENTER as i32);
    canvas.paste(corner, &hero);
    if let Some(hand) = hand {
        draw_baton(&mut canvas, corner + hand);
    }

    draw_fireflies(&mut canvas, clock);
    let sway = ((clock * 0.9).sin() * 1.2) as i32;
    stage.backdrop.draw_front(&mut canvas, sway);

    for button in Button::ALL {
        draw_button(&mut canvas, stage, menu, *button, beat);
    }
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

fn draw_title(canvas: &mut Canvas, menu: &Menu) {
    const NAME: &str = "ПИКСЕЛЬНЫЙ";
    const TOP: i32 = 10;
    canvas.text_centered(161, TOP + 1, NAME, 'k');
    canvas.text_centered(160, TOP, NAME, 's');
    let half = crate::ui::font::width(NAME) / 2 + 6;
    for side in [-1, 1] {
        flourish(canvas, IVec2::new(160 + side * half, TOP + 2), side, 24);
    }
    for note in 0..LETTERS {
        let wave = (menu.clock * 2.2 - note as f32 * 0.75).sin();
        let jump = hop(menu.since_letter[note] / HOP_SECONDS, 4.0);
        let lift = (wave * 0.9).round() as i32 + jump;
        letter(canvas, letter_corner(note) - IVec2::Y * lift, note);
    }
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

fn draw_button(canvas: &mut Canvas, stage: &Stage, menu: &Menu, button: Button, beat: f32) {
    let look = menu.choice.look(button, menu.clock);
    let medallion = match button {
        Button::Play => Medallion::main(button.center()),
        Button::Settings => Medallion::small(button.center(), 'U'),
        Button::Exit => Medallion::small(button.center(), 'R'),
    };
    let place = medallion.draw(canvas, look);
    match button {
        Button::Play => play_sign(canvas, place),
        Button::Settings => {
            draw_icon(canvas, &stage.icons, Icon::Gear, true, place - 8, 1.0);
        }
        Button::Exit => draw_icon(canvas, &stage.icons, Icon::Exit, true, place - 8, 1.0),
    }
    if menu.choice.focus() == button {
        medallion.point_at(canvas, beat);
    }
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
            backdrop: Backdrop::new(Screen::new(window, GameState::Menu).area()),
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
                assert_eq!(canvas.area(), stage.backdrop.area);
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
                "full" => Skin::Cat,
                "later" => Skin::Minstrel,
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
