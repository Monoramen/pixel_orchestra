//! Как выглядит кнопка меню и дирижёрская палочка, которая показывает на выбранную.

use bevy::math::{IVec2, Vec2};

use super::Canvas;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Rest,
    /// Выбрана стрелками или мышью.
    Selected,
    Pressed,
}

/// Дирижёрская палочка показывает на выбранную кнопку. `tip` — её светлый конец.
pub fn wand(canvas: &mut Canvas, tip: IVec2) {
    let end = tip.as_vec2() + 0.5;
    let along = Vec2::new(-10.0, 10.0);
    let shadow = Vec2::new(0.0, 0.8);
    canvas.stroke(end + shadow, end + along + shadow, 1.0, 'k');
    canvas.stroke(end + along * 0.6, end + along, 1.4, 'b');
    canvas.stroke(end, end + along * 0.65, 0.8, 'w');
    spark(canvas, tip);
}

/// Искра на конце палочки: мягкое свечение и тонкие лучи.
pub fn spark(canvas: &mut Canvas, at: IVec2) {
    let middle = at.as_vec2() + 0.5;
    canvas.halo(middle, Vec2::splat(3.5), 'y', 0.45);
    let width = canvas.hair_width();
    for ray in [Vec2::new(2.5, 0.0), Vec2::new(0.0, 2.5)] {
        canvas.stroke(middle - ray, middle + ray, width, 'y');
    }
    canvas.stroke(middle, middle, 1.4, 'w');
}
