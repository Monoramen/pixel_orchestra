//! Дом, на который нажали на карте: какой он и где перед ним встать. Без ECS.
//!
//! В кварталах герой встаёт на улице перед домом: во дворе его держал бы забор. В усадьбе улиц нет,
//! там он встаёт у самого фасада.

use std::collections::{HashSet, VecDeque};

use bevy::math::{IVec2, Vec2};

use super::{
    Building, PLAN, SITES, Site, cell, from_middle, middle_of,
    plan::{Cover, is_town},
    relief, steps,
    survey::{self, STEP},
    tile_at, walks,
};

/// Место в `SITES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct House(usize);

impl House {
    /// Дом под местом карты или ближайший к нему, но не дальше `gap`. Всё в точках рисунка карты.
    pub fn near(place: Vec2, gap: f32) -> Option<Self> {
        let plan = survey::plan_at(place);
        let houses = SITES.iter().enumerate().filter(|(_, site)| is_house(site));
        let near = houses.filter_map(|(index, site)| {
            let away = site.footing().away(plan);
            (away <= gap * STEP).then_some((away, site.size.element_product(), index))
        });
        // Пристройка внутри чужого прямоугольника важнее большого дома.
        near.min_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)))
            .map(|(_, _, index)| Self(index))
    }

    /// Углы дома на карте.
    pub fn corners(self) -> [Vec2; 4] {
        SITES[self.0].footing().corners().map(survey::place_of)
    }

    /// Точка мира перед домом, куда встанут ступни.
    pub fn door(self) -> Option<Vec2> {
        self.street().or_else(|| self.facade())
    }

    /// Место на тротуаре напротив дома, а если его нет — у дороги.
    fn street(self) -> Option<Vec2> {
        /// Дальше этого от дома улица уже не его.
        const FAR: f32 = 420.0;
        const PACE: f32 = 8.0;
        let middle = SITES[self.0].footing().middle;
        if !is_town(middle) {
            return None;
        }
        let ways = PLAN.ways.iter().filter(|way| walks::has_walks(way));
        let near = ways
            .map(|way| (walks::nearest(&way.points, middle), way.half))
            .min_by(|one, other| one.0.distance(middle).total_cmp(&other.0.distance(middle)));
        let (foot, half) = near.filter(|(foot, _)| foot.distance(middle) < FAR)?;
        let out = (middle - foot).normalize_or_zero();
        let along = out.perp();
        // От дороги до забора и в обе стороны вдоль неё.
        let (low, high) = ((half / PACE) as i32 + 1, (walks::AWAY / PACE) as i32 + 1);
        let places = (low..=high).flat_map(|away| (-20..=20).map(move |aside| (away, aside)));
        let mut places: Vec<_> = places
            .filter_map(|(away, aside)| {
                let (away, aside) = (away as f32 * PACE, aside as f32 * PACE);
                let plan = foot + out * away + along * aside;
                let cost = match PLAN.cover(plan) {
                    Cover::Sidewalk | Cover::Footpath => 0.0,
                    Cover::Road => return None,
                    _ => 90.0,
                };
                // Тротуар шире шага: посередине него свободнее.
                let edge = (away - walks::AWAY).abs() / 4.0;
                Some((cost + aside.abs() + edge, plan))
            })
            .collect();
        places.sort_by(|one, other| one.0.total_cmp(&other.0));
        let tiles = places
            .into_iter()
            .map(|(_, plan)| tile_at(relief::on_screen(plan)));
        let mut tiles = tiles.filter(|tile| is_free(*tile) && leads_out(*tile));
        tiles.next().map(middle_of)
    }

    /// Место у фасада или у другой стены.
    fn facade(self) -> Option<Vec2> {
        let site = &SITES[self.0];
        let (size, footing) = (site.size.as_vec2(), site.footing());
        let faces_east = match site.building {
            // У этих вход посередине длинной стены.
            Building::Flats(..) | Building::Service(..) => size.y > size.x,
            building => building.faces_east(),
        };
        let entrance = match site.building.axis() {
            0 => size / 2.0,
            axis => Vec2::new(axis as f32, size.y / 2.0),
        };
        let (south, east) = (Vec2::NEG_Y, Vec2::X);
        let sides = match faces_east {
            true => [east, south, -south, -east],
            false => [south, east, -east, -south],
        };
        sides.into_iter().find_map(|side| {
            let mut spots = spots(size, entrance, side);
            for (cost, plan) in &mut spots {
                *plan = footing.outside(*plan);
                // На проезжей части героя ждали бы машины.
                if PLAN.cover(*plan) == Cover::Road {
                    *cost += 60.0;
                }
            }
            spots.sort_by(|one, other| one.0.total_cmp(&other.0));
            let mut seen = HashSet::new();
            spots
                .into_iter()
                .map(|(_, plan)| tile_at(relief::on_screen(plan)))
                .filter(|tile| seen.insert(*tile))
                .find(|tile| is_free(*tile) && leads_out(*tile))
                .map(middle_of)
        })
    }
}

/// Дом, к которому можно подойти: за краем карты только лес.
fn is_house(site: &Site) -> bool {
    let is_building = matches!(
        site.building,
        Building::Palace
            | Building::ClockTower
            | Building::GateTower
            | Building::GateArch
            | Building::Wing
            | Building::Suite
            | Building::Workshop
            | Building::Utility
            | Building::Services
            | Building::Service(..)
            | Building::SugarMill
            | Building::WaterTower
            | Building::January13
            | Building::FirstSchool
            | Building::Cafe
            | Building::RedHouse
            | Building::EducationCenter
            | Building::Town(..)
            | Building::Flats(..)
            | Building::TwinTowers
    );
    is_building && from_middle(site.footing().middle) < 1.0
}

/// Места у стены `side` в осях дома. Чем дальше от неё и от входа, тем они дороже.
fn spots(size: Vec2, entrance: Vec2, side: Vec2) -> Vec<(f32, Vec2)> {
    const NEAREST: f32 = 20.0;
    const PACE: f32 = 8.0;
    let wall = size / 2.0 + side * size / 2.0;
    let along = side.perp().abs();
    let (from, long) = (entrance.dot(along), size.dot(along));
    let wall = wall - along * wall.dot(along);
    (0..16)
        .flat_map(|step| {
            let out = NEAREST + PACE * step as f32;
            (0..=(long / PACE) as i32).map(move |step| {
                let at = PACE * step as f32;
                (
                    out + (at - from).abs() / 2.0,
                    wall + side * out + along * at,
                )
            })
        })
        .collect()
}

/// Помещается ли здесь герой целиком. Где преграды по точкам, там для верности не встаём.
fn is_free(tile: IVec2) -> bool {
    !cell(tile).is_solid() && steps::dots(tile).is_none()
}

/// Можно ли отсюда уйти: до дороги или просто далеко. Двор бывает заперт заборами со всех сторон.
fn leads_out(start: IVec2) -> bool {
    const FAR: usize = 1500;
    let mut seen = HashSet::from([start]);
    let mut next = VecDeque::from([start]);
    while let Some(tile) = next.pop_front() {
        if seen.len() > FAR || PLAN.cover(relief::seen(middle_of(tile)).plan) == Cover::Road {
            return true;
        }
        for step in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
            let near = tile + step;
            if !seen.contains(&near) && !cell(near).is_solid() {
                seen.insert(near);
                next.push_back(near);
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{super::tests::ESTATE, *};

    fn houses() -> impl Iterator<Item = (House, &'static Site)> {
        let sites = SITES.iter().enumerate();
        sites
            .filter(|(_, site)| is_house(site))
            .map(|(index, site)| (House(index), site))
    }

    #[test]
    fn hero_can_walk_away_from_the_door_of_every_house() {
        let (map, reached) = &*ESTATE;
        let (mut wrong, mut count, mut nameless) = (Vec::new(), 0, 0);
        let mut longest = std::time::Duration::ZERO;
        for (house, site) in houses() {
            count += 1;
            let start = std::time::Instant::now();
            let door = house.door();
            longest = longest.max(start.elapsed());
            let Some(door) = door else {
                wrong.push(format!("некуда встать: {site:?}"));
                continue;
            };
            nameless += i32::from(survey::street_at(door, None).is_none());
            let mut player = crate::player::Player::new(Vec2::ZERO);
            player.place(door);
            let feet = bevy::math::Rect::from_center_half_size(door + Vec2::Y, Vec2::new(5.0, 3.0));
            let plan = relief::seen(player.ground()).plan;
            let away = site.footing().away(plan);
            // Из двора на улицу пришлось бы искать калитку.
            let is_outside = house.street().is_none_or(|street| {
                let feet = relief::seen(street).plan;
                let mut lines = PLAN
                    .ways
                    .iter()
                    .map(|way| walks::nearest(&way.points, feet));
                lines.any(|line| line.distance(feet) < walks::AWAY + walks::HALF + 8.0)
            });
            let far = if house.street().is_some() {
                420.0
            } else {
                170.0
            };
            if map.is_rect_blocked(feet)
                || map.is_gate_at(feet)
                || !reached.contains(&tile_at(door))
                || away > far
                || !is_outside
            {
                wrong.push(format!("{away}: {site:?}"));
            }
        }
        println!("домов {count}, дольше всего {longest:?}, без улицы {nameless}");
        assert!(count > 100, "{count}");
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn hero_comes_to_the_front_of_the_palace() {
        let (palace, site) = houses()
            .find(|(_, site)| site.building == Building::Palace)
            .unwrap();
        let plan = relief::seen(palace.door().unwrap()).plan;
        let entrance = (site.at.x + Building::Palace.axis()) as f32;
        assert!(plan.y < site.at.y as f32, "{plan}");
        assert!((plan.x - entrance).abs() < 40.0, "{plan}");
    }

    #[test]
    fn house_is_found_under_the_cursor_and_a_little_around_it() {
        for (house, site) in houses() {
            let middle = survey::place_of(site.footing().middle);
            assert!(House::near(middle, 0.0).is_some(), "{site:?}");
            let corner = house.corners()[0];
            assert!(House::near(corner, 1.0).is_some());
        }
        // Посреди лужайки домов нет.
        let lawn = survey::place_of(Vec2::new(136.0, -400.0));
        assert_eq!(House::near(lawn, 20.0), None);
    }
}
