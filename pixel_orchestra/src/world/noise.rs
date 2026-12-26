//! Повторяемая случайность: одинаковые числа на входе дают одинаковый результат
//! на любом компьютере. Поэтому здесь нет синусов: их точность зависит от системы.

use bevy::math::{IVec2, Vec2};

/// Перемешивает seed, назначение числа и координаты.
pub fn hash(seed: u32, salt: u32, at: IVec2) -> u32 {
    let mut value = (u64::from(seed) << 32) | u64::from(salt);
    for part in [at.x, at.y] {
        value = scramble(value ^ u64::from(part as u32));
    }
    (value >> 32) as u32
}

fn scramble(value: u64) -> u64 {
    let mut value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// Число от 0 до 1, не включая 1.
pub fn chance(seed: u32, salt: u32, at: IVec2) -> f32 {
    (hash(seed, salt, at) >> 8) as f32 / (1 << 24) as f32
}

/// Плавный шум от 0 до 1. `scale` — размер пятен в тайлах.
pub fn smooth(seed: u32, salt: u32, at: IVec2, scale: f32) -> f32 {
    let point = at.as_vec2() / scale;
    let corner = point.floor();
    let part = point - corner;
    let weight = part * part * (Vec2::splat(3.0) - 2.0 * part);
    let value = |x, y| chance(seed, salt, corner.as_ivec2() + IVec2::new(x, y));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(
        mix(value(0, 0), value(1, 0), weight.x),
        mix(value(0, 1), value(1, 1), weight.x),
        weight.y,
    )
}

/// Плавный шум от 0 до 1, который повторяется через `size`.
/// `spots` — размер пятен в пикселях, делитель `size`.
pub fn tiled(salt: u32, at: IVec2, spots: IVec2, size: IVec2) -> f32 {
    let at = at.rem_euclid(size);
    let corner = at / spots;
    let part = (at - corner * spots).as_vec2() / spots.as_vec2();
    let weight = part * part * (3.0 - 2.0 * part);
    let count = size / spots;
    let value = |x, y| chance(0, salt, (corner + IVec2::new(x, y)) % count);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(
        mix(value(0, 0), value(1, 0), weight.x),
        mix(value(0, 1), value(1, 1), weight.x),
        weight.y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_never_change_between_versions() {
        // Если тест упал, у всех детей изменятся их миры.
        let numbers = [IVec2::ZERO, IVec2::new(-3, 7)].map(|at| hash(42, 1, at));
        assert_eq!(numbers, [4_263_928_073, 3_952_462_763]);
    }

    #[test]
    fn smooth_noise_has_no_jumps() {
        for x in -100..100 {
            let at = IVec2::new(x, 5);
            let value = smooth(7, 1, at, 10.0);
            assert!((0.0..1.0).contains(&value));
            assert!((value - smooth(7, 1, at + IVec2::X, 10.0)).abs() < 0.2);
        }
    }
}
