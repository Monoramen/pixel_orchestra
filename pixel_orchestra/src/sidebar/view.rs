//! Показ боковой панели: одна картинка у правого края, рисуется заново, только когда что-то сменилось.

use bevy::prelude::*;

use super::{
    Sidebar, World,
    layout::{AREA, PANEL, Row, TAB, TITLE, Target},
};
use crate::{
    camera::{Corner, UiCamera},
    state::GameState,
    ui::{Canvas, UI_Z, board, font, picture, place, rect},
};

/// Ниже кнопок в углу.
const SIDEBAR_Z: f32 = UI_Z - 0.5;

#[derive(Component)]
struct SidebarPicture;

type Values = [Option<String>; Row::ALL.len()];

/// Из чего нарисована картинка.
#[derive(PartialEq, Clone)]
struct Scene {
    values: Values,
    is_open: bool,
    hover: Option<Target>,
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn)
            .add_systems(PostUpdate, redraw);
    }
}

fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let empty = picture(&mut images, Canvas::new(AREA), SIDEBAR_Z);
    commands.entity(*camera).with_children(|screen| {
        screen
            .spawn(Corner::TopRight)
            .with_child((SidebarPicture, empty, Visibility::Hidden));
    });
}

fn redraw(
    state: Res<State<GameState>>,
    sidebar: Res<Sidebar>,
    world: World,
    shown: Option<Single<(&Sprite, &mut Transform, &mut Visibility), With<SidebarPicture>>>,
    mut images: ResMut<Assets<Image>>,
    mut drawn: Local<Option<Scene>>,
) {
    let Some(shown) = shown else {
        return;
    };
    let (sprite, mut transform, mut visibility) = shown.into_inner();
    if *state.get() != GameState::Explore {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    let slide = IVec2::X * sidebar.slide();
    let area = IRect::from_corners(AREA.min + slide, AREA.max + slide);
    transform.set_if_neq(place(area, SIDEBAR_Z));
    let scene = Scene {
        values: world.values(),
        is_open: sidebar.is_open,
        hover: sidebar.hover,
    };
    if drawn.as_ref() != Some(&scene)
        && let Some(mut image) = images.get_mut(&sprite.image)
    {
        image.data = Some(draw(&scene).rgba);
        *drawn = Some(scene);
    }
}

fn draw(scene: &Scene) -> Canvas {
    let mut canvas = Canvas::new(AREA);
    draw_tab(&mut canvas, scene);
    board(&mut canvas, PANEL);
    canvas.text_centered(PANEL.center().x, TITLE, "НАСТРОЙ МИР", '|');
    for (row, value) in Row::ALL.into_iter().zip(&scene.values) {
        draw_row(&mut canvas, row, value.as_deref(), scene.hover);
    }
    canvas
}

/// Язычок со стрелкой: куда поедет панель.
fn draw_tab(canvas: &mut Canvas, scene: &Scene) {
    let is_lit = scene.hover == Some(Target::Tab);
    canvas.plate(TAB, 'k');
    canvas.plate(TAB.inflate(-1), '|');
    canvas.fill(TAB.inflate(-2), if is_lit { 'б' } else { 'ш' });
    let color = if is_lit { '|' } else { 'w' };
    draw_arrow(canvas, TAB.center(), scene.is_open, color);
}

fn draw_arrow(canvas: &mut Canvas, center: IVec2, forward: bool, symbol: char) {
    for x in 0..3 {
        let column = if forward {
            center.x + 1 - x
        } else {
            center.x - 1 + x
        };
        canvas.fill(rect(column, center.y - x, 1, 2 * x + 1), symbol);
    }
}

fn draw_row(canvas: &mut Canvas, row: Row, value: Option<&str>, hover: Option<Target>) {
    let area = row.rect();
    let way = match hover {
        Some(Target::Row(over, way)) if over == row => {
            canvas.plate(area, 'б');
            way
        }
        _ => None,
    };
    let y = area.center().y - font::HEIGHT / 2;
    let color = if value.is_some() { 'w' } else { 'm' };
    canvas.text(IVec2::new(area.min.x + 4, y), row.name(), color);
    let middle = row.value().center().x;
    let Some(value) = value else {
        canvas.text_centered(middle, y, "-", 'm');
        return;
    };
    canvas.text_centered(middle, y, value, '|');
    for forward in [false, true] {
        let color = if way == Some(forward) { '|' } else { 'l' };
        draw_arrow(canvas, row.arrow(forward).center(), forward, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        light::Hour,
        song::ramon::Tune,
        weather::{Season, Weather},
    };

    #[test]
    fn every_value_fits_between_the_arrows() {
        let names = Tune::ALL.map(Tune::name).into_iter();
        let names = names
            .chain(Weather::ALL.map(Weather::name))
            .chain(Season::ALL.map(Season::name))
            .chain(Hour::ALL.map(Hour::name))
            .chain(["ПО СЕЗОНУ", "САМА", "САМО", "200%", "5/5"]);
        for name in names {
            assert!(font::width(name) <= Row::Tune.value().width(), "{name}");
            assert!(name.chars().all(font::is_known), "{name}");
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_sidebar_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_sidebar_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/sidebar");
        std::fs::create_dir_all(&folder).unwrap();
        let values = ["ПРОСЁЛОК", "96", "4/5", "125%", "ДОЖДЬ", "ОСЕНЬ", "НОЧЬ"];
        let scene = Scene {
            values: values.map(|value| Some(value.into())),
            is_open: true,
            hover: Some(Target::Row(Row::Weather, Some(true))),
        };
        let mut canvas = Canvas::new(AREA.inflate(4));
        canvas.fill(canvas.area(), 'T');
        canvas.paste(AREA.min, &draw(&scene).into_sheet());
        let size = canvas.area().size();
        let mut file = format!("P6\n{} {}\n255\n", size.x, size.y).into_bytes();
        file.extend(canvas.rgba.chunks(4).flat_map(|dot| &dot[..3]));
        std::fs::write(folder.join("open.ppm"), file).unwrap();
    }
}
