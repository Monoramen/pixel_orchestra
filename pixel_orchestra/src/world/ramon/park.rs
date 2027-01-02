//! Парк перед дворцом: ворота, фонари, скамьи, урны и изгороди. Без ECS.
//!
//! Места сняты с панорам, фотографий и снимка Яндекс Карт на глаз: ворота у каждого выхода,
//! вдоль главной аллеи фонари парами и стриженые изгороди, вокруг клумбы скамьи и двойные фонари.
//! До точки измерены только сами дорожки, поэтому всё стоит у их края, а не по координатам.
use std::sync::LazyLock;

use bevy::math::{IVec2, Vec2, Vec2Swizzles};

use super::{
    buildings::{
        Building::{self, *},
        Side,
    },
    footing::Footing,
    is_paved,
    plan::PLAN,
    to_screen,
};

/// Главные ворота парка напротив ворот с часами.
pub const MAIN_GATE: Vec2 = Vec2::new(137.0, -88.0);
/// Ворота на линии стены: середины двух столбов. Парк — слева, если идти от первого ко
/// второму. Угловые ворота стоят между углами стены, поэтому шире.
const GATES: [[Vec2; 2]; 6] = [
    [Vec2::new(171.0, -88.0), Vec2::new(103.0, -88.0)],
    [Vec2::new(-587.0, -1375.0), Vec2::new(-593.0, -1443.0)],
    [Vec2::new(687.0, -1413.0), Vec2::new(688.0, -1345.0)],
    [Vec2::new(77.0, -2240.0), Vec2::new(143.0, -2256.0)],
    [Vec2::new(-643.0, -2012.0), Vec2::new(-592.0, -2085.0)],
    [Vec2::new(622.0, -2335.0), Vec2::new(681.0, -2299.0)],
];
/// От середины столба до его грани: основание на две точки шире и закрывает стык с оградой.
const POST_HALF: f32 = 7.0;

/// Клумба, вокруг которой идёт кольцо, круг, на котором стоят скамьи, и радиус внешнего кольца.
pub const RING: Vec2 = Vec2::new(119.0, -1381.0);
const RING_PLACE: f32 = 162.0;
/// На сколько градусов от двойного фонаря отстоят урна и скамья.
const RING_BIN: f32 = 9.5;
const RING_BENCH: f32 = 23.0;
const OUTER_RADIUS: f32 = 325.0;

/// Между постройкой и дорожкой: ноги героя не цепляют её с края дорожки.
const CLEAR: f32 = 9.0;
/// Дальше от середины дорожки не ставим: значит, рядом перекрёсток.
const REACH: i32 = 64;
/// Шаг фонарей вдоль аллеи, между ними изгородь или скамья.
const STEP: f32 = 104.0;
/// От середины скамьи до урны и просвет между ними.
const BIN_STEP: f32 = 35.0;
const BIN_GAP: f32 = 2.0;
const HEDGE: IVec2 = IVec2::new(72, 12);

/// Липы главной аллеи стоят за изгородью, по три на каждую: расстояние от середины дорожки
/// и между стволами. Ближе нельзя: восточный ряд закрыл бы кронами саму дорожку.
const LINDEN_ROW: f32 = 72.0;
const LINDEN_STEP: f32 = 34.0;

/// Аллея от точки до точки и что вдоль неё стоит.
struct Alley {
    from: Vec2,
    to: Vec2,
    /// Изгороди между фонарями.
    has_hedges: bool,
    /// Через сколько пролётов скамья.
    bench_every: i32,
}

const fn alley(from: (f32, f32), to: (f32, f32), has_hedges: bool, bench_every: i32) -> Alley {
    Alley {
        from: Vec2::new(from.0, from.1),
        to: Vec2::new(to.0, to.1),
        has_hedges,
        bench_every,
    }
}

const ALLEYS: [Alley; 12] = [
    // Главная: через лужайку и от поперечной дорожки к кольцу.
    alley((137.0, -190.0), (130.0, -797.0), true, 3),
    alley((127.0, -930.0), (119.0, -1090.0), true, 9),
    // На запад, на восток и на юг от внешнего кольца.
    alley((-260.0, -1396.0), (-520.0, -1404.0), true, 3),
    alley((490.0, -1382.0), (640.0, -1380.0), true, 9),
    alley((118.0, -1780.0), (111.0, -2190.0), true, 3),
    // Косые дорожки к углам.
    alley((-160.0, -1660.0), (-490.0, -1941.0), false, 3),
    alley((285.0, -1738.0), (545.0, -2167.0), false, 3),
    alley((360.0, -1111.0), (560.0, -829.0), false, 3),
    alley((-160.0, -1141.0), (-400.0, -980.0), false, 3),
    // По краю парка.
    alley((588.0, -1290.0), (584.0, -880.0), false, 9),
    alley((588.0, -1470.0), (588.0, -2150.0), false, 9),
    alley((-440.0, -1060.0), (-515.0, -1880.0), false, 9),
];

/// Постройка парка: что, где, какого размера и на сколько градусов повёрнута вокруг середины.
#[derive(Debug, Clone, Copy)]
pub struct Thing {
    pub building: Building,
    pub at: IVec2,
    pub size: IVec2,
    pub turn: i32,
}

impl Thing {
    fn new(building: Building, middle: Vec2) -> Self {
        Self {
            building,
            at: IVec2::ZERO,
            size: building.size(),
            turn: 0,
        }
        .moved(middle)
    }

    /// Скамья лицом туда, куда смотрит `way`. У неё есть рисунки на четыре стороны, остаток
    /// угла добирает поворот.
    fn bench(way: Vec2, middle: Vec2) -> Self {
        let side = facing(way);
        Self {
            turn: small_turn(straight(side), way),
            ..Self::new(Bench(side), middle)
        }
    }

    fn moved(self, middle: Vec2) -> Self {
        let at = (middle - self.size.as_vec2() / 2.0).round().as_ivec2();
        Self { at, ..self }
    }

    pub fn footing(&self) -> Footing {
        Footing::new(self.at, self.size, self.turn)
    }
}

/// На сколько градусов повернуть от `straight` до `way`. На пару градусов незачем: линия 2:1
/// стала бы неровной, а поворота никто не заметит.
pub fn small_turn(straight: Vec2, way: Vec2) -> i32 {
    let degrees = straight.angle_to(way).to_degrees().round() as i32;
    if degrees.abs() < 3 { 0 } else { degrees }
}

/// Ворота: середина и расстояние, на котором к ним подходит ограда. Она упирается прямо в
/// кирпич столба, второй столб рядом не нужен.
pub fn gates() -> impl Iterator<Item = (Vec2, f32)> {
    let gates = GATES.into_iter();
    gates.map(|[from, to]| (from.midpoint(to), from.distance(to) / 2.0 + POST_HALF))
}

/// Столбы с горящими плафонами на внешней, уличной стороне и створки, распахнутые в парк.
fn gate([from, to]: [Vec2; 2], things: &mut Vec<Thing>) {
    let along = (to - from).normalize();
    let open = along.perp();
    let leaf = match facing(open) {
        Side::East | Side::West => GateLeaf(Side::South),
        Side::South | Side::North => GateLeaf(Side::East),
    };
    let long = leaf.size().max_element() as f32;
    for (post, aside) in [(from, along), (to, -along)] {
        things.push(Thing::new(GlobePost(facing(-open)), post));
        // Петли на внутреннем углу столба.
        let middle = post + aside * (POST_HALF - 1.0) + open * (POST_HALF + long / 2.0);
        things.push(Thing {
            turn: small_turn(straight(facing(open)), open),
            ..Thing::new(leaf, middle)
        });
    }
}

pub fn things() -> Vec<Thing> {
    let mut things = Vec::new();
    for ends in GATES {
        gate(ends, &mut things);
    }
    rings(&mut things);
    for alley in &ALLEYS {
        alley.fill(&mut things);
    }
    ALLEYS[0].plant_lindens(&mut things);
    things
}

/// Закроет ли дерево клумбу, скамью, двойной фонарь или ворота: на экране они над его стволом.
/// На снимке клумба и подходы к ней открыты.
pub fn hides_things(plan: Vec2) -> bool {
    static SEEN: LazyLock<Vec<Vec2>> = LazyLock::new(|| {
        let things = things().into_iter();
        let things = things.filter(|thing| {
            matches!(
                thing.building,
                Bench(_) | DoubleLamp | GlobePost(_) | GateLeaf(_)
            )
        });
        things
            .map(|thing| to_screen(thing.footing().middle))
            .collect()
    });
    let trunk = to_screen(plan);
    plan.distance(RING) < RING_PLACE
        || SEEN.iter().any(|thing| {
            let from = *thing - trunk;
            // Запас снизу — на то, что дерево встанет в середину тайла.
            from.x.abs() < 60.0 && (-24.0..92.0).contains(&from.y)
        })
}

/// Место не задевает ни дорожек, ни того, что уже стоит ближе `gap`.
fn is_free(things: &[Thing], thing: &Thing, gap: f32) -> bool {
    let footing = thing.footing();
    let size = thing.size.as_vec2() + 2.0 * CLEAR;
    let steps = (size / 6.0).ceil().as_ivec2();
    let is_grass = |index: i32| {
        let step = IVec2::new(index % (steps.x + 1), index / (steps.x + 1)).as_vec2();
        let dot = size * step / steps.as_vec2() - CLEAR;
        !is_paved(PLAN.cover(footing.outside(dot)))
    };
    !things
        .iter()
        .any(|other| footing.meets(&other.footing(), gap))
        && (0..(steps.x + 1) * (steps.y + 1)).all(is_grass)
}

/// Ставит у края дорожки: отходит от её середины, пока место не станет свободным.
fn beside(things: &mut Vec<Thing>, thing: Thing, road: Vec2, away: Vec2, gap: f32) {
    let mut places = (0..=REACH).map(|far| thing.moved(road + away * far as f32));
    let free = places.find(|place| is_free(things, place, gap));
    things.extend(free);
}

/// Вокруг клумбы всё стоит на одном круге: двойные фонари по диагоналям, между ними и
/// дорожками скамьи лицом к клумбе, у каждой своя урна со стороны фонаря.
fn rings(things: &mut Vec<Thing>) {
    for diagonal in [45.0, 135.0, 225.0, 315.0] {
        let place = |degrees: f32| {
            let away = Vec2::from_angle((diagonal + degrees).to_radians());
            (RING + away * RING_PLACE, away)
        };
        things.push(Thing::new(DoubleLamp, place(0.0).0));
        for side in [-1.0, 1.0] {
            let (middle, away) = place(RING_BENCH * side);
            things.push(Thing::bench(-away, middle));
            things.push(Thing::new(Bin, place(RING_BIN * side).0));
        }
    }
    for index in 0..8 {
        let away = Vec2::from_angle((22.5 + 45.0 * index as f32).to_radians());
        let lamp = Thing::new(SingleLamp, RING);
        beside(things, lamp, RING + away * OUTER_RADIUS, away, CLEAR);
    }
}

impl Alley {
    /// Там, где вместо изгороди скамья, просвет: видно лужайку и партеры.
    fn plant_lindens(&self, things: &mut Vec<Thing>) {
        let way = (self.to - self.from).normalize();
        let count = (self.from.distance(self.to) / STEP) as i32;
        for index in (0..count).filter(|index| index % self.bench_every != 1) {
            let middle = self.from + way * STEP * (index as f32 + 0.5);
            for away in [way.perp(), -way.perp()] {
                for tree in -1..=1 {
                    let road = middle + way * LINDEN_STEP * tree as f32;
                    let place = road + away * LINDEN_ROW;
                    let linden = Thing::new(ClippedLinden, place);
                    beside(things, linden, place, away, CLEAR);
                }
            }
        }
    }

    fn fill(&self, things: &mut Vec<Thing>) {
        let way = (self.to - self.from).normalize();
        let is_wide = way.x.abs() > way.y.abs();
        let count = (self.from.distance(self.to) / STEP) as i32;
        for index in 0..=count {
            let lamp = self.from + way * STEP * index as f32;
            let between = lamp + way * STEP / 2.0;
            for (side, away) in [way.perp(), -way.perp()].into_iter().enumerate() {
                // На узких дорожках фонари стоят через один то слева, то справа.
                if self.has_hedges || (index % 2 == 0 && index / 2 % 2 == side as i32) {
                    beside(things, Thing::new(SingleLamp, lamp), lamp, away, BIN_GAP);
                }
                if index == count {
                    continue;
                }
                if index % self.bench_every == 1 && (self.has_hedges || side == 0) {
                    beside(things, Thing::bench(-away, between), between, away, CLEAR);
                    // Урна вплотную к скамье, поэтому запас между ними меньше.
                    // У перекрёстка с одной стороны места нет, тогда она встаёт с другой.
                    let places = [BIN_STEP, -BIN_STEP].map(|step| between + way * step);
                    let count = things.len();
                    for place in places {
                        if things.len() == count {
                            beside(things, Thing::new(Bin, place), place, away, BIN_GAP);
                        }
                    }
                } else if self.has_hedges {
                    let hedge = Thing {
                        building: Hedge,
                        at: IVec2::ZERO,
                        size: if is_wide { HEDGE } else { HEDGE.yx() },
                        turn: 0,
                    };
                    beside(things, hedge, between, away, CLEAR);
                }
            }
        }
    }
}

pub fn straight(side: Side) -> Vec2 {
    match side {
        Side::East => Vec2::X,
        Side::North => Vec2::Y,
        Side::West => Vec2::NEG_X,
        Side::South => Vec2::NEG_Y,
    }
}

/// Сторона плана, ближайшая к направлению.
pub fn facing(way: Vec2) -> Side {
    match way.x.abs() > way.y.abs() {
        true if way.x > 0.0 => Side::East,
        true => Side::West,
        false if way.y > 0.0 => Side::North,
        false => Side::South,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(is_right: impl Fn(Building) -> bool) -> usize {
        let things = things().into_iter();
        things.filter(|thing| is_right(thing.building)).count()
    }

    /// Координаты для Blender в точках плана, без проекции на экран.
    #[test]
    #[ignore = "пишет файл для Blender"]
    fn save_park_planting() {
        let planting: Vec<_> = things()
            .into_iter()
            .filter_map(|thing| {
                let kind = match thing.building {
                    ClippedLinden => "clipped_linden",
                    Hedge => "hedge",
                    _ => return None,
                };
                let middle = thing.footing().middle;
                let height = super::super::relief::height(middle).round() as i32;
                Some((
                    kind,
                    (thing.at.x, thing.at.y, height),
                    (thing.size.x, thing.size.y),
                ))
            })
            .collect();
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon-pilot");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("park.ron"), ron::to_string(&planting).unwrap()).unwrap();
    }

    #[test]
    fn park_is_furnished() {
        assert_eq!(count(|thing| thing == DoubleLamp), 4);
        let posts = count(|thing| matches!(thing, GlobePost(_)));
        assert_eq!(posts, 2 * GATES.len());
        let leaves = count(|thing| matches!(thing, GateLeaf(_)));
        assert_eq!(leaves, 2 * GATES.len());
        let lamps = count(|thing| thing == SingleLamp);
        assert!((50..100).contains(&lamps), "{lamps}");
        let benches = count(|thing| matches!(thing, Bench(_)));
        assert!((14..40).contains(&benches), "{benches}");
        let hedges = count(|thing| thing == Hedge);
        assert!((12..50).contains(&hedges), "{hedges}");
        assert_eq!(count(|thing| thing == ClippedLinden), 18);
    }

    #[test]
    fn globes_light_the_street_and_leaves_open_into_the_park() {
        for thing in things() {
            let middle = thing.footing().middle;
            let (GlobePost(_) | GateLeaf(_)) = thing.building else {
                continue;
            };
            let near = |ends: &[Vec2; 2]| ends[0].midpoint(ends[1]).distance(middle);
            let gate = GATES.iter().min_by(|a, b| near(a).total_cmp(&near(b)));
            let [from, to] = *gate.unwrap();
            let inward = (to - from).normalize().perp();
            assert!((RING - from).dot(inward) > 0.0);
            match thing.building {
                GlobePost(side) => assert!(straight(side).dot(inward) < -0.7, "{thing:?}"),
                _ => assert!((middle - from).dot(inward) > 10.0, "{thing:?}"),
            }
        }
    }

    #[test]
    fn nothing_stands_on_the_paths_or_in_each_other() {
        let things = things();
        // Ворота стоят поперёк дорожек.
        let is_gate = |thing: &&Thing| matches!(thing.building, GateLeaf(_) | GlobePost(_));
        for (index, thing) in things
            .iter()
            .enumerate()
            .filter(|(_, thing)| !is_gate(thing))
        {
            assert!(is_free(&things[..index], thing, BIN_GAP), "{thing:?}");
        }
    }

    #[test]
    fn benches_around_the_flowers_face_them_and_have_bins() {
        let things = things();
        let near = |thing: &&Thing| thing.footing().middle.distance(RING) < RING_PLACE + 4.0;
        let benches: Vec<_> = things
            .iter()
            .filter(|thing| matches!(thing.building, Bench(_)))
            .filter(near)
            .collect();
        assert_eq!(benches.len(), 8);
        for bench in benches {
            let Bench(side) = bench.building else {
                unreachable!()
            };
            let turn = Vec2::from_angle((bench.turn as f32).to_radians());
            let faces = turn.rotate(straight(side));
            let to_flowers = (RING - bench.footing().middle).normalize();
            assert!(faces.dot(to_flowers) > 0.999, "{bench:?}");
        }
        // Урна есть у каждой скамьи парка, не только здесь.
        for bench in things
            .iter()
            .filter(|thing| matches!(thing.building, Bench(_)))
        {
            let from = bench.footing().middle;
            let has_bin = things
                .iter()
                .any(|thing| thing.building == Bin && thing.footing().middle.distance(from) < 48.0);
            assert!(has_bin, "{bench:?}");
        }
    }
}
