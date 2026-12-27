//! Опавшая листва усадьбы: где какой лист ляжет. Без ECS.
//!
//! Места известны заранее и всегда одинаковы, поэтому листва не пропадает, когда герой уходит.
//! Сколько её лежит сейчас, решает время года ([`Foliage`]): лист появляется на земле тогда,
//! когда такой же пропал с кроны.

use bevy::math::{IVec2, Vec2};

use super::{Building, SITES, cover_at, is_paved, occupied, relief};
use crate::{
    art::{
        foliage::{Foliage, Shed, shed},
        grand, palette,
        plants::{Plant, Wood},
    },
    weather,
    world::{chunk_of, noise::chance, plant_bottom, tile_at},
};

/// С дорожек листья метут: остаётся такая часть.
const ON_PATH: f32 = 0.3;
/// Земля на экране сжата по вертикали.
const FLAT: f32 = 0.55;

/// Лист на земле.
#[derive(Debug, Clone, Copy)]
pub struct Fallen {
    pub at: IVec2,
    luck: f32,
    pub color: [u8; 4],
    /// Как лист повёрнут, от 0 до 3.
    pub turn: u8,
    /// Столько снега его закрывает.
    hidden_from: f32,
}

/// Листья одного дерева или куста.
#[derive(Debug)]
pub struct Patch {
    pub center: Vec2,
    /// Дальше этого от середины листьев нет.
    pub reach: f32,
    pub shed: Shed,
    /// Тайл, на котором растёт дерево: срубленное больше ничего не роняет.
    pub tile: IVec2,
    /// Ширина и верх кроны и сколько листьев с неё летит, от 0 до 1.
    pub crown: Vec2,
    pub share: f32,
    leaves: Vec<Fallen>,
}

impl Patch {
    fn new(tile: IVec2, plant: Plant) -> Option<Self> {
        let shed = shed(plant)?;
        let wood = plant.wood()?;
        let crown = grand::crown(plant);
        let (count, wide, crown, share) = match wood {
            Wood::Tall => (700, crown.x * 0.62, crown, 1.0),
            Wood::Small => (300, crown.x * 0.62, crown, 0.5),
            Wood::Bush => (110, 19.0, Vec2::new(28.0, 22.0), 0.15),
        };
        let center = plant_bottom(tile, plant);
        Some(Self::around(tile, center, count, wide, shed, crown, share))
    }

    fn around(
        tile: IVec2,
        center: Vec2,
        count: i32,
        wide: f32,
        shed: Shed,
        crown: Vec2,
        share: f32,
    ) -> Self {
        let leaf = |index: i32| {
            let random = |salt: u32| chance(120 + salt, index as u32, tile);
            let way = Vec2::from_angle(std::f32::consts::TAU * random(0));
            // Гуще всего у ствола, а каждый восьмой лист улетел далеко за крону.
            let far = if index % 8 == 0 { 2.0 } else { 1.0 };
            let place = center + way * Vec2::new(1.0, FLAT) * wide * far * random(1).powf(0.85);
            let seen = relief::seen(place);
            if seen.wall.is_some() || occupied(seen.plan) {
                return None;
            }
            let is_paved = is_paved(cover_at(seen.plan));
            if is_paved && random(2) > ON_PATH {
                return None;
            }
            // Самые тёмные ступени остаются для тени в кроне.
            let colors = &shed.colors[1..];
            let color = colors[(random(3) * colors.len() as f32) as usize];
            Some(Fallen {
                at: place.floor().as_ivec2(),
                luck: random(4),
                color: palette::rgba(color).expect("цвет есть в палитре"),
                turn: (random(5) * 4.0) as u8,
                hidden_from: weather::hides_from(is_paved, place.floor().as_ivec2()),
            })
        };
        Self {
            center,
            reach: wide * 2.0,
            shed,
            tile,
            crown,
            share,
            leaves: (0..count).filter_map(leaf).collect(),
        }
    }

    /// Листья, которые лежат сейчас и не под снегом.
    pub fn lying(&self, foliage: Foliage, snow: f32) -> impl Iterator<Item = &Fallen> {
        let share = foliage.leaves(self.shed.late).litter;
        let is_shown = move |leaf: &&Fallen| leaf.luck < share && leaf.hidden_from >= snow;
        let leaves = if share > 0.0 { &self.leaves[..] } else { &[] };
        leaves.iter().filter(is_shown)
    }
}

/// Листва под всеми деревьями и кустами чанка.
pub fn patches<'a>(
    coord: IVec2,
    plants: impl Iterator<Item = (&'a IVec2, &'a Plant)>,
) -> Vec<Patch> {
    plants
        .filter_map(|(tile, plant)| Patch::new(*tile, *plant))
        .chain(clipped(coord))
        .collect()
}

/// Листва стриженых лип и изгороди: на карте это постройки, а не растения.
fn clipped(coord: IVec2) -> impl Iterator<Item = Patch> {
    /// Изгородь длинная, и листья под ней лежат кучками через столько точек.
    const STEP: i32 = 24;
    let shed = Shed {
        late: grand::LINDEN_LATE,
        colors: &grand::GOLD,
    };
    let places = SITES.iter().flat_map(|site| {
        let count = match site.building {
            Building::ClippedLinden => 1,
            Building::Hedge => site.size.max_element() / STEP,
            _ => 0,
        };
        let from = site.at.as_vec2();
        (0..count).map(move |index| {
            let part = (index as f32 + 0.5) / count as f32;
            let size = site.size.as_vec2();
            let along = if size.x > size.y {
                Vec2::new(part, 0.5)
            } else {
                Vec2::new(0.5, part)
            };
            let place = relief::on_screen(from + size * along);
            (site.building == Building::Hedge, place)
        })
    });
    places
        .map(|(is_hedge, place)| (is_hedge, place, tile_at(place)))
        .filter(move |(.., tile)| chunk_of(*tile) == coord)
        .map(move |(is_hedge, place, tile)| {
            let (count, wide, crown, share) = if is_hedge {
                (90, 20.0, Vec2::new(24.0, 18.0), 0.1)
            } else {
                (320, 27.0, Vec2::new(44.0, 66.0), 0.5)
            };
            Patch::around(tile, place, count, wide, shed, crown, share)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tile_at;

    #[test]
    fn litter_grows_in_autumn_thicker_near_the_trunk_and_is_gone_by_summer() {
        let lawn = tile_at(relief::on_screen(Vec2::new(300.0, -1500.0)));
        let patch = Patch::new(lawn, Plant::Birch).unwrap();
        let count = |moment: f32| patch.lying(Foliage::at(moment), 0.0).count();
        assert_eq!(count(0.5), 0);
        assert!(count(1.5) > 0 && count(1.5) < count(1.8));
        assert!(count(1.8) < count(2.5) && count(3.8) == 0);
        let radius = |leaf: &&Fallen| leaf.at.as_vec2().distance(patch.center) < 22.0;
        let near = patch.lying(Foliage::at(2.5), 0.0).filter(radius).count();
        assert!(near * 3 > count(2.5), "{near} из {}", count(2.5));
        assert!(Patch::new(lawn, Plant::Spruce).is_none());
    }
}
