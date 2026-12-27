//! Листопад: листья срываются с крон, а опавшие разлетаются от шагов. Без ECS.
//!
//! Где лежит опавшая листва, заранее решает `world::ramon::litter`.

use bevy::math::Vec2;

use super::{Nature, Place};
use crate::{
    camera::VIEW_SIZE,
    world::{chunk_of, tile_at},
};

/// Листьев в секунду с высокого дерева в тихую погоду и во сколько раз больше в сильный ветер.
const PER_TREE: f32 = 1.3;
const GALE: f32 = 4.0;
/// Дальше этого за краем экрана листья не летят.
const MARGIN: f32 = 60.0;
/// Листья на таком расстоянии от ступни взлетают.
const KICK: f32 = 5.0;

impl Nature {
    /// Срывает листья с деревьев вокруг героя.
    pub(super) fn shed_leaves(&mut self, seconds: f32, hero: Vec2, place: Place) {
        let gust = 1.0 + (GALE - 1.0) * self.wind.length();
        for patch in place.lands.0.values().flat_map(|land| &land.litter) {
            let leaves = self.foliage.leaves(patch.shed.late);
            if !leaves.are_falling() || place.map.is_felled(patch.tile) {
                continue;
            }
            let (foot, crown) = (patch.center, patch.crown);
            let out = (foot - hero).abs() - VIEW_SIZE.as_vec2() / 2.0;
            if out.max_element() > MARGIN {
                continue;
            }
            // Гуще всего листопад в середине.
            let thick = 0.3 + 2.8 * leaves.fallen * (1.0 - leaves.fallen);
            if self.dice.roll() >= PER_TREE * patch.share * thick * gust * seconds {
                continue;
            }
            let across = (self.dice.roll() - 0.5) * crown.x;
            let deep = (self.dice.roll() - 0.6) * crown.x * 0.5;
            let height = crown.y * (0.45 + 0.45 * self.dice.roll());
            let start = (foot + Vec2::new(across, deep)).extend(height);
            let color = self.dice.pick(&patch.shed.colors[1..]);
            let push = (self.wind * 20.0).extend(0.0);
            self.leaves.let_go(start, push, color, chunk_of(patch.tile));
        }
    }

    /// Шаг по опавшей листве. Возвращает, лежала ли она здесь.
    pub(super) fn kick_litter(&mut self, foot: Vec2, velocity: Vec2, place: Place) -> bool {
        let patches = place.lands.0.values().flat_map(|land| &land.litter);
        let near = patches
            .filter(|patch| patch.center.distance(foot) < patch.reach)
            .find(|patch| {
                let mut leaves = patch.lying(self.foliage, self.snow);
                leaves.any(|leaf| leaf.at.as_vec2().distance(foot) < KICK)
            });
        let Some(patch) = near else {
            return false;
        };
        for _ in 0..2 {
            let side = Vec2::new(self.dice.roll() - 0.5, self.dice.roll() - 0.5) * 30.0;
            let up = 28.0 + 25.0 * self.dice.roll();
            let color = self.dice.pick(&patch.shed.colors[1..]);
            let push = (velocity * 0.5 + side).extend(up);
            let home = chunk_of(tile_at(foot));
            self.leaves.let_go(foot.extend(1.0), push, color, home);
        }
        true
    }
}
