//! Калитки и ворота дворов: где у них створки и задевает ли их герой. Без ECS.
//!
//! В чанке проём всегда свободен, а закрыт ли он сейчас, помнит [`super::super::WorldMap`].
//! Картинок у каждого проёма две: закрытый стоит в `SITES`, открытый — его двойник.

use std::sync::LazyLock;

use bevy::math::{Rect, Vec2};

use super::{
    Building, CHUNK_SIZE, SITES, Site, TILE_SIZE, area_of, buildings::Gateway, footing::Footing,
    relief,
};

/// От середины столба до створки и толщина створки с запасом: сквозь неё не проскочить.
const HINGE: f32 = 3.5;
const THICK: f32 = 3.0;
/// Толщина столба: дальше по проёму ходят.
pub(super) const POST: f32 = 8.0;
/// Дальше этого от середины проёма створки ничего не задевают.
const REACH: f32 = 90.0;

/// Закрытые калитки и ворота, места в `SITES`. Номер калитки — место в этом списке.
static GATES: LazyLock<Vec<usize>> = LazyLock::new(|| {
    let gates = SITES.iter().enumerate();
    gates
        .filter(|(_, site)| site.gateway().is_some())
        .map(|(index, _)| index)
        .collect()
});

impl Site {
    pub(super) fn gateway(self) -> Option<Gateway> {
        match self.building {
            Building::YardGate(gate) => Some(gate),
            _ => None,
        }
    }

    /// Тот же проём со створками, распахнутыми во двор. Столбы остаются на месте.
    pub(super) fn opened(self) -> Option<Self> {
        let gate = self.gateway()?;
        let building = Building::YardGate(Gateway {
            is_open: true,
            ..gate
        });
        let size = building.size();
        let deep = if gate.is_north { size.x } else { size.y } as f32;
        let middle = self.footing().middle + self.inside(gate) * (deep / 2.0 - POST / 2.0);
        Some(Self {
            building,
            at: (middle - size.as_vec2() / 2.0).round().as_ivec2(),
            size,
            ..self
        })
    }

    /// Куда открываются створки.
    fn inside(self, gate: Gateway) -> Vec2 {
        let east = Vec2::from_angle((self.turn as f32).to_radians());
        let way = if gate.is_north { -east } else { east.perp() };
        if gate.is_flipped { -way } else { way }
    }

    /// Вдоль проёма, от того столба, на котором висит калитка.
    fn along(self, gate: Gateway) -> Vec2 {
        let east = Vec2::from_angle((self.turn as f32).to_radians());
        if gate.is_north { east.perp() } else { east }
    }

    /// Основания столбов и створок. Место берётся у закрытого проёма.
    fn parts(self, is_open: bool) -> (Vec<Footing>, Vec<Footing>) {
        let Some(gate) = self.gateway() else {
            return (Vec::new(), Vec::new());
        };
        let (along, inside) = (self.along(gate), self.inside(gate));
        let middle = self.footing().middle;
        let half = (self.size.max_element() as f32 - POST) / 2.0;
        let put = |place: Vec2, long: f32, deep: f32| {
            let size = if gate.is_north {
                Vec2::new(deep, long)
            } else {
                Vec2::new(long, deep)
            };
            Footing::around(place, size, self.turn)
        };
        let posts = [-half, half].map(|from| put(middle + along * from, POST, POST));
        let leaves = if is_open {
            let long = if gate.is_wide { 37.0 } else { 26.0 };
            let hinges: &[f32] = if gate.is_wide { &[-1.0, 1.0] } else { &[-1.0] };
            let leaf = |side: &f32| {
                let hinge = middle + along * side * (half - HINGE);
                put(hinge + inside * long / 2.0, THICK, long)
            };
            hinges.iter().map(leaf).collect()
        } else {
            vec![put(middle, half * 2.0 - POST + 2.0, THICK)]
        };
        (posts.to_vec(), leaves)
    }
}

/// Открытый проём: по какой высоте столбец `x` встаёт в глубину. Створка и столбы стоят
/// на разных местах, и герой между ними то перед ней, то за ней. `site` — закрытый проём.
pub(super) fn floor(site: &Site, x: f32) -> f32 {
    let (posts, leaves) = site.parts(true);
    let away = |footing: &Footing| {
        let places = footing.corners().map(|corner| corner.x + corner.y);
        let low = places.into_iter().fold(f32::MAX, f32::min);
        let high = places.into_iter().fold(f32::MIN, f32::max);
        (low - x).max(x - high).max(0.0)
    };
    let parts = leaves.iter().chain(&posts);
    let near = parts.min_by(|one, other| away(one).total_cmp(&away(other)));
    near.map_or(0.0, |part| part.floor(x)) + site.level as f32
}

pub(super) fn closed() -> impl Iterator<Item = &'static Site> {
    GATES.iter().map(|index| &SITES[*index])
}

/// Номер калитки по её месту в `SITES`.
pub(super) fn number(site: usize) -> Option<usize> {
    GATES.binary_search(&site).ok()
}

/// Калитки, которых можно коснуться, не выходя из чанка.
pub(super) fn in_chunk(coord: bevy::math::IVec2) -> Vec<usize> {
    let area = area_of(coord).inflate(REACH);
    debug_assert!(REACH < CHUNK_SIZE as f32 * TILE_SIZE);
    let gates = GATES.iter().enumerate();
    gates
        .filter(|(_, site)| area.contains(middle(&SITES[**site])))
        .map(|(number, _)| number)
        .collect()
}

fn middle(site: &Site) -> Vec2 {
    relief::on_screen(site.footing().middle)
}

/// Середина проёма в мире.
pub fn place(number: usize) -> Vec2 {
    middle(&SITES[GATES[number]])
}

/// Задевает ли прямоугольник на экране створки.
pub fn stops(number: usize, is_open: bool, rect: Rect) -> bool {
    let site = &SITES[GATES[number]];
    if middle(site).distance(rect.center()) > REACH {
        return false;
    }
    // Квадрат экрана на плане повёрнут на 45°.
    let size = rect.size() * Vec2::new(0.5, 1.0) * std::f32::consts::SQRT_2;
    let own = Footing::around(relief::seen(rect.center()).plan, size, 45);
    let (_, leaves) = site.parts(is_open);
    leaves.iter().any(|leaf| leaf.meets(&own, 0.0))
}

/// Сколько точек плана от места в мире до закрытых створок.
pub fn away(number: usize, world: Vec2) -> f32 {
    let (_, leaves) = SITES[GATES[number]].parts(false);
    let plan = relief::seen(world).plan;
    leaves[0].away(plan)
}

#[cfg(test)]
mod tests {
    use super::super::tests::ESTATE;
    use super::*;
    use crate::player::{Player, along_paths};

    /// Идёт с улицы во двор или обратно. Возвращает, на сколько точек зашёл за линию забора.
    fn walk(map: &crate::world::WorldMap, site: &Site, is_inwards: bool) -> f32 {
        let gate = site.gateway().unwrap();
        let (middle, inside) = (site.footing().middle, site.inside(gate));
        let way = if is_inwards { inside } else { -inside };
        let mut player = Player::new(Vec2::ZERO);
        player.place(relief::on_screen(middle - way * 24.0));
        for _ in 0..40 {
            let wanted = relief::along_ground(player.ground(), along_paths(way));
            player.walk(map, wanted, 1.0 / 60.0);
        }
        (relief::seen(player.ground()).plan - middle).dot(way)
    }

    #[test]
    fn closed_gate_stops_the_hero_and_open_one_lets_through_both_ways() {
        let mut map = ESTATE.0.clone();
        let mut wrong = Vec::new();
        for (number, site) in closed().enumerate() {
            for is_inwards in [true, false] {
                let stopped = walk(&map, site, is_inwards);
                map.turn_gate(number);
                let passed = walk(&map, site, is_inwards);
                map.turn_gate(number);
                if stopped > 2.0 || passed < 10.0 {
                    wrong.push(format!("{stopped} {passed} {is_inwards} {site:?}"));
                }
            }
        }
        println!("калиток и ворот {}, мимо {}", GATES.len(), wrong.len());
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn hero_is_never_locked_inside_a_moving_leaf() {
        let mut map = ESTATE.0.clone();
        for (number, site) in closed().enumerate().step_by(5) {
            // Встали прямо в проёме и закрыли калитку на себе.
            let mut player = Player::new(Vec2::ZERO);
            let middle = site.footing().middle;
            player.place(relief::on_screen(middle));
            assert!(!map.is_gate_open(number));
            let way = site.inside(site.gateway().unwrap());
            for _ in 0..40 {
                let wanted = relief::along_ground(player.ground(), along_paths(way));
                player.walk(&map, wanted, 1.0 / 60.0);
            }
            let after = relief::seen(player.ground()).plan.distance(middle);
            assert!(after > 12.0, "{after}: {site:?}");
        }
        map.turn_gate(0);
        assert!(map.is_gate_open(0));
    }

    #[test]
    fn posts_stay_where_they_were_when_the_gate_opens() {
        for site in closed() {
            let gate = site.gateway().unwrap();
            let open = site.opened().unwrap();
            let edge = |site: &Site| {
                let size = site.size.as_vec2() / 2.0;
                let deep = if gate.is_north { size.x } else { size.y };
                site.footing().middle - site.inside(gate) * deep
            };
            assert!(edge(site).distance(edge(&open)) < 1.5, "{site:?}");
        }
    }
}
