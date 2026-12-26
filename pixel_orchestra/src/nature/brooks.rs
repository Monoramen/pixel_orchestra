//! Вода ручьёв: течёт по новому руслу постепенно и постепенно уходит из старого. Без ECS.

use std::collections::{HashMap, HashSet};

use bevy::math::{IVec2, Vec2};

use super::shape;
use crate::world::{Brook, Edit, TILE_SIZE, Valley};

/// Половина ширины ручья в пикселях.
pub const RADIUS: f32 = 5.5;
/// Уровень воды в секунду: сколько прибывает и сколько уходит.
const FILL: f32 = 6.0;
const DRY: f32 = 0.6;
/// С такого уровня вода течёт дальше.
const FULL: f32 = 0.6;

#[derive(Debug, Clone, Copy)]
struct Wet {
    level: f32,
    from: Option<IVec2>,
    flow: Vec2,
    /// Вода сюда ещё идёт, а не уходит отсюда.
    fed: bool,
}

#[derive(Debug, Default)]
pub struct Brooks {
    /// Ручьи по чанкам, где у них родники.
    streams: HashMap<IVec2, Brook>,
    tiles: HashMap<IVec2, Wet>,
    mouths: HashSet<IVec2>,
}

impl Brooks {
    /// Чанк загружен: ручей в нём течёт уже давно.
    pub fn load(&mut self, coord: IVec2, valley: &Valley, edits: &HashMap<IVec2, Edit>) {
        self.streams.insert(coord, valley.flood(edits));
        self.join();
        for (tile, _) in &self.streams[&coord].tiles {
            if let Some(wet) = self.tiles.get_mut(tile) {
                wet.level = 1.0;
            }
        }
    }

    pub fn unload(&mut self, coord: IVec2) {
        if self.streams.remove(&coord).is_some() {
            self.join();
            self.tiles.retain(|_, wet| wet.fed);
        }
    }

    /// Землю раскопали или насыпали: вода ищет дорогу заново.
    pub fn reroute(&mut self, coord: IVec2, valley: &Valley, edits: &HashMap<IVec2, Edit>) {
        self.streams.insert(coord, valley.flood(edits));
        self.join();
    }

    /// Собирает все ручьи вместе. Уровень воды на тайлах остаётся прежним.
    fn join(&mut self) {
        for wet in self.tiles.values_mut() {
            wet.fed = false;
        }
        self.mouths.clear();
        for brook in self.streams.values() {
            self.mouths.extend(brook.mouth);
            for (tile, from) in &brook.tiles {
                let wet = self.tiles.entry(*tile).or_insert(Wet {
                    level: 0.0,
                    from: *from,
                    flow: Vec2::ZERO,
                    fed: false,
                });
                // Там, где ручьи сошлись, главный тот, что записан первым.
                if !wet.fed {
                    wet.fed = true;
                    wet.from = *from;
                    wet.flow = brook.flow.get(tile).map_or(Vec2::ZERO, |way| way.as_vec2());
                }
            }
        }
    }

    pub fn advance(&mut self, seconds: f32) {
        let ready: Vec<_> = self
            .tiles
            .iter()
            .filter(|(_, wet)| wet.fed && wet.from.is_none_or(|from| self.level(from) >= FULL))
            .map(|(tile, _)| *tile)
            .collect();
        for wet in self.tiles.values_mut().filter(|wet| !wet.fed) {
            wet.level -= DRY * seconds;
        }
        for tile in ready {
            if let Some(wet) = self.tiles.get_mut(&tile) {
                wet.level = (wet.level + FILL * seconds).min(1.0);
            }
        }
        self.tiles.retain(|_, wet| wet.fed || wet.level > 0.0);
    }

    pub fn level(&self, tile: IVec2) -> f32 {
        self.tiles.get(&tile).map_or(0.0, |wet| wet.level)
    }

    pub fn flow(&self, tile: IVec2) -> Vec2 {
        self.tiles.get(&tile).map_or(Vec2::ZERO, |wet| wet.flow)
    }

    /// Есть ли на тайле вода. Пересыхающая тоже считается.
    pub fn is_wet(&self, tile: IVec2) -> bool {
        self.level(tile) > 0.0
    }

    /// На сколько точек пиксель мира внутри воды.
    pub fn depth(&self, at: IVec2) -> f32 {
        let level = self.level(at.div_euclid(IVec2::splat(TILE_SIZE as i32)));
        if level <= 0.0 {
            return f32::MIN;
        }
        let joined = |tile| self.level(tile) >= 0.3 || self.mouths.contains(&tile);
        shape::depth(at, RADIUS * level, joined)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_comes_step_by_step_and_leaves_the_old_bed() {
        let valley = Valley::drawn(&[
            "#######", "#88888#", "#@765~#", "#88888#", "#8765~#", "#######",
        ]);
        let mut brooks = Brooks::default();
        brooks.load(IVec2::ZERO, &valley, &HashMap::new());
        let old = IVec2::new(4, 3);
        assert_eq!(brooks.level(old), 1.0);

        let dam = HashMap::from([(IVec2::new(2, 3), Edit::Heap)]);
        brooks.reroute(IVec2::ZERO, &valley, &dam);
        brooks.advance(0.1);
        let far = valley.flood(&dam).tiles.last().unwrap().0;
        assert!(brooks.level(old) > 0.5, "старое русло сохнет не сразу");
        if brooks.level(far) < 1.0 {
            assert!(brooks.level(far) < 0.7, "вода не появляется вдалеке сразу");
        }
        for _ in 0..200 {
            brooks.advance(0.05);
        }
        assert_eq!(brooks.level(IVec2::new(2, 3)), 0.0);
        assert_eq!(brooks.level(far), 1.0);

        brooks.unload(IVec2::ZERO);
        assert!(brooks.tiles.is_empty());
    }
}
