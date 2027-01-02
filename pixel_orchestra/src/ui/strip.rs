//! Строгие детали панелей с дорожками: кнопка с надписью, знак «играть» и бледная нота усадьбы.
//! Из них сложены и сетка, и дорожки на прогулке.

use bevy::math::{IRect, IVec2};

use super::{Canvas, Look, Tone, button, font, rect};
use crate::sequencer::LOOP_STEPS;

/// Кнопка с надписью, та же, что в меню. Под курсором она янтарная.
pub fn text_button(canvas: &mut Canvas, area: IRect, text: &str, color: char, is_lit: bool) {
    let look = if is_lit { Look::Selected } else { Look::Rest };
    let place = button(canvas, area, look, Tone::Usual);
    let y = place.center().y - font::HEIGHT / 2;
    let color = if is_lit { 'ξ' } else { color };
    canvas.text_centered(place.center().x, y, text, color);
}

/// Мятная кнопка «играть»: на ней квадрат, пока музыка играет, и треугольник, пока стоит.
pub fn play_button(canvas: &mut Canvas, area: IRect, playing: bool, is_lit: bool) {
    canvas.drop_shadow(area, 2.0);
    let top = if is_lit { '◇' } else { 'ψ' };
    canvas.surface(area, 2.0, Some('n'), (top, 'ψ'));
    canvas.hairline(area, 2, true, '◇');
    let center = area.center();
    if playing {
        canvas.fill(rect(center.x - 2, center.y - 2, 4, 4), 'ξ');
        return;
    }
    arrow(canvas, center, true, 'ξ');
}

/// Стрелка вправо или влево, 3×5 точек.
pub fn arrow(canvas: &mut Canvas, center: IVec2, forward: bool, symbol: char) {
    const RIGHT: [&str; 5] = ["#..", "##.", "###", "##.", "#.."];
    const LEFT: [&str; 5] = ["..#", ".##", "###", ".##", "..#"];
    if canvas.unit() > 1 {
        let way = if forward { IVec2::X } else { IVec2::NEG_X };
        canvas.wedge(center.as_vec2() + 0.5, way, 2.4, symbol);
        return;
    }
    let rows = if forward { RIGHT } else { LEFT };
    canvas.stencil(center - IVec2::new(1, 2), &rows, symbol);
}

/// Правый край ноты, которая начинается в шаге `step` и тянется `length` шагов: не дальше конца такта.
pub fn note_end(step: usize, length: f64, cell: impl Fn(usize) -> IRect) -> i32 {
    let end = (step as f64 + length).min(LOOP_STEPS as f64);
    let last = (end.ceil() as usize).clamp(step + 1, LOOP_STEPS) - 1;
    let part = (end - last as f64).clamp(0.25, 1.0);
    let cell = cell(last);
    cell.min.x + (part * f64::from(cell.width())).round() as i32
}

/// Удар усадьбы: бледная чёрточка посередине клетки.
pub fn faint_hit(canvas: &mut Canvas, cell: IRect) {
    canvas.fill(rect(cell.min.x + 2, cell.center().y - 1, 3, 2), 'i');
}

/// Нота усадьбы: тонкая и бледная, чтобы своя была заметнее. Тянется до `right`.
pub fn faint_note(canvas: &mut Canvas, cell: IRect, right: i32, key: u8) {
    let thick = if cell.height() > 10 { 2 } else { 1 };
    // Две октавы на всю клетку, дальше — по кругу: важно, куда идёт мелодия.
    let height = i32::from(key % 24) * (cell.height() - 1 - thick) / 24;
    let top = cell.max.y - 1 - thick - height;
    let width = (right - 1 - cell.min.x).max(2);
    canvas.fill(rect(cell.min.x, top, width, thick), 'i');
}
