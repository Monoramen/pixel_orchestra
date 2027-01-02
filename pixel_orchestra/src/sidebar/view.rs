//! Показ боковой панели: одна картинка у правого края, рисуется заново, только когда что-то сменилось.

use bevy::prelude::*;

use super::{
    Sidebar, World,
    layout::{CLOSE, PANEL, Row, TITLE, Target, lift},
};
use crate::{
    camera::{Corner, Screen, UiCamera},
    state::GameState,
    ui::{Canvas, Print, Sign, UI_Z, arrow, board, draw_sign, font, picture, place, repaint},
};

/// Выше ряда кнопок: в маленьком окне панель стоит поверх него.
const SIDEBAR_Z: f32 = UI_Z + 0.6;

#[derive(Component)]
struct SidebarPicture;

type Values = [Option<String>; Row::ALL.len()];

/// Из чего нарисована картинка.
#[derive(PartialEq, Clone)]
struct Scene {
    unit: i32,
    values: Values,
    hover: Option<Target>,
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn)
            .add_systems(PostUpdate, redraw);
    }
}

fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let empty = picture(&mut images, Canvas::new(PANEL), SIDEBAR_Z);
    commands.entity(*camera).with_children(|screen| {
        screen
            .spawn(Corner::TopRight)
            .with_child((SidebarPicture, empty, Visibility::Hidden));
    });
}

fn redraw(
    (state, screen): (Res<State<GameState>>, Res<Screen>),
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
    let slide = IVec2::new(sidebar.slide(), -lift(&screen));
    let area = IRect::from_corners(PANEL.min + slide, PANEL.max + slide);
    transform.set_if_neq(place(area, SIDEBAR_Z));
    let scene = Scene {
        unit: screen.density(),
        values: world.values(),
        hover: sidebar.hover,
    };
    if drawn.as_ref() != Some(&scene)
        && let Some(mut image) = images.get_mut(&sprite.image)
    {
        repaint(&mut image, draw(&scene).into_sheet());
        *drawn = Some(scene);
    }
}

fn draw(scene: &Scene) -> Canvas {
    let mut canvas = Canvas::dense(PANEL, scene.unit);
    board(&mut canvas, PANEL);
    Print::Title.write_shaded(&mut canvas, TITLE, "Твой мир", 'λ');
    let color = if scene.hover == Some(Target::Close) {
        'λ'
    } else {
        'Ψ'
    };
    draw_sign(&mut canvas, CLOSE.center(), Sign::Cross, color);
    for (row, value) in Row::ALL.into_iter().zip(&scene.values) {
        draw_row(&mut canvas, row, value.as_deref(), scene.hover);
    }
    canvas
}

fn draw_row(canvas: &mut Canvas, row: Row, value: Option<&str>, hover: Option<Target>) {
    let area = row.rect();
    let way = match hover {
        Some(Target::Row(over, way)) if over == row => {
            canvas.plate(area, 'ζ');
            way
        }
        _ => None,
    };
    let y = area.center().y - font::HEIGHT / 2;
    let color = if value.is_some() { '▇' } else { '▆' };
    canvas.text(IVec2::new(area.min.x + 4, y), row.name(), color);
    let middle = row.value().center().x;
    let Some(value) = value else {
        canvas.text_centered(middle, y, "-", '▆');
        return;
    };
    canvas.text_centered(middle, y, value, 'λ');
    for forward in [false, true] {
        let color = if way == Some(forward) { 'λ' } else { 'Ψ' };
        arrow(canvas, row.arrow(forward).center(), forward, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::snapshot;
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
            .chain(["По сезону", "Сама", "Само", "200%", "5/5"]);
        for name in names {
            assert!(font::width(name) <= Row::Tune.value().width(), "{name}");
            assert!(name.chars().all(font::is_known), "{name}");
        }
    }

    /// Кадры для просмотра глазами: `cargo test save_sidebar_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_sidebar_pictures() {
        let values = ["Просёлок", "96", "4/5", "125%", "Дождь", "Осень", "Ночь"];
        let scene = Scene {
            unit: snapshot::UNIT,
            values: values.map(|value| Some(value.into())),
            hover: Some(Target::Row(Row::Weather, Some(true))),
        };
        snapshot::save("sidebar/open", PANEL.inflate(4), 'T', &[draw(&scene)]);
    }
}
