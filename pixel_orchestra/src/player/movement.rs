//! Ход героя по миру: разгон, торможение, столкновения и прыжок. Без ECS.

use bevy::math::{Rect, Vec2};

use crate::world::{WorldMap, to_screen};

/// Полная скорость, пикселей в секунду.
pub const FULL_SPEED: f32 = 76.0;
/// Разгон до полной скорости занимает около восьмой доли секунды:
/// вес уже чувствуется, а управление ещё не вязкое.
const PUSH: f32 = 600.0;
/// Торможение чуть резче разгона.
const BRAKE: f32 = 700.0;

/// Область ног относительно места героя. Она меньше тайла, чтобы ребёнок
/// легко проходил в проёмы шириной в один тайл.
pub const FEET: Rect = Rect {
    min: Vec2::new(-5.0, -8.0),
    max: Vec2::new(5.0, -2.0),
};

/// Высота прыжка в пикселях и его время от земли до земли.
const JUMP_HEIGHT: f32 = 14.0;
const JUMP_SECONDS: f32 = 0.5;
const GRAVITY: f32 = 8.0 * JUMP_HEIGHT / (JUMP_SECONDS * JUMP_SECONDS);

/// Прыжок на месте или на ходу. Проходимость он не меняет: через стены и воду не перепрыгнуть.
#[derive(Debug, Clone, Copy, Default)]
pub struct Jump {
    height: f32,
    speed: f32,
}

impl Jump {
    /// Отталкивается от земли. В воздухе ничего не происходит.
    pub fn start(&mut self) {
        if !self.is_airborne() {
            self.speed = GRAVITY * JUMP_SECONDS / 2.0;
        }
    }

    pub fn advance(&mut self, seconds: f32) {
        if !self.is_airborne() {
            return;
        }
        // Точная формула: высота прыжка не зависит от частоты кадров.
        self.height += (self.speed - GRAVITY * seconds / 2.0) * seconds;
        self.speed -= GRAVITY * seconds;
        if self.height <= 0.0 {
            *self = Self::default();
        }
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn is_airborne(&self) -> bool {
        self.height > 0.0 || self.speed > 0.0
    }
}

/// Новая скорость, если игрок просит идти в сторону `wanted` длиной от 0 до 1.
pub fn change_speed(velocity: Vec2, wanted: Vec2, seconds: f32) -> Vec2 {
    let target = wanted * FULL_SPEED;
    let power = if target.length_squared() < velocity.length_squared() {
        BRAKE
    } else {
        PUSH
    };
    velocity.move_towards(target, power * seconds)
}

/// В изометрии одна стрелка ведёт вдоль дорожек: вверх — это вправо и вверх под 2:1,
/// а две сразу — прямо по экрану. Скорость везде одинаковая.
pub fn along_paths(wanted: Vec2) -> Vec2 {
    to_screen(wanted).normalize_or_zero() * wanted.length()
}

/// Двигает по осям отдельно, поэтому вдоль стены герой скользит, а не застревает.
/// Шаги не длиннее пикселя: сквозь тайл проскочить нельзя.
pub fn move_with_collisions(map: &WorldMap, mut position: Vec2, delta: Vec2) -> Vec2 {
    let steps = delta.abs().max_element().ceil();
    if steps < 1.0 {
        return position;
    }
    let step = delta / steps;
    for _ in 0..steps as u32 {
        for axis_step in [Vec2::new(step.x, 0.0), Vec2::new(0.0, step.y)] {
            let next = position + axis_step;
            if can_stand(map, next) {
                position = next;
            }
        }
    }
    position
}

fn can_stand(map: &WorldMap, position: Vec2) -> bool {
    !map.is_rect_blocked(Rect {
        min: position + FEET.min,
        max: position + FEET.max,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{TILE_SIZE, drawn_map::parse};

    #[test]
    fn one_arrow_follows_the_paths_and_two_go_straight() {
        let slope = Vec2::new(2.0, 1.0).normalize();
        let half = std::f32::consts::FRAC_1_SQRT_2;
        for (keys, way) in [
            (Vec2::Y, slope),
            (Vec2::NEG_Y, -slope),
            (Vec2::X, slope * Vec2::new(1.0, -1.0)),
            (Vec2::NEG_X, slope * Vec2::new(-1.0, 1.0)),
            (Vec2::splat(half), Vec2::X),
            (Vec2::new(-half, half), Vec2::Y),
            (Vec2::ZERO, Vec2::ZERO),
        ] {
            assert!(along_paths(keys).distance(way) < 1e-5, "{keys}");
        }
        assert!((along_paths(Vec2::new(0.3, 0.2)).length() - 0.13_f32.sqrt()).abs() < 1e-5);
    }

    fn map(rows: &[&str]) -> WorldMap {
        parse(rows)
    }

    #[test]
    fn jump_is_the_same_at_any_frame_rate_and_cannot_be_repeated_in_the_air() {
        for rate in [30.0, 60.0, 144.0] {
            let (mut jump, mut top, mut frames) = (Jump::default(), 0.0_f32, 0.0);
            jump.start();
            while jump.is_airborne() {
                jump.advance(1.0 / rate);
                top = top.max(jump.height());
                frames += 1.0;
                jump.start();
                if jump.height() == 0.0 {
                    break;
                }
            }
            assert!((top - JUMP_HEIGHT).abs() < 0.3, "{rate}: {top}");
            assert!((frames / rate - JUMP_SECONDS).abs() <= 1.5 / rate, "{rate}");
        }
    }

    #[test]
    fn walks_freely_on_grass() {
        let map = map(&["....", ".@..", "...."]);
        let start = map.start_position();
        let end = move_with_collisions(&map, start, Vec2::new(5.0, -3.0));
        assert!(end.distance(start + Vec2::new(5.0, -3.0)) < 0.001);
    }

    #[test]
    fn tree_stops_even_a_huge_step() {
        let map = map(&["@.T.."]);
        let end = move_with_collisions(&map, map.start_position(), Vec2::new(60.0, 0.0));
        let tree_left_edge = 2.0 * TILE_SIZE;
        assert!(end.x + FEET.max.x <= tree_left_edge);
        assert!(end.x + FEET.max.x > tree_left_edge - 1.5);
    }

    #[test]
    fn slides_along_a_wall() {
        let map = map(&["TTTT", "@...", "...."]);
        let start = map.start_position();
        let end = move_with_collisions(&map, start, Vec2::new(20.0, 20.0));
        assert!((end.x - start.x - 20.0).abs() < 0.001);
        assert!(can_stand(&map, end));
    }

    #[test]
    fn wall_around_is_solid() {
        let map = map(&["@"]);
        let end = move_with_collisions(&map, map.start_position(), Vec2::new(-100.0, 100.0));
        assert!(can_stand(&map, end));
    }

    #[test]
    fn fits_through_a_one_tile_gap() {
        let map = map(&["T.T", "T.T", "T@T"]);
        let start = map.start_position();
        let end = move_with_collisions(&map, start, Vec2::new(0.0, 2.0 * TILE_SIZE));
        assert!((end.y - start.y - 2.0 * TILE_SIZE).abs() < 0.001);
    }

    #[test]
    fn small_steps_are_not_lost_at_high_frame_rate() {
        let map = map(&["@..."]);
        let start = map.start_position();
        let mut position = start;
        for _ in 0..100 {
            position = move_with_collisions(&map, position, Vec2::new(0.1, 0.0));
        }
        assert!((position.x - start.x - 10.0).abs() < 0.01);
    }

    #[test]
    fn speed_grows_and_fades_smoothly() {
        let frame = 1.0 / 60.0;
        let mut velocity = Vec2::ZERO;
        let mut frames = 0;
        while velocity.x < FULL_SPEED {
            let next = change_speed(velocity, Vec2::X, frame);
            assert!(next.x > velocity.x && next.x - velocity.x < FULL_SPEED / 4.0);
            velocity = next;
            frames += 1;
        }
        assert!((5..12).contains(&frames), "{frames}");

        while velocity != Vec2::ZERO {
            velocity = change_speed(velocity, Vec2::ZERO, frame);
            frames -= 1;
        }
        assert!(frames >= 0, "тормозит не дольше, чем разгоняется");
    }
}
