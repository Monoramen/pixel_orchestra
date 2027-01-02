//! Усадьба с высоты птичьего полёта — рисунок для карты: земля, кроны и настоящие крыши зданий.
//! Без ECS.
//!
//! Стороны у карты те же, что у экрана: куда на экране вверх, туда и на карте. Но экран сжимает
//! план по высоте вдвое, а карта — нет, поэтому углы и длины на ней верные.

use std::f32::consts::FRAC_1_SQRT_2;

use bevy::math::{IRect, IVec2, Vec2, Vec3};

use super::{
    BED_WAYS, BEDS, Building, Cover, MILL, PLAN, PLANTED, SITES, Site, bridge,
    buildings::Home,
    from_middle, is_shaded, middle_of, mix, park,
    relief::{self, Seen, Surface},
    stairs, stone,
};
use crate::{
    art::{pixels::PixelSheet, plants::Plant},
    world::{
        iso::{Above, Up},
        noise::hash,
    },
};

/// Рисунок усадьбы бывает четырёх размеров, каждый вдвое мельче прежнего.
pub const LEVELS: usize = 4;
/// Размер самого подробного рисунка в точках: усадьба в правом конце, улица Ленина в левом.
pub const SIZE: IVec2 = IVec2::new(6160, 3184);
/// Точек плана в точке самого подробного рисунка.
pub(super) const STEP: f32 = 3.0;

/// Склон освещён одинаково в квадрате с такой стороной, в точках рисунка.
const BLOCK: i32 = 4;

/// Под деревьями и у стен: насколько тень темнее земли.
const SHADE: f32 = 0.38;
/// Куда падает тень кроны и какая она, в точках плана.
const CROWN_SHADE: Vec2 = Vec2::new(9.0, 5.0);
/// Лес за краем усадьбы темнеет, и на таком расстоянии карта кончается.
const EDGE: f32 = 1.05;

/// Левый верхний угол рисунка в точках плана, повёрнутых под экран.
const CORNER: Vec2 = Vec2::new(-15600.0, -6570.0);

/// План, повёрнутый под экран. Ось Y вниз.
fn turned(plan: Vec2) -> Vec2 {
    Vec2::new(plan.x + plan.y, plan.x - plan.y) * FRAC_1_SQRT_2
}

fn turned_back(place: Vec2) -> Vec2 {
    Vec2::new(place.x + place.y, place.x - place.y) * FRAC_1_SQRT_2
}

/// Место точки мира на самом подробном рисунке.
pub fn place(world: Vec2) -> Vec2 {
    place_of(relief::seen(world).plan)
}

pub(super) fn place_of(plan: Vec2) -> Vec2 {
    (turned(plan) - CORNER) / STEP
}

/// Направление на экране — направление на карте. Обе оси Y вверх.
pub fn way(screen: Vec2) -> Vec2 {
    Vec2::new(screen.x, screen.y * 2.0).normalize_or_zero()
}

fn middle_of_building(building: Building) -> Vec2 {
    let site = SITES.iter().find(|site| site.building == building);
    site.expect("постройка стоит на карте").footing().middle
}

/// Середина дома, до которого ведёт дорога.
fn goal() -> Vec2 {
    let is_goal = |site: &&Site| matches!(site.building, Building::Town(Home::Lenina9, _));
    let site = SITES.iter().find(is_goal);
    site.expect("дом на улице Ленина стоит").footing().middle
}

/// Приметы усадьбы: место на рисунке и подпись.
pub fn landmarks() -> [(Vec2, &'static str); 9] {
    let middle = middle_of_building;
    let (building, at, _) = stairs::BUILT[0];
    let grotto = at.as_vec2() + building.size().as_vec2() / 2.0;
    [
        (middle(Building::Palace), "Дворец"),
        (middle(Building::GateArch), "Ворота"),
        (park::RING, "Парк"),
        (middle(Building::Workshop), "Службы"),
        (middle(Building::WaterTower), "Башня"),
        (grotto, "Грот"),
        (bridge::place().1.as_vec2(), "Мост"),
        (
            MILL.as_vec2() + Building::SugarMill.size().as_vec2() / 2.0,
            "Завод",
        ),
        (goal(), "Ленина, 9"),
    ]
    .map(|(plan, name)| (place_of(plan), name))
}

/// Улицы: имя и ломаная вдоль середины, в точках плана. Линии — из OpenStreetMap, имена — оттуда же,
/// а где их там нет (начало улицы 9 Января, Фрунзе) — с Яндекс Карт.
const STREETS: [(&str, &[(i32, i32)]); 14] = [
    (
        "ул. Ленина",
        &[(-12392, -8323), (-12738, -6010), (-12869, -4432)],
    ),
    (
        "ул. 50 лет ВЛКСМ",
        &[
            (-3625, -4500),
            (-5827, -4763),
            (-9366, -5468),
            (-12738, -6010),
            (-14448, -6267),
        ],
    ),
    ("ул. Фрунзе", &[(-11207, -7900), (-11736, -4039)]),
    ("ул. Мичурина", &[(-11269, -7452), (-7841, -6304)]),
    (
        "ул. Мира",
        &[(-7236, -3642), (-9611, -3774), (-12056, -4058)],
    ),
    (
        "Советская ул.",
        &[(-8555, -2579), (-7403, -2639), (-6420, -2834)],
    ),
    ("Юбилейная ул.", &[(-7963, -5198), (-7818, -6472)]),
    (
        "ул. Калинина",
        &[(-6420, -2834), (-6757, -2593), (-7215, -2030)],
    ),
    ("ул. 50 лет Октября", &[(-4422, -5108), (-4683, -2814)]),
    (
        "ул. Чусова",
        &[(-3942, -2658), (-4048, -1978), (-4030, -1164)],
    ),
    (
        "ул. Мосина",
        &[
            (-6420, -2834),
            (-5940, -2971),
            (-4683, -2814),
            (-3254, -2548),
            (-2133, -2039),
            (-1784, -1985),
            (-755, -2162),
            (692, -2617),
        ],
    ),
    ("Коммунальный пер.", &[(-1784, -1985), (-1388, -3936)]),
    (
        "ул. 9 Января",
        &[(-755, -2162), (-582, -684), (-658, -149), (-989, 1142)],
    ),
    (
        "Школьная ул.",
        &[(692, -2617), (928, -1152), (1289, 105), (1669, 372)],
    ),
];

/// Улицы на рисунке: имя и ломаная.
pub fn streets() -> impl Iterator<Item = (&'static str, Vec<Vec2>)> {
    STREETS.iter().map(|(name, line)| {
        let line = line.iter().map(|at| place_of(IVec2::from(*at).as_vec2()));
        (*name, line.collect())
    })
}

/// Сколько точек плана до ломаной.
fn away(line: &[(i32, i32)], plan: Vec2) -> f32 {
    let parts = line.windows(2).map(|ends| {
        let [from, to] = [ends[0], ends[1]].map(|at| IVec2::from(at).as_vec2());
        let along = to - from;
        let part = ((plan - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
        plan.distance(from + along * part)
    });
    parts.fold(f32::MAX, f32::min)
}

/// Улица, на которой стоит герой: вместе с тротуарами и домами вдоль неё. `last` — прежняя:
/// у перекрёстка она держится чуть дольше, чтобы имя не мелькало.
pub fn street_at(world: Vec2, last: Option<&str>) -> Option<&'static str> {
    const NEAR: f32 = 450.0;
    const KEEP: f32 = 40.0;
    let plan = relief::seen(world).plan;
    let streets = STREETS.iter().map(|(name, line)| {
        let kept = if last == Some(*name) { KEEP } else { 0.0 };
        (away(line, plan) - kept, *name)
    });
    streets
        .filter(|(far, _)| *far < NEAR)
        .min_by(|one, other| one.0.total_cmp(&other.0))
        .map(|(_, name)| name)
}

/// Идёт ли дорога с карты по улице с именем: большая её часть лежит на одной из линий.
pub(super) fn is_street(way: &[Vec2]) -> bool {
    const NEAR: f32 = 45.0;
    let is_on_line = |plan: Vec2| STREETS.iter().any(|(_, line)| away(line, plan) < NEAR);
    let (mut named, mut all) = (0.0, 0.0);
    for ends in way.windows(2) {
        let long = ends[0].distance(ends[1]);
        all += long;
        for part in [0.2, 0.5, 0.8] {
            named += f32::from(is_on_line(ends[0].lerp(ends[1], part))) * long / 3.0;
        }
    }
    named > all * 0.5
}

/// Крона сверху: шар из листвы. Место и радиус — в точках рисунка.
#[derive(Debug, Clone, Copy)]
struct Crown {
    middle: Vec2,
    radius: f32,
    /// На сколько крона выше соседних того же размера: стык у деревьев всегда разный.
    lift: f32,
    /// От тени к свету.
    ramp: &'static [char; 5],
    tile: Option<IVec2>,
}

const LEAVES: [char; 5] = ['Q', 'T', 'V', 'W', 'X'];
const BIRCH: [char; 5] = ['T', 'V', 'W', 'X', 'j'];
const NEEDLES: [char; 5] = ['Q', 'f', 'T', 'G', 'V'];
const TRIMMED: [char; 5] = ['T', 'V', 'W', 'g', 'j'];

impl Crown {
    fn of(tile: IVec2, plant: Plant) -> Self {
        let (radius, ramp) = match plant {
            Plant::Birch | Plant::BirchSecond => (24.0, &BIRCH),
            Plant::Spruce => (22.0, &NEEDLES),
            Plant::Linden | Plant::LindenSecond => (28.0, &LEAVES),
            Plant::Bush | Plant::BushSecond | Plant::GuelderRose => (11.0, &TRIMMED),
            _ => (32.0, &LEAVES),
        };
        let luck = (hash(0, 151, tile) % 100) as f32 / 100.0;
        Self {
            middle: place(middle_of(tile)),
            radius: radius * (0.85 + 0.3 * luck) / STEP,
            lift: luck * 3.0,
            ramp,
            tile: Some(tile),
        }
    }

    /// Где лежат крона и её тень.
    fn area(&self) -> IRect {
        let reach = self.radius * 1.1 + CROWN_SHADE.max_element() / STEP;
        let (low, high) = (self.middle - reach, self.middle + reach);
        IRect::from_corners(low.floor().as_ivec2(), high.ceil().as_ivec2())
    }

    /// Высота и цвет кроны в точке рисунка.
    fn at(&self, place: Vec2) -> Option<(f32, char)> {
        let dot = place.floor().as_ivec2();
        // Край кроны неровный.
        let rough = (hash(0, 152, dot.div_euclid(IVec2::splat(2))) % 100) as f32 / 100.0;
        let from = (place - self.middle) / (self.radius * (0.86 + 0.2 * rough));
        let up = (1.0 - from.length_squared()).max(0.0).sqrt();
        if up <= 0.0 {
            return None;
        }
        // Солнце на западе, то есть на карте слева и сверху.
        let light = Vec3::new(from.x, from.y, up).dot(Vec3::new(-0.55, -0.55, 0.62));
        let tone = 1.5 + light * 2.6 + (rough - 0.5) * 1.3;
        let color = self.ramp[tone.clamp(0.0, 4.0) as usize];
        Some((self.radius * up + self.lift, color))
    }
}

/// Рисунок усадьбы. Срубленное на нём исчезает.
pub struct Survey {
    /// Земля и крыши без деревьев и то, что крыша кроной не закрыта.
    bare: Vec<([u8; 4], bool)>,
    crowns: Vec<Crown>,
    levels: [PixelSheet; LEVELS],
}

impl Survey {
    /// Считается несколько секунд, поэтому в фоне.
    pub fn new() -> Self {
        let blocks = SIZE / BLOCK;
        let climbs = in_parts(blocks.element_product(), |index| {
            let block = IVec2::new(index % blocks.x, index / blocks.x);
            let plan = plan_at((block.as_vec2() + 0.5) * BLOCK as f32);
            // Далеко за краем карты одна ночь.
            match from_middle(plan) < EDGE * 1.1 {
                true => relief::climb(plan),
                false => Vec2::ZERO,
            }
        });
        let mut bare = in_parts(SIZE.element_product(), |index| {
            let dot = IVec2::new(index % SIZE.x, index / SIZE.x);
            let block = dot / BLOCK;
            let climb = climbs[(block.y * blocks.x + block.x) as usize];
            (land(plan_at(dot.as_vec2() + 0.5), climb), false)
        });
        for roof in roofs() {
            roof.draw(&mut bare);
        }
        let planted = PLANTED.iter();
        let mut crowns: Vec<_> = planted
            .map(|(tile, (_, plant))| Crown::of(*tile, *plant))
            .collect();
        let linden = |site: &&Site| site.building == Building::ClippedLinden;
        crowns.extend(SITES.iter().filter(linden).map(|site| Crown {
            middle: place_of(site.footing().middle),
            radius: 15.0 / STEP,
            lift: 0.0,
            ramp: &TRIMMED,
            tile: None,
        }));
        let levels = std::array::from_fn(|level| {
            let size = (SIZE >> level as i32).as_usizevec2();
            PixelSheet {
                width: size.x,
                height: size.y,
                rgba: vec![255; size.x * size.y * 4],
            }
        });
        let mut survey = Self {
            bare,
            crowns,
            levels,
        };
        survey.repaint(IRect::from_corners(IVec2::ZERO, SIZE));
        survey
    }

    /// Рисунок размера `level`: ноль — самый подробный.
    pub fn level(&self, level: usize) -> &PixelSheet {
        &self.levels[level]
    }

    /// Дерева на этом тайле больше нет.
    pub fn fell(&mut self, tile: IVec2) {
        let mut crowns = self.crowns.iter();
        if let Some(index) = crowns.position(|crown| crown.tile == Some(tile)) {
            let crown = self.crowns.swap_remove(index);
            self.repaint(crown.area());
        }
    }

    /// Рисует заново часть усадьбы: землю, на ней тени крон, выше всего сами кроны.
    fn repaint(&mut self, area: IRect) {
        // Точка мелкого рисунка — четыре крупного, поэтому края делятся на всех размерах.
        const WHOLE: i32 = 1 << (LEVELS - 1);
        let low = area.min.div_euclid(IVec2::splat(WHOLE)) * WHOLE;
        let high = (area.max + WHOLE - 1).div_euclid(IVec2::splat(WHOLE)) * WHOLE;
        let area = IRect::from_corners(low, high).intersect(IRect::from_corners(IVec2::ZERO, SIZE));
        if area.is_empty() {
            return;
        }
        let size = area.size();
        let night = stone('z');
        let mut leaves = vec![None; (size.x * size.y) as usize];
        let mut shades = vec![false; leaves.len()];
        for crown in &self.crowns {
            let near = crown.area().intersect(area);
            for y in near.min.y..near.max.y {
                for x in near.min.x..near.max.x {
                    let dot = IVec2::new(x, y);
                    let from = dot - area.min;
                    let index = (from.y * size.x + from.x) as usize;
                    let place = dot.as_vec2() + 0.5;
                    shades[index] |= crown.at(place - CROWN_SHADE / STEP).is_some();
                    if let Some((high, leaf)) = crown.at(place)
                        && leaves[index].is_none_or(|(top, _)| top < high)
                    {
                        leaves[index] = Some((high, leaf));
                    }
                }
            }
        }
        for (index, (leaf, is_shaded)) in leaves.into_iter().zip(shades).enumerate() {
            let index = index as i32;
            let dot = area.min + IVec2::new(index % size.x, index / size.x);
            let place = (dot.y * SIZE.x + dot.x) as usize;
            let (bare, is_roof) = self.bare[place];
            let color = match leaf {
                _ if is_roof => bare,
                Some((_, leaf)) => {
                    let away = beyond(plan_at(dot.as_vec2() + 0.5));
                    mix(stone(leaf), night, away)
                }
                None if is_shaded => mix(bare, night, SHADE),
                None => bare,
            };
            self.levels[0].rgba[place * 4..place * 4 + 4].copy_from_slice(&color);
        }
        for level in 1..LEVELS {
            let (fine, coarse) = self.levels.split_at_mut(level);
            shrink(&fine[level - 1], &mut coarse[0], area, level);
        }
    }
}

/// Считает `count` значений по порядку на четверти ядер: остальные заняты кадром и чанками.
pub(super) fn in_parts<T: Send>(count: i32, make: impl Fn(i32) -> T + Sync) -> Vec<T> {
    // В браузере ядер не видно и потоков нет: тогда всё считается здесь же.
    let threads = std::thread::available_parallelism().map_or(1, |all| (all.get() / 4).max(1));
    if threads == 1 {
        return (0..count).map(make).collect();
    }
    // Кусков больше, чем потоков: за краем карты считать почти нечего.
    let part = count / (threads as i32 * 8) + 1;
    let next = std::sync::atomic::AtomicI32::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let start = next.fetch_add(part, std::sync::atomic::Ordering::Relaxed);
            if start >= count {
                return done;
            }
            let values = (start..(start + part).min(count)).map(&make);
            done.push((start, values.collect::<Vec<_>>()));
        }
    };
    let mut parts: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        let done = threads.into_iter().map(|thread| thread.join());
        done.flat_map(|part| part.expect("рисунок карты посчитан"))
            .collect()
    });
    parts.sort_unstable_by_key(|(start, _)| *start);
    parts.into_iter().flat_map(|(_, values)| values).collect()
}

/// Складывает каждые четыре точки в одну. `area` — в точках самого подробного рисунка.
fn shrink(fine: &PixelSheet, coarse: &mut PixelSheet, area: IRect, level: usize) {
    let (low, high) = (area.min >> level as i32, area.max >> level as i32);
    for y in low.y as usize..high.y as usize {
        for x in low.x as usize..high.x as usize {
            let start = (y * coarse.width + x) * 4;
            let above = (y * 2 * fine.width + x * 2) * 4;
            let below = above + fine.width * 4;
            for part in 0..3 {
                let four = [above, above + 4, below, below + 4];
                let sum: u16 = four
                    .map(|dot| u16::from(fine.rgba[dot + part]))
                    .iter()
                    .sum();
                coarse.rgba[start + part] = ((sum + 2) / 4) as u8;
            }
        }
    }
}

/// Все постройки сверху: кто выше, тот позже.
fn roofs() -> Vec<Roof> {
    let sites = SITES.iter().copied();
    let sites = sites.filter(|site| site.building != Building::ClippedLinden);
    // По лестницам и мосту ходят, поэтому среди построек их нет.
    let walked = stairs::BUILT.into_iter().chain([bridge::place()]);
    let walked = walked.map(|(building, at, level)| Site {
        building,
        at,
        size: building.size(),
        turn: 0,
        level,
    });
    let mut roofs: Vec<_> = sites.chain(walked).map(Roof::of).collect();
    roofs.sort_by_key(|roof| roof.site.level);
    roofs
}

/// Точка плана под точкой рисунка.
pub(super) fn plan_at(place: Vec2) -> Vec2 {
    turned_back(place * STEP + CORNER)
}

/// Насколько темно за краем усадьбы: внутри ноль.
fn beyond(plan: Vec2) -> f32 {
    ((from_middle(plan) - 1.0) / (EDGE - 1.0)).clamp(0.0, 1.0)
}

/// За краем усадьбы, где на рисунке уже одна ночь.
pub fn is_beyond(place: Vec2) -> bool {
    beyond(plan_at(place)) >= 1.0
}

/// Земля сверху: чем покрыта, как освещён склон и куда легла тень зданий.
fn land(plan: Vec2, climb: Vec2) -> [u8; 4] {
    let night = stone('z');
    let away = beyond(plan);
    if away >= 1.0 {
        return night;
    }
    let tuft = hash(0, 153, plan.div_euclid(Vec2::splat(7.0)).as_ivec2()) % 8;
    let surface = relief::surface(plan);
    let color = match (surface, PLAN.cover(plan)) {
        (Surface::Tread, _) => stone('('),
        (Surface::Nose, _) => stone('ё'),
        (Surface::Built | Surface::Terrace, _) => stone('('),
        (Surface::Plinth, _) => stone('m'),
        (_, Cover::Road) => stone('m'),
        (_, Cover::Sidewalk) => stone('a'),
        (_, Cover::Footpath) => stone('8'),
        (_, Cover::Plaza) => stone('F'),
        (_, Cover::Gravel) => stone('s'),
        (_, Cover::Brick) => stone('I'),
        (_, Cover::Lot) => stone('8'),
        (_, Cover::Lawn) if is_bed(plan) => stone(['p', 'w', 'y', '4'][tuft as usize % 4]),
        (_, Cover::Lawn) => mix(stone('g'), stone('j'), if tuft < 4 { 0.3 } else { 0.45 }),
        (_, Cover::Wild) => mix(stone('3'), stone('2'), if tuft < 3 { 0.55 } else { 0.2 }),
    };
    let climb = match surface {
        Surface::Slope => climb,
        _ => Vec2::ZERO,
    };
    // Склон на запад освещён.
    let light = climb.x + climb.y * 0.4;
    let color = match light > 0.0 {
        true => mix(color, stone('w'), (light * 0.7).min(0.3)),
        false => mix(color, night, (-light * 1.1).min(0.45)),
    };
    let seen = Seen {
        plan,
        height: relief::height(plan),
        wall: None,
    };
    let shade = if is_shaded(plan, seen) { SHADE } else { 0.0 };
    mix(mix(color, night, shade), night, away)
}

/// Цветы партера.
fn is_bed(plan: Vec2) -> bool {
    BEDS.into_iter().any(|bed| {
        let from = plan - bed;
        BED_WAYS
            .into_iter()
            .all(|way| from.dot(way.perp()).abs() < 94.0)
    })
}

/// Постройка сверху и её место.
struct Roof {
    site: Site,
    above: Above,
}

impl Roof {
    fn of(site: Site) -> Self {
        // Поворачивает уже готовый рисунок `Footing`, а не модель.
        let above = site.building.model(site.size).from_above();
        Self { site, above }
    }

    /// Рисует крышу, смешивая точки плана, которые попали в одну точку рисунка.
    fn draw(&self, bare: &mut [([u8; 4], bool)]) {
        let footing = self.site.footing();
        let (low, high) = self.above.frame();
        let corners = [
            low,
            high,
            Vec2::new(low.x, high.y),
            Vec2::new(high.x, low.y),
        ];
        let corners = corners.map(|corner| place_of(footing.outside(corner)));
        let from = corners.into_iter().fold(Vec2::MAX, Vec2::min).floor();
        let to = corners.into_iter().fold(Vec2::MIN, Vec2::max).ceil();
        let (from, to) = (from.as_ivec2(), to.as_ivec2().min(SIZE));
        for y in from.y.max(0)..to.y {
            for x in from.x.max(0)..to.x {
                let mut sum = [0.0; 3];
                let mut count = 0.0;
                for part in 0..9 {
                    let part = Vec2::new((part % 3) as f32, (part / 3) as f32) / 3.0 + 1.0 / 6.0;
                    let place = Vec2::new(x as f32, y as f32) + part;
                    let plan = plan_at(place);
                    let Some(top) = self.above.at(footing.inside(plan)) else {
                        continue;
                    };
                    let light = match top.up {
                        Up::Lit => 1.08,
                        Up::Shaded => 0.8,
                        Up::Flat | Up::No => 1.0,
                    };
                    let color = stone(top.color);
                    for (sum, part) in sum.iter_mut().zip(color) {
                        *sum += (f32::from(part) * light).min(255.0);
                    }
                    count += 1.0;
                }
                if count == 0.0 {
                    continue;
                }
                let [red, green, blue] = sum.map(|part| (part / count) as u8);
                let away = beyond(plan_at(Vec2::new(x as f32, y as f32)));
                let color = mix([red, green, blue, 255], stone('z'), away);
                let (dot, is_roof) = &mut bare[(y * SIZE.x + x) as usize];
                *dot = mix(*dot, color, count / 9.0);
                *is_roof |= count > 4.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streets_lie_on_roads() {
        for (name, line) in STREETS {
            for ends in line.windows(2) {
                let [from, to] = [ends[0], ends[1]].map(|at| IVec2::from(at).as_vec2());
                for part in [0.25, 0.5, 0.75] {
                    let plan = from.lerp(to, part);
                    let near = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
                    let is_road = near
                        .into_iter()
                        .any(|way| PLAN.cover(plan + way * 30.0) == Cover::Road);
                    assert!(is_road, "{name}: {plan}");
                }
            }
        }
    }

    #[test]
    fn street_is_named_along_its_whole_length_and_not_in_the_estate() {
        let at = |x: f32, y: f32, last| street_at(relief::on_screen(Vec2::new(x, y)), last);
        assert_eq!(at(-12620.0, -6690.0, None), Some("ул. Ленина"));
        assert_eq!(at(-8000.0, -5150.0, None), Some("ул. 50 лет ВЛКСМ"));
        // Двор перед дворцом и парк.
        assert_eq!(at(131.0, 220.0, None), None);
        assert_eq!(at(188.0, -1290.0, None), None);
        // На перекрёстке остаётся то имя, с которым пришли.
        let corner = (-12738.0, -6010.0);
        for name in ["ул. Ленина", "ул. 50 лет ВЛКСМ"] {
            assert_eq!(at(corner.0, corner.1, Some(name)), Some(name));
        }
    }

    #[test]
    fn map_keeps_the_sides_of_the_screen_and_true_angles() {
        let plan = Vec2::new(300.0, -200.0);
        assert!(turned_back(turned(plan)).distance(plan) < 0.01);
        // Куда на экране вверх, туда и на карте; оси плана остаются под прямым углом.
        let up = turned(crate::world::iso::to_plan(Vec2::Y));
        assert!(up.x.abs() < 1e-4 && up.y < 0.0);
        assert!(turned(Vec2::X).dot(turned(Vec2::Y)).abs() < 1e-4);
        for (_, name) in landmarks() {
            assert!(name.chars().all(crate::ui::font::is_known), "{name}");
        }
        for (place, name) in landmarks() {
            assert!(
                place.cmpgt(Vec2::ZERO).all() && place.cmplt(SIZE.as_vec2()).all(),
                "{name}"
            );
        }
    }

    #[test]
    fn felled_tree_opens_the_ground_and_only_there() {
        let mut survey = Survey::new();
        let is_apart = |crown: &&Crown| {
            let others = survey.crowns.iter();
            let near = others.filter(|other| other.middle.distance(crown.middle) < 30.0);
            crown.radius > 7.0 && near.count() == 1 && crown.tile.is_some()
        };
        let crown = *survey.crowns.iter().find(is_apart).unwrap();
        let before = survey.levels[0].rgba.clone();
        survey.fell(crown.tile.unwrap());
        let mut changed = 0;
        for (index, (old, new)) in before
            .chunks(4)
            .zip(survey.levels[0].rgba.chunks(4))
            .enumerate()
        {
            if old != new {
                let index = index as i32;
                assert!(
                    crown
                        .area()
                        .contains(IVec2::new(index % SIZE.x, index / SIZE.x))
                );
                assert_eq!(new, survey.bare[index as usize].0);
                changed += 1;
            }
        }
        assert!(changed > 100, "{changed}");
        // Дворец на карте под крышей, а двор перед ним открыт.
        let roof = |plan: Vec2| {
            let dot = place_of(plan).as_ivec2();
            survey.bare[(dot.y * SIZE.x + dot.x) as usize].1
        };
        assert!(roof(middle_of_building(Building::Palace)) && !roof(Vec2::new(131.0, 240.0)));
    }

    /// Рисунок целиком, все размеры: `cargo test save_survey -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_survey() {
        let start = std::time::Instant::now();
        println!("мест {} за {:?}", SITES.len(), start.elapsed());
        let start = std::time::Instant::now();
        println!("посажено {} за {:?}", PLANTED.len(), start.elapsed());
        let start = std::time::Instant::now();
        let count = super::super::pictures().len();
        println!("построек {count} за {:?}", start.elapsed());
        let start = std::time::Instant::now();
        let survey = Survey::new();
        println!("готово за {:?}", start.elapsed());
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/map");
        std::fs::create_dir_all(&folder).unwrap();
        for level in 0..LEVELS {
            let sheet = survey.level(level);
            let mut file = format!("P6 {} {} 255\n", sheet.width, sheet.height).into_bytes();
            file.extend(sheet.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("survey{level}.ppm")), file).unwrap();
        }
    }
}
