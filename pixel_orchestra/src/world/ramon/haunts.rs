//! Угодья усадьбы: где улица, лужайка, парк и лес, где у лис норы, на каких крышах сидят голуби
//! и где после дождя стоит вода. Кто здесь поселится, решает `ecology`. Без ECS.

use std::{collections::HashMap, sync::LazyLock};

use bevy::math::{IVec2, Vec2};

use super::{
    Building::{self, *},
    Cell, Cover, Object, PICTURES, PLAN, PLANTED, Picture, Surface, Up, cell, cover_at, flowers,
    is_paved, middle_of, occupied,
    plan::from_estate,
    puddles, relief,
};
use crate::{
    art::shrubs::Shrub,
    world::{
        CHUNK_SIZE, TILE_SIZE, chunk_of,
        ecology::{Bloom, Roost, Zone, doorstep},
        iso::STRIP,
        noise::{chance, hash},
        tile_at,
    },
};

/// Парк по его ограде: юго-западный и северо-восточный угол в точках плана.
const PARK: (Vec2, Vec2) = (Vec2::new(-650.0, -2370.0), Vec2::new(700.0, -88.0));

/// Лисьих нор в парке и в лесу. В соседних норах лисы не живут.
const PARK_DENS: usize = 2;
const WILD_DENS: usize = 4;
const DEN_GAP: f32 = 800.0;
/// У норы растёт не меньше стольких деревьев, считая до стольких тайлов.
const DEN_TREES: usize = 3;
const DEN_REACH: i32 = 4;
/// Ближе этого к норе нет ни одной дорожки, в точках экрана.
const DEN_QUIET: f32 = 56.0;

/// Вода держится там, где она появляется уже при такой влаге.
const POOL: f32 = 0.55;
/// Лужайка для голубей не дальше этого от крыши, в точках экрана.
const NEAR_LAWN: i32 = 200;

/// Что за место в этой точке мира.
pub fn zone(place: Vec2) -> Zone {
    let plan = relief::seen(place).plan;
    let cover = cover_at(plan);
    let (low, high) = PARK;
    match cover {
        _ if relief::surface(plan) != Surface::Slope || is_paved(cover) => Zone::Street,
        Cover::Lot => Zone::Street,
        Cover::Lawn => Zone::Lawn,
        _ if plan.cmpge(low).all() && plan.cmplt(high).all() => Zone::Park,
        _ => Zone::Wild,
    }
}

/// Норы лис: всегда на одних и тех же местах, в самых густых рощах.
static DENS: LazyLock<Vec<IVec2>> = LazyLock::new(|| {
    let is_quiet = |tile: IVec2| {
        let trees = (-DEN_REACH..=DEN_REACH)
            .flat_map(|y| (-DEN_REACH..=DEN_REACH).map(move |x| tile + IVec2::new(x, y)))
            .filter(|near| matches!(PLANTED.get(near), Some((Object::Tree, _))));
        let is_far = (0..8).all(|turn| {
            let way = Vec2::from_angle(turn as f32 * std::f32::consts::FRAC_PI_4);
            zone(doorstep(tile) + way * DEN_QUIET) != Zone::Street
        });
        cell(tile).object.is_none() && trees.count() >= DEN_TREES && is_far
    };
    let mut places: Vec<_> = PLAN
        .groves()
        .filter(|(_, plan, thick)| *thick >= 5 && from_estate(*plan) < 0.93)
        .map(|(cell, plan, _)| (hash(0, 160, cell), plan))
        .collect();
    places.sort_by_key(|(luck, _)| *luck);
    let mut dens: Vec<(Zone, Vec2, IVec2)> = Vec::new();
    for (_, plan) in places {
        let tile = tile_at(relief::on_screen(plan));
        let zone = zone(middle_of(tile));
        let limit = match zone {
            Zone::Park => PARK_DENS,
            Zone::Wild => WILD_DENS,
            _ => continue,
        };
        let is_full = dens.iter().filter(|den| den.0 == zone).count() >= limit;
        let is_near = dens.iter().any(|den| den.1.distance(plan) < DEN_GAP);
        if !is_full && !is_near && is_quiet(tile) {
            dens.push((zone, plan, tile));
        }
        if dens.len() == PARK_DENS + WILD_DENS {
            break;
        }
    }
    dens.into_iter().map(|(_, _, tile)| tile).collect()
});

pub fn dens(coord: IVec2) -> Vec<IVec2> {
    let dens = DENS.iter().copied();
    dens.filter(|tile| chunk_of(*tile) == coord).collect()
}

/// Крыши, на которых сидят голуби, по чанкам. На тайл не больше одного места.
static ROOSTS: LazyLock<HashMap<IVec2, Vec<Roost>>> = LazyLock::new(|| {
    let mut roosts: HashMap<IVec2, Vec<Roost>> = HashMap::new();
    for picture in PICTURES.iter() {
        let has_roof = matches!(
            picture.site.building,
            Palace | ClockTower | GateTower | Wing | Suite | Workshop | Utility | Services
        ) || matches!(picture.site.building, Building::Service(..));
        // У кусков лестниц места нет, их глубина задана сразу.
        if !has_roof || picture.depth != super::Depth::Site {
            continue;
        }
        for roost in ridge(picture) {
            let near = roosts.entry(chunk_of(tile_at(roost.place))).or_default();
            if near
                .iter()
                .all(|other| tile_at(other.place) != tile_at(roost.place))
            {
                near.push(roost);
            }
        }
    }
    roosts
});

/// Верхний край крыши: места, где он ровный и на нём лежал бы снег, то есть это не шпиль и не труба.
fn ridge(picture: &Picture) -> impl Iterator<Item = Roost> {
    let (width, height) = (picture.sheet.width, picture.sheet.height);
    let top = move |x: usize| {
        (0..height).find(|row| picture.sheet.rgba[(row * width + x) * 4 + 3] == u8::MAX)
    };
    (8..width.saturating_sub(8))
        .step_by(6)
        .filter_map(move |x| {
            let row = top(x)?;
            let is_even =
                (x - 5..=x + 5).all(|x| top(x).is_some_and(|other| other.abs_diff(row) <= 4));
            let is_roof = (row + 1..(row + 6).min(height))
                .filter(|row| picture.ups[row * width + x] != Up::No)
                .count()
                >= 3;
            if !is_even || !is_roof {
                return None;
            }
            // Когти чуть ниже края: птица стоит на скате, а не в воздухе.
            let seat = picture.corner.as_vec2() + Vec2::new(x as f32, (height - row) as f32 - 2.0);
            // Птица шире столбца картинки, и ни один из соседних не должен её закрыть.
            let floor = [-1.0, 0.0, 1.0]
                .map(|side| picture.floor_at(seat.x + side * STRIP as f32))
                .into_iter()
                .fold(f32::MAX, f32::min);
            let place = Vec2::new(seat.x, floor - 1.0);
            Some(Roost {
                place,
                top: seat.y - place.y,
                lawn: None,
                flock: 0,
            })
        })
}

pub fn roosts(coord: IVec2) -> Vec<Roost> {
    ROOSTS.get(&coord).cloned().unwrap_or_default()
}

/// Ближайшая к крыше лужайка, на которой хватит места стайке.
pub fn lawn_near(place: Vec2) -> Option<Vec2> {
    let is_lawn = |spot: Vec2| {
        [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
            .into_iter()
            .map(|side| spot + side * Vec2::new(28.0, 16.0))
            .all(|spot| zone(spot) == Zone::Lawn && cell(tile_at(spot)).object.is_none())
    };
    (40..=NEAR_LAWN).step_by(16).find_map(|radius| {
        (0..16).find_map(|turn| {
            let way = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 16.0);
            let spot = place + way * radius as f32;
            is_lawn(spot).then_some(spot)
        })
    })
}

/// Тайлы на траве, где после дождя дольше всего стоит вода, и какая влага для этого нужна.
pub fn pools(coord: IVec2) -> Vec<(IVec2, f32)> {
    let tiles = (0..CHUNK_SIZE * CHUNK_SIZE)
        .map(|index| coord * CHUNK_SIZE + IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE));
    let is_wet = |tile: IVec2| {
        let seen = relief::seen(middle_of(tile));
        let is_grass = seen.wall.is_none()
            && !occupied(seen.plan)
            && zone(doorstep(tile)) != Zone::Street
            && cell(tile) == Cell::empty(cell(tile).ground);
        let need = puddles::need(seen.plan);
        (is_grass && need < POOL).then_some((tile, need))
    };
    tiles.filter_map(is_wet).collect()
}

/// Цветы чанка, на которые садятся пчёлы и бабочки: какое соцветие выбрать, решает место.
pub fn blooms(coord: IVec2) -> Vec<Bloom> {
    let flowers = flowers(coord).into_iter();
    flowers
        .filter(|(_, shrub)| !shrub.is_mushroom())
        .map(|(bottom, shrub)| {
            let luck = chance(0, 161, (bottom / TILE_SIZE * 4.0).as_ivec2());
            let (x, high) = match shrub {
                Shrub::Daisies => (0.0, 5.0),
                _ if luck < 0.4 => (0.0, 11.0),
                _ if luck < 0.7 => (-4.0, 8.0),
                _ => (4.0, 8.0),
            };
            Bloom {
                place: bottom + Vec2::new(x, 4.0),
                high,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_foxes_live_in_the_park_and_the_rest_in_the_woods() {
        let zones: Vec<_> = DENS.iter().map(|tile| zone(middle_of(*tile))).collect();
        let count = |zone| zones.iter().filter(|other| **other == zone).count();
        assert_eq!(
            (count(Zone::Park), count(Zone::Wild)),
            (PARK_DENS, WILD_DENS)
        );
    }

    #[test]
    fn pigeons_have_many_roofs_and_some_of_them_have_a_lawn() {
        let roosts: Vec<_> = ROOSTS.values().flatten().collect();
        assert!(roosts.len() > 40, "{}", roosts.len());
        for roost in &roosts {
            assert!((8.0..400.0).contains(&roost.top), "{roost:?}");
        }
        let lawns = ROOSTS
            .values()
            .filter(|near| lawn_near(near[0].place).is_some());
        assert!(lawns.count() >= 3);
    }

    #[test]
    fn streets_lawns_and_groves_are_told_apart() {
        for (name, x, y, expected) in [
            ("улица у ворот", 400.0, -30.0, Zone::Street),
            ("дорожка через лужайку", 294.0, -500.0, Zone::Street),
            ("нижняя терраса", 136.0, 1100.0, Zone::Street),
            ("южный партер", 400.0, -500.0, Zone::Lawn),
            ("роща парка", -400.0, -1700.0, Zone::Park),
            ("лес", 1100.0, 1600.0, Zone::Wild),
        ] {
            assert_eq!(zone(relief::on_screen(Vec2::new(x, y))), expected, "{name}");
        }
    }
}
