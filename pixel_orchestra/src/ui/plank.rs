//! Плашка — кнопка с надписью, и тёмное окно в золотой рамке, на котором плашки лежат.
//! Так выглядят главный экран, пауза и настройки.

use bevy::math::{IRect, IVec2};

use super::{Canvas, Look, font, rect, wand};

/// Надписи на плашках вдвое крупнее обычных.
const BIG: i32 = 2;
/// Высота крупной надписи.
pub const BIG_HEIGHT: i32 = font::HEIGHT * BIG;
/// Место значка у левого края плашки.
pub const ICON_ROOM: i32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Usual,
    /// Выбранный раздел или вариант: у левого края золотая полоска.
    Open,
    /// Действие, о котором можно пожалеть.
    Warning,
}

pub fn big_width(text: &str) -> i32 {
    font::width(text) * BIG
}

/// Крупная надпись с тенью. `at` — её левый верхний угол.
pub fn big_text(canvas: &mut Canvas, at: IVec2, text: &str, symbol: char) {
    for (shift, symbol) in [(1, 'k'), (0, symbol)] {
        write_big(canvas, at + shift, text, symbol);
    }
}

pub fn big_text_centered(canvas: &mut Canvas, x: i32, y: i32, text: &str, symbol: char) {
    let at = IVec2::new(x - big_width(text) / 2, y);
    big_text(canvas, at, text, symbol);
}

fn write_big(canvas: &mut Canvas, at: IVec2, text: &str, symbol: char) {
    for (x, y) in font::dots(text) {
        // Чёрточка «Й» прижата к букве, иначе она вылезла бы за плашку.
        let corner = at + IVec2::new(x * BIG, y * BIG + i32::from(y < 0));
        canvas.fill(rect(corner.x, corner.y, BIG, BIG), symbol);
    }
}

/// Тёмное окно с тонкой золотой рамкой.
pub fn board(canvas: &mut Canvas, area: IRect) {
    canvas.plate(area, 'k');
    canvas.plate(area.inflate(-1), '|');
    canvas.fill(area.inflate(-2), 'k');
    let inside = area.inflate(-3);
    canvas.fill(inside, 'ш');
    // Уголки: точка золота внутри рамки.
    let last = inside.max - 1;
    for x in [inside.min.x + 1, last.x - 1] {
        for y in [inside.min.y + 1, last.y - 1] {
            canvas.dot(IVec2::new(x, y), '|');
        }
    }
}

/// Рисует плашку. `icon_room` — сколько места слева оставить под значок.
/// Возвращает, где она оказалась: нажатая опущена на точку.
pub fn plank(
    canvas: &mut Canvas,
    area: IRect,
    label: &str,
    look: Look,
    tone: Tone,
    icon_room: i32,
) -> IRect {
    let down = IVec2::Y * i32::from(look == Look::Pressed);
    let place = IRect::from_corners(area.min + down, area.max + down);
    // Поле, светлая кромка сверху, тень снизу.
    let (body, light, shade) = match (look, tone) {
        (Look::Selected { .. }, Tone::Warning) => ('%', '&', 'Z'),
        (Look::Pressed, Tone::Warning) => ('Z', '%', 'B'),
        (Look::Selected { .. }, _) => ('|', 's', ']'),
        (Look::Pressed, _) => ('{', '}', '['),
        (Look::Rest, _) => ('б', '2', 'T'),
    };
    canvas.plate(place, 'k');
    let inside = place.inflate(-1);
    canvas.fill(inside, body);
    canvas.fill(rect(inside.min.x, inside.min.y, inside.width(), 1), light);
    let bottom = inside.max.y - 1;
    canvas.fill(rect(inside.min.x, bottom, inside.width(), 1), shade);
    if tone == Tone::Open {
        let mark = if look == Look::Rest { '|' } else { 'k' };
        let height = inside.height() - 4;
        canvas.fill(rect(inside.min.x, inside.min.y + 2, 2, height), mark);
    }

    let left = place.min.x + icon_room;
    let at = IVec2::new(
        (left + place.max.x - big_width(label)) / 2,
        place.min.y + (place.height() - BIG_HEIGHT) / 2 + 1,
    );
    match (look, tone) {
        // На золоте тёмные буквы, тень им не нужна.
        (Look::Selected { .. } | Look::Pressed, Tone::Usual | Tone::Open) => {
            write_big(canvas, at, label, 'k');
        }
        (Look::Rest, Tone::Open) => big_text(canvas, at, label, '|'),
        _ => big_text(canvas, at, label, 'w'),
    }
    place
}

/// Палочка у левого края выбранной плашки или строки, кивает на каждый удар.
pub fn point_at_plank(canvas: &mut Canvas, area: IRect, beat: f32) {
    let nod = i32::from(beat.fract() < 0.3);
    wand(
        canvas,
        IVec2::new(area.min.x - 3, area.center().y - 2 + nod),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_differ_and_the_pressed_plank_goes_down() {
        let area = rect(0, 0, 60, 18);
        let looks = [Look::Rest, Look::Selected { turn: 0.0 }, Look::Pressed];
        let mut seen = Vec::new();
        for tone in [Tone::Usual, Tone::Open, Tone::Warning] {
            for look in looks {
                let mut canvas = Canvas::new(rect(0, 0, 60, 20));
                let place = plank(&mut canvas, area, "ДА", look, tone, 0);
                assert_eq!(place.min.y, i32::from(look == Look::Pressed));
                assert!(
                    !seen.contains(&canvas.rgba) || tone == Tone::Warning && look == Look::Rest
                );
                seen.push(canvas.rgba);
            }
        }
    }
}
