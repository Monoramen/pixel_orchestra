//! Плашка — кнопка с надписью, и сливовое окно в медной рамке, на котором плашки лежат.
//! Из них сложены главный экран, пауза, настройки и панели на прогулке.

use bevy::math::{IRect, IVec2};

use super::{Canvas, Look, Print, Sign, draw_sign, rect, wand};

/// Место значка у левого края плашки.
pub const ICON_ROOM: i32 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Usual,
    /// Выбранный раздел или вариант: у левого края янтарная полоска.
    Open,
    /// Действие, о котором можно пожалеть.
    Warning,
    /// Мятная: пускает музыку.
    Play,
}

pub fn big_width(text: &str) -> i32 {
    Print::Big.width(text)
}

/// Поле окна или кнопки: сверху светлее, книзу темнее.
pub fn fade(canvas: &mut Canvas, area: IRect, top: char, bottom: char) {
    canvas.fade(area, top, bottom);
}

/// Сливовое окно в тонкой медной кромке с мягкой тенью.
pub fn board(canvas: &mut Canvas, area: IRect) {
    canvas.drop_shadow(area, WINDOW_ROUND);
    canvas.surface(area, WINDOW_ROUND, Some('δ'), ('β', 'π'));
    canvas.hairline(area, WINDOW_ROUND as i32, true, 'Δ');
}

/// Скругление окна и кнопки в точках интерфейса.
pub const WINDOW_ROUND: f32 = 3.0;
pub const ROUND: f32 = 2.0;

/// Высота шапки вместе с чертой под ней.
pub const HEAD: i32 = 24;
const CLOSE: i32 = 13;

/// Окно с заголовком, чертой под ним и крестиком. Место крестика даёт [`close_rect`].
pub fn window(canvas: &mut Canvas, area: IRect, title: &str) {
    board(canvas, area);
    let at = area.min + IVec2::new(10, 8);
    Print::Title.write_shaded(canvas, at, title, 'λ');
    let line = rect(at.x, area.min.y + HEAD - 1, area.width() - 20, 1);
    canvas.fill(line, 'θ');
}

/// Крестик в правом верхнем углу окна.
pub const fn close_rect(area: IRect) -> IRect {
    rect(area.max.x - 8 - CLOSE, area.min.y + 7, CLOSE, CLOSE)
}

pub fn draw_close(canvas: &mut Canvas, area: IRect, look: Look) {
    let place = close_rect(area);
    let color = match look {
        Look::Rest => 'Ψ',
        Look::Selected => {
            canvas.surface(place, ROUND, Some('ε'), ('η', 'η'));
            'λ'
        }
        Look::Pressed => 'μ',
    };
    let center = place.center() + IVec2::Y * i32::from(look == Look::Pressed);
    draw_sign(canvas, center, Sign::Cross, color);
}

/// Углублённая тёмная карточка внутри окна. У выбранной янтарная кромка.
pub fn card_plate(canvas: &mut Canvas, area: IRect, is_open: bool) {
    let edge = if is_open { 'μ' } else { 'Δ' };
    canvas.surface(area, ROUND, Some(edge), ('△', '△'));
}

/// Кнопка без надписи. Возвращает, где она оказалась: нажатая опущена на точку.
pub fn button(canvas: &mut Canvas, area: IRect, look: Look, tone: Tone) -> IRect {
    let down = IVec2::Y * i32::from(look == Look::Pressed);
    let place = IRect::from_corners(area.min + down, area.max + down);
    // Кромка, светлая черта сверху, поле сверху и снизу.
    let [edge, light, top, bottom] = match (look, tone) {
        (Look::Selected, Tone::Warning) => ['B', '&', '%', 'Z'],
        (Look::Pressed, Tone::Warning) => ['B', '%', 'Z', 'Z'],
        (Look::Selected, _) => ['τ', 'λ', 'λ', 'μ'],
        (Look::Pressed, _) => ['τ', 'μ', 'μ', 'μ'],
        (Look::Rest, Tone::Play) => ['e', '◇', '◇', 'ψ'],
        (Look::Rest, _) => ['ε', '▆', 'ζ', 'η'],
    };
    if look != Look::Pressed {
        canvas.drop_shadow(place, ROUND);
    }
    canvas.surface(place, ROUND, Some(edge), (top, bottom));
    canvas.hairline(place, ROUND as i32, true, light);
    if tone == Tone::Open {
        let mark = if look == Look::Rest { 'λ' } else { 'ξ' };
        // На низкой кнопке полоска у края задела бы надпись: там она снизу.
        let bar = if place.height() < 14 {
            rect(place.min.x + 4, place.max.y - 2, place.width() - 8, 1)
        } else {
            rect(place.min.x + 2, place.min.y + 3, 2, place.height() - 6)
        };
        canvas.plate(bar, mark);
    }
    place
}

/// Каким цветом писать на кнопке.
pub fn label_color(look: Look, tone: Tone) -> char {
    match (look, tone) {
        // На золоте и на мяте тёмные буквы.
        (Look::Selected | Look::Pressed, Tone::Usual | Tone::Open | Tone::Play)
        | (Look::Rest, Tone::Play) => 'ξ',
        (Look::Rest, Tone::Open) => 'λ',
        _ => '▇',
    }
}

/// Рисует кнопку с крупной надписью. `icon_room` — сколько места слева занимает значок, 0 — значка нет.
/// Возвращает, где она оказалась.
pub fn plank(
    canvas: &mut Canvas,
    area: IRect,
    label: &str,
    look: Look,
    tone: Tone,
    icon_room: i32,
) -> IRect {
    let place = button(canvas, area, look, tone);
    // Чуть выше середины: внизу место хвостикам «р» и «у».
    let top = place.min.y + (place.height() - Print::Big.height()) / 2;
    // Рядом со значками надписи стоят столбцом, без значков — посередине.
    let left = (icon_room > 0).then_some(place.min.x + icon_room);
    write_label(canvas, Print::Big, place, (left, top), label, (look, tone));
    place
}

/// Небольшая кнопка с мелкой надписью посередине.
pub fn small_plank(canvas: &mut Canvas, area: IRect, label: &str, look: Look, tone: Tone) -> IRect {
    let place = button(canvas, area, look, tone);
    let top = place.min.y + (place.height() - Print::Text.height()) / 2;
    write_label(canvas, Print::Text, place, (None, top), label, (look, tone));
    place
}

/// Без левого края надпись встаёт посередине.
fn write_label(
    canvas: &mut Canvas,
    print: Print,
    place: IRect,
    (left, top): (Option<i32>, i32),
    label: &str,
    (look, tone): (Look, Tone),
) {
    let color = label_color(look, tone);
    // Тёмным буквам тень не нужна.
    let is_dark = color == 'ξ';
    let middle = place.center().x;
    match left {
        Some(left) if is_dark => print.write(canvas, IVec2::new(left, top), label, color),
        Some(left) => print.write_shaded(canvas, IVec2::new(left, top), label, color),
        None if is_dark => print.write_centered(canvas, middle, top, label, color),
        None => print.write_centered_shaded(canvas, middle, top, label, color),
    }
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
        let looks = [Look::Rest, Look::Selected, Look::Pressed];
        let mut seen = Vec::new();
        for tone in [Tone::Usual, Tone::Open, Tone::Warning, Tone::Play] {
            for look in looks {
                let mut canvas = Canvas::new(rect(0, 0, 60, 20));
                let place = plank(&mut canvas, area, "Да", look, tone, 0);
                assert_eq!(place.min.y, i32::from(look == Look::Pressed));
                let is_same = tone == Tone::Warning && look == Look::Rest
                    || tone == Tone::Play && look != Look::Rest;
                assert!(!seen.contains(&canvas.rgba) || is_same);
                seen.push(canvas.rgba);
            }
        }
    }
}
