//! Усадьба в Рамони в изометрии. План чертится в клетках на восток и на север, а в мир
//! ложится повёрнутым: стены идут по диагоналям 2:1, ось от ворот к дворцу — вправо и вверх.
//! Остальная игра видит обычные тайлы, поэтому ходьба, свет и погода прежние.
//!
//! Дороги, дома, склон и густота деревьев взяты с карты (`plan`), здесь они показаны и
//! заселены. Контуры © участники OpenStreetMap (ODbL). <https://www.openstreetmap.org/copyright>
//! Масштаб 10,5 точки на метр: герой ростом 32 точки, в дверь и в ворота он проходит.
mod bridge;
mod buildings;
mod corner;
pub(super) mod dress;
mod facade;
mod footing;
pub(crate) mod garage;
pub(crate) mod gates;
pub(crate) mod haunts;
mod line;
pub mod litter;
mod park;
mod plan;
pub mod puddles;
mod relief;
mod square;
mod stairs;
mod steps;
mod street;
pub mod survey;
mod town;
pub mod visit;
mod walks;
mod yards;

use std::{collections::HashMap, sync::LazyLock};

use super::{
    CHUNK_SIZE, Cell, Chunk, Ground, Object, TILE_SIZE, depth,
    iso::{Drawn, STRIP, Up, shaded, to_screen},
    noise::{chance, hash},
    tile_at,
    view::{FADED, fade},
};
use crate::{
    art::{palette, pixels::PixelSheet, plants::Plant, shrubs::Shrub},
    light::Glow,
    player::Player,
};
use bevy::prelude::*;
pub(crate) use bridge::{along_deck, hero_floor as bridge_floor};
use buildings::{
    Building::{self, *},
    Roofing,
};
use footing::Footing;
use plan::{Cover, Near, PLAN, Roof, from_middle};
pub(crate) use relief::on_screen;
use relief::{Kind, LOWER, Surface, UPPER};
pub(crate) use relief::{along_ground, height_at};

/// Перед воротами, на оси усадьбы.
pub const START: IVec2 = IVec2::new(12, -3);

/// Ось усадьбы в точках плана: на ней ворота, цветник и вход во дворец.
const AXIS: i32 = 136;
/// Передняя стена ворот.
const GATES: i32 = 80;
/// Половина проёма под аркой.
const ARCH_HALF: i32 = 31;
/// Фасад дворца: дом на карте глубже нарисованного, середины у них общие.
const PALACE_FRONT: i32 = 680;
const FENCE_THICK: i32 = 12;
/// Ширина прохода на верхнюю террасу с запада, вдоль стены дворца. Дальше земля уходит вниз,
/// и край террасы становится выше ступени.
const WEST_PASS: f32 = 44.0;
/// Юго-западный угол завода. На местности руины начинаются здесь же и уходят дальше на север,
/// за край усадьбы: в игре завод короче.
const MILL: IVec2 = IVec2::new(-260, 2880);
/// Середина водонапорной башни.
const TOWER: IVec2 = IVec2::new(-1408, -1073);
/// Юго-западный угол дома 13 по улице 9 Января: фасадом на восток, к улице.
const JANUARY_13: IVec2 = IVec2::new(-1170, -607);
/// Юго-западный угол первой школы. Улица от неё на западе, а фасад повёрнут на восток, иначе
/// его не было бы видно.
const FIRST_SCHOOL: IVec2 = IVec2::new(1000, -1490);
/// Юго-западные углы кафе «У Графини» (слева от него глухая стена) и красного дома рядом.
/// Места и ширина фасадов сняты с панорамы и снимка.
const CAFE: IVec2 = IVec2::new(-1414, -1040);
const RED_HOUSE: IVec2 = IVec2::new(-1228, -899);
/// Юго-западный угол образовательного центра. Настоящий уходит дальше на юг плана, за край
/// усадьбы: в игре он чуть короче и стоит вдоль осей.
const EDUCATION_CENTER: IVec2 = IVec2::new(1290, -2190);
/// Два дома карты у башни — это и есть кафе с соседями: сами они не ставятся.
const CAFE_YARD: (IVec2, IVec2) = (IVec2::new(-1450, -940), IVec2::new(-1060, -660));
/// Кафе и дом рядом стоят не вдоль осей плана, а вдоль улицы: поворот в градусах.
const STREET_TURN: i32 = 33;
/// Двор перед центром: лес за краем усадьбы там не растёт, иначе закрыл бы фасад.
const CENTER_YARD: (Vec2, Vec2) = (Vec2::new(1270.0, -2400.0), Vec2::new(1900.0, -1200.0));
/// Середины двух партеров на лужайке. Они ромбами, вытянуты вдоль главной аллеи: `BED_WAYS` —
/// направления их сторон.
const BEDS: [Vec2; 2] = [Vec2::new(-206.0, -505.0), Vec2::new(442.0, -446.0)];
const BED_WAYS: [Vec2; 2] = [Vec2::new(0.5, 0.866), Vec2::new(-0.5, 0.866)];

/// Мощение лежит на земле, но под цветами и следами.
const PAVING_Z: f32 = 0.3;

/// Постройка: место юго-западного угла и размеры основания в точках плана.
#[derive(Debug, Clone, Copy)]
struct Site {
    building: Building,
    at: IVec2,
    size: IVec2,
    /// На сколько градусов повёрнута вокруг своей середины.
    turn: i32,
    /// Высота земли под постройкой.
    level: i32,
}

/// Постройка, готовая к показу. `corner` — левый нижний угол картинки в мире.
pub(super) struct Picture {
    site: Site,
    corner: IVec2,
    sheet: PixelSheet,
    /// Куда ложится снег, точка в точку с картинкой.
    ups: Vec<Up>,
    leaves: Option<dress::Leaves>,
    depth: Depth,
}

/// По какой высоте картинка встаёт в глубину.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Depth {
    /// По основанию постройки, у каждого столбца своя.
    Site,
    /// Одна на всю картинку: у кусков перил из `stairs`.
    Flat(f32),
    /// По линии вдоль моста: столько точек от его южного края.
    Bridge(f32),
    /// Открытая калитка: у столбов и створок своя. Число — место закрытой в `SITES`.
    Gate(usize),
}

static SITES: LazyLock<Vec<Site>> = LazyLock::new(sites);
/// Самая длинная тень и запас на край плана.
const SITE_REACH: f32 = 84.0;
static SITES_NEAR: LazyLock<Near<Site>> = LazyLock::new(|| {
    let mut near = Near::default();
    for site in SITES.iter() {
        let corners = site.footing().corners();
        let low = corners.into_iter().fold(Vec2::MAX, Vec2::min);
        let high = corners.into_iter().fold(Vec2::MIN, Vec2::max);
        near.insert(low - SITE_REACH, high + SITE_REACH, *site);
    }
    near
});
/// Здание шире чанка, и каждый чанк берёт отсюда свой кусок.
static PICTURES: LazyLock<Vec<Picture>> = LazyLock::new(|| {
    // Места на плане у таких картинок нет: в глубину они встают сами.
    let nowhere = |building| Site {
        building,
        at: IVec2::ZERO,
        size: IVec2::ZERO,
        turn: 0,
        level: 0,
    };
    let bridge = bridge::layers().into_iter().map(|layer| Picture {
        site: nowhere(LoversBridge),
        corner: layer.corner,
        depth: Depth::Bridge(layer.line()),
        sheet: layer.sheet,
        ups: layer.ups,
        leaves: None,
    });
    let pieces = stairs::pieces().iter().map(|piece| Picture {
        site: nowhere(piece.building),
        corner: piece.corner,
        sheet: piece.sheet.clone(),
        ups: piece.ups.clone(),
        leaves: None,
        depth: Depth::Flat(piece.floor),
    });
    // Домов в кварталах сотни: на одном ядре они рисовались бы несколько секунд.
    let sites = survey::in_parts(SITES.len() as i32, |index| SITES[index as usize].picture());
    // Картинки открытых калиток идут в том же порядке, что и сами калитки.
    let opened = SITES.iter().enumerate().filter_map(|(index, site)| {
        Some(Picture {
            depth: Depth::Gate(index),
            ..site.opened()?.picture()
        })
    });
    let opened: Vec<_> = opened.collect();
    let all = sites.into_iter().chain(opened).chain(pieces);
    all.chain(bridge).collect()
});

/// Здания с местом и размером основания. Где они стоят, сказано здесь, а какие они —
/// в `assets/buildings/`. Высота земли под ними ещё не известна: по ним `relief` кладёт цоколи.
fn houses() -> Vec<(Building, IVec2, IVec2)> {
    let single = |building: Building, at: IVec2| (building, at, building.size());
    let around = |building: Building, middle: IVec2| single(building, middle - building.size() / 2);
    let half = GateArch.size().x / 2;
    let mut houses = vec![
        single(Palace, IVec2::new(AXIS - Palace.axis(), PALACE_FRONT)),
        single(
            ClockTower,
            IVec2::new(AXIS - half - ClockTower.size().x, GATES),
        ),
        single(GateTower, IVec2::new(AXIS + half, GATES)),
        single(GateArch, IVec2::new(AXIS - half, GATES + 6)),
        single(Wing, IVec2::new(-450, 96)),
        single(Suite, IVec2::new(360, 24)),
        // Двор служб слева от дворца. Крыло стоит вплотную к длинному корпусу, а между ним
        // и дворцом проход: на местности он около трёх метров.
        single(Workshop, IVec2::new(-606, 192)),
        single(Utility, IVec2::new(-625, 633)),
        single(Services, IVec2::new(-300, 633 - Services.size().y)),
        around(Fountain, IVec2::new(131, 412)),
        around(WaterTower, TOWER),
        single(SugarMill, MILL),
        single(January13, JANUARY_13),
        single(FirstSchool, FIRST_SCHOOL),
        single(Cafe, CAFE),
        single(RedHouse, RED_HOUSE),
        single(EducationCenter, EDUCATION_CENTER),
    ];
    // На карте отмечены и дома, нарисованные отдельно: второй раз их не ставим.
    let drawn = houses.clone();
    let plain = PLAN.houses.iter().filter(|house| {
        let middle = house.at + house.size / 2;
        let is_cafe = middle.cmpge(CAFE_YARD.0).all() && middle.cmplt(CAFE_YARD.1).all();
        !is_cafe
            && !drawn
                .iter()
                .any(|(_, at, size)| middle.cmpge(*at).all() && middle.cmplt(*at + *size).all())
    });
    houses.extend(plain.map(|house| {
        let roof = match house.roof {
            Roof::Grey => Roofing::Metal,
            Roof::Red => Roofing::RedTiles,
        };
        (Service(house.floors, roof), house.at, house.size)
    }));
    houses
}

/// Основания зданий, которым нужен цоколь, и сколько срезано с углов: под аркой и фонтаном земля ровная.
fn footprints() -> Vec<(Vec2, Vec2, f32)> {
    let is_solid = |building| !matches!(building, GateArch | Fountain);
    let houses = houses().into_iter();
    houses
        .filter(|(building, ..)| is_solid(*building))
        .map(|(building, at, size)| {
            let (low, high) = (at.as_vec2(), (at + size).as_vec2());
            // Цоколь всегда вдоль осей: у повёрнутого дома он только под серединой.
            let spare = match building {
                Cafe | RedHouse => (high - low) * 0.2,
                _ => Vec2::ZERO,
            };
            (low + spare, high - spare, building.cut())
        })
        .collect()
}

fn sites() -> Vec<Site> {
    let site = |(building, at, size): (Building, IVec2, IVec2)| {
        let middle = at.as_vec2() + size.as_vec2() / 2.0;
        Site {
            building,
            at,
            size,
            turn: match building {
                Cafe | RedHouse => STREET_TURN,
                _ => 0,
            },
            level: relief::height(middle).round() as i32,
        }
    };
    let mut sites: Vec<_> = houses().into_iter().map(site).collect();
    // Створки под аркой с часами распахнуты к улице: вход открыт.
    let open = ArchLeaf.size();
    for x in [AXIS - ARCH_HALF, AXIS + ARCH_HALF - open.x] {
        let at = IVec2::new(x, GATES + 13 - open.y);
        sites.push(site((ArchLeaf, at, open)));
    }
    let mut stone = |x: f32, y: f32, w: f32, d: f32| {
        let (at, size) = (Vec2::new(x, y).as_ivec2(), Vec2::new(w, d).as_ivec2());
        sites.push(site((Balustrade, at, size)));
    };
    let thick = FENCE_THICK as f32;
    // Верхняя терраса: сзади широкая лестница на нижнюю.
    let behind = (PALACE_FRONT + Palace.size().y) as f32 + 4.0;
    let (low, high) = UPPER;
    // Справа проход между дворцом и перилами, слева дворец шире террасы, и перила начинаются дальше.
    let west = behind + WEST_PASS;
    stone(low.x, west, thick, high.y - west);
    stone(high.x - thick, behind, thick, high.y - behind);
    stone(LOWER.1.x, high.y - thick, high.x - LOWER.1.x, thick);
    // Северный край нижней занят гротом, перила над ним — его часть.
    let (low, high) = LOWER;
    stone(low.x, low.y, thick, high.y - low.y);
    stone(high.x - thick, low.y, thick, high.y - low.y);
    sites.push(site((
        Fish,
        ((low + high) / 2.0).as_ivec2() - Fish.size() / 2,
        Fish.size(),
    )));
    sites.extend(park::things().into_iter().map(|thing| Site {
        turn: thing.turn,
        ..site((thing.building, thing.at, thing.size))
    }));
    for bed in BEDS {
        bed_fence(&mut sites, bed);
    }
    for line in &PLAN.fences {
        // Ограда парка замкнута, остальные — короткие линии у ворот с часами.
        let is_park = line.len() > 2 && line.first() == line.last();
        for ends in line.windows(2) {
            for part in without_gates(ends[0], ends[1]) {
                fence(&mut sites, is_park, part);
            }
        }
    }
    let town = town::sites(&sites);
    sites.extend(town);
    let parked = town::things(&sites);
    sites.extend(parked);
    sites
}

/// Низкая оградка вокруг партера: ромб чуть больше цветника, посередине каждой стороны проход.
fn bed_fence(sites: &mut Vec<Site>, bed: Vec2) {
    /// От середины партера до оградки вдоль стороны, половина прохода и толщина.
    const HALF: f32 = 134.0;
    const PASS: f32 = 30.0;
    const THICK: i32 = 5;
    let mut put = |middle: Vec2, long: i32, turn: i32| {
        let size = IVec2::new(THICK, long);
        sites.push(Site {
            building: LowFence,
            at: (middle - size.as_vec2() / 2.0).round().as_ivec2(),
            size,
            turn,
            level: relief::height(middle).round() as i32,
        });
    };
    for [way, other] in [BED_WAYS, [BED_WAYS[1], BED_WAYS[0]]] {
        let turn = park::small_turn(Vec2::Y, way);
        for side in [-1.0, 1.0] {
            let line = bed + other * HALF * side;
            for end in [-1.0, 1.0] {
                let (gate, corner) = (line + way * PASS * end, line + way * HALF * end);
                put(gate, THICK, 0);
                // Панель заходит под столбики.
                put(gate.midpoint(corner), (HALF - PASS) as i32 - 2, turn);
            }
        }
        // Два угла из четырёх: остальные поставит другая пара сторон.
        for end in [-1.0, 1.0] {
            put(
                bed + (way + other * (way.x.signum())) * HALF * end,
                THICK,
                0,
            );
        }
    }
}

/// Кусок ограды. У ворот своего столба на конце нет: она упирается в столб ворот.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    ends: [Vec2; 2],
    has_posts: [bool; 2],
}

/// Куски линии ограды между воротами парка.
fn without_gates(from: Vec2, to: Vec2) -> Vec<Stretch> {
    let long = from.distance(to);
    let way = (to - from) / long;
    let mut parts = vec![((0.0_f32, true), (long, true))];
    for (middle, half) in park::gates() {
        let along = (middle - from).dot(way);
        let aside = (middle - from - way * along).length();
        // Стену, которая уходит от угловых ворот в сторону, резать не нужно.
        if aside > 6.0 {
            continue;
        }
        let (before, after) = ((along - half, false), (along + half, false));
        parts = parts
            .into_iter()
            .flat_map(|(start, end)| {
                [
                    (start, if before.0 < end.0 { before } else { end }),
                    (if after.0 > start.0 { after } else { start }, end),
                ]
            })
            .filter(|(start, end)| end.0 - start.0 > FENCE_THICK as f32)
            .collect();
    }
    let stretch = |(start, end): ((f32, bool), (f32, bool))| Stretch {
        ends: [from + way * start.0, from + way * end.0],
        has_posts: [start.1, end.1],
    };
    parts.into_iter().map(stretch).collect()
}

/// Ограда вдоль линии карты: столбы через равные промежутки, между ними куски стены,
/// повёрнутые вдоль линии. На склоне они спускаются уступами, у дорог остаются проходы.
/// Парк обнесён кирпичной стеной, и только по бокам главных ворот стоит кованая ограда.
fn fence(sites: &mut Vec<Site>, is_park: bool, stretch: Stretch) {
    const PIECE: f32 = 72.0;
    const IRON: f32 = 200.0;
    let Stretch {
        ends: [mut from, mut to],
        mut has_posts,
    } = stretch;
    let way = (to - from).normalize();
    // Линия на карте заходит внутрь дома: ограда кончается у его стены и столба там не ставит.
    let is_built = |place: Vec2| {
        sites.iter().any(|site| {
            let is_fence = matches!(
                site.building,
                Fence | BrickWall | GateLeaf(_) | GlobePost(_)
            );
            !is_fence && site.is_near(place, 1.0)
        })
    };
    while is_built(from) && from.distance(to) > PIECE / 2.0 {
        (from, has_posts[0]) = (from + way, false);
    }
    while is_built(to) && from.distance(to) > PIECE / 2.0 {
        (to, has_posts[1]) = (to - way, false);
    }
    let long = from.distance(to);
    let is_wide = way.x.abs() > way.y.abs();
    let straight = match is_wide {
        true => Vec2::X * way.x.signum(),
        false => Vec2::Y * way.y.signum(),
    };
    let turn = park::small_turn(straight, way);
    let kind = |middle: Vec2| match is_park && middle.distance(park::MAIN_GATE) > IRON {
        true => BrickWall,
        false => Fence,
    };
    let mut put = |middle: Vec2, size: IVec2, turn: i32| {
        let half = way * (size.max_element() / 2) as f32;
        let is_free = (-4..=4).all(|step| {
            let place = middle + half * step as f32 / 4.0;
            let is_open = |shift: Vec2| {
                matches!(
                    PLAN.cover(place + shift),
                    Cover::Wild | Cover::Lawn | Cover::Lot
                )
            };
            [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                .into_iter()
                .all(|way| is_open(way * 10.0))
                && !sites.iter().any(|site| {
                    !matches!(
                        site.building,
                        Fence | BrickWall | GateLeaf(_) | GlobePost(_)
                    ) && site.is_near(place, 1.0)
                })
        });
        // На углу сходятся две линии, а столб нужен один.
        let is_taken = size.x == size.y
            && sites.iter().any(|site| {
                let is_post = site.size == size || matches!(site.building, GlobePost(_));
                is_post && site.footing().middle.distance(middle) < size.x as f32 * 1.5
            });
        if is_free && !is_taken {
            sites.push(Site {
                building: kind(middle),
                at: (middle - size.as_vec2() / 2.0).round().as_ivec2(),
                size,
                turn,
                level: relief::height(middle).round() as i32,
            });
        }
    };
    let count = (long / PIECE).round().max(1.0) as i32;
    let joint = |index: i32| from + way * long * index as f32 / count as f32;
    let has_post = |index: i32| match index {
        0 => has_posts[0],
        _ if index == count => has_posts[1],
        _ => true,
    };
    for index in 0..=count {
        if has_post(index) {
            put(joint(index), IVec2::splat(FENCE_THICK), 0);
        }
    }
    for index in 0..count {
        // Стена заходит под основание столба на точку: иначе в стыке была бы щель.
        let inset = |index| match has_post(index) {
            true => FENCE_THICK as f32 / 2.0 - 1.0,
            false => 0.0,
        };
        let start = joint(index) + way * inset(index);
        let end = joint(index + 1) - way * inset(index + 1);
        let long = start.distance(end).round() as i32;
        // Кусок короче толщины ряд принял бы за столб.
        if long <= FENCE_THICK {
            continue;
        }
        let size = match is_wide {
            true => IVec2::new(long, FENCE_THICK),
            false => IVec2::new(FENCE_THICK, long),
        };
        put((start + end) / 2.0, size, turn);
    }
}

/// Постройка в своих цветах и её листва.
type Painted = (Drawn, Option<dress::Leaves>);

fn draw(building: Building, size: IVec2, turn: i32, seed: u32) -> Painted {
    let mut drawn = building.drawn(size, turn, seed);
    // Листву ищут по цветам палитры, поэтому раньше, чем красят.
    let mut leaves = dress::Leaves::new(building, &drawn);
    building.paint(size, turn, &mut drawn);
    if let Some(leaves) = &mut leaves {
        leaves.follow_look(&drawn);
    }
    (drawn, leaves)
}

impl Site {
    fn footing(self) -> Footing {
        Footing::new(self.at, self.size, self.turn)
    }

    /// Место угла на экране вместе с высотой.
    fn corner(self) -> Vec2 {
        to_screen(self.at.as_vec2()) + Vec2::Y * self.level as f32
    }

    fn picture(self) -> Picture {
        // Деревьев в садах сотни, а рисунок у каждой породы один.
        static ORCHARD: LazyLock<Vec<(Building, Painted)>> = LazyLock::new(|| {
            let fruits = town::FRUITS.map(Orchard);
            let draw = |building: Building| (building, draw(building, building.size(), 0, 1));
            fruits.into_iter().map(draw).collect()
        });
        let seed = hash(0, 151, self.at);
        let ready = ORCHARD
            .iter()
            .find(|(building, _)| *building == self.building);
        let (drawn, leaves) = ready.map_or_else(
            || draw(self.building, self.size, self.turn, seed),
            |(_, drawn)| drawn.clone(),
        );
        Picture {
            corner: self.corner().as_ivec2() + drawn.low,
            site: self,
            leaves,
            sheet: drawn.sheet,
            ups: drawn.ups,
            depth: Depth::Site,
        }
    }

    /// Стоит ли постройка ближе `gap` точек от точки плана.
    fn is_near(self, plan: Vec2, gap: f32) -> bool {
        if self.building == TwinTowers {
            return town::towers_are_near(self.at, plan, gap);
        }
        if self.turn != 0 {
            return self.footing().is_near(plan, gap);
        }
        let from = plan - self.at.as_vec2();
        let size = self.size.as_vec2();
        from.cmpgt(Vec2::splat(-gap)).all()
            && from.cmplt(size + gap).all()
            && relief::is_inside_cut(from, Vec2::ZERO, size, self.building.cut() - gap)
    }

    /// Нельзя ли здесь стоять: `gap` — запас вокруг постройки.
    fn stops(self, plan: Vec2, gap: f32) -> bool {
        match self.building {
            GateArch => false,
            _ => {
                self.is_near(plan, gap)
                    && !(self.gateway().is_some() && self.is_in_gateway(plan, gap))
            }
        }
    }

    /// Проходят ли здесь насквозь: в калитку. Расти и стоять тут нельзя ничему.
    fn is_passable(self) -> bool {
        self.gateway().is_some()
    }

    /// Между столбами калитки. Закрыта ли она, решает `gates`.
    fn is_in_gateway(self, plan: Vec2, gap: f32) -> bool {
        let from = self.footing().inside(plan);
        let (along, long) = match self.size.x > self.size.y {
            true => (from.x, self.size.x),
            false => (from.y, self.size.y),
        };
        (gates::POST + gap..long as f32 - gates::POST - gap).contains(&along)
    }

    /// Высота на экране, по которой столбец `x` мира встаёт в глубину. Внутрь здания не войти,
    /// поэтому это середина основания: кто южнее, тот перед стеной, кто севернее — за ней.
    fn floor(self, x: f32) -> f32 {
        if self.turn != 0 {
            return self.footing().floor(x) + self.level as f32;
        }
        let corner = self.corner();
        let size = self.size.as_vec2();
        let along = (x - corner.x).clamp(0.0, size.x + size.y);
        let front = along.min(size.x);
        let back = (along - size.y).max(0.0);
        let east = match self.building {
            // Под сводом ходят: его лицо всегда впереди.
            GateArch => front,
            _ => (front + back) / 2.0,
        };
        corner.y + along / 2.0 - east
    }
}

impl Picture {
    fn rect(&self) -> Rect {
        let size = Vec2::new(self.sheet.width as f32, self.sheet.height as f32);
        Rect::from_corners(self.corner.as_vec2(), self.corner.as_vec2() + size)
    }

    /// Столбцы картинки: место в мире и высота, по которой он встаёт в глубину.
    pub fn strips(&self) -> impl Iterator<Item = (Rect, f32)> {
        let whole = self.rect();
        (0..self.sheet.width as u32 / STRIP).map(move |index| {
            let left = whole.min.x + (index * STRIP) as f32;
            let strip = Rect::new(left, whole.min.y, left + STRIP as f32, whole.max.y);
            (strip, self.floor_at(strip.center().x))
        })
    }

    fn floor_at(&self, x: f32) -> f32 {
        match self.depth {
            Depth::Site => self.site.floor(x),
            Depth::Flat(floor) => floor,
            Depth::Bridge(north) => bridge::Layer::floor(north, x),
            Depth::Gate(site) => gates::floor(&SITES[site], x),
        }
    }

    /// Картинка целиком для кадра без окна.
    #[cfg(test)]
    pub fn whole(&self, look: dress::Look) -> PixelSheet {
        self.dressed(self.rect(), look)
    }

    /// Закрыт ли герой. Мост под его ногами не в счёт.
    pub fn hides_player(&self, player: &Player) -> bool {
        let is_under_feet = player.is_on_bridge() && matches!(self.depth, Depth::Bridge(_));
        !is_under_feet && self.hides(player.sprite_rect())
    }

    /// Закрывает ли здание большую часть героя.
    fn hides(&self, hero: Rect) -> bool {
        hides(&self.sheet, self.rect(), hero, |x| self.floor_at(x))
    }
}

/// Закрывает ли картинка, которая стоит в `whole`, большую часть героя. `floor` — высота,
/// по которой её столбец встаёт в глубину.
fn hides(sheet: &PixelSheet, whole: Rect, hero: Rect, floor: impl Fn(f32) -> f32) -> bool {
    let seen = hero.intersect(whole);
    if seen.is_empty() || hero.min.y <= floor(hero.center().x) {
        return false;
    }
    let dots = (seen.min - whole.min).as_ivec2();
    let size = seen.size().as_ivec2();
    let solid = (0..size.x * size.y)
        .map(|index| dots + IVec2::new(index % size.x, index / size.x))
        .filter(|dot| {
            let row = sheet.height - 1 - dot.y as usize;
            sheet.rgba[(row * sheet.width + dot.x as usize) * 4 + 3] > 0
        })
        .count();
    solid as f32 > hero.size().element_product() * 0.4
}

/// Точка плана на земле под точкой мира.
pub(crate) fn plan_at(world: Vec2) -> Vec2 {
    relief::seen(world).plan
}

/// Середина ближайшей к точке плана скамьи.
pub(crate) fn bench_near(plan: Vec2) -> Vec2 {
    let benches = SITES
        .iter()
        .filter(|site| matches!(site.building, Bench(_)));
    let middles = benches.map(|site| site.footing().middle);
    let near = middles.min_by(|a, b| a.distance(plan).total_cmp(&b.distance(plan)));
    near.expect("в парке есть скамьи")
}

/// Кусок фасада дворца. `part` — место на его картинке от левого верхнего угла, ось Y вниз,
/// `paint` — новый цвет точки или `None`, если её не видно. Возвращает кусок, его середину
/// в мире и глубину чуть ближе стены.
pub(crate) fn palace_part(
    part: URect,
    paint: impl Fn(IVec2, [u8; 4]) -> Option<[u8; 4]>,
) -> (PixelSheet, Vec3) {
    let mut pictures = PICTURES.iter();
    let palace = pictures.find(|picture| picture.site.building == Palace);
    let palace = palace.expect("дворец стоит на карте");
    let size = part.size();
    let rgba = (0..size.x * size.y).flat_map(|index| {
        let local = UVec2::new(index % size.x, index / size.x);
        let at = (part.min + local).as_usizevec2();
        let start = (at.y * palace.sheet.width + at.x) * 4;
        let old = &palace.sheet.rgba[start..start + 4];
        paint(local.as_ivec2(), [old[0], old[1], old[2], old[3]]).unwrap_or([0; 4])
    });
    let sheet = PixelSheet {
        width: size.x as usize,
        height: size.y as usize,
        rgba: rgba.collect(),
    };
    let whole = palace.rect();
    let corner = Vec2::new(whole.min.x, whole.max.y);
    let middle = corner + (part.min.as_vec2() + size.as_vec2() / 2.0) * Vec2::new(1.0, -1.0);
    // Кусок задевает соседние столбцы картинки: он должен быть ближе каждого из них.
    let ends = [part.min.x, part.max.x].map(|x| palace.floor_at(whole.min.x + x as f32));
    (sheet, middle.extend(depth(ends[0].min(ends[1]) - 12.0)))
}

/// Круглая клумба парка на плане.
#[cfg(test)]
pub(super) fn ring() -> IVec2 {
    park::RING.as_ivec2()
}

/// Все постройки усадьбы для кадра без окна.
#[cfg(test)]
pub(super) fn pictures() -> &'static [Picture] {
    &PICTURES
}

fn middle_of(tile: IVec2) -> Vec2 {
    (tile.as_vec2() + 0.5) * TILE_SIZE
}

#[cfg(test)]
fn plan_of(tile: IVec2) -> Vec2 {
    relief::seen(middle_of(tile)).plan
}

/// Чем земля покрыта на самом деле: каменные террасы лежат поверх плана.
fn cover_at(plan: Vec2) -> Cover {
    match relief::surface(plan) {
        Surface::Slope => PLAN.cover(plan),
        _ => Cover::Brick,
    }
}

fn is_paved(cover: Cover) -> bool {
    !matches!(cover, Cover::Wild | Cover::Lawn | Cover::Lot)
}

/// Солнце на западе: склон к нему светлее, склон на восток и от зрителя темнее. Тонов
/// немного, между ними переход в шахматном порядке. Ноль — ровная земля.
fn slope_light(climb: Vec2, dot: IVec2) -> i32 {
    const ORDER: [f32; 4] = [0.125, 0.625, 0.875, 0.375];
    let facing = climb.x + climb.y * 0.8;
    let turn = (dot.x.rem_euclid(2) + dot.y.rem_euclid(2) * 2) as usize;
    ((facing * 13.0 + ORDER[turn]).floor() as i32).clamp(-4, 3)
}

fn mix(color: [u8; 4], other: [u8; 4], part: f32) -> [u8; 4] {
    let mut mixed = color;
    for (channel, other) in mixed.iter_mut().zip(other).take(3) {
        *channel = (f32::from(*channel) * (1.0 - part) + f32::from(other) * part) as u8;
    }
    mixed
}

fn stone(symbol: char) -> [u8; 4] {
    palette::rgba(symbol).expect("цвет камня есть в палитре")
}

fn is_shaded(plan: Vec2, seen: relief::Seen) -> bool {
    let under_wall = relief::solids_near(plan).iter().any(|solid| {
        let away = plan.x - solid.high.x;
        let drop = solid.level - seen.height;
        solid.kind != Kind::Stair
            && drop > 4.0
            && (0.0..drop.min(36.0)).contains(&away)
            && (solid.low.y..solid.high.y).contains(&plan.y)
    });
    under_wall
        || bridge::shades(plan, seen.height)
        || SITES_NEAR.at(plan).iter().any(|site| {
            // Тень не перепрыгивает на другую террасу.
            if (site.level as f32 - seen.height).abs() > 60.0 {
                return false;
            }
            if site.turn != 0 || site.is_passable() {
                let long = site.building.shadow() as i32;
                let mut steps = (0..=long).step_by(2).map(|step| step as f32);
                return steps.any(|step| site.stops(plan - Vec2::new(step, step * 0.3), 0.0));
            }
            let from = plan - site.at.as_vec2();
            let size = site.size.as_vec2();
            // Солнце на западе: тень уходит вдоль фасада на восток. От круглых стен она начинается
            // у середины, а не у края квадрата, в который они вписаны.
            let (start, size) = match site.building {
                WaterTower => (size.x * 0.6, size * 0.8),
                _ => (size.x, size),
            };
            let away = from.x - start;
            let low = (away * 0.3).max(0.0);
            let under = site.building == GateArch && site.is_near(plan, 0.0);
            under
                || (0.0..site.building.shadow()).contains(&away)
                    && (low..size.y + low).contains(&from.y)
        })
}

/// Цвет покрытия без света.
fn paving(cover: Cover, plan: Vec2) -> [u8; 4] {
    let dot = plan.floor().as_ivec2();
    let is_edge = || {
        let ways = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter();
        ways.map(|way| cover_at(plan + way * 2.0))
            .any(|near| !is_paved(near))
    };
    let look = hash(0, 76, dot.div_euclid(IVec2::splat(2))) % 24;
    if cover == Cover::Plaza {
        return plaza_tile(dot);
    }
    stone(match cover {
        Cover::Road => match look {
            _ if is_edge() => 'm',
            0..=2 => 'd',
            3 => 'm',
            _ => 'x',
        },
        // Плиты вперевязку.
        Cover::Brick => {
            let row = dot.y.div_euclid(12);
            let along = dot.x + row.rem_euclid(2) * 12;
            match hash(0, 83, IVec2::new(along.div_euclid(24), row)) % 5 {
                _ if is_edge() => 'l',
                _ if dot.y.rem_euclid(12) == 0 || along.rem_euclid(24) == 0 => 'm',
                0 => 'l',
                1 => 'i',
                _ => 'a',
            }
        }
        // Ровный серый камешник без плиток, по краю светлый бордюр.
        _ => match look {
            _ if is_edge() && (dot.x + dot.y).rem_euclid(16) == 0 => 'x',
            _ if is_edge() => 'l',
            0..=2 => 'i',
            3..=4 => 'x',
            _ => 'm',
        },
    })
}

/// Мелкая песочная плитка площади. Поясами потемнее она делится на большие квадраты.
fn plaza_tile(dot: IVec2) -> [u8; 4] {
    const TILE: i32 = 12;
    const SQUARE: i32 = 8;
    let tile = dot.div_euclid(IVec2::splat(TILE));
    let is_seam = dot.rem_euclid(IVec2::splat(TILE)).min_element() == 0;
    let is_belt = tile.rem_euclid(IVec2::splat(SQUARE)).min_element() == 0;
    let color = match hash(0, 191, tile) % 6 {
        _ if is_seam => 'D',
        _ if is_belt => 'E',
        0 => 'E',
        1 => 'I',
        _ => 'F',
    };
    mix(stone(color), stone('a'), 0.25)
}

/// Плиты террас — из того же светлого камня, что грот и лестницы.
fn terrace_slab(plan: Vec2) -> [u8; 4] {
    let dot = plan.floor().as_ivec2();
    let is_seam = dot.rem_euclid(IVec2::splat(20)).min_element() == 0;
    stone(if is_seam { ')' } else { '(' })
}

/// Цвет мощения, склона и тени от построек в точке мира.
fn ground_color(pixel: IVec2) -> [u8; 4] {
    let seen = relief::seen(pixel.as_vec2() + 0.5);
    let built = stairs::ground(pixel);
    if let Some(wall) = seen.wall
        && built.is_none()
    {
        return wall_color(seen.plan, wall);
    }
    let plan = seen.plan;
    let surface = relief::surface(plan);
    let is_shaded = is_shaded(plan, seen);
    let night = stone('z');
    let shade = |color| match is_shaded {
        true => mix(color, night, 0.42),
        false => color,
    };
    if let Some(color) = built {
        return shade(color);
    }
    match surface {
        Surface::Tread => {
            let look = hash(0, 81, plan.floor().as_ivec2().div_euclid(IVec2::splat(3))) % 9;
            return shade(stone(if look == 0 { ')' } else { '(' }));
        }
        Surface::Nose => return shade(stone('ё')),
        Surface::Built => return shade(stone(')')),
        Surface::Terrace => return shade(terrace_slab(plan)),
        Surface::Plinth => return shade(stone('m')),
        Surface::Slope => {}
    }
    let climb = relief::climb(plan);
    let light = slope_light(climb, pixel);
    let sun = stone('4');
    let cover = PLAN.cover(plan);
    let street = match cover {
        Cover::Sidewalk | Cover::Footpath => {
            street::color(plan).or_else(|| street::walk_color(plan))
        }
        _ => street::color(plan),
    };
    // Край грунтовой дороги неровный: там видна трава.
    let is_grass = street.is_some_and(|color| color[3] == 0);
    if is_paved(cover) && !is_grass {
        let color = street.unwrap_or_else(|| paving(cover, plan));
        let color = match light {
            ..0 => mix(color, night, 0.09 * -light as f32),
            _ => mix(color, stone('w'), 0.09 * light as f32),
        };
        return shade(color);
    }
    // Видеокарта смешивает иначе, чем графический редактор, поэтому не 0,42.
    let over = |color: [u8; 4], part: f32| [color[0], color[1], color[2], (part * 255.0) as u8];
    if is_shaded {
        return over(night, super::SHADOW_OPACITY);
    }
    // Борозды идут по одной высоте: по их изгибу и частоте видно, куда и как круто падает земля.
    const LEDGE: f32 = 14.0;
    let steep = climb.length();
    if steep > 0.1 && cover != Cover::Lot {
        let from = seen.height.rem_euclid(LEDGE) / steep;
        let tuft = hash(0, 82, plan.as_ivec2().div_euclid(IVec2::splat(14))) % 8;
        if tuft < 6 && from < 6.0 {
            // Под бровкой тень, на самой бровке свет.
            return match from < 3.0 {
                true => over(stone('1'), 0.8),
                false => over(sun, 0.36),
            };
        }
    }
    match light {
        ..0 => over(night, 0.16 * -light as f32),
        0 => [0; 4],
        _ => over(sun, 0.15 * light as f32),
    }
}

/// Стена террасы: белая кромка и дикий камень. У дома на склоне цоколь весь каменный.
/// Грань на восток темнее.
fn wall_color(plan: Vec2, wall: relief::Wall) -> [u8; 4] {
    let along = if wall.is_south { plan.x } else { plan.y }.floor() as i32;
    let (up, down) = (wall.up as i32, wall.down as i32);
    let block = if (along + down / 6 * 8).rem_euclid(16) == 0 || down % 6 == 5 {
        'd'
    } else {
        'm'
    };
    let color = match (wall.kind, up) {
        (Kind::Plinth, 0..=1) => 'l',
        (Kind::Plinth, _) => block,
        (_, 0..=3) => 'ё',
        _ if wall.is_south => buildings::fieldstone(along, down),
        _ => return stone(buildings::shaded_fieldstone(along, down)),
    };
    stone(if wall.is_south { color } else { shaded(color) })
}

/// Мощение и тени чанка одной картинкой. Считается в фоне, поэтому на одном ядре:
/// остальные в это время рисуют кадр.
pub(super) fn ground(coord: IVec2) -> PixelSheet {
    let side = CHUNK_SIZE * TILE_SIZE as i32;
    let corner = coord * side;
    let mut rgba = vec![0; (side * side * 4) as usize];
    for (index, dot) in rgba.chunks_exact_mut(4).enumerate() {
        let index = index as i32;
        let pixel = corner + IVec2::new(index % side, side - 1 - index / side);
        dot.copy_from_slice(&ground_color(pixel));
    }
    PixelSheet {
        width: side as usize,
        height: side as usize,
        rgba,
    }
}

/// Занято ли место постройкой. Запас в полклетки держит ноги героя у самой стены, но не в ней.
fn occupied(plan: Vec2) -> bool {
    let mut sites = SITES_NEAR.at(plan).iter();
    sites.any(|site| site.stops(plan, TILE_SIZE * 0.5))
        || stairs::is_taken(plan, 5)
        || bridge::is_taken(plan, 5.0)
}

/// Дорога, лестница, обрыв или постройка: здесь ничего не растёт.
fn is_busy(plan: Vec2) -> bool {
    let half = TILE_SIZE * 0.75;
    let near = [
        (0.0, 0.0),
        (half, half),
        (-half, -half),
        (half, -half),
        (-half, half),
    ];
    let in_gateway = || {
        let mut sites = SITES_NEAR.at(plan).iter();
        sites.any(|site| {
            // Открытым створкам тоже нужно место.
            let gap = match site.gateway() {
                Some(_) => TILE_SIZE * 2.5,
                None => TILE_SIZE,
            };
            site.is_passable() && site.is_near(plan, gap)
        })
    };
    occupied(plan)
        || in_gateway()
        || near
            .into_iter()
            .any(|(x, y)| is_paved(cover_at(plan + Vec2::new(x, y))))
}

fn cell(tile: IVec2) -> Cell {
    let middle = middle_of(tile);
    let plan = relief::seen(middle).plan;
    let solid = |object| Cell {
        ground: Ground::Grass,
        object: Some(object),
    };
    if let Some((object, _)) = PLANTED.get(&tile) {
        // Сквозь куст проходят, но не в стену, к которой он прижался, и не за край карты.
        let is_end = occupied(plan) || relief::is_edge(middle) || from_middle(plan) > 1.0;
        if *object == Object::Bush && is_end {
            return solid(Object::Wall);
        }
        return solid(*object);
    }
    if let Some(dots) = steps::dots(tile) {
        let blocked: u32 = dots.iter().map(|row| row.count_ones()).sum();
        return match blocked * 2 > (TILE_SIZE * TILE_SIZE) as u32 {
            true => solid(Object::Wall),
            false => Cell::empty(ground_of(plan)),
        };
    }
    // За обведённой областью сплошной лес: дальше карты нет.
    if occupied(plan) || relief::is_edge(middle) || from_middle(plan) > 1.0 {
        return solid(Object::Wall);
    }
    Cell::empty(ground_of(plan))
}

fn ground_of(plan: Vec2) -> Ground {
    // Под мощением — гравий, но только там, где он не выглянет из-под ровного края.
    let half = TILE_SIZE;
    let covers = [
        (0.0, 0.0),
        (half, 0.0),
        (-half, 0.0),
        (0.0, half),
        (0.0, -half),
    ]
    .map(|(x, y)| cover_at(plan + Vec2::new(x, y)));
    match covers[0] {
        _ if covers.into_iter().all(is_paved) => Ground::Gravel,
        Cover::Lot => Ground::Path,
        // На лужайке и в парке траву стригут, в лесу она высокая.
        Cover::Wild if plan.y > 900.0 && PLAN.grove(plan) >= 5 => Ground::TallGrass,
        _ => Ground::Grass,
    }
}

/// Посадки по тайлам: что загораживает путь и какое растение видно.
static PLANTED: LazyLock<HashMap<IVec2, (Object, Plant)>> = LazyLock::new(planted);

fn planted() -> HashMap<IVec2, (Object, Plant)> {
    let mut planted = HashMap::new();
    let mut put = |plan: Vec2, object: Object, plant: Plant| {
        let place = relief::on_screen(plan);
        // За стеной террасы дерево не видно: на этом месте экрана уже другая земля.
        let is_seen = relief::seen(place).plan.distance(plan) < 4.0;
        if is_seen {
            planted.entry(tile_at(place)).or_insert((object, plant));
        }
    };
    for row in &PLAN.rows {
        let count = (row.from.distance(row.to) / row.step).round() as i32;
        for index in 0..=count {
            let plan = row.from.lerp(row.to, index as f32 / count as f32);
            if is_busy(plan) || from_middle(plan) > 1.0 {
                continue;
            }
            let second = index % 2 == 1;
            match (row.is_tree, second) {
                (true, false) => put(plan, Object::Tree, Plant::Linden),
                (true, true) => put(plan, Object::Tree, Plant::LindenSecond),
                (false, false) => put(plan, Object::Bush, Plant::Bush),
                (false, true) => put(plan, Object::Bush, Plant::BushSecond),
            }
        }
    }
    for (cell, middle, thick) in PLAN.groves() {
        // До леса вокруг ещё далеко: этих клеток на карте большинство.
        if from_middle(middle) > 1.4 {
            continue;
        }
        let part = |salt| (hash(0, salt, cell) % 1000) as f32 / 1000.0;
        let plan = middle + (Vec2::new(part(84), part(85)) - 0.5) * 36.0;
        let from = from_middle(plan);
        let thick = if from > 1.0 { 9 } else { thick };
        // Лес за краем растёт и поперёк дорог, иначе казалось бы, что по ним можно уйти.
        let is_yard = plan.cmpge(CENTER_YARD.0).all() && plan.cmplt(CENTER_YARD.1).all();
        let is_taken = from <= 1.0 && is_busy(plan) || occupied(plan) || is_yard;
        let is_lawn = matches!(PLAN.cover(plan), Cover::Lawn | Cover::Lot);
        if from > 1.3 || is_taken || is_lawn || part(86) * 9.0 >= f32::from(thick) {
            continue;
        }
        // Редкая зелень — это кусты и молодые деревья, густая — лес.
        if thick < 4 && part(87) < 0.5 {
            let bushes = [Plant::Bush, Plant::BushSecond, Plant::GuelderRose];
            put(plan, Object::Bush, bushes[hash(0, 88, cell) as usize % 3]);
            continue;
        }
        let forest = [
            Plant::BigTree,
            Plant::Linden,
            Plant::BigTreeSecond,
            Plant::Birch,
            Plant::BigTreeThird,
            Plant::LindenSecond,
            Plant::BirchSecond,
            Plant::Spruce,
        ];
        if hides_stairs(plan)
            || hides_mill(plan)
            || hides_tower(plan)
            || town::is_hidden_by(plan)
            || town::hides_street(plan)
            || PLAN.is_by_walk(plan, 18.0)
            || bridge::is_hidden_by(plan)
            || park::hides_things(plan)
        {
            continue;
        }
        put(
            plan,
            Object::Tree,
            forest[hash(0, 89, cell) as usize % forest.len()],
        );
    }
    planted
}

/// Закрыла бы крона завод: перед его фасадом и торцом деревьев нет.
fn hides_mill(plan: Vec2) -> bool {
    const CLEAR: f32 = 84.0;
    let (low, high) = (MILL.as_vec2(), (MILL + SugarMill.size()).as_vec2());
    let from = low - Vec2::new(CLEAR / 4.0, CLEAR);
    plan.cmpgt(from).all() && plan.cmplt(high + Vec2::new(CLEAR, 0.0)).all()
}

/// Закрыла бы крона водонапорную башню: деревьев нет перед дверью и вплотную к стенам.
fn hides_tower(plan: Vec2) -> bool {
    let from = to_screen(plan) - to_screen(TOWER.as_vec2());
    let half = WaterTower.size().x as f32;
    from.x.abs() < half + 16.0 && (-half - 112.0..half / 2.0).contains(&from.y)
}

/// Закрыла бы крона лестницу или террасу: на экране они выше дерева, то есть западнее и севернее.
fn hides_stairs(plan: Vec2) -> bool {
    (0..=7).any(|step| {
        let behind = plan + Vec2::new(-1.0, 1.0) * step as f32 * 18.0;
        let sides = [Vec2::ZERO, Vec2::splat(20.0), Vec2::splat(-20.0)];
        sides.into_iter().any(|side| {
            let place = behind + side;
            matches!(
                relief::surface(place),
                Surface::Terrace | Surface::Tread | Surface::Nose | Surface::Built
            )
        })
    })
}

/// Что посажено на этом тайле.
pub(super) fn plant(tile: IVec2) -> Option<Plant> {
    PLANTED.get(&tile).map(|(_, plant)| *plant)
}

/// Кустики цветов чанка: место нижнего края картинки в мире и вид. На партерах они стоят
/// решёткой, на круглой клумбе — кольцами, на траве изредка растут ромашки, а под деревьями грибы.
pub(super) fn flowers(coord: IVec2) -> Vec<(Vec2, Shrub)> {
    /// Клеток решётки в стороне, их размер и шаг кустиков вдоль линий.
    const SQUARES: i32 = 3;
    const SQUARE: i32 = 72;
    const GAP: i32 = 18;
    let origin = coord * CHUNK_SIZE;
    let is_here = |place: &Vec2| tile_at(*place).div_euclid(IVec2::splat(CHUNK_SIZE)) == coord;
    let steps = SQUARES * SQUARE / GAP + 1;
    let every = SQUARE / GAP;
    let in_beds = BEDS.into_iter().flat_map(move |bed| {
        (0..steps * steps).filter_map(move |index| {
            let step = IVec2::new(index % steps, index / steps);
            let on_line = [step.x, step.y].map(|step| step % every == 0);
            let shrub = match on_line {
                [true, true] => Shrub::PinkFlowers,
                [true, _] | [_, true] => Shrub::WhiteFlowers,
                _ if step % every == IVec2::splat(every / 2) => Shrub::GoldFlowers,
                _ => return None,
            };
            let from = (step * GAP).as_vec2() - (SQUARES * SQUARE / 2) as f32;
            let [one, other] = BED_WAYS;
            Some((bed + one * from.x + other * from.y, shrub))
        })
    });
    let rings = [
        (20.0, 6, Shrub::GoldFlowers),
        (44.0, 14, Shrub::PinkFlowers),
        (66.0, 22, Shrub::GoldFlowers),
        (88.0, 30, Shrub::WhiteFlowers),
    ];
    let in_park = rings.into_iter().flat_map(|(radius, count, shrub)| {
        (0..count).map(move |index| {
            let turn = index as f32 / count as f32 * std::f32::consts::TAU;
            (park::RING + Vec2::from_angle(turn) * radius, shrub)
        })
    });
    let planted = in_beds.chain(in_park);
    // Основание картинки — овал, а не точка, поэтому она чуть ниже своего места.
    let planted =
        planted.map(|(plan, shrub)| (relief::on_screen(plan).round() - Vec2::Y * 6.0, shrub));
    let on_grass = (0..CHUNK_SIZE * CHUNK_SIZE)
        .map(|index| origin + IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE))
        .filter(|tile| chance(0, 79, *tile) < 0.03)
        .filter(|tile| cell(*tile) == Cell::empty(Ground::Grass))
        .filter(|tile| {
            let corner = (tile.as_vec2() + Vec2::X * 0.5) * TILE_SIZE;
            let plan = relief::seen(corner + Vec2::Y * 6.0).plan;
            !is_busy(plan) && PLAN.cover(plan) == Cover::Wild
        })
        .map(|tile| {
            let corner = (tile.as_vec2() + Vec2::X * 0.5) * TILE_SIZE;
            (corner, Shrub::Daisies)
        });
    // Где траву не стригут, под большими деревьями растут грибы.
    let under_trees = (0..CHUNK_SIZE * CHUNK_SIZE)
        .map(|index| origin + IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE))
        .filter(|tile| chance(0, 79, *tile) >= 0.03 && chance(0, 132, *tile) < 0.09)
        .filter(|tile| cell(*tile) == Cell::empty(Ground::Grass))
        .filter(|tile| {
            let is_tree = |x, y| {
                let near = PLANTED.get(&(*tile + IVec2::new(x, y)));
                near.is_some_and(|(object, _)| *object == Object::Tree)
            };
            // Крона закрывает то, что севернее ствола, поэтому грибы растут перед деревом или сбоку.
            (0..=1).any(|y| (-1..=1).any(|x| is_tree(x, y)))
        })
        .filter_map(|tile| {
            let corner = (tile.as_vec2() + Vec2::X * 0.5) * TILE_SIZE;
            let plan = relief::seen(corner + Vec2::Y * 6.0).plan;
            let is_wild = !is_busy(plan) && PLAN.cover(plan) == Cover::Wild;
            let shrub = if chance(0, 133, tile) < 0.4 {
                Shrub::Toadstools
            } else {
                Shrub::BrownMushrooms
            };
            is_wild.then_some((corner, shrub))
        });
    planted
        .filter(|(place, _)| is_here(place))
        .chain(on_grass)
        .chain(under_trees)
        .collect()
}

pub(super) fn chunk(coord: IVec2) -> Chunk {
    let mut chunk = Chunk::from_fn(|local| cell(coord * CHUNK_SIZE + local));
    chunk.dots = steps::in_chunk(coord);
    chunk.decks = bridge::in_chunk(coord);
    chunk.gates = gates::in_chunk(coord);
    chunk
}

/// Вырезает из картинки, которая занимает в мире `whole`, часть внутри `part`.
fn cut(sheet: &PixelSheet, whole: Rect, part: Rect) -> PixelSheet {
    let size = part.size().as_usizevec2();
    let left = (part.min.x - whole.min.x) as usize;
    let top = (whole.max.y - part.max.y) as usize;
    let rgba = (top..top + size.y)
        .flat_map(|row| {
            let start = (row * sheet.width + left) * 4;
            &sheet.rgba[start..start + size.x * 4]
        })
        .copied()
        .collect();
    PixelSheet {
        width: size.x,
        height: size.y,
        rgba,
    }
}

/// Кусок постройки. Внутри — её номер: прозрачными все куски становятся вместе.
#[derive(Component)]
pub struct Part(usize);

/// Картинка калитки: которой и открытой ли.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GateLook {
    number: usize,
    is_open: bool,
}

/// Калитка ли на картинке с этим номером.
fn gate_look(picture: usize) -> Option<GateLook> {
    let is_open = picture >= SITES.len();
    let number = match is_open {
        true => Some(picture - SITES.len()).filter(|number| *number < gates::closed().count()),
        false => gates::number(picture),
    };
    number.map(|number| GateLook { number, is_open })
}

/// Видна ли картинка сейчас: у калитки их две, открытая и закрытая.
#[cfg(test)]
pub(super) fn is_shown(picture: usize, map: &super::WorldMap) -> bool {
    gate_look(picture).is_none_or(|look| look.is_open == map.is_gate_open(look.number))
}

/// Показывает калитки такими, какие они сейчас.
pub(super) fn show_gates(
    map: Res<super::WorldMap>,
    mut looks: Query<(&GateLook, &mut Visibility)>,
) {
    for (look, mut visibility) in &mut looks {
        visibility.set_if_neq(match look.is_open == map.is_gate_open(look.number) {
            true => Visibility::Inherited,
            false => Visibility::Hidden,
        });
    }
}

/// Место чанка в мире.
pub(super) fn area_of(coord: IVec2) -> Rect {
    let side = CHUNK_SIZE as f32 * TILE_SIZE;
    let corner = coord.as_vec2() * side;
    Rect::from_corners(corner, corner + side)
}

pub(super) fn spawn_paving(
    commands: &mut Commands,
    root: Entity,
    coord: IVec2,
    paving: &Handle<Image>,
) {
    commands.spawn((
        ChildOf(root),
        Sprite::from_image(paving.clone()),
        Transform::from_translation(area_of(coord).center().extend(PAVING_Z)),
    ));
}

pub(super) fn spawn_lamps(commands: &mut Commands, root: Entity, coord: IVec2) {
    for place in lamps(coord) {
        let place = Transform::from_translation(place.extend(0.0));
        commands.spawn((ChildOf(root), Glow::LAMP, place));
    }
}

/// Здание больше чанка, поэтому чанк показывает только то, что лежит над ним самим.
/// Иначе дворец появлялся бы на глазах, когда загрузится чанк с его серединой.
/// Возвращает номера построек и вырезанные куски.
pub(super) fn pieces(area: Rect) -> Vec<(usize, PixelSheet)> {
    let pictures = PICTURES.iter().enumerate();
    pictures
        .filter_map(|(index, picture)| {
            let whole = picture.rect();
            let shown = whole.intersect(area);
            (!shown.is_empty()).then(|| (index, cut(&picture.sheet, whole, shown)))
        })
        .collect()
}

pub(super) fn spawn_buildings(
    commands: &mut Commands,
    root: Entity,
    coord: IVec2,
    pieces: &[(usize, Handle<Image>)],
) {
    let area = area_of(coord);
    for (index, image) in pieces {
        let picture = &PICTURES[*index];
        let shown = picture.rect().intersect(area);
        let look = gate_look(*index);
        for (strip, floor) in picture.strips() {
            let part = strip.intersect(area);
            if part.is_empty() {
                continue;
            }
            let left = part.min.x - shown.min.x;
            let mut piece = commands.spawn((
                ChildOf(root),
                Part(*index),
                Sprite {
                    rect: Some(Rect::new(left, 0.0, left + part.width(), part.height())),
                    ..Sprite::from_image(image.clone())
                },
                Transform::from_translation(part.center().extend(depth(floor))),
            ));
            if let Some(look) = look {
                // Открытой калитка бывает реже, её покажет `show_gates`.
                let visibility = match look.is_open {
                    true => Visibility::Hidden,
                    false => Visibility::Inherited,
                };
                piece.insert((look, visibility));
            }
        }
    }
}

/// Фонари чанка: места, откуда идёт свет.
pub(super) fn lamps(coord: IVec2) -> impl Iterator<Item = Vec2> {
    let area = area_of(coord);
    let places = SITES.iter().filter_map(|site| {
        let up = Vec2::Y * (site.level as f32 + site.building.light()?);
        Some(to_screen(site.at.as_vec2() + site.size.as_vec2() / 2.0) + up)
    });
    places.filter(move |place| place.cmpge(area.min).all() && place.cmplt(area.max).all())
}

/// Здание, за которым или под которым стоит герой, становится прозрачным целиком.
pub(super) fn fade_buildings(
    time: Res<Time>,
    player: Single<&Player>,
    mut parts: Query<(&Part, &mut Sprite)>,
) {
    let pictures = PICTURES.iter();
    let hides: Vec<_> = pictures
        .map(|picture| picture.hides_player(&player))
        .collect();
    for (Part(index), mut sprite) in &mut parts {
        let target = if hides[*index] { FADED } else { 1.0 };
        fade(&mut sprite, target, time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::hero::HERO_HEIGHT,
        world::{WorldMap, reachable},
    };
    use std::collections::HashSet;

    /// Вся область и лес вокруг неё.
    fn all_chunks() -> impl Iterator<Item = IVec2> {
        let side = CHUNK_SIZE as f32 * TILE_SIZE;
        (-88..=24)
            .flat_map(|x| (-20..=32).map(move |y| IVec2::new(x, y)))
            .filter(move |coord| {
                let middle = (coord.as_vec2() + 0.5) * side;
                from_middle(relief::seen(middle).plan) < 1.45
            })
    }

    pub(super) static ESTATE: LazyLock<(WorldMap, HashSet<IVec2>)> = LazyLock::new(|| {
        let mut map = WorldMap::new(START);
        for coord in all_chunks() {
            map.insert(coord, chunk(coord));
        }
        let reached = reachable(&map).into_iter().collect();
        (map, reached)
    });

    fn find(building: Building) -> &'static Picture {
        let mut pictures = PICTURES.iter();
        let found = pictures.find(|picture| picture.site.building == building);
        found.expect("постройка есть на карте")
    }

    #[test]
    fn every_landmark_can_be_reached_on_foot() {
        let (map, reached) = &*ESTATE;
        for (name, x, y) in [
            ("двор перед дворцом", 131.0, 220.0),
            ("двор служб", -410.0, 480.0),
            ("верхняя терраса", 200.0, 950.0),
            ("нижняя терраса", 200.0, 1140.0),
            ("западная лестница по кругу", 45.0, 1280.0),
            ("восточная лестница по кругу", 227.0, 1280.0),
            ("площадка грота", 176.0, 1220.0),
            ("парадная лестница", 136.0, 1500.0),
            ("дорога на склоне", 511.0, 1214.0),
            ("дорога к заводу", 57.0, 2700.0),
            ("дом на поляне", -140.0, 1750.0),
            ("лужайка с партерами", 136.0, -400.0),
            ("клумба парка", 188.0, -1290.0),
            ("улица за парком", 0.0, -2400.0),
            ("водонапорная башня", -1400.0, -1180.0),
            ("площадь", -1000.0, 700.0),
            ("Школьная улица", 1200.0, -300.0),
            ("улица Мосина", -2600.0, -2300.0),
            ("улица 50 лет ВЛКСМ", -8000.0, -4800.0),
            ("перекрёсток с улицей Ленина", -12720.0, -5960.0),
            ("улица Ленина, 9", -12620.0, -6690.0),
        ] {
            let tile = tile_at(relief::on_screen(Vec2::new(x, y)));
            let is_near = (-1..=1)
                .flat_map(|x| (-1..=1).map(move |y| IVec2::new(x, y)))
                .any(|step| reached.contains(&(tile + step)));
            assert!(is_near, "{name}: {:?}", map.cell(tile));
        }
        for (_, chunk) in map.chunks() {
            assert!(chunk.sources().next().is_none() && chunk.hidden.is_empty());
        }
    }

    /// Ведёт героя стрелками: куда на плане и сколько секунд. Возвращает, где он оказался.
    fn walk_by_arrows(from: Vec2, ways: &[(Vec2, f32)]) -> Vec2 {
        use crate::player::along_paths;
        let (map, _) = &*ESTATE;
        let mut player = Player::new(relief::on_screen(from) + Vec2::Y * 6.0);
        for (way, seconds) in ways {
            for _ in 0..(60.0 * seconds) as i32 {
                let wanted = along_ground(player.ground(), along_paths(way.normalize()));
                player.walk(map, wanted, 1.0 / 60.0);
            }
        }
        relief::seen(player.ground()).plan
    }

    #[test]
    fn both_round_stairs_lead_from_the_terrace_to_the_long_one_and_back() {
        let mut stuck = Vec::new();
        let mut check = |name, from: Vec2, ways: &[(Vec2, f32)], is_there: fn(Vec2) -> bool| {
            let end = walk_by_arrows(from, ways);
            if !is_there(end) {
                stuck.push(format!("{name}, {from}: {end}"));
            }
        };
        for x in [2.0, 11.0, 20.0] {
            let ways = [(Vec2::Y, 6.0), (Vec2::ONE, 1.0), (Vec2::Y, 6.0)];
            check("запад вниз", Vec2::new(x, 1150.0), &ways, |end| {
                end.y > 1640.0
            });
        }
        for x in [255.0, 262.0, 270.0] {
            let ways = [(Vec2::Y, 4.0), (Vec2::NEG_X, 1.4), (Vec2::Y, 8.0)];
            check("восток вниз", Vec2::new(x, 1150.0), &ways, |end| {
                end.y > 1640.0
            });
        }
        for x in [120.0, 136.0, 152.0] {
            let from = Vec2::new(x, 1600.0);
            let ways = [(Vec2::NEG_Y, 5.0), (Vec2::NEG_X, 7.0)];
            check("запад вверх", from, &ways, |end| {
                end.y < 1185.0 && end.x < 30.0
            });
            let ways = [(Vec2::NEG_Y, 4.0), (Vec2::X, 3.0), (Vec2::NEG_Y, 4.0)];
            check("восток вверх", from, &ways, |end| {
                end.y < 1185.0 && end.x > 200.0
            });
        }
        assert!(stuck.is_empty(), "{stuck:#?}");
    }

    #[test]
    fn hero_comes_to_the_door_of_the_tower_and_walks_along_its_corners() {
        let tower = TOWER.as_vec2();
        // С дороги к двери: герой упирается в неё, а не в угол невидимого квадрата.
        let from = tower + Vec2::new(100.0, -100.0);
        let end = walk_by_arrows(from, &[(Vec2::new(-1.0, 1.0), 4.0)]);
        let away = end.distance(tower);
        assert!((58.0..72.0).contains(&away), "{end}, {away}");
        // Перед дверью крон нет.
        let trees = PLANTED
            .iter()
            .filter(|(_, (object, _))| *object == Object::Tree);
        let mut near = trees.filter(|(tile, _)| hides_tower(plan_of(**tile)));
        assert!(near.next().is_none());
    }

    #[test]
    fn terrace_is_open_from_both_sides_of_the_palace() {
        for x in [-166.0, -156.0] {
            let end = walk_by_arrows(Vec2::new(x, 600.0), &[(Vec2::Y, 4.0), (Vec2::X, 4.0)]);
            assert!(UPPER.0.x < end.x && end.y < UPPER.1.y, "слева, {x}: {end}");
        }
        let end = walk_by_arrows(Vec2::new(320.0, 780.0), &[(Vec2::Y, 3.0)]);
        assert!(end.y > 900.0 && end.x < UPPER.1.x, "справа: {end}");
    }

    #[test]
    fn rails_hold_everywhere_except_the_ends_of_the_stairs() {
        // Кто сошёл бы с марша сквозь перила, оказался бы на склоне сбоку от лестницы.
        for (from, way) in [
            (Vec2::new(11.0, 1200.0), Vec2::NEG_X),
            (Vec2::new(262.0, 1200.0), Vec2::X),
            (Vec2::new(136.0, 1400.0), Vec2::NEG_X),
            (Vec2::new(136.0, 1400.0), Vec2::X),
            (Vec2::new(136.0, 1550.0), Vec2::new(-1.0, 1.0)),
            (Vec2::new(136.0, 1550.0), Vec2::new(1.0, -1.0)),
        ] {
            let end = walk_by_arrows(from, &[(way, 5.0)]);
            let is_inside =
                stairs::floor(end).is_some() || relief::surface(end) == Surface::Terrace;
            assert!(is_inside, "{from}, {way}: {end}");
        }
    }

    #[test]
    fn nobody_leaves_the_estate_or_walks_through_walls() {
        let (map, reached) = &*ESTATE;
        assert!(reached.len() > 10_000, "{}", reached.len());
        for tile in reached {
            let plan = plan_of(*tile);
            assert!(from_middle(plan) <= 1.0, "{tile}");
            assert!(map.cell(*tile).is_some());
            // Там, где преграды по точкам, середина клетки бывает и в столбе.
            if steps::dots(*tile).is_some() {
                continue;
            }
            let mut sites = SITES_NEAR.at(plan).iter();
            let wall = sites.find(|site| site.stops(plan, 0.0));
            assert!(wall.is_none(), "{wall:?}, {tile}");
        }
    }

    #[test]
    fn roads_are_not_blocked_by_houses() {
        // Дома на карте повёрнуты, а в игре стоят вдоль осей: дорогу они задеть не должны.
        for site in SITES.iter() {
            let is_house = matches!(
                site.building,
                Service(..)
                    | Wing
                    | Suite
                    | Workshop
                    | Utility
                    | Services
                    | WaterTower
                    | SugarMill
                    | January13
                    | FirstSchool
                    | Cafe
                    | RedHouse
                    | EducationCenter
                    | Town(..)
                    | Flats(..)
                    | TwinTowers
            );
            if !is_house {
                continue;
            }
            let mut covered = 0;
            for index in 0..400 {
                let part = Vec2::new((index % 20) as f32, (index / 20) as f32) / 19.0;
                let plan = site.footing().outside(site.size.as_vec2() * part);
                covered += i32::from(PLAN.cover(plan) == Cover::Road);
            }
            assert!(covered < 40, "{site:?}: {covered}");
        }
    }

    #[test]
    fn arrows_carry_the_hero_down_the_stairs_and_past_the_palace() {
        use crate::player::along_paths;
        let (map, _) = &*ESTATE;
        for (from, way, far) in [
            // Проход между дворцом и службами.
            (Vec2::new(-166.0, 600.0), Vec2::Y, 180.0),
            (Vec2::new(200.0, 960.0), Vec2::Y, 120.0),
            (Vec2::new(136.0, 1336.0), Vec2::Y, 270.0),
        ] {
            let mut player = Player::new(relief::on_screen(from));
            for _ in 0..60 * 7 {
                let wanted = along_ground(player.ground(), along_paths(way));
                player.walk(map, wanted, 1.0 / 60.0);
            }
            let after = relief::seen(player.ground()).plan - from;
            assert!(after.dot(way) > far, "{from}: прошёл {after}");
        }
    }

    #[test]
    fn one_arrow_leads_through_the_gate() {
        use crate::player::along_paths;
        let (map, _) = &*ESTATE;
        let mut player = Player::new(map.start_position());
        for _ in 0..60 * 5 {
            let wanted = along_ground(player.ground(), along_paths(Vec2::Y));
            player.walk(map, wanted, 1.0 / 60.0);
        }
        let place = relief::seen(player.ground()).plan;
        let from_axis = (place.x - AXIS as f32).abs();
        assert!(place.y > 260.0 && from_axis < 60.0, "{place}");
    }

    #[test]
    fn trees_stand_where_the_photo_shows_them() {
        let count = |low: Vec2, high: Vec2| {
            let trees = PLANTED
                .iter()
                .filter(|(_, (object, _))| *object == Object::Tree);
            trees
                .map(|(tile, _)| plan_of(*tile))
                .filter(|plan| plan.cmpgt(low).all() && plan.cmplt(high).all())
                .count()
        };
        // Парк, лес на склоне и пустая лужайка между ними.
        assert!(count(Vec2::new(-590.0, -2200.0), Vec2::new(640.0, -980.0)) > 60);
        assert!(count(Vec2::new(600.0, 1200.0), Vec2::new(1200.0, 1700.0)) > 25);
        assert_eq!(
            count(Vec2::new(-360.0, -700.0), Vec2::new(560.0, -180.0)),
            0
        );
    }

    #[test]
    fn flowers_never_grow_on_paths_or_in_walls() {
        let mut beds = 0;
        for coord in all_chunks() {
            for (place, shrub) in flowers(coord) {
                let plan = relief::seen(place + Vec2::Y * 6.0).plan;
                assert!(!is_paved(cover_at(plan)), "{shrub:?}, {plan}");
                let mut sites = SITES_NEAR.at(plan).iter();
                assert!(!sites.any(|site| site.is_near(plan, 2.0)), "{plan}");
                beds += i32::from(!shrub.is_low());
            }
        }
        // Каждый кустик показан ровно одним чанком.
        assert_eq!(beds, 2 * (4 * 13 * 2 - 16 + 9) + 72);
    }

    /// План сверху, север плана вверху: `cargo test save_ramon_plan -- --ignored`.
    /// Его удобно сравнивать со снимком.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_ramon_plan() {
        const DOT: i32 = 8;
        let (width, height) = (460, 860);
        let mut rgb = Vec::new();
        for index in 0..width * height {
            let place = IVec2::new(index % width - width / 2, height / 2 - index / width);
            let plan = (place * DOT).as_vec2();
            let color = match PLAN.cover(plan) {
                _ if SITES_NEAR
                    .at(plan)
                    .iter()
                    .any(|site| site.is_near(plan, 0.0)) =>
                {
                    [200, 90, 70]
                }
                Cover::Wild => [70, 100, 70],
                Cover::Lawn => [90, 140, 80],
                Cover::Lot => [170, 140, 110],
                Cover::Road => [150, 150, 155],
                Cover::Gravel | Cover::Brick | Cover::Sidewalk | Cover::Plaza => [200, 195, 185],
                Cover::Footpath => [185, 150, 110],
            };
            let light = 1.0 + relief::climb(plan).dot(Vec2::new(0.8, 0.8));
            let dark = if from_middle(plan) > 1.0 { 0.5 } else { 1.0 };
            rgb.extend(color.map(|part| (part as f32 * light * dark).clamp(0.0, 255.0) as u8));
        }
        for (tile, (object, _)) in PLANTED.iter() {
            let place = (plan_of(*tile) / DOT as f32).round().as_ivec2();
            let reach = if *object == Object::Tree { 4 } else { 2 };
            for index in 0..(2 * reach + 1) * (2 * reach + 1) {
                let step = IVec2::new(index % (2 * reach + 1), index / (2 * reach + 1)) - reach;
                let dot = place + step + IVec2::new(width / 2, 0);
                let row = height / 2 - dot.y;
                let is_here = (0..width).contains(&dot.x) && (0..height).contains(&row);
                if is_here && step.length_squared() <= reach * reach {
                    let at = ((row * width + dot.x) * 3) as usize;
                    rgb[at..at + 3].copy_from_slice(&[35, 65, 45]);
                }
            }
        }
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon");
        std::fs::create_dir_all(&folder).unwrap();
        let mut file = format!("P6 {width} {height} 255\n").into_bytes();
        file.extend(rgb);
        std::fs::write(folder.join("plan.ppm"), file).unwrap();
        // Заодно: сколько готовится земля чанка.
        let measure = |name, make: &dyn Fn(IVec2)| {
            let time = |coord| {
                let start = std::time::Instant::now();
                make(coord);
                start.elapsed()
            };
            let mut times: Vec<_> = all_chunks().step_by(23).map(time).collect();
            times.sort();
            println!(
                "{name}: {:?}, дольше всего {:?}",
                times[times.len() / 2],
                times.last()
            );
        };
        measure("картинка", &|coord| {
            drop(std::hint::black_box(ground(coord)))
        });
        measure("клетки", &|coord| {
            drop(std::hint::black_box(chunk(coord)))
        });
    }

    #[test]
    fn whoever_stands_before_a_wall_is_drawn_over_it() {
        // Куски перил встают в глубину сами, места на плане у них нет.
        for picture in PICTURES
            .iter()
            .filter(|picture| picture.depth == Depth::Site)
        {
            let Site {
                at, size, building, ..
            } = picture.site;
            let (at, size) = (at.as_vec2(), size.as_vec2());
            let footing = picture.site.footing();
            // Прямо на зрителя смотрят не все стороны: та, что видна с ребра, никого не закроет.
            let is_seen = |side: Vec2| {
                let out = footing.outside(side) - footing.outside(Vec2::ZERO);
                (out.x - out.y).abs() > 0.4
            };
            let screen = |plan: Vec2| {
                let plan = footing.outside(plan - at);
                let place = to_screen(plan) + Vec2::Y * picture.site.level as f32;
                (place.y, picture.site.floor(place.x))
            };
            for part in 1..10 {
                let along = size * part as f32 / 10.0;
                for (side, front) in [
                    (Vec2::Y, Vec2::new(along.x, -4.0)),
                    (Vec2::X, Vec2::new(size.x + 4.0, along.y)),
                ] {
                    if !is_seen(side) {
                        continue;
                    }
                    let (hero, wall) = screen(at + front);
                    assert!(hero < wall, "{building:?}, {front}");
                }
                for (side, back) in [
                    (Vec2::Y, Vec2::new(along.x, size.y + 4.0)),
                    (Vec2::X, Vec2::new(-4.0, along.y)),
                ] {
                    if !is_seen(side) {
                        continue;
                    }
                    let (hero, wall) = screen(at + back);
                    assert!(hero > wall, "{building:?}, {back}");
                }
            }
        }
    }

    #[test]
    fn building_fades_only_when_the_hero_is_behind_it() {
        let palace = find(Palace);
        let middle = palace.site.at.as_vec2() + palace.site.size.as_vec2() / 2.0;
        let hero = |plan: Vec2| {
            let feet = to_screen(plan);
            Rect::new(feet.x - 8.0, feet.y, feet.x + 8.0, feet.y + HERO_HEIGHT)
        };
        let step = Vec2::Y * (palace.site.size.y as f32 / 2.0 + 12.0);
        assert!(palace.hides(hero(middle + step)));
        assert!(!palace.hides(hero(middle - step)));
        assert!(!palace.hides(hero(middle - step * 4.0)));
    }

    #[test]
    fn service_yard_keeps_the_places_of_the_map() {
        for building in [Workshop, Utility] {
            let site = find(building).site;
            let mut houses = PLAN.houses.iter();
            assert!(houses.any(|house| house.at == site.at), "{site:?}");
        }
        // Крыло примыкает к длинному корпусу и стоит на той же высоте: крыши сходятся.
        let (long, wing) = (find(Utility).site, find(Services).site);
        assert_eq!(wing.at.y + wing.size.y, long.at.y);
        assert_eq!(wing.at.x + wing.size.x, long.at.x + long.size.x);
        assert_eq!(wing.level, long.level);
        // Между корпусом и дворцом проходит герой.
        assert!(find(Palace).site.at.x - (long.at.x + long.size.x) >= 48);
    }

    #[test]
    fn walls_run_up_to_the_posts_of_every_gate() {
        let is_wall =
            |site: &&Site| matches!(site.building, Fence | BrickWall) && site.size.x != site.size.y;
        let posts = SITES
            .iter()
            .filter(|site| matches!(site.building, GlobePost(_)));
        for post in posts {
            let mut walls = SITES.iter().filter(is_wall);
            let touches = walls.any(|wall| wall.footing().meets(&post.footing(), 1.0));
            assert!(touches, "{post:?}");
            // И рядом нет второго столба.
            let mut others = SITES.iter().filter(|site| {
                matches!(site.building, Fence | BrickWall) && site.size.x == site.size.y
            });
            assert!(!others.any(|other| other.footing().meets(&post.footing(), 8.0)));
        }
    }

    #[test]
    fn gate_and_palace_door_stand_on_one_axis() {
        let arch = find(GateArch).site;
        assert_eq!(arch.at.x + arch.size.x / 2, AXIS);
        assert_eq!(find(Palace).site.at.x + Palace.axis(), AXIS);
    }

    #[test]
    fn sprites_of_chunks_make_up_whole_buildings() {
        let mut world = World::new();
        let mut images = Assets::<Image>::default();
        for coord in all_chunks() {
            let root = world.spawn_empty().id();
            let pieces = pieces(area_of(coord)).into_iter();
            let pieces: Vec<_> = pieces
                .map(|(index, sheet)| (index, images.add(sheet.into_image())))
                .collect();
            spawn_buildings(&mut world.commands(), root, coord, &pieces);
        }
        world.flush();
        let mut shown = 0.0_f64;
        let mut sprites = world.query::<(&Part, &Sprite, &Transform)>();
        for (Part(index), sprite, transform) in sprites.iter(&world) {
            let size = sprite.rect.expect("кусок вырезан").size();
            let place = Rect::from_center_size(transform.translation.truncate(), size);
            assert_eq!(place.min, place.min.round());
            let whole = PICTURES[*index].rect();
            assert_eq!(place.intersect(whole), place);
            shown += f64::from(size.element_product());
        }
        let all = PICTURES
            .iter()
            .map(|picture| f64::from(picture.rect().size().element_product()));
        assert_eq!(shown, all.sum::<f64>());
    }

    /// Каждое здание отдельно, на белом фоне: `cargo test save_building_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_building_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/buildings");
        std::fs::create_dir_all(&folder).unwrap();
        for building in [
            Palace,
            ClockTower,
            GateTower,
            GateArch,
            Wing,
            Suite,
            Workshop,
            Utility,
            Services,
            Fountain,
            WaterTower,
            SugarMill,
            January13,
            FirstSchool,
            Cafe,
            RedHouse,
            EducationCenter,
        ] {
            let sheet = &find(building).sheet;
            let size = format!("{} {}", sheet.width, sheet.height);
            let mut file = format!("P6 {size} 255\n").into_bytes();
            for dot in sheet.rgba.chunks(4) {
                file.extend(if dot[3] > 0 { &dot[..3] } else { &[255; 3] });
            }
            std::fs::write(folder.join(format!("{building:?}.ppm")), file).unwrap();
        }
    }
}
