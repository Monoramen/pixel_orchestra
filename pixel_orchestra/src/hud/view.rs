//! Показ кнопок прогулки. Картинки рисуются заново, только когда что-то сменилось.

use bevy::prelude::*;

use super::{
    Hover, Shown,
    layout::{
        Button, COLUMN_AREA, EDGE, PLACE, PLACE_LINE, Plank, ROW_AREA, SIGN_ROOM, cap_width,
        column_rect,
    },
};
use crate::{
    camera::{Corner, Screen, UiCamera},
    groovebox,
    minimap::Street,
    sequencer,
    sidebar::Sidebar,
    state::GameState,
    studio::Studio,
    synth::Mute,
    ui::{
        Canvas, Print, Sign, UI_Z, draw_sign, font, picture, rect, repaint, slab, stud, stud_plate,
    },
    world::Location,
};

/// Ниже дорожек и заданий, но выше мини-карты.
const HUD_Z: f32 = UI_Z + 0.2;

/// Одна из картинок.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Row,
    Column,
    /// Имя места и улицы под мини-картой.
    Place,
    /// Две кнопки в углу, пока открыты сетка или грувбокс: закрыть и перейти в соседа.
    Devices,
}

const DEVICES: IRect = rect(292, 4, 24, 52);

/// Из чего нарисованы картинки.
#[derive(PartialEq, Clone)]
struct Scene {
    unit: i32,
    state: GameState,
    row: Vec<Plank>,
    has_column: bool,
    hover: Option<Button>,
    is_muted: bool,
    open: [bool; 2],
    street: Option<&'static str>,
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .init_resource::<Street>()
            .add_systems(OnExit(GameState::Loading), spawn)
            .add_systems(PostUpdate, redraw);
    }
}

fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Option<Single<Entity, With<UiCamera>>>,
) {
    let Some(camera) = camera else {
        return;
    };
    commands.entity(*camera).with_children(|screen| {
        for (corner, part, area) in [
            (Corner::Bottom, Part::Row, ROW_AREA),
            (Corner::TopRight, Part::Column, COLUMN_AREA),
            (Corner::TopRight, Part::Place, PLACE),
            (Corner::TopRight, Part::Devices, DEVICES),
        ] {
            let empty = picture(&mut images, Canvas::new(area), HUD_Z);
            screen
                .spawn(corner)
                .with_child((part, empty, Visibility::Hidden));
        }
    });
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn redraw(
    (state, screen): (Res<State<GameState>>, Res<Screen>),
    shown: Shown,
    hover: Res<Hover>,
    mute: Res<Mute>,
    studio: Res<Studio>,
    sidebar: Res<Sidebar>,
    street: Res<Street>,
    mut pictures: Query<(&Part, &Sprite, &mut Visibility)>,
    mut images: ResMut<Assets<Image>>,
    mut drawn: Local<Option<Scene>>,
) {
    let scene = Scene {
        unit: screen.density(),
        state: *state.get(),
        row: shown.row(),
        has_column: shown.has_column(),
        hover: hover.0,
        is_muted: mute.0,
        open: [studio.is_open(), sidebar.is_open()],
        street: street.0,
    };
    if drawn.as_ref() == Some(&scene) {
        return;
    }
    for (part, sprite, mut visibility) in &mut pictures {
        let canvas = draw(&scene, *part);
        visibility.set_if_neq(if canvas.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(canvas) = canvas
            && let Some(mut image) = images.get_mut(&sprite.image)
        {
            repaint(&mut image, canvas.into_sheet());
        }
    }
    *drawn = Some(scene);
}

fn draw(scene: &Scene, part: Part) -> Option<Canvas> {
    let is_walking = scene.state == GameState::Explore;
    let is_shown = match part {
        Part::Row => is_walking && !scene.row.is_empty(),
        Part::Column => is_walking && scene.has_column,
        Part::Place => is_walking,
        Part::Devices => matches!(scene.state, GameState::Sequencer | GameState::Groovebox),
    };
    is_shown.then(|| match part {
        Part::Row => draw_row(scene),
        Part::Column => draw_column(scene),
        Part::Place => draw_place(scene.unit, scene.street),
        Part::Devices => draw_devices(scene),
    })
}

fn draw_row(scene: &Scene) -> Canvas {
    let mut canvas = Canvas::dense(ROW_AREA, scene.unit);
    for plank in &scene.row {
        let area = plank.area;
        let is_lit = scene.hover == Some(plank.button);
        let is_on = plank.button == Button::Studio && scene.open[0];
        stud_plate(&mut canvas, area, is_lit, is_on);
        let color = if is_lit || is_on { 'λ' } else { '▇' };
        let middle = area.center().y;
        let sign = plank.button.sign(false);
        draw_sign(&mut canvas, IVec2::new(area.min.x + 8, middle), sign, color);
        let at = IVec2::new(area.min.x + SIGN_ROOM, middle - 3);
        Print::Text.write_shaded(&mut canvas, at, plank.name, color);
        let width = cap_width(plank.key);
        let cap = rect(area.max.x - EDGE - width, area.min.y + 4, width, 9);
        canvas.plate(cap, '▂');
        let y = cap.center().y - font::HEIGHT / 2;
        canvas.text_centered(cap.center().x, y, plank.key, 'Ψ');
    }
    canvas
}

fn draw_column(scene: &Scene) -> Canvas {
    let mut canvas = Canvas::dense(COLUMN_AREA, scene.unit);
    for (index, button) in Button::COLUMN.into_iter().enumerate() {
        let is_on = button == Button::World && scene.open[1];
        let is_lit = scene.hover == Some(button);
        let sign = button.sign(scene.is_muted);
        stud(&mut canvas, column_rect(index), sign, is_lit, is_on);
    }
    canvas
}

/// Табличка висит на нижнем краю мини-карты.
fn draw_place(unit: i32, street: Option<&str>) -> Canvas {
    let mut canvas = Canvas::dense(PLACE, unit);
    let Location::Ramon = Location::ALL[0];
    let area = place_area(street);
    slab(&mut canvas, area);
    let (x, y) = (area.center().x, area.min.y + 3);
    Print::Text.write_centered(&mut canvas, x, y, "Рамонь", '▇');
    if let Some(street) = street {
        Print::Text.write_centered(&mut canvas, x, y + 9, street, 'λ');
    }
    canvas
}

/// Табличка по ширине имени: у улицы своя строка.
fn place_area(street: Option<&str>) -> IRect {
    let widths =
        [Some("Рамонь"), street].map(|name| name.map_or(0, |name| Print::Text.width(name)));
    let width = (widths[0].max(widths[1]) + 8) / 2 * 2 + 1;
    let height = if street.is_some() {
        PLACE.height()
    } else {
        PLACE_LINE
    };
    rect(PLACE.center().x - width / 2, PLACE.min.y, width, height)
}

/// Нажатия по этим кнопкам ловят сетка и грувбокс, у каждого своя.
fn draw_devices(scene: &Scene) -> Canvas {
    let mut canvas = Canvas::dense(DEVICES, scene.unit);
    let is_grid = scene.state == GameState::Sequencer;
    for (area, sign, is_open) in [
        (sequencer::TOGGLE, Sign::Grid, is_grid),
        (groovebox::TOGGLE, Sign::Sliders, !is_grid),
    ] {
        let sign = if is_open { Sign::Cross } else { sign };
        stud(&mut canvas, area.inflate(-2), sign, false, false);
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::{super::layout::row, *};
    use crate::ui::snapshot;
    use crate::{
        controls::{Bindings, key_label},
        minimap,
        world::{Location, survey::streets},
    };

    #[test]
    fn place_hangs_under_the_map_and_its_name_fits() {
        assert!(!PLACE.intersect(minimap::AREA).is_empty());
        const { assert!(PLACE.max.y > minimap::AREA.max.y) };
        assert!(COLUMN_AREA.intersect(minimap::AREA).is_empty());
        assert_eq!(PLACE.center().x, minimap::AREA.center().x);
        for name in [None]
            .into_iter()
            .chain(streets().map(|(name, _)| Some(name)))
        {
            let area = place_area(name);
            assert_eq!(area.intersect(PLACE), area, "{name:?}");
        }
        assert_eq!(Location::ALL.len(), 1, "новому месту нужна своя табличка");
    }

    /// Кадры для просмотра глазами: `cargo test save_hud_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_hud_pictures() {
        let bindings = Bindings::default();
        let key = |action| key_label(bindings.key(action)).unwrap_or("-");
        let scene = |state, hover, is_muted| Scene {
            unit: snapshot::UNIT,
            state,
            row: row(Button::ROW.into_iter(), key),
            has_column: true,
            hover,
            is_muted,
            open: [false; 2],
            street: is_muted.then_some("ул. 50 лет Октября"),
        };
        for (name, scene) in [
            ("walk", scene(GameState::Explore, None, false)),
            ("lit", scene(GameState::Explore, Some(Button::Grid), true)),
            ("grid", scene(GameState::Sequencer, None, false)),
        ] {
            let parts = [Part::Row, Part::Column, Part::Place, Part::Devices];
            let pictures: Vec<_> = parts
                .iter()
                .filter_map(|part| draw(&scene, *part))
                .collect();
            snapshot::save(&format!("hud/{name}"), rect(0, 0, 320, 180), 'v', &pictures);
        }
    }
}
