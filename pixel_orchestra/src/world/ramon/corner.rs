//! Угол улиц Ленина и 50 лет ВЛКСМ: ремонтный цех и дома по спутниковому снимку. Без ECS.
//!
//! Половины этих домов на карте OpenStreetMap нет, у остальных неизвестны крыши, поэтому места
//! заданы здесь. Коробка с карты под таким домом пропадает сама (`town::sites`). Рисунки —
//! в `assets/buildings/neighborhood/corner/`, деревья и площадки — в `assets/ramon/corner.txt`.

use bevy::math::Vec2;

use super::{
    Building, Site,
    buildings::{Home, Side},
    town, yards,
};

/// Что стоит, куда смотрит фасадом и где его середина на плане. Дома стоят
/// вдоль своей улицы, как и заборы, а корпуса цеха — вдоль осей.
const PLACES: [(Home, Side, (f32, f32)); 23] = [
    (Home::RepairWorks, Side::South, (-12984.0, -6810.5)),
    (Home::RepairWing, Side::South, (-13316.0, -7094.5)),
    // По улице Ленина с юга на север, до дома 9 и после него.
    (Home::SlateShed, Side::South, (-12301.0, -7566.0)),
    (Home::SlateWood, Side::South, (-12340.0, -7410.0)),
    (Home::RedRoof, Side::South, (-12350.0, -7251.0)),
    (Home::SlateBrick, Side::East, (-12365.0, -7092.0)),
    // Вытянут вдоль улицы, фасад к ней, то есть от зрителя. Перед ним палисадник.
    (Home::Lenina9, Side::West, (-12414.0, -6667.0)),
    (Home::Lenina9Part2, Side::East, (-12468.0, -6362.0)),
    (Home::YardWorkshop, Side::South, (-12275.0, -6336.0)),
    // Сараи и летняя кухня во дворах.
    (Home::SlateShed, Side::South, (-12262.0, -6573.0)),
    (Home::SlateShed, Side::South, (-12325.0, -6212.0)),
    (Home::RedShed, Side::South, (-12120.0, -6551.0)),
    (Home::BlueShed, Side::East, (-11649.0, -6538.0)),
    (Home::TileManor, Side::South, (-12124.0, -6184.0)),
    // За улицей 50 лет ВЛКСМ.
    (Home::PoolHouse, Side::South, (-13215.0, -5764.0)),
    (Home::DarkVilla, Side::South, (-12990.0, -5730.0)),
    (Home::HalfRoof, Side::East, (-12580.0, -5521.0)),
    (Home::SlateWood, Side::South, (-12435.0, -5530.0)),
    (Home::TwinRoof, Side::South, (-12230.0, -5550.0)),
    (Home::OrangeRoof, Side::South, (-11995.0, -5480.0)),
    (Home::PatchRoof, Side::South, (-11769.0, -5480.0)),
    (Home::BlueShed, Side::South, (-13416.0, -6290.0)),
    (Home::RedShed, Side::South, (-12420.0, -5390.0)),
];

pub(super) fn houses() -> Vec<Site> {
    let places = PLACES.iter();
    places
        .map(|&(home, side, middle)| {
            let middle = Vec2::from(middle);
            let is_works = matches!(home, Home::RepairWorks | Home::RepairWing);
            let along = yards::along_street(middle).filter(|_| !is_works);
            town::standing(Building::Town(home, side), middle, along.unwrap_or(0))
        })
        .collect()
}

/// Жилой ли дом угла: забор ставят только вокруг таких.
pub(super) fn is_lived_in(home: Home) -> bool {
    matches!(
        home,
        Home::Lenina9Part2
            | Home::RedRoof
            | Home::SlateWood
            | Home::SlateBrick
            | Home::TileManor
            | Home::DarkVilla
            | Home::PoolHouse
            | Home::HalfRoof
            | Home::PatchRoof
            | Home::TwinRoof
            | Home::OrangeRoof
    )
}

#[cfg(test)]
mod tests {
    use super::super::{
        SITES,
        plan::{Cover, PLAN},
        relief,
    };
    use super::*;

    #[test]
    fn houses_of_the_corner_stand_clear_of_streets_and_each_other() {
        let houses = houses();
        for (index, house) in houses.iter().enumerate() {
            let is_same = |site: &&Site| (site.building, site.at) == (house.building, house.at);
            assert_eq!(SITES.iter().filter(is_same).count(), 1, "{house:?}");
            let own = house.footing();
            for other in &houses[index + 1..] {
                // Корпуса цеха стоят вплотную.
                let gap = if index == 0 { -1.0 } else { 4.0 };
                assert!(!own.meets(&other.footing(), gap), "{house:?} {other:?}");
            }
            for part in 0..400 {
                let part = Vec2::new((part % 20) as f32, (part / 20) as f32) / 19.0;
                let plan = own.outside(house.size.as_vec2() * part);
                let cover = PLAN.cover(plan);
                let is_way = matches!(cover, Cover::Road | Cover::Sidewalk | Cover::Footpath);
                assert!(!is_way, "{house:?}: {cover:?} в {plan}");
            }
        }
    }

    /// Дом стоит на самом низком своём углу: на крутом месте дальний угол ушёл бы в землю с окнами.
    #[test]
    fn houses_of_the_corner_are_not_buried_in_the_slope() {
        for house in houses() {
            let corners = house.footing().corners().map(relief::natural);
            let high = corners.into_iter().fold(f32::MIN, f32::max);
            let sunk = high - house.level as f32;
            assert!(sunk < 24.0, "{:?}: {sunk}", house.building);
        }
    }
}
