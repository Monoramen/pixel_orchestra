//! Лужи и мокрые дорожки. Где собирается вода, заранее решает `world::ramon::puddles`,
//! здесь она прибывает, сохнет, рисуется и хлюпает под ногами. Без ECS.

use bevy::math::{IVec2, ivec2};

use super::{Nature, Place, draw::Canvas};
use crate::{
    art::{palette, pixels::dither},
    world::{CHUNK_SIZE, TILE_SIZE, noise},
};

/// Насколько темнеет промокшая дорожка и сырая земля вокруг лужи.
const PAVED_ALPHA: f32 = 105.0;
const RIM_ALPHA: f32 = 70.0;
/// Ширина сырого края, в тех же долях, что и глубина.
const DAMP: f32 = 0.09;
/// С такой влаги из-под подошвы летят капли.
const SPLASHY: f32 = 0.45;

impl Nature {
    /// Сколько влаги на виду: под снегом луж нет.
    fn open_water(&self) -> f32 {
        self.wet * (1.0 - self.snow * 2.0).max(0.0)
    }

    pub(super) fn is_puddle(&self, place: Place, at: IVec2) -> bool {
        let wet = self.open_water();
        wet > 0.0
            && place.lands.at(at).is_some_and(|(land, local)| {
                let puddles = land.puddles.as_ref();
                puddles.is_some_and(|puddles| puddles.depth(local, wet) > 0.0)
            })
    }

    /// Мокро ли на дорожке в этом месте.
    pub(super) fn is_damp(&self, place: Place, at: IVec2) -> bool {
        self.open_water() > SPLASHY
            && place.lands.at(at).is_some_and(|(land, local)| {
                let puddles = land.puddles.as_ref();
                puddles.is_some_and(|puddles| puddles.is_paved(local))
            })
    }
}

/// Лужи отражают небо: у дальнего берега темнее, посередине светлые полосы.
pub(super) fn paint(nature: &Nature, place: Place, canvas: &mut Canvas) {
    let wet = nature.open_water();
    if wet <= 0.0 {
        return;
    }
    let color = |symbol| palette::rgba(symbol).expect("цвет есть в палитре");
    let [bank, deep, water, light, glint] = ['<', '@', '!', '~', '^'].map(color);
    let night = color('z');
    let shade = |alpha: f32| [night[0], night[1], night[2], alpha as u8];

    let side = IVec2::splat(CHUNK_SIZE * TILE_SIZE as i32);
    let end = canvas.corner + canvas.size;
    let (first, last) = (canvas.corner.div_euclid(side), (end - 1).div_euclid(side));
    for index in 0..(last.x - first.x + 1) * (last.y - first.y + 1) {
        let wide = last.x - first.x + 1;
        let origin = (first + ivec2(index % wide, index / wide)) * side;
        let Some((land, _)) = place.lands.at(origin) else {
            continue;
        };
        let Some(puddles) = &land.puddles else {
            continue;
        };
        let (from, to) = (origin.max(canvas.corner), (origin + side).min(end));
        for y in from.y..to.y {
            for x in from.x..to.x {
                let at = ivec2(x, y);
                let local = at - origin;
                let depth = puddles.depth(local, wet);
                if depth > 0.0 {
                    let above = local + ivec2(0, 2);
                    let is_bank = above.y < side.y && puddles.depth(above, wet) <= 0.0;
                    // Отражение неба дрожит по строкам и медленно плывёт.
                    let drift = (nature.time * 1.5) as i32;
                    let streak = noise::smooth(0, 142, ivec2(x + drift, y * 5), 14.0);
                    let tone = streak + (dither(at) - 0.5) * 0.12;
                    let pixel = match () {
                        () if is_bank => bank,
                        () if tone > 0.86 => glint,
                        () if tone > 0.66 => light,
                        () if tone > 0.34 || depth < 0.03 => water,
                        () => deep,
                    };
                    canvas.put(at, pixel);
                } else if puddles.is_paved(local) {
                    canvas.put(at, shade(wet * PAVED_ALPHA));
                } else if depth > -DAMP {
                    canvas.put(at, shade((1.0 + depth / DAMP) * RIM_ALPHA));
                }
            }
        }
    }
}
