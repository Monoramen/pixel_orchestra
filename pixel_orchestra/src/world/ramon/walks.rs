//! Тротуары вдоль улиц кварталов. Без ECS.
//!
//! На снимке они идут не у самой дороги, а вдоль заборов: между ними и проезжей частью полоса
//! травы с деревьями. Где дом стоит ближе, тротуар подходит к дороге.

use bevy::math::Vec2;

use super::{
    footing::Footing,
    plan::{Block, Cover, House, Way, from_middle, is_town},
    street::Pavement,
};

/// От середины улицы до середины тротуара: обычно и там, где мешает дом.
pub const AWAY: f32 = 100.0;
const NEAREST: f32 = 46.0;
pub const HALF: f32 = 12.0;
/// Просвет между краем тротуара и домом.
const GAP: f32 = 14.0;
/// Шаг точек и то, насколько круто тротуар отходит от улицы.
const STEP: f32 = 24.0;
const BEND: f32 = 0.4;

/// Тротуар: чем покрыт и ломаная посередине.
pub struct Walk {
    pub cover: Cover,
    pub points: Vec<Vec2>,
}

/// Улица, собранная из кусков, на которые её режет карта.
struct Street {
    is_country: bool,
    points: Vec<Vec2>,
}

pub fn lay(ways: &[Way], blocks: &[Block], houses: &[House]) -> Vec<Walk> {
    let blocks = blocks.iter();
    let blocks = blocks.map(|block| Footing::new(block.at, block.size, block.turn));
    let houses = houses.iter();
    let houses = houses.map(|house| Footing::new(house.at, house.size, 0));
    let houses: Vec<_> = blocks.chain(houses).collect();
    let streets = streets(ways);
    let sides = streets
        .iter()
        .flat_map(|street| [(street, 1.0), (street, -1.0)]);
    sides
        .flat_map(|(street, side)| beside(street, side, &houses))
        .collect()
}

/// Ближе этого по ширине — проезд во двор, тротуара там нет.
pub fn has_walks(way: &Way) -> bool {
    way.half > 20.0
}

fn streets(ways: &[Way]) -> Vec<Street> {
    let mut streets: Vec<_> = ways
        .iter()
        .filter(|way| has_walks(way))
        .map(|way| Street {
            is_country: way.pavement == Pavement::Country,
            points: way.points.clone(),
        })
        .collect();
    let meets = |point: Vec2| {
        let points = ways.iter().flat_map(|way| &way.points);
        points.filter(|other| **other == point).count()
    };
    // Два куска, которые сходятся концами, и больше там никого: это одна улица.
    let mut index = 0;
    while index < streets.len() {
        let end = *streets[index].points.last().expect("у улицы есть точки");
        let next = streets.iter().enumerate().position(|(other, street)| {
            let ends = [street.points.first(), street.points.last()];
            other != index
                && street.is_country == streets[index].is_country
                && ends.contains(&Some(&end))
        });
        let Some(next) = next.filter(|_| meets(end) == 2) else {
            index += 1;
            continue;
        };
        let mut tail = streets.remove(next).points;
        index -= usize::from(next < index);
        if tail[0] != end {
            tail.reverse();
        }
        streets[index].points.extend(&tail[1..]);
    }
    streets
}

/// Ближайшая к `plan` точка ломаной.
pub fn nearest(line: &[Vec2], plan: Vec2) -> Vec2 {
    let feet = line.windows(2).map(|ends| {
        let way = ends[1] - ends[0];
        let part = ((plan - ends[0]).dot(way) / way.length_squared()).clamp(0.0, 1.0);
        ends[0] + way * part
    });
    let near = feet.min_by(|one, other| one.distance(plan).total_cmp(&other.distance(plan)));
    near.unwrap_or(line[0])
}

fn beside(street: &Street, side: f32, houses: &[Footing]) -> Vec<Walk> {
    let line = &street.points;
    let long: f32 = line.windows(2).map(|ends| ends[0].distance(ends[1])).sum();
    let at = |along: f32| {
        let mut left = along.clamp(0.0, long);
        for ends in line.windows(2) {
            let part = ends[0].distance(ends[1]);
            if left <= part {
                return ends[0].lerp(ends[1], left / part);
            }
            left -= part;
        }
        line[line.len() - 1]
    };
    let count = (long / STEP).ceil().max(1.0) as usize;
    // Точка на улице и куда от неё отходит тротуар.
    let feet: Vec<_> = (0..=count)
        .map(|index| {
            let along = long * index as f32 / count as f32;
            let way = at(along + 40.0) - at(along - 40.0);
            (at(along), way.normalize_or_zero().perp() * side)
        })
        .collect();
    let is_free = |foot: Vec2, out: Vec2, away: f32, gap: f32| {
        let place = foot + out * away;
        !houses.iter().any(|house| house.is_near(place, gap))
    };
    let mut aways: Vec<_> = feet
        .iter()
        .map(|(foot, out)| {
            let steps = ((AWAY - NEAREST) / 6.0) as i32;
            let mut aways = (0..=steps).map(|step| AWAY - step as f32 * 6.0);
            let found = aways.find(|away| is_free(*foot, *out, *away, HALF + GAP));
            found.unwrap_or(NEAREST)
        })
        .collect();
    // Отходит от улицы и возвращается к ней плавно.
    for index in 1..aways.len() {
        aways[index] = aways[index].min(aways[index - 1] + STEP * BEND);
    }
    for index in (1..aways.len()).rev() {
        aways[index - 1] = aways[index - 1].min(aways[index] + STEP * BEND);
    }
    let cover = match street.is_country {
        true => Cover::Footpath,
        false => Cover::Sidewalk,
    };
    let mut walks = Vec::new();
    let mut points = Vec::new();
    for ((foot, out), away) in feet.into_iter().zip(aways) {
        let place = foot + out * away;
        // Внутри крутого поворота отступ перехлёстывает: эти точки лишние.
        if nearest(line, place).distance(place) < away - 8.0 {
            continue;
        }
        // Дом у самой дороги: мимо него тротуара нет.
        let has_room = is_free(foot, out, away, HALF);
        if has_room && is_town(place) && from_middle(place) < 1.0 {
            points.push(place);
        } else if points.len() > 1 {
            walks.push(std::mem::take(&mut points));
        } else {
            points.clear();
        }
    }
    if points.len() > 1 {
        walks.push(points);
    }
    walks
        .into_iter()
        .map(|points| Walk { cover, points })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::{SITES_NEAR, plan::PLAN};
    use super::*;
    use crate::world::TILE_SIZE;

    /// Точки посередине тротуаров, кроме тех, что попали на проезжую часть.
    fn dots() -> Vec<Vec2> {
        let walks = lay(&PLAN.ways, &PLAN.blocks, &PLAN.houses);
        let ends = walks.iter().flat_map(|walk| walk.points.windows(2));
        ends.map(|ends| ends[0].midpoint(ends[1]))
            .filter(|plan| PLAN.cover(*plan) != Cover::Road)
            .collect()
    }

    #[test]
    fn sidewalks_are_open_along_every_street() {
        let dots = dots();
        let is_blocked = |plan: &&Vec2| {
            let mut sites = SITES_NEAR.at(**plan).iter();
            sites.any(|site| site.stops(**plan, TILE_SIZE * 0.5))
        };
        let blocked: Vec<_> = dots.iter().filter(is_blocked).collect();
        println!("точек {}, занято {blocked:?}", dots.len());
        assert!(dots.len() > 2000);
        assert!(blocked.is_empty());
    }

    #[test]
    fn grass_lies_between_the_road_and_the_sidewalk() {
        // Улица 50 лет ВЛКСМ: дорога, трава, тротуар, с обеих сторон.
        let (from, to) = (Vec2::new(-6444.0, -4895.0), Vec2::new(-7892.0, -5183.0));
        let out = (to - from).normalize().perp();
        let mut whole = 0;
        for part in 1..20 {
            let middle = from.lerp(to, part as f32 / 20.0);
            for side in [1.0, -1.0] {
                let covers = [0.0, 55.0, AWAY].map(|away| PLAN.cover(middle + out * away * side));
                whole += i32::from(covers == [Cover::Road, Cover::Wild, Cover::Sidewalk]);
            }
        }
        assert!(whole > 24, "{whole}");
    }
}
