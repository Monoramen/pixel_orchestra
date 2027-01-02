//! Кварталы за усадьбой: какой нарисованный дом встаёт на место коробки с карты. Без ECS.
//!
//! Место дома, его стороны и этажи — из OpenStreetMap (`PLAN.blocks`), а вид подбирается из
//! `assets/buildings/neighborhood/` по размеру, и соседи не повторяются. Чего не нарисовали
//! или что не помещается, строится по правилам `Flats`: окна, подъезды и балконы под размер дома.
//! Заборы вокруг частных домов ставит `yards`.
//!
//! Вдоль улиц стоят машины, урны и баки, во дворах растут плодовые деревья (`things`). Их на карте
//! нет, места придуманы: по правилам, всегда одни и те же.

use std::sync::LazyLock;

use bevy::math::{IVec2, Vec2};

use super::{
    Building, SITES_NEAR, Site,
    buildings::{Car, Container, Flats, Fruit, Home, Side},
    corner,
    footing::Footing,
    park::{facing, small_turn, straight},
    plan::{Block, Cover, PLAN, Way, from_estate, from_middle, is_town},
    relief, square,
    street::{CROSSINGS, is_by_junction},
    yards,
};
use crate::world::noise::hash;

/// Торговые залы без своего рисунка: рынок, универмаг, хозяйственный, строительный и другие.
const HALLS: [Vec2; 7] = [
    Vec2::new(-5810.0, -4474.0),
    Vec2::new(-5381.0, -4284.0),
    Vec2::new(-4897.0, -3469.0),
    Vec2::new(-4829.0, -4386.0),
    Vec2::new(-4984.0, -4034.0),
    Vec2::new(-5319.0, -4544.0),
    Vec2::new(-5425.0, -3914.0),
];
/// Этаж у карты, в точках.
const STOREY: f32 = 31.0;
/// Магазины и церковь стоят там, где они на карте.
const SHOPS: [(Home, Vec2); 3] = [
    (Home::Church, Vec2::new(-3793.0, -2140.0)),
    (Home::PyaterochkaGlass, Vec2::new(-3442.0, -2406.0)),
    (Home::Magnit, Vec2::new(-5620.0, -5297.0)),
];
/// Юго-западный угол дома с двумя башнями. На карте это одиннадцать корпусов высотой в пять
/// этажей у площади. Там дом развёрнут к ней, то есть от зрителя: в игре он смотрит на юго-восток.
const TOWERS: IVec2 = IVec2::new(-3250, -3620);
type Pair = (i32, i32);
/// Его корпуса и башни, как в файле: точка поворота, угол и размер от неё, градусы.
const TOWER_PARTS: [(Pair, Pair, Pair, i32); 9] = [
    ((28, 26), (0, 0), (156, 147), 0),
    ((184, 48), (-149, -4), (149, 206), 0),
    ((184, 226), (-143, -8), (143, 127), -15),
    ((212, 332), (-7, 0), (119, 140), 45),
    ((286, 406), (-6, 0), (127, 135), 15),
    ((420, 440), (-112, -2), (112, 404), 0),
    ((34, 722), (0, 0), (299, 120), 0),
    ((174, 38), (-30, -30), (60, 60), 0),
    ((401, 446), (-30, -30), (60, 60), 0),
];
/// Дома, из которых выбирает квартал.
const LOW: [Home; 7] = [
    Home::CarvedHouse,
    Home::ButterHouse,
    Home::GreyStucco,
    Home::IceSiding,
    Home::SageVeranda,
    Home::SkyHouse,
    Home::WhiteSiding,
];
const TALL: [Home; 3] = [Home::BalconyHouse, Home::SilicateHouse, Home::MilkChalet];
/// Выше этого в доме два этажа.
const ONE_STOREY: i32 = 40;
/// Дом с карты длиннее или выше этого — не частный: для него рисунка нет.
const LONGEST: i32 = 260;
const HIGHEST: i32 = 70;
/// Меньше этого — сарай: дом на его месте был бы вдвое больше настоящего.
const SHED: i32 = 62;
/// Просвет до чужого дома, в точках плана.
const GAP: f32 = 10.0;
/// Почти прямой дом ставится вдоль осей, как и дома усадьбы: так линии рисунка ровные.
const STRAIGHT: i32 = 15;
/// Одинаковые дома ближе этого бросаются в глаза.
const SAME_NEAR: f32 = 900.0;

fn footing(block: &Block) -> Footing {
    Footing::new(block.at, block.size, block.turn)
}

fn is_near(one: &Footing, other: &Footing, gap: f32) -> bool {
    one.middle.distance(other.middle) < 900.0 && one.meets(other, gap)
}

/// Ближе ли `gap` до корпусов дома с башнями, который стоит в `at`. Площадка в изгибе фасада
/// и двор открыты, хотя лежат внутри общего прямоугольника.
pub(super) fn towers_are_near(at: IVec2, plan: Vec2, gap: f32) -> bool {
    static PARTS: LazyLock<Vec<Footing>> = LazyLock::new(|| {
        let parts = TOWER_PARTS.iter();
        let part = parts.map(|&(pivot, corner, size, turn)| {
            let (pivot, corner, size) =
                (IVec2::from(pivot), IVec2::from(corner), IVec2::from(size));
            let half = size.as_vec2() / 2.0;
            let way = Vec2::from_angle((turn as f32).to_radians());
            // `Footing` вертит вокруг середины, а файл — вокруг своей точки.
            let middle = pivot.as_vec2() + way.rotate(corner.as_vec2() + half);
            Footing::new((middle - half).round().as_ivec2(), size, turn)
        });
        part.collect()
    });
    let from = plan - at.as_vec2();
    PARTS.iter().any(|part| part.is_near(from, gap))
}

/// Дома и заборы. `drawn` — то, что на карте уже стоит.
pub(super) fn sites(drawn: &[Site]) -> Vec<Site> {
    let towers = site(Building::TwinTowers, TOWERS, Building::TwinTowers.size(), 0);
    let mut placed = corner::houses();
    placed.push(towers);
    let drawn = drawn.iter().chain(&placed);
    let drawn: Vec<_> = drawn.map(|site| site.footing()).collect();
    let is_free = |footing: &Footing, gap| !drawn.iter().any(|other| is_near(other, footing, gap));
    let houses = PLAN.blocks.iter();
    let houses: Vec<_> = houses
        .filter(|block| is_free(&footing(block), 8.0))
        .collect();

    let mut groups = groups(&houses);
    // Большому дому место найти труднее, поэтому он выбирает раньше.
    groups.sort_by_key(|group| -group[0].size.element_product());
    for (index, group) in groups.iter().enumerate() {
        let others = groups
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index);
        let others: Vec<_> = others
            .flat_map(|(_, group)| group)
            .map(|block| footing(block))
            .collect();
        let fits = |site: &Site| {
            let own = site.footing();
            is_free(&own, GAP)
                && !others.iter().any(|other| is_near(other, &own, GAP))
                && !placed
                    .iter()
                    .any(|other| is_near(&other.footing(), &own, GAP))
                && is_off_road(&own)
        };
        match choose(group, &placed).into_iter().find(fits) {
            Some(site) => placed.push(site),
            None => placed.extend(flats(group, |parts| parts.iter().all(fits))),
        }
    }
    let built = placed.iter().map(|site| site.footing());
    let built: Vec<_> = built.chain(drawn.iter().copied()).collect();
    let homes: Vec<_> = placed
        .iter()
        .filter(|site| is_private(site))
        .copied()
        .collect();
    placed.extend(yards::fences(&homes, &built));
    placed
}

/// Буква «Г» на карте — несколько коробок вплотную: это один дом, первой идёт самая большая.
fn groups<'a>(houses: &[&'a Block]) -> Vec<Vec<&'a Block>> {
    let mut left = houses.to_vec();
    let mut groups = Vec::new();
    while let Some(first) = left.pop() {
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            let own = footing(group[next]);
            let (near, far) = left
                .into_iter()
                .partition(|block| is_near(&footing(block), &own, 2.0));
            group.extend::<Vec<_>>(near);
            left = far;
            next += 1;
        }
        group.sort_by_key(|block| -block.size.element_product());
        groups.push(group);
    }
    groups
}

/// Чем можно заменить дом с карты, от лучшего к худшему.
fn choose(group: &[&Block], placed: &[Site]) -> Vec<Site> {
    let main = group[0];
    let shop = SHOPS.iter().find(|(_, place)| {
        let mut parts = group.iter();
        parts.any(|block| footing(block).is_near(*place, 0.0))
    });
    let is_tall = main.height > ONE_STOREY;
    let homes: &[Home] = match shop {
        Some((home, _)) => std::slice::from_ref(home),
        _ if main.size.max_element() > LONGEST
            || main.size.min_element() < SHED
            || main.height > HIGHEST =>
        {
            return Vec::new();
        }
        _ if is_tall => &TALL,
        _ => &LOW,
    };
    let middle = footing(main).middle;
    let straight = if main.turn.abs() < STRAIGHT {
        0
    } else {
        main.turn
    };
    // Частный дом стоит вдоль забора, то есть вдоль улицы. Как на карте — только если не помещается.
    let along = shop
        .is_none()
        .then(|| yards::along_street(middle))
        .flatten();
    let mut turns = vec![(along.unwrap_or(straight), 0.0)];
    if along.is_some_and(|along| along != straight) {
        turns.push((straight, 1000.0));
    }
    let mut found = Vec::new();
    for (index, home) in homes.iter().enumerate() {
        for side in [Side::South, Side::East] {
            let building = Building::Town(*home, side);
            let size = building.size();
            let mut cost = (size - main.size).abs().element_sum() as f32;
            // С юга у дома, который смотрит на восток, глухая стена.
            cost += if side == Side::East { 40.0 } else { 0.0 };
            cost += (hash(0, 160 + index as u32, main.at) % 40) as f32;
            for other in placed {
                if matches!(other.building, Building::Town(same, _) if same == *home) {
                    let away = other.footing().middle.distance(middle);
                    cost += 160.0 * (1.0 - away / SAME_NEAR).max(0.0);
                }
            }
            for (x, y) in SHIFTS {
                let shift = Vec2::new(x, y) * 22.0;
                let at = (middle + shift - size.as_vec2() / 2.0).round().as_ivec2();
                for (turn, more) in &turns {
                    let cost = cost + shift.length() + more;
                    found.push((cost, site(building, at, size, *turn)));
                }
            }
        }
    }
    found.sort_by(|one, other| one.0.total_cmp(&other.0));
    found.into_iter().map(|(_, site)| site).collect()
}

/// Нарисованный дом больше настоящего: у дороги и у соседа он отступает.
const SHIFTS: [(f32, f32); 13] = [
    (0.0, 0.0),
    (1.0, 0.0),
    (-1.0, 0.0),
    (0.0, 1.0),
    (0.0, -1.0),
    (1.0, 1.0),
    (-1.0, 1.0),
    (1.0, -1.0),
    (-1.0, -1.0),
    (2.0, 0.0),
    (-2.0, 0.0),
    (0.0, 2.0),
    (0.0, -2.0),
];

/// Дом по правилам на каждый корпус группы. `fits` — помещаются ли они, если дом выпрямить.
fn flats(group: &[&Block], fits: impl Fn(&[Site]) -> bool) -> Vec<Site> {
    let main = group[0];
    let floors = (main.height as f32 / STOREY).round().max(1.0) as i32;
    let parts = || group.iter().map(|block| footing(block));
    let is_hall = HALLS
        .iter()
        .any(|place| parts().any(|part| part.is_near(*place, 4.0)));
    let kind = match hash(0, 171, main.at) % 3 {
        _ if main.size.max_element() < 110 && floors == 1 => Flats::Shed,
        _ if is_hall => Flats::Shop,
        _ if floors > 2 => Flats::Panel,
        0 => Flats::Yellow,
        1 => Flats::Brick,
        _ => Flats::Office,
    };
    let building = Building::Flats(kind, floors, group.len() == 1);
    let pivot = footing(main).middle;
    let built = |is_straight: bool| {
        let sites = group.iter().map(|block| {
            if !is_straight {
                return site(building, block.at, block.size, block.turn);
            }
            // Корпуса поворачиваются вместе, вокруг середины главного.
            let back = Vec2::from_angle(-(main.turn as f32).to_radians());
            let middle = pivot + back.rotate(footing(block).middle - pivot);
            let at = (middle - block.size.as_vec2() / 2.0).round().as_ivec2();
            site(building, at, block.size, 0)
        });
        let mut sites: Vec<_> = sites.collect();
        // Крыша у корпусов общая, поэтому стоят они на одной высоте.
        let level = sites.iter().map(|site| site.level).min().unwrap_or(0);
        sites.iter_mut().for_each(|site| site.level = level);
        sites
    };
    if main.turn.abs() < STRAIGHT {
        let straight = built(true);
        if fits(&straight) {
            return straight;
        }
    }
    built(false)
}

/// Закрыла бы крона улицу: к зрителю от дороги в кварталах дерево стоит не вплотную.
pub(super) fn hides_street(plan: Vec2) -> bool {
    from_estate(plan) > 1.0
        && (1..=4).any(|step| {
            let behind = plan + Vec2::new(-1.0, 1.0) * step as f32 * 16.0;
            matches!(PLAN.cover(behind), Cover::Road | Cover::Brick)
        })
}

/// Закрыла бы крона фасад: перед домами кварталов деревьев нет.
pub(super) fn is_hidden_by(plan: Vec2) -> bool {
    const CLEAR: f32 = 84.0;
    SITES_NEAR
        .at(plan)
        .iter()
        .any(|site| stands_before(site, plan, CLEAR))
}

/// Стоит ли дерево перед домом, ближе `clear` от его видимых стен.
fn stands_before(site: &Site, plan: Vec2, clear: f32) -> bool {
    let from = site.footing().inside(plan);
    let size = site.size.as_vec2();
    // Зритель смотрит с юго-востока.
    matches!(
        site.building,
        Building::Town(..) | Building::Flats(..) | Building::TwinTowers
    ) && from.cmpgt(Vec2::new(-clear / 2.0, -clear)).all()
        && from.cmplt(size + Vec2::new(clear, 0.0)).all()
}

const CARS: [Car; 8] = [
    Car::Sedan,
    Car::Hatch,
    Car::Offroad,
    Car::Estate,
    Car::Pickup,
    Car::Van,
    Car::Bus,
    Car::Truck,
];
const BINS: [Container; 3] = [Container::Street, Container::Park, Container::Hood];
pub(super) const FRUITS: [Fruit; 5] = [
    Fruit::Apple,
    Fruit::Pear,
    Fruit::Cherry,
    Fruit::Plum,
    Fruit::Apricot,
];

/// Место на улице: точка на её середине и куда она идёт.
#[derive(Clone, Copy)]
struct Spot {
    at: Vec2,
    way: Vec2,
}

/// Точки вдоль улицы через `step`.
fn spots(way: &Way, step: f32) -> Vec<Spot> {
    let mut spots = Vec::new();
    let mut next = step / 2.0;
    for ends in way.points.windows(2) {
        let long = ends[0].distance(ends[1]);
        let along = (ends[1] - ends[0]) / long;
        while next < long {
            spots.push(Spot {
                at: ends[0] + along * next,
                way: along,
            });
            next += step;
        }
        next -= long;
    }
    spots
}

/// Всё, что стоит у улиц и во дворах. `drawn` — то, что на карте уже есть.
pub(super) fn things(drawn: &[Site]) -> Vec<Site> {
    let mut street = Street {
        drawn,
        placed: square::things(),
    };
    for way in &PLAN.ways {
        street.put_containers(way);
    }
    for way in &PLAN.ways {
        street.put_bins(way);
        street.park_cars(way);
    }
    street.put_wheelies();
    street.plant_orchards();
    street.placed
}

struct Street<'a> {
    drawn: &'a [Site],
    placed: Vec<Site>,
}

impl Street<'_> {
    fn is_free(&self, own: &Footing, gap: f32) -> bool {
        from_middle(own.middle) < 0.97
            && is_town(own.middle)
            && !self.drawn.iter().chain(&self.placed).any(|other| {
                // За калиткой и перед ней должен поместиться герой, да и створкам нужно место.
                let gap = match other.gateway() {
                    Some(_) => gap.max(44.0),
                    None => gap,
                };
                is_near(&other.footing(), own, gap)
            })
    }

    /// Машины стоят у правого бордюра, носом по движению. Вторая половина улицы свободна.
    fn park_cars(&mut self, way: &Way) {
        /// Шаг мест, доля занятых в процентах и просвет до бордюра.
        const STEP: f32 = 118.0;
        const SHARE: u32 = 26;
        const CURB: f32 = 5.0;
        const PASSING: f32 = 260.0;
        // Столько должно остаться рядом с машиной, чтобы проехала другая.
        const LANE: f32 = 25.0;
        // По узкому проезду мимо машины было бы не пройти.
        if way.half < 20.0 {
            return;
        }
        for spot in spots(way, STEP) {
            let seed = spot.at.as_ivec2();
            if hash(0, 181, seed) % 100 >= SHARE
                || is_by_junction(spot.at, &way.points, 70.0)
                || CROSSINGS
                    .iter()
                    .any(|place| place.distance(spot.at) < 120.0)
            {
                continue;
            }
            let side = if hash(0, 182, seed).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let nose = spot.way * side;
            // Между машинами у разных бордюров должно хватить места, чтобы их объехать.
            let is_opposite = |site: &Site| {
                let from = site.footing().middle - spot.at;
                let aside = from.perp_dot(nose);
                matches!(site.building, Building::Car(..))
                    && from.length() < PASSING
                    && aside < 0.0
                    && -aside < way.half
            };
            if self.placed.iter().any(is_opposite) {
                continue;
            }
            // Легковых больше, чем автобусов и грузовиков.
            let luck = hash(0, 183, seed) as usize % 11;
            let car = Building::Car(CARS[if luck < 8 { luck } else { luck - 8 }], facing(nose));
            let size = car.size();
            let wide = size.min_element() as f32;
            if way.half * 2.0 - CURB - wide < LANE {
                continue;
            }
            // У стоянки машины стоят на ней, а не поперёк выезда.
            if PLAN.cover(spot.at - nose.perp() * (way.half + 20.0)) == Cover::Road {
                continue;
            }
            let place = spot.at - nose.perp() * (way.half - CURB - wide / 2.0);
            self.put(car, place, small_turn(straight(facing(nose)), nose), 10.0);
        }
    }

    fn put(&mut self, building: Building, middle: Vec2, turn: i32, gap: f32) -> bool {
        let thing = standing(building, middle, turn);
        let is_free = self.is_free(&thing.footing(), gap);
        if is_free {
            self.placed.push(thing);
        }
        is_free
    }

    /// Урны на траве у бордюра: тротуар за ними остаётся свободным.
    fn put_bins(&mut self, way: &Way) {
        const STEP: f32 = 430.0;
        let curb = way.pavement.curb();
        if curb == 0.0 {
            return;
        }
        for spot in spots(way, STEP) {
            let seed = spot.at.as_ivec2();
            let side = if hash(0, 184, seed).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let bin = BINS[hash(0, 185, seed) as usize % BINS.len()];
            let place = spot.at + spot.way.perp() * side * (way.half + curb + 8.0);
            let is_open = matches!(
                PLAN.cover(place + spot.way.perp() * side * 9.0),
                Cover::Wild | Cover::Lawn | Cover::Lot
            );
            if is_open && !is_by_junction(spot.at, &way.points, 40.0) {
                self.put(Building::Container(bin), place, 0, 6.0);
            }
        }
    }

    /// Баки рядом у дороги, но только там, где близко многоэтажный дом или магазин.
    fn put_containers(&mut self, way: &Way) {
        const STEP: f32 = 90.0;
        const NEAR: f32 = 330.0;
        /// Одной площадки хватает на весь двор.
        const APART: f32 = 620.0;
        const GAP: f32 = 5.0;
        use Container::{Dumpster, Glass, Paper, Skip};
        const SETS: [[Container; 4]; 3] = [
            [Dumpster, Dumpster, Paper, Glass],
            [Skip, Dumpster, Dumpster, Paper],
            [Dumpster, Paper, Glass, Skip],
        ];
        for spot in spots(way, STEP) {
            let needs = self.drawn.iter().any(|site| {
                let is_big = match site.building {
                    Building::Flats(kind, floors, _) => {
                        kind == Flats::Shop || kind != Flats::Shed && floors > 1
                    }
                    Building::Town(home, _) => {
                        matches!(home, Home::Magnit | Home::PyaterochkaGlass)
                    }
                    _ => false,
                };
                is_big && site.footing().is_near(spot.at, NEAR)
            });
            let is_served = self.placed.iter().any(|site| {
                let middle = site.footing().middle;
                matches!(site.building, Building::Container(_)) && middle.distance(spot.at) < APART
            });
            if !needs || is_served || is_by_junction(spot.at, &way.points, 60.0) {
                continue;
            }
            let set = SETS[hash(0, 186, spot.at.as_ivec2()) as usize % SETS.len()];
            let is_wide = spot.way.x.abs() > spot.way.y.abs();
            let axis = if is_wide { Vec2::X } else { Vec2::Y };
            let along = spot.way * spot.way.dot(axis).signum();
            let turn = small_turn(axis, along);
            let long = |kind: Container| {
                let size = Building::Container(kind).size().as_vec2();
                if is_wide { size.x } else { size.y }
            };
            let whole: f32 = set.iter().map(|kind| long(*kind) + GAP).sum();
            for side in [1.0, -1.0] {
                let away = along.perp() * side;
                let line = spot.at + away * (way.half + way.pavement.curb() + 20.0);
                let mut from = -whole / 2.0;
                let row = set.map(|kind| {
                    let place = line + along * (from + long(kind) / 2.0);
                    from += long(kind) + GAP;
                    standing(Building::Container(kind), place, turn)
                });
                let fits = |thing: &Site| {
                    let own = thing.footing();
                    self.is_free(&own, 8.0) && stands_on_grass(&own)
                };
                if row.iter().all(fits) {
                    self.placed.extend(row);
                    break;
                }
            }
        }
    }

    /// Зелёный бак у частного дома, на ближней к нему стороне улицы.
    fn put_wheelies(&mut self) {
        for site in self.drawn {
            let middle = site.footing().middle;
            if !is_private(site) || hash(0, 187, site.at) % 100 >= 55 {
                continue;
            }
            let spots = PLAN.ways.iter().flat_map(|way| {
                let spots = spots(way, 30.0).into_iter();
                spots.map(move |spot| (spot, way))
            });
            let near = spots.min_by(|one, other| {
                let away = |spot: &Spot| spot.at.distance(middle);
                away(&one.0).total_cmp(&away(&other.0))
            });
            let Some((spot, way)) = near.filter(|(spot, _)| spot.at.distance(middle) < 330.0)
            else {
                continue;
            };
            let away = spot.way.perp();
            let away = away * away.dot(middle - spot.at).signum();
            let place = spot.at + away * (way.half + way.pavement.curb() + 11.0);
            let wheelie = standing(Building::Container(Container::Wheelie), place, 0);
            let own = wheelie.footing();
            if self.is_free(&own, 3.0) && stands_on_grass(&own) {
                self.placed.push(wheelie);
            }
        }
    }

    /// До трёх плодовых деревьев за частным домом или сбоку: фасад и улицу они не закрывают.
    fn plant_orchards(&mut self) {
        const TREES: usize = 3;
        /// Между стволами, чтобы кроны не слились.
        const APART: f32 = 84.0;
        for site in self.drawn.iter().filter(|site| is_private(site)) {
            let footing = site.footing();
            let size = site.size.as_vec2();
            let mut places: Vec<_> = (0..24)
                .map(|index| {
                    let (x, y) = ((index % 6) as f32, (index / 6) as f32);
                    let shift = |salt| (hash(index as u32, salt, site.at) % 24) as f32 - 12.0;
                    let dot = Vec2::new(-150.0 + x * 68.0, size.y + 44.0 + y * 62.0);
                    let plan = footing.outside(dot + Vec2::new(shift(188), shift(189)));
                    (hash(index as u32, 190, site.at), plan)
                })
                .collect();
            places.sort_by_key(|(luck, _)| *luck);
            let mut count = 0;
            for (luck, plan) in places {
                if count == TREES {
                    break;
                }
                let fruit = FRUITS[luck as usize / 7 % FRUITS.len()];
                let tree = standing(Building::Orchard(fruit), plan, 0);
                let is_hidden = self
                    .drawn
                    .iter()
                    .any(|site| stands_before(site, plan, 64.0));
                let is_close = self.placed.iter().any(|site| {
                    matches!(site.building, Building::Orchard(_))
                        && site.footing().middle.distance(plan) < APART
                });
                let own = tree.footing();
                if !is_hidden
                    && !is_close
                    && !hides_street(plan)
                    && stands_on_grass(&own)
                    && self.is_free(&own, 16.0)
                {
                    self.placed.push(tree);
                    count += 1;
                }
            }
        }
    }
}

fn is_private(site: &Site) -> bool {
    let Building::Town(home, _) = site.building else {
        return false;
    };
    LOW.contains(&home)
        || TALL.contains(&home)
        || home == Home::Lenina9
        || corner::is_lived_in(home)
}

/// Вещь на земле: в отличие от дома, её высота — по середине.
pub(super) fn standing(building: Building, middle: Vec2, turn: i32) -> Site {
    let size = building.size();
    Site {
        building,
        at: (middle - size.as_vec2() / 2.0).round().as_ivec2(),
        size,
        turn,
        level: relief::height(middle).round() as i32,
    }
}

fn stands_on_grass(footing: &Footing) -> bool {
    let corners = footing.corners().into_iter().chain([footing.middle]);
    corners
        .into_iter()
        .all(|plan| matches!(PLAN.cover(plan), Cover::Wild | Cover::Lawn | Cover::Lot))
}

fn is_off_road(footing: &Footing) -> bool {
    const STEPS: i32 = 10;
    let [low, east, _, north] = footing.corners();
    (0..=STEPS * STEPS + 2 * STEPS).all(|index| {
        let (x, y) = (index % (STEPS + 1), index / (STEPS + 1));
        let part = Vec2::new(x as f32, y as f32) / STEPS as f32;
        let plan = low + (east - low) * part.x + (north - low) * part.y;
        from_middle(plan) < 0.99
            && !matches!(
                PLAN.cover(plan),
                Cover::Road | Cover::Sidewalk | Cover::Footpath | Cover::Gravel
            )
    })
}

fn site(building: Building, at: IVec2, size: IVec2, turn: i32) -> Site {
    // Цоколя здесь нет: дом стоит на самом низком углу, а остальное уходит в склон.
    let low = Footing::new(at, size, turn).corners().map(relief::natural);
    Site {
        building,
        at,
        size,
        turn,
        level: low.into_iter().fold(f32::MAX, f32::min).floor() as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::super::SITES;
    use super::*;

    fn homes() -> Vec<(Home, Footing)> {
        let homes = SITES.iter().filter_map(|site| match site.building {
            Building::Town(home, _) => Some((home, site.footing())),
            _ => None,
        });
        homes.collect()
    }

    #[test]
    fn drawn_houses_stand_apart() {
        let homes = homes();
        let flats = SITES
            .iter()
            .filter(|site| matches!(site.building, Building::Flats(..)));
        println!("домов {}, корпусов {}", homes.len(), flats.count());
        assert!(homes.len() > 100, "{}", homes.len());
        for (index, (home, one)) in homes.iter().enumerate() {
            for (other, two) in &homes[index + 1..] {
                // Корпуса цеха стоят вплотную.
                let is_wing = (home, other) == (&Home::RepairWorks, &Home::RepairWing);
                let gap = if is_wing { -1.0 } else { 4.0 };
                assert!(!one.meets(two, gap), "{home:?} {other:?} {}", one.middle);
            }
        }
    }

    #[test]
    fn things_stand_apart_and_leave_half_of_the_street_open() {
        let is_thing = |site: &&Site| {
            matches!(
                site.building,
                Building::Car(..) | Building::Container(_) | Building::Orchard(_)
            )
        };
        let things: Vec<_> = SITES.iter().filter(is_thing).collect();
        let count = |is: fn(&Building) -> bool| {
            let found = things.iter().filter(|site| is(&site.building));
            found.count()
        };
        let cars = count(|building| matches!(building, Building::Car(..)));
        let bins = count(|building| matches!(building, Building::Container(_)));
        let trees = count(|building| matches!(building, Building::Orchard(_)));
        println!("машин {cars}, урн и баков {bins}, плодовых деревьев {trees}");
        assert!(cars > 40 && bins > 60 && trees > 80);
        for (index, thing) in things.iter().enumerate() {
            let own = thing.footing();
            for other in &things[index + 1..] {
                assert!(!is_near(&own, &other.footing(), 2.0), "{thing:?} {other:?}");
            }
            let is_car = matches!(thing.building, Building::Car(..));
            for corner in own.corners() {
                let is_road = PLAN.cover(corner) == Cover::Road;
                assert_eq!(is_road, is_car, "{thing:?}");
            }
        }
    }

    #[test]
    fn lenina_9_and_its_fence_face_the_street() {
        let find = |is: fn(&Building) -> bool| SITES.iter().find(|site| is(&site.building));
        let house = find(|building| matches!(building, Building::Town(Home::Lenina9, _))).unwrap();
        let fence = find(|building| *building == Building::Lenina9Fence).unwrap();
        assert_eq!(house.building, Building::Town(Home::Lenina9, Side::West));
        let along = (fence.footing().middle - house.footing().middle).y.abs();
        assert!(along < 100.0, "{along}");
        // Улица Ленина с той же стороны, что и ограда, и не дальше ширины участка с тротуаром.
        let (near, far) = (fence.footing().middle, house.footing().middle);
        let is_road = |way: f32| {
            (0..300).any(|step| PLAN.cover(near + Vec2::X * way * step as f32) == Cover::Road)
        };
        assert!(near.x < far.x);
        assert!(is_road(-1.0) && !is_road(1.0));
    }

    #[test]
    fn trees_leave_the_square_and_the_streets_open() {
        let square = Vec2::new(-3690.0, -2930.0);
        for (tile, (object, _)) in super::super::PLANTED.iter() {
            let plan = super::super::plan_of(*tile);
            assert!(
                plan.distance(square) > 180.0,
                "на площади {object:?}: {plan}"
            );
        }
    }

    #[test]
    fn twin_towers_replace_their_blocks_and_leave_the_forecourt_open() {
        let is_towers = |site: &&Site| site.building == Building::TwinTowers;
        let towers = SITES.iter().find(is_towers).unwrap();
        assert_eq!(SITES.iter().filter(is_towers).count(), 1);
        let is_wall = |x: f32, y: f32| towers.stops(TOWERS.as_vec2() + Vec2::new(x, y), 8.0);
        for (x, y) in [
            (100.0, 100.0),
            (174.0, 20.0),
            (360.0, 600.0),
            (150.0, 780.0),
        ] {
            assert!(is_wall(x, y), "{x} {y}");
        }
        for (x, y) in [(330.0, 200.0), (260.0, 300.0), (150.0, 620.0)] {
            assert!(!is_wall(x, y), "{x} {y}");
        }
        // Корпусов с карты под ним не осталось.
        let own = towers.footing();
        for site in SITES.iter().filter(|site| !is_towers(site)) {
            assert!(!is_near(&site.footing(), &own, 0.0), "{:?}", site.building);
        }
    }

    #[test]
    fn shops_and_the_goal_stand_where_the_map_says() {
        let homes = homes();
        let goal = (Home::Lenina9, Vec2::new(-12358.0, -6690.0));
        for (home, place) in SHOPS.into_iter().chain([goal]) {
            let mut same = homes.iter().filter(|(other, _)| *other == home);
            let away = same.next().unwrap().1.middle.distance(place);
            assert!(away < 130.0, "{home:?}: {away}");
            assert!(same.next().is_none());
        }
    }
}
