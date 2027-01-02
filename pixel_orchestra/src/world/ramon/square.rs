//! Центральная площадь Рамони: что на ней стоит. Без ECS.
//!
//! Покрытие, газоны и дорожки — в `assets/ramon/square.txt`. Места фонтана, сцены и памятника
//! сняты со спутникового снимка, скамьи и фонари расставлены по краям.

use bevy::math::Vec2;

use super::{
    Building, Site,
    buildings::{Car, Container, Side},
    park::{facing, small_turn, straight},
    town::standing,
};
use crate::world::noise::hash;

/// Площадь повёрнута вместе с улицей Мосина, в градусах.
const TURN: i32 = 9;
/// Стоянка: улица рядом, от её середины до середины ряда и шаг машин.
const STREET: [Vec2; 2] = [Vec2::new(-3866.0, -2646.0), Vec2::new(-3290.0, -2554.0)];
const ROW: f32 = 59.0;
const STEP: f32 = 37.0;
/// Здесь выходит пешеходный переход: машины его не загораживают.
const CROSSING: Vec2 = Vec2::new(-3420.0, -2574.0);

pub(super) fn things() -> Vec<Site> {
    use Building::{Bench, Monument, SingleLamp, SquareFountain, Stage};
    let bin = Building::Container(Container::Street);
    let places = [
        (SquareFountain, -3517, -3030),
        (Stage, -3884, -2872),
        (Monument, -4160, -3150),
        // Вокруг фонтана и вдоль западного края.
        (Bench(Side::East), -3590, -3040),
        (Bench(Side::East), -3590, -2965),
        (Bench(Side::North), -3660, -3078),
        (Bench(Side::North), -3745, -3092),
        (bin, -3702, -3088),
        (SingleLamp, -3440, -3040),
        (SingleLamp, -3570, -3088),
        (SingleLamp, -3800, -3112),
        (SingleLamp, -3490, -2738),
        (SingleLamp, -3640, -2762),
        (SingleLamp, -3790, -2788),
        // Сквер.
        (Bench(Side::East), -4215, -3160),
        (Bench(Side::North), -4165, -3198),
        (bin, -4108, -3178),
        (SingleLamp, -4205, -3108),
        (SingleLamp, -4300, -3160),
        (SingleLamp, -4040, -3098),
        (SingleLamp, -4210, -2930),
        (SingleLamp, -4420, -2975),
    ];
    let things = places.into_iter().map(|(building, x, y)| {
        let middle = Vec2::new(x as f32, y as f32);
        // Круглое и столбы не поворачиваются, а для скамей под таким углом нет картинки в `looks/`.
        let turn = match building {
            Stage | Monument => TURN,
            _ => 0,
        };
        standing(building, middle, turn)
    });
    things.chain(parked()).collect()
}

/// Машины в ряд, носом к площади.
fn parked() -> impl Iterator<Item = Site> {
    const CARS: [Car; 6] = [
        Car::Sedan,
        Car::Hatch,
        Car::Estate,
        Car::Sedan,
        Car::Offroad,
        Car::Pickup,
    ];
    let [from, to] = STREET;
    let way = (to - from).normalize();
    let nose = -way.perp();
    let count = (from.distance(to) / STEP) as i32;
    (0..=count).filter_map(move |index| {
        let foot = from + way * index as f32 * STEP;
        let luck = hash(index as u32, 195, from.as_ivec2());
        if foot.distance(CROSSING) < 52.0 || luck % 100 < 22 {
            return None;
        }
        let side = facing(nose);
        let car = Building::Car(CARS[luck as usize / 100 % CARS.len()], side);
        let turn = small_turn(straight(side), nose);
        Some(standing(car, foot + nose * ROW, turn))
    })
}

#[cfg(test)]
mod tests {
    use super::super::{
        SITES,
        plan::{Cover, PLAN},
    };
    use super::*;

    #[test]
    fn square_looks_like_the_photo() {
        for (name, x, y, cover) in [
            ("середина площади", -3690, -2930, Cover::Plaza),
            ("дорожка сквера", -4300, -3183, Cover::Brick),
            ("газон сквера", -4300, -3050, Cover::Lawn),
            ("стоянка", -3650, -2670, Cover::Road),
            ("тротуар у стоянки", -3650, -2712, Cover::Sidewalk),
        ] {
            let plan = Vec2::new(x as f32, y as f32);
            assert_eq!(PLAN.cover(plan), cover, "{name}");
        }
        // Всё, что задумано, встало на карту, и ничто ни на чём не стоит.
        let things = things();
        for (index, thing) in things.iter().enumerate() {
            let is_same = |site: &&Site| site.building == thing.building && site.at == thing.at;
            assert!(SITES.iter().any(|site| is_same(&site)), "{thing:?}");
            for other in &things[index + 1..] {
                assert!(
                    !thing.footing().meets(&other.footing(), 2.0),
                    "{thing:?} {other:?}"
                );
            }
        }
    }
}
