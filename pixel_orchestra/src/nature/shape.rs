//! Форма воды и ямок: круги на тайлах и перемычки между соседними. Край неровный. Без ECS.

use bevy::math::{IVec2, Vec2};

use crate::world::{SIDES, TILE_SIZE, wobble};

/// Насколько пиксель мира глубоко внутри фигуры: больше нуля — внутри, меньше — снаружи.
/// Тайл самого пикселя должен входить в фигуру. `radius` — половина ширины русла.
pub fn depth(at: IVec2, radius: f32, joined: impl Fn(IVec2) -> bool) -> f32 {
    let tile = at.div_euclid(IVec2::splat(TILE_SIZE as i32));
    let point = at.as_vec2() + 0.5 + wobble(at) * 0.5;
    let from_center = point - (tile.as_vec2() + 0.5) * TILE_SIZE;
    let half = TILE_SIZE / 2.0;
    let sides = SIDES.map(|side| joined(tile + side));
    let ways = SIDES.map(IVec2::as_vec2);
    let mut nearest = from_center.length();
    // Поворот срезает угол: русло лесенкой превращается в плавную диагональ.
    let turn = (0..4).find(|first| {
        let second = (first + 1) % 4;
        sides[*first] && sides[second] && sides.iter().filter(|side| **side).count() == 2
    });
    if let Some(first) = turn {
        let (start, end) = (ways[first] * half, ways[(first + 1) % 4] * half);
        let line = end - start;
        let part = (from_center - start).dot(line) / line.length_squared();
        nearest = from_center.distance(start + line * part.clamp(0.0, 1.0));
    }
    for (way, _) in ways
        .into_iter()
        .zip(sides)
        .filter(|(_, side)| *side && turn.is_none())
    {
        let along = from_center.dot(way).clamp(0.0, half + 1.0);
        nearest = nearest.min(from_center.distance(way * along));
    }
    // Четыре тайла квадратом — это лужа, а не кольцо.
    let corner = Vec2::ONE.copysign(from_center).as_ivec2();
    let (x, y) = (IVec2::new(corner.x, 0), IVec2::new(0, corner.y));
    if joined(tile + x) && joined(tile + y) && joined(tile + corner) {
        return radius;
    }
    radius - nearest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_join_into_one_shape() {
        let row = |tile: IVec2| tile.y == 0;
        for x in 0..64 {
            assert!(depth(IVec2::new(x, 8), 5.0, row) > 0.0, "{x}");
            assert!(depth(IVec2::new(x, 0), 5.0, row) < 0.0, "{x}");
        }
        let alone = |tile: IVec2| tile == IVec2::ZERO;
        assert!(depth(IVec2::new(8, 8), 5.0, alone) > 0.0);
        assert!(depth(IVec2::new(0, 8), 5.0, alone) < 0.0);
    }

    #[test]
    fn pool_has_no_hole_in_the_middle() {
        for index in 0..256 {
            let at = IVec2::new(8 + index % 16, 8 + index / 16);
            assert!(depth(at, 5.0, |_| true) > 0.0, "{at}");
        }
    }
}
