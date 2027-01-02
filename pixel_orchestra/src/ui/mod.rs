//! Общие кирпичики интерфейса, внешний вид — по `docs/STYLE.md`.
//! Прямоугольники заданы в пикселях холста 320×180 от левого верхнего угла,
//! а показываются дочерними сущностями камеры интерфейса.

mod canvas;
mod choice;
pub mod font;
mod glass;
pub mod mono;
mod notes;
mod plank;
mod print;
#[cfg(test)]
pub mod snapshot;
mod strip;
mod stud;
mod wand;

pub use canvas::{Canvas, DENSEST};
pub use choice::{Choice, MenuKeys, PENTATONIC, confirm, uses};
pub use glass::{SIDE, case, panel, slab};
pub use notes::{
    CARD_SIZE, CellLook, NoteLook, bar, card, card_notes, card_step, cell, empty_card, flying_note,
    note_name, pitch_ramp, ramp, step_notes,
};
pub use plank::{
    HEAD, ICON_ROOM, Tone, WINDOW_ROUND, big_width, board, button, card_plate, close_rect,
    draw_close, fade, label_color, plank, point_at_plank, small_plank, window,
};
pub use print::Print;
pub use strip::{arrow, faint_hit, faint_note, note_end, play_button, text_button};
pub use stud::{Sign, draw_sign, stud, stud_plate};
pub use wand::{Look, spark, wand};

use bevy::{math::IRect, prelude::*};

use crate::{
    art::{
        GameArt,
        icons::{ICON_COLUMNS, Icon},
        palette,
        pixels::{PixelSheet, SPRITE_SIZE},
    },
    camera::UI_SIZE,
};

/// Интерфейс выше всего, что есть в мире.
pub const UI_Z: f32 = 100.0;

/// Столько точек вокруг холста хватает и самому вытянутому окну.
const BEYOND_THE_SCREEN: i32 = 1000;

/// Непрозрачность темноты под панелью.
const SHADE_ALPHA: f32 = 0.62;

pub const fn rect(x: i32, y: i32, width: i32, height: i32) -> IRect {
    IRect {
        min: IVec2::new(x, y),
        max: IVec2::new(x + width, y + height),
    }
}

/// Центр прямоугольника холста относительно камеры: у неё ось Y вверх.
pub fn place(rect: IRect, z: f32) -> Transform {
    let center = rect.min.as_vec2() + rect.size().as_vec2() / 2.0 - UI_SIZE.as_vec2() / 2.0;
    Transform::from_xyz(center.x, -center.y, z)
}

pub fn block(rect: IRect, symbol: char, z: f32) -> (Sprite, Transform) {
    let sprite = Sprite::from_color(palette::color(symbol), rect.size().as_vec2());
    (sprite, place(rect, z))
}

/// Сплошной цвет на всё окно: оно бывает шире и выше холста.
pub fn backdrop(symbol: char, z: f32) -> (Sprite, Transform) {
    let screen = rect(0, 0, UI_SIZE.x as i32, UI_SIZE.y as i32);
    block(screen.inflate(BEYOND_THE_SCREEN), symbol, z)
}

/// Темнота на весь экран под панелью.
pub fn shade(z: f32) -> (Sprite, Transform) {
    let (mut sprite, place) = backdrop('z', z);
    let [red, green, blue, _] = palette::rgba('z').expect("цвет ночи есть в палитре");
    let [red, green, blue, alpha] = palette::overlay([red, green, blue], SHADE_ALPHA);
    sprite.color = Color::srgba_u8(red, green, blue, alpha);
    (sprite, place)
}

/// Готовый рисунок на своём месте холста. Размер задан точками интерфейса: сама картинка бывает плотнее.
pub fn picture(images: &mut Assets<Image>, canvas: Canvas, z: f32) -> (Sprite, Transform) {
    let area = canvas.area();
    let image = images.add(canvas.into_sheet().into_image());
    let sprite = Sprite {
        custom_size: Some(area.size().as_vec2()),
        ..Sprite::from_image(image)
    };
    (sprite, place(area, z))
}

/// Показывает новый рисунок вместо прежнего. Он может быть и другого размера: пикселей в точке бывает разное число.
pub fn repaint(image: &mut Image, sheet: PixelSheet) {
    if image.size() == UVec2::new(sheet.width as u32, sheet.height as u32) {
        image.data = Some(sheet.rgba);
    } else {
        *image = sheet.into_image();
    }
}

pub fn icon(art: &GameArt, icon: Icon) -> Sprite {
    Sprite::from_atlas_image(
        art.icons.clone(),
        TextureAtlas {
            layout: art.icons_layout.clone(),
            index: icon.index(),
        },
    )
}

/// Кадр значка в листе: ненайденный предмет виден только силуэтом.
pub fn icon_frame(icon: Icon, found: bool) -> usize {
    icon.index() + if found { 0 } else { ICON_COLUMNS }
}

/// Лист значков для рисования на холсте: сверху цветные, под ними силуэты.
pub fn icon_sheet(art: &GameArt, images: &Assets<Image>) -> PixelSheet {
    let icons = images.get(&art.icons).and_then(|image| image.data.clone());
    let (width, height) = (ICON_COLUMNS * SPRITE_SIZE, 2 * SPRITE_SIZE);
    PixelSheet {
        width,
        height,
        // Без картинки значков просто не видно.
        rgba: icons.unwrap_or_else(|| vec![0; width * height * 4]),
    }
}

/// Значок на холсте. Ненайденный виден силуэтом.
pub fn draw_icon(
    canvas: &mut Canvas,
    sheet: &PixelSheet,
    icon: Icon,
    found: bool,
    corner: IVec2,
    alpha: f32,
) {
    let frame = icon_frame(icon, found);
    let frame = UVec2::new((frame % ICON_COLUMNS) as u32, (frame / ICON_COLUMNS) as u32);
    canvas.paste_part(corner, sheet, SPRITE_SIZE, frame, alpha);
}

pub fn contains(rect: IRect, point: IVec2) -> bool {
    point.cmpge(rect.min).all() && point.cmplt(rect.max).all()
}

/// Ближайшее место в сторону `direction` (вправо и вниз со знаком плюс) для стрелок и геймпада.
pub fn nearest<T>(
    from: IRect,
    direction: IVec2,
    targets: impl Iterator<Item = (T, IRect)>,
) -> Option<T> {
    targets
        .filter_map(|(target, rect)| {
            let delta = rect.center() - from.center();
            let along = delta.dot(direction);
            let across = delta.dot(direction.perp()).abs();
            // По горизонтали остаёмся в своём ряду.
            let same_row = rect.min.y < from.max.y && from.min.y < rect.max.y;
            let allowed = along > 0 && (direction.y != 0 || same_row);
            allowed.then_some(((along, across), target))
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, target)| target)
}
