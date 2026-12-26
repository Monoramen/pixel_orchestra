//! Прибой: волна быстро накатывает на песок и медленно отступает. Без ECS.

use std::f32::consts::PI;

use bevy::math::IVec2;

/// Волны идут так же часто, как шумят в `synth/ambience.rs`.
const SECONDS: f32 = 7.0;
/// Как далеко волна заходит на песок, в пикселях.
const REACH: f32 = 20.0;
/// В какой части круга волна дальше всего от моря.
const PEAK: f32 = 0.25;

/// Место в круге от 0 до 1. Вдоль берега волна приходит не разом.
fn part(time: f32, at: IVec2) -> f32 {
    let along = (at.x + at.y).rem_euclid(512) as f32 / 512.0;
    let late = (along * 2.0 * PI).sin() * 0.05;
    (time / SECONDS + late).rem_euclid(1.0)
}

/// Докуда от моря сейчас достаёт вода.
pub fn reach(time: f32, at: IVec2) -> f32 {
    let swell = (PI * part(time, at).sqrt()).sin().max(0.0);
    swell * swell * REACH
}

/// Насколько мокрый песок в `distance` пикселях от моря: от 0 до 1.
pub fn wetness(time: f32, at: IVec2, distance: f32) -> f32 {
    let part = part(time, at);
    if distance > REACH || part < PEAK {
        return 0.0;
    }
    1.0 - (part - PEAK) / (1.0 - PEAK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_comes_quickly_and_leaves_slowly() {
        let at = IVec2::ZERO;
        assert!(reach(0.0, at) < 0.1 && reach(SECONDS * 0.999, at) < 0.1);
        assert!(reach(SECONDS * PEAK, at) > REACH - 0.1);
        assert!(reach(SECONDS * 0.6, at) > 3.0);
        assert!(wetness(SECONDS * 0.3, at, 10.0) > wetness(SECONDS * 0.9, at, 10.0));
        assert_eq!(wetness(SECONDS * 0.5, at, REACH + 1.0), 0.0);
    }
}
