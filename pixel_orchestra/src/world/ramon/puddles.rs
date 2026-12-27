//! Лужи усадьбы: где соберётся вода и какая земля темнеет от дождя. Без ECS.
//!
//! Форма луж известна заранее и считается в фоне вместе с чанком. Сколько воды сейчас, решает
//! погода: чем земля мокрее, тем дальше лужа расходится от самого низкого места.

use bevy::math::{IVec2, Vec2};

use super::{Cover, PLAN, Surface, cover_at, is_paved, occupied, relief};
use crate::world::{CHUNK_SIZE, TILE_SIZE, noise::smooth};

/// Глубина известна через столько точек, между ними она меняется плавно.
const STEP: i32 = 2;
const SIDE: i32 = CHUNK_SIZE * TILE_SIZE as i32 / STEP;
/// Строка узлов на один длиннее: по последнему узлу сходятся соседние чанки.
const NODES: i32 = SIDE + 1;
/// Здесь воды не бывает.
const NEVER: f32 = 1.27;
/// На таком расстоянии сравниваются высоты: ниже соседей — значит, низина.
const AROUND: f32 = 48.0;

/// Вода в одном чанке.
#[derive(Debug)]
pub struct Puddles {
    /// Насколько мокрой должна стать земля, чтобы здесь появилась вода, в сотых.
    needs: Vec<u8>,
    paved: Vec<bool>,
}

impl Puddles {
    pub fn new(coord: IVec2) -> Self {
        let origin = coord * CHUNK_SIZE * TILE_SIZE as i32;
        let nodes = (0..NODES * NODES).map(|index| {
            let pixel = origin + IVec2::new(index % NODES, index / NODES) * STEP;
            let seen = relief::seen(pixel.as_vec2() + 0.5);
            let is_wall = seen.wall.is_some() || occupied(seen.plan);
            let need = if is_wall { NEVER } else { need(seen.plan) };
            let is_paved = !is_wall && is_paved(cover_at(seen.plan));
            ((need * 100.0).round() as u8, is_paved)
        });
        let (needs, paved) = nodes.unzip();
        Self { needs, paved }
    }

    /// Насколько глубока вода в пикселе чанка, если земля промокла на `wet`. Ноль и меньше — сухо.
    pub fn depth(&self, local: IVec2, wet: f32) -> f32 {
        let node = local / STEP;
        let part = (local - node * STEP).as_vec2() / STEP as f32;
        let need = |x, y| {
            let index = (node.y + y) * NODES + node.x + x;
            f32::from(self.needs[index as usize]) / 100.0
        };
        let low = need(0, 0) * (1.0 - part.x) + need(1, 0) * part.x;
        let high = need(0, 1) * (1.0 - part.x) + need(1, 1) * part.x;
        wet - (low * (1.0 - part.y) + high * part.y)
    }

    /// Мощёная ли здесь земля: она темнеет от дождя.
    pub fn is_paved(&self, local: IVec2) -> bool {
        let node = local / STEP;
        self.paved[(node.y * NODES + node.x) as usize]
    }
}

/// Насколько мокрой должна стать земля, чтобы вода собралась в этой точке плана.
pub fn need(plan: Vec2) -> f32 {
    let bonus = match (relief::surface(plan), PLAN.cover(plan)) {
        (Surface::Terrace, _) => -0.06,
        (Surface::Slope, Cover::Lot) => 0.08,
        // Дорожки утоптаны, и вода с них уходит хуже, чем с травы.
        (Surface::Slope, cover) if is_paved(cover) => 0.05,
        (Surface::Slope, _) => -0.05,
        _ => return NEVER,
    };
    let around = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
    let near = around.map(|way| relief::natural(plan + way * AROUND));
    let hollow = near.iter().sum::<f32>() / 4.0 - relief::natural(plan);
    let steep = relief::climb(plan).length();
    // Без изгиба края луж шли бы по сетке шума, то есть ровно вдоль осей экрана.
    let cell = plan.floor().as_ivec2();
    let bend = |salt| (smooth(0, salt, cell, 11.0) - 0.5) * 16.0;
    let at = (plan + Vec2::new(bend(143), bend(144))).floor().as_ivec2();
    let bumps = 0.72 * smooth(0, 140, at, 52.0) + 0.28 * smooth(0, 141, at, 15.0);
    let low = bumps + bonus + (hollow * 0.05).clamp(-0.12, 0.2) - steep * 0.6;
    // Самые глубокие места наполняются первыми.
    (1.0 - (low - 0.70) / 0.2).clamp(0.2, NEVER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::ramon::START;

    #[test]
    fn puddles_grow_with_rain_and_leave_most_of_the_ground_dry() {
        let middle = START.div_euclid(IVec2::splat(CHUNK_SIZE));
        let (mut damp, mut soaked, mut all) = (0, 0, 0);
        for index in 0..9 {
            let puddles = Puddles::new(middle + IVec2::new(index % 3, index / 3) - 1);
            for index in 0..SIDE * SIDE {
                let local = IVec2::new(index % SIDE, index / SIDE) * STEP;
                assert!(puddles.depth(local, 0.0) < 0.0);
                damp += i32::from(puddles.depth(local, 0.5) > 0.0);
                soaked += i32::from(puddles.depth(local, 1.0) > 0.0);
                all += 1;
            }
        }
        assert!(
            damp < soaked && soaked > all / 100,
            "{damp}, {soaked}, {all}"
        );
        assert!(soaked < all / 4, "{soaked} из {all}");
    }

    #[test]
    fn neighbour_chunks_agree_on_their_border() {
        let middle = START.div_euclid(IVec2::splat(CHUNK_SIZE));
        let [here, east, north] =
            [IVec2::ZERO, IVec2::X, IVec2::Y].map(|way| Puddles::new(middle + way));
        let node = |x: i32, y: i32| (y * NODES + x) as usize;
        for at in 0..NODES {
            assert_eq!(here.needs[node(SIDE, at)], east.needs[node(0, at)]);
            assert_eq!(here.needs[node(at, SIDE)], north.needs[node(at, 0)]);
        }
    }
}
