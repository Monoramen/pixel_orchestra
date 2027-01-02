//! Панели и корпуса приборов.

use bevy::math::{IRect, IVec2};

use super::{Canvas, board, rect};

/// Панель: то же окно, что и у меню.
pub fn panel(canvas: &mut Canvas, area: IRect) {
    board(canvas, area);
}

/// Низкая панель: та же тонкая медная кромка вокруг сливового поля.
pub fn slab(canvas: &mut Canvas, area: IRect) {
    board(canvas, area);
}

/// Ширина деревянной боковины.
pub const SIDE: i32 = 6;

/// Корпус музыкального прибора: сливовое поле между деревянными боковинами на винтах.
pub fn case(canvas: &mut Canvas, area: IRect) {
    slab(canvas, area);
    for left in [area.min.x, area.max.x - SIDE] {
        let side = rect(left, area.min.y, SIDE, area.height());
        canvas.plate(side, 'k');
        let wood = side.inflate(-1);
        for (x, color) in ['■', '□', '■', '▲'].into_iter().enumerate() {
            canvas.fill(
                rect(wood.min.x + x as i32, wood.min.y, 1, wood.height()),
                color,
            );
        }
        for y in [wood.min.y + 3, wood.max.y - 5] {
            canvas.fill(rect(wood.min.x + 1, y, 2, 2), 'σ');
            canvas.dot(IVec2::new(wood.min.x + 2, y + 1), 'ε');
        }
    }
}
