//! Облака и солнце, какими их видно сверху: по земле плывут тени, между ними светлые пятна и лучи.
//! Самих облаков в кадре нет: они выше зрителя. Без ECS, рисует их `light.rs` вместе с темнотой.

use std::sync::LazyLock;

use bevy::math::{IVec2, ivec2};

use crate::{art::pixels::dither, world::noise};

/// Узор облаков повторяется через столько пикселей: шире экрана и почти с него высотой.
const SIZE: IVec2 = IVec2::new(1024, 512);
/// Ширина мягкого края тени: доля всего узора.
const EDGE: f32 = 0.14;
/// Лучи видны, пока облаков мало: при таком покрытии их уже нет.
const RAYS_END: f32 = 0.5;
/// Узор лучей повторяется через столько пикселей поперёк.
const RAYS_SIZE: i32 = 256;

/// Для каждого пикселя — при каком покрытии он уходит в тень, от 0 до 255.
/// Всех значений поровну, поэтому покрытие 0,3 закрывает ровно 30 % земли.
static CLOUDS: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let count = (SIZE.x * SIZE.y) as usize;
    let height = |index: usize| {
        let at = ivec2(index as i32 % SIZE.x, index as i32 / SIZE.x);
        [(95, 128, 0.62), (96, 64, 0.26), (97, 32, 0.12)]
            .into_iter()
            .map(|(salt, spot, part)| part * noise::tiled(salt, at, ivec2(spot, spot / 2), SIZE))
            .sum::<f32>()
    };
    let heights: Vec<_> = (0..count).map(height).collect();
    let mut order: Vec<_> = (0..count).collect();
    order.sort_by(|a, b| heights[*a].total_cmp(&heights[*b]));
    let mut ranks = vec![0; count];
    for (rank, index) in order.into_iter().enumerate() {
        ranks[index] = (rank * 256 / count) as u8;
    }
    ranks
});

static RAYS: LazyLock<Vec<f32>> = LazyLock::new(|| {
    (0..RAYS_SIZE)
        .map(|x| {
            let wave = |salt, spot| noise::tiled(salt, ivec2(x, 0), ivec2(spot, 1), ivec2(256, 1));
            0.65 * wave(98, 32) + 0.35 * wave(99, 8)
        })
        .collect()
});

/// Насколько пиксель освещён.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Daylight {
    Ray,
    Sun,
    /// Край облака.
    Edge,
    Cloud,
}

impl Daylight {
    pub const COUNT: usize = 4;
}

/// Тени облаков в этот миг. Пока значение то же, перерисовывать свет не нужно.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shade {
    /// Покрытие в 1/128: мельче перемен не видно.
    cover: u8,
    drift: IVec2,
}

/// Считает узоры заранее, пока игра загружается: на ходу был бы рывок.
pub fn prepare() {
    LazyLock::force(&CLOUDS);
    LazyLock::force(&RAYS);
}

impl Shade {
    pub fn new(cover: f32, drift: IVec2) -> Self {
        Self {
            cover: (cover.clamp(0.0, 1.0) * 128.0).round() as u8,
            drift,
        }
    }

    /// Сплошные облака: обычный вечер без солнца.
    #[cfg(test)]
    pub fn overcast() -> Self {
        Self::new(1.0, IVec2::ZERO)
    }

    /// Свет в пикселе мира.
    #[inline]
    pub fn at(&self, pixel: IVec2) -> Daylight {
        let cover = f32::from(self.cover) / 128.0;
        // Стороны узора — степени двойки: остаток берётся маской, это много быстрее деления.
        let place = (pixel - self.drift) & (SIZE - 1);
        let height = f32::from(CLOUDS[(place.y * SIZE.x + place.x) as usize]) / 256.0;
        // Край расширяет узор, поэтому при полном покрытии просветов нет, а при нулевом — теней.
        let shadow = (cover * (1.0 + EDGE) - height) / EDGE;
        let step = (shadow * 2.0 + dither(pixel) * 0.9).max(0.0) as i32;
        match step {
            0 if self.is_ray(pixel, cover) => Daylight::Ray,
            0 => Daylight::Sun,
            1 => Daylight::Edge,
            _ => Daylight::Cloud,
        }
    }

    /// То же плавно, без узора: 0 — луч, 0,5 — солнце, 1 — тень облака.
    #[inline]
    pub fn softly(&self, pixel: IVec2) -> f32 {
        let cover = f32::from(self.cover) / 128.0;
        let place = (pixel - self.drift) & (SIZE - 1);
        let height = f32::from(CLOUDS[(place.y * SIZE.x + place.x) as usize]) / 256.0;
        let shadow = ((cover * (1.0 + EDGE) - height) / EDGE).clamp(0.0, 1.0);
        let across = pixel.x + pixel.y / 2 - self.drift.x / 3;
        let ray = RAYS[(across & (RAYS_SIZE - 1)) as usize];
        let power = (1.0 - cover / RAYS_END).max(0.0);
        let ray = ((ray - 0.75 + 0.17 * power) * 7.0).clamp(0.0, 1.0) * power;
        0.5 - 0.5 * ray * (1.0 - shadow) + 0.5 * shadow
    }

    /// Лучи идут сверху слева вниз направо, как весь свет в мире, и чуть сдвигаются с облаками.
    fn is_ray(&self, pixel: IVec2, cover: f32) -> bool {
        let across = pixel.x + pixel.y / 2 - self.drift.x / 3;
        let ray = RAYS[(across & (RAYS_SIZE - 1)) as usize];
        let power = 1.0 - cover / RAYS_END;
        power > 0.0 && ray + (dither(pixel) - 0.5) * 0.12 > 0.75 - 0.17 * power
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn share(cover: f32, daylight: Daylight) -> f32 {
        let shade = Shade::new(cover, IVec2::new(-300, 77));
        let pixels = (0..SIZE.x * SIZE.y).step_by(7);
        let count = pixels.len() as f32;
        let same = pixels
            .map(|index| ivec2(index % SIZE.x, index / SIZE.x))
            .filter(|at| shade.at(*at) == daylight);
        same.count() as f32 / count
    }

    #[test]
    fn cover_is_the_part_of_the_ground_in_shadow() {
        assert_eq!(share(1.0, Daylight::Cloud), 1.0);
        assert_eq!(
            share(0.0, Daylight::Cloud) + share(0.0, Daylight::Edge),
            0.0
        );
        let half = share(0.5, Daylight::Cloud);
        assert!((0.38..0.6).contains(&half), "{half}");
    }

    #[test]
    fn rays_shine_only_through_rare_clouds() {
        let rays = share(0.15, Daylight::Ray);
        assert!((0.05..0.45).contains(&rays), "{rays}");
        assert_eq!(share(0.6, Daylight::Ray), 0.0);
    }

    #[test]
    fn shadows_move_with_the_drift_and_have_no_seam() {
        let shade = Shade::new(0.5, IVec2::ZERO);
        // Сдвиг кратен узору 4×4, чтобы совпал и он.
        let moved = Shade::new(0.5, IVec2::new(40, -12));
        for x in -600..600 {
            let at = IVec2::new(x, 3 * x);
            if shade.at(at) != Daylight::Ray && shade.at(at) != Daylight::Sun {
                assert_eq!(shade.at(at), moved.at(at + IVec2::new(40, -12)));
            }
        }
    }
}
