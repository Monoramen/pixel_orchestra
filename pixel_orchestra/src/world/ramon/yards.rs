//! Заборы частных домов: у каждого двора свой комплект из `neighborhood/fences/`. Без ECS.
//!
//! Границ участков на карте нет. Соседи по одной стороне улицы стоят рядом, и забор у них общий:
//! спереди — одна линия за тротуаром, сзади — межа посередине квартала, общая с дворами соседней
//! улицы, между дворами — перегородки. Дом, который вышел на линию, сам её продолжает. В каждом дворе калитка, а где хватает места, и ворота.

use bevy::math::Vec2;

use super::{
    Building, Site,
    buildings::{Gateway, Home, Kit},
    footing::Footing,
    line::{self, Line},
    plan::{Cover, PLAN, from_middle, is_town},
    relief, walks,
};
use crate::world::noise::hash;
use std::sync::LazyLock;

/// Глухое звено забора. Порядок тот же, что в `FILES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Module {
    Short,
    Fence,
}

/// Что стоит между двумя соседними столбами.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Piece {
    Solid(Module),
    Wicket,
    Gate,
    /// Ограда дома 9 на улице Ленина, она одна.
    Lenina9,
}

const KITS: [Kit; 9] = [
    Kit::Blue,
    Kit::Picket,
    Kit::Timber,
    Kit::Mesh,
    Kit::Garden,
    Kit::Green,
    Kit::Wine,
    Kit::Slats,
    Kit::Forge,
];
/// Длины обычных звеньев делятся на это.
const UNIT: i32 = 16;
/// Самая короткая сплошная часть забора.
const SHORTEST: f32 = 32.0;
/// Забор вдоль улицы стоит на таком расстоянии от её середины: сразу за тротуаром.
pub(super) const FRONT: f32 = walks::AWAY + walks::HALF + 12.0;
/// Дальше этого от улицы дом стоит не на ней.
const DEEPEST: f32 = 420.0;
/// Сколько места за самым дальним домом ряда: сначала пробуем побольше.
const BEHIND: [f32; 5] = [96.0, 80.0, 64.0, 48.0, 32.0];
/// Дворы двух улиц сходятся посередине, если до середины не дальше этого.
const MIDDLE: f32 = 560.0;
/// Задние заборы соседних улиц ближе этого — один и тот же забор.
const COMMON: f32 = 14.0;
/// У крайнего дома ряда двор шире него на столько.
const BESIDE: f32 = 72.0;
/// Если между домами больше, это уже не соседи.
const APART: f32 = 260.0;
/// Просвет от забора до стены.
const GAP: f32 = 3.0;
/// Просвет от распахнутых створок до стены: там проходят.
const ROOM: f32 = 16.0;
/// Одинаковые заборы у близких соседей бросаются в глаза.
const SAME_NEAR: f32 = 800.0;
/// Толщина забора вместе со столбами.
const THICK: f32 = 8.0;
/// Шаг, с которым проверяется, свободно ли место.
const STEP: f32 = 2.0;
/// Перед домом 9 на улице Ленина, с юга на север. У него два хозяина, и у каждого свой вход.
const LENINA: [Piece; 4] = [Piece::Gate, Piece::Wicket, Piece::Lenina9, Piece::Wicket];
/// От южного конца этой линии до столба на меже двух хозяев: он напротив стыка половин дома.
const LENINA_JOINT: f32 = 256.0;

impl Piece {
    /// Между серединами столбов.
    fn long(self) -> i32 {
        match self {
            Self::Solid(Module::Short) | Self::Wicket => 32,
            Self::Solid(Module::Fence) => 48,
            Self::Gate => 80,
            Self::Lenina9 => 252,
        }
    }
}

/// Двор: дома и место вдоль линии забора.
struct Yard {
    homes: Vec<Site>,
    low: f32,
    high: f32,
    /// Как далеко за линию уходит дальняя стена.
    deep: f32,
}

/// Сторона улицы: линия забора и куда от неё двор.
#[derive(Clone)]
struct Front {
    line: Line,
    side: f32,
}

/// Соседи, у которых забор общий. Границ на одну больше, чем дворов.
struct Row {
    yards: Vec<Yard>,
    borders: Vec<f32>,
    front: usize,
}

impl Front {
    fn out(&self, along: f32) -> Vec2 {
        self.line.way(along).perp() * self.side
    }

    /// Место на линии на `far` южнее.
    fn south(&self, along: f32, far: f32) -> f32 {
        along - far * self.line.way(along).y.signum()
    }

    /// Можно ли здесь поставить забор: не на дороге и не за краем карты.
    fn is_open(&self, along: f32) -> bool {
        is_grass(self.line.at(along))
    }
}

/// Линии заборов по обеим сторонам каждой улицы.
static FRONTS: LazyLock<Vec<Front>> = LazyLock::new(|| {
    line::streets(&PLAN.ways)
        .iter()
        .flat_map(|street| {
            [1.0, -1.0].map(|side| Front {
                line: street.beside(side, FRONT),
                side,
            })
        })
        .collect()
});

/// Поворот дома, который стоит вдоль своей улицы. `None` — улицы рядом нет.
pub(super) fn along_street(middle: Vec2) -> Option<i32> {
    let near = FRONTS.iter().filter_map(|front| {
        let along = front.line.nearest(middle);
        let from = middle - front.line.at(along);
        let is_behind = from.dot(front.out(along)) > -FRONT / 2.0;
        (is_behind && from.length() < DEEPEST - FRONT)
            .then(|| (from.length(), axis(front.line.way(along)).1))
    });
    let near = near.min_by(|one, other| one.0.total_cmp(&other.0));
    near.map(|(_, turn)| turn)
}

/// Сколько от забора до середины квартала: за ней дворы соседней улицы.
fn to_middle(front: &Front, along: f32) -> Option<f32> {
    let (from, out) = (front.line.at(along), front.out(along));
    let crossings = FRONTS.iter().flat_map(|other| {
        other.line.points.windows(2).filter_map(move |ends| {
            let way = ends[1] - ends[0];
            let facing = way.normalize().perp() * other.side;
            let cross = out.perp_dot(way);
            let away = (ends[0] - from).perp_dot(way) / cross;
            let part = (ends[0] - from).perp_dot(out) / cross;
            (facing.dot(out) < -0.9 && away > 0.0 && (0.0..=1.0).contains(&part)).then_some(away)
        })
    });
    crossings
        .min_by(f32::total_cmp)
        .map(|away| away / 2.0)
        .filter(|half| *half < MIDDLE)
}

fn is_grass(plan: Vec2) -> bool {
    from_middle(plan) < 0.98
        && is_town(plan)
        && matches!(PLAN.cover(plan), Cover::Wild | Cover::Lawn | Cover::Lot)
}

/// Дома по сторонам улиц, вдоль каждой по порядку.
fn yards(homes: &[Site], fronts: &[Front]) -> Vec<Vec<Yard>> {
    let mut all: Vec<Vec<Yard>> = fronts.iter().map(|_| Vec::new()).collect();
    for home in homes {
        let middle = home.footing().middle;
        // Ближе всего та линия, за которой дом и стоит.
        let near = fronts.iter().enumerate().filter_map(|(index, front)| {
            let along = front.line.nearest(middle);
            let from = middle - front.line.at(along);
            let is_behind = from.dot(front.out(along)) > -FRONT / 2.0;
            let away = from.length();
            (is_behind && away < DEEPEST - FRONT).then_some((away, index))
        });
        let Some((_, index)) = near.min_by(|one, other| one.0.total_cmp(&other.0)) else {
            continue;
        };
        let front = &fronts[index];
        let corners = home.footing().corners();
        let places = corners.map(|corner| front.line.nearest(corner));
        let deep = corners.iter().zip(places).map(|(corner, along)| {
            let from = *corner - front.line.at(along);
            from.dot(front.out(along))
        });
        all[index].push(Yard {
            homes: vec![*home],
            low: places.into_iter().fold(f32::MAX, f32::min),
            high: places.into_iter().fold(f32::MIN, f32::max),
            deep: deep.fold(0.0, f32::max),
        });
    }
    for yards in &mut all {
        yards.sort_by(|one, other| one.low.total_cmp(&other.low));
        // Дома друг за другом стоят в одном дворе.
        let mut whole: Vec<Yard> = Vec::new();
        for yard in std::mem::take(yards) {
            match whole.last_mut() {
                Some(last) if yard.low < last.high - THICK => {
                    last.homes.extend(yard.homes);
                    last.high = last.high.max(yard.high);
                    last.deep = last.deep.max(yard.deep);
                }
                _ => whole.push(yard),
            }
        }
        *yards = whole;
    }
    all
}

/// Край двора, рядом с которым соседа нет: до дороги или на `BESIDE` от дома.
fn open_end(front: &Front, from: f32, way: f32, deep: f32) -> f32 {
    let is_free = |along: f32| {
        let (start, out) = (front.line.at(along), front.out(along));
        let mut steps = (0..=(deep / 16.0) as i32).map(|step| start + out * step as f32 * 16.0);
        steps.all(is_grass)
    };
    let steps = (1..=(BESIDE / 4.0) as i32).map(|step| from + way * step as f32 * 4.0);
    steps
        .take_while(|along| is_free(*along))
        .last()
        .unwrap_or(from)
}

fn rows(yards: Vec<Yard>, index: usize, front: &Front) -> Vec<Row> {
    let mut groups: Vec<Vec<Yard>> = Vec::new();
    for yard in yards {
        let is_next = groups
            .last()
            .and_then(|group| group.last())
            .is_some_and(|last| {
                let steps = ((yard.low - last.high) / 8.0).max(0.0) as i32;
                yard.low - last.high < APART
                    && (0..=steps).all(|step| front.is_open(last.high + step as f32 * 8.0))
            });
        match groups.last_mut() {
            Some(group) if is_next => group.push(yard),
            _ => groups.push(vec![yard]),
        }
    }
    let row = |yards: Vec<Yard>| {
        let (first, last) = (&yards[0], &yards[yards.len() - 1]);
        let start = open_end(front, first.low, -1.0, first.deep);
        let end = open_end(front, last.high, 1.0, last.deep);
        let between = yards
            .windows(2)
            .map(|pair| (pair[0].high + pair[1].low) / 2.0);
        let mut borders: Vec<_> = [start].into_iter().chain(between).chain([end]).collect();
        // Звенья складываются без остатка, если дворы кратны шагу.
        let count = borders.len();
        for border in &mut borders[1..count - 1] {
            *border = start + ((*border - start) / UNIT as f32).round() * UNIT as f32;
        }
        if let Some(index) = yards.iter().position(is_lenina) {
            // Столб на меже стоит напротив стыка половин дома, а он посередине.
            let long = LENINA.iter().map(|piece| piece.long()).sum::<i32>() as f32;
            let home = yards[index].homes.iter().find(|home| is_lenina_home(home));
            let joint = home.map_or(0.0, |home| front.line.nearest(home.footing().middle));
            let south = front.south(joint, LENINA_JOINT);
            let north = front.south(joint, LENINA_JOINT - long);
            borders[index] = south.min(north);
            borders[index + 1] = south.max(north);
        }
        Row {
            yards,
            borders,
            front: index,
        }
    };
    groups.into_iter().map(row).collect()
}

fn is_lenina(yard: &Yard) -> bool {
    yard.homes.iter().any(is_lenina_home)
}

fn is_lenina_home(home: &Site) -> bool {
    matches!(home.building, Building::Town(Home::Lenina9, _))
}

/// Глухие звенья на `long` точек. Из 32 и 48 складывается любая длина от 32, кратная 16.
fn solid(long: i32) -> Vec<Piece> {
    let (whole, rest) = (long / 48, long % 48);
    let (fences, shorts) = match rest {
        0 => (whole, 0),
        16 => (whole - 1, 2),
        _ => (whole, 1),
    };
    let fences = (0..fences.max(0)).map(|_| Piece::Solid(Module::Fence));
    let shorts = (0..shorts).map(|_| Piece::Solid(Module::Short));
    fences.chain(shorts).collect()
}

/// Звенья на отрезке любой длины от 32, по порядку, и где каждое начинается. Остаток прячется:
/// одно глухое звено заходит за соседнее. `None` — проёмам `ways` здесь места нет.
/// Где они встанут, решает `luck`.
fn layout(long: f32, ways: &[Piece], luck: u32) -> Option<Vec<(f32, Piece)>> {
    let whole = ((long - 0.5) / UNIT as f32).ceil() as i32 * UNIT;
    let spare = whole - ways.iter().map(|piece| piece.long()).sum::<i32>();
    let places: Vec<_> = (0..=spare.max(-1) / UNIT)
        .map(|step| step * UNIT)
        .filter(|left| [*left, spare - left].iter().all(|part| *part != UNIT))
        .collect();
    if spare < 0 || places.is_empty() {
        return None;
    }
    let left = places[luck as usize % places.len()];
    let mut pieces = solid(left);
    pieces.extend(ways);
    pieces.extend(solid(spare - left));
    let extra = whole as f32 - long;
    if extra > 0.5 && pieces.len() == 1 {
        pieces = vec![Piece::Solid(Module::Short); 2];
    }
    let sum: i32 = pieces.iter().map(|piece| piece.long()).sum();
    let extra = (sum as f32 - long).max(0.0);
    let is_solid = |piece: &Piece| matches!(piece, Piece::Solid(_));
    let joint = pieces.windows(2).position(|pair| pair.iter().all(is_solid));
    if extra > 0.5 && joint.is_none() {
        return None;
    }
    let mut passed = 0.0;
    let mut placed = Vec::new();
    for (index, piece) in pieces.into_iter().enumerate() {
        if extra > 0.5 && joint == Some(index.wrapping_sub(1)) {
            passed -= extra;
        }
        placed.push((passed, piece));
        passed += piece.long() as f32;
    }
    Some(placed)
}

/// Отрезок забора. `inside` — куда от него двор.
#[derive(Clone, Copy)]
struct Run {
    from: Vec2,
    to: Vec2,
    inside: Vec2,
}

impl Run {
    fn long(&self) -> f32 {
        self.from.distance(self.to)
    }

    fn way(&self) -> Vec2 {
        (self.to - self.from).normalize()
    }

    fn cut(&self, from: f32, to: f32) -> Self {
        let way = self.way();
        Self {
            from: self.from + way * from,
            to: self.from + way * to,
            ..*self
        }
    }

    fn footing(&self) -> Footing {
        let turn = self.way().to_angle().to_degrees().round() as i32;
        let size = Vec2::new(self.long() + THICK, THICK);
        Footing::around(self.from.midpoint(self.to), size, turn)
    }

    /// Свободные части: где нет ни домов, ни дорог, ни чужих дворов.
    fn free(&self, built: &[Footing], taken: &[Footing]) -> Vec<Run> {
        if self.long() < 1.0 {
            return Vec::new();
        }
        let whole = self.footing();
        let near = |others: &[Footing], gap: f32| -> Vec<Footing> {
            let others = others.iter().copied();
            others.filter(|other| other.meets(&whole, gap)).collect()
        };
        let (built, taken) = (near(built, GAP), near(taken, 0.0));
        let (way, turn) = (
            self.way(),
            self.way().to_angle().to_degrees().round() as i32,
        );
        let is_free = |along: f32| {
            let plan = self.from + way * along;
            let own = Footing::around(plan, Vec2::new(STEP, THICK), turn);
            // Столбы толще звена, и тротуар бывает сбоку от них.
            let (ahead, side) = (way * 6.0, way.perp() * 6.0);
            [ahead + side, ahead - side, side - ahead, -ahead - side]
                .into_iter()
                .all(|shift| is_grass(plan + shift))
                && !built.iter().any(|other| other.meets(&own, GAP))
                && !taken.iter().any(|other| other.is_near(plan, 0.0))
        };
        let count = (self.long() / STEP).ceil() as i32;
        let place = |step: i32| (step as f32 * STEP).min(self.long());
        let mut parts = Vec::new();
        let mut start = None;
        for step in 0..=count + 1 {
            let is_free = step <= count && is_free(place(step));
            match start {
                None if is_free => start = Some(place(step)),
                Some(from) if !is_free => {
                    let to = place(step - 1);
                    if to - from >= SHORTEST {
                        parts.push(self.cut(from, to));
                    }
                    start = None;
                }
                _ => {}
            }
        }
        parts
    }

    fn put(&self, kit: Kit, pieces: &[(f32, Piece)]) -> Vec<Site> {
        let way = self.way();
        let put = |(from, piece): &(f32, Piece)| {
            let start = self.from + way * *from;
            self.site(kit, *piece, start, start + way * piece.long() as f32)
        };
        pieces.iter().map(put).collect()
    }

    /// Звено между двумя столбами.
    fn site(&self, kit: Kit, piece: Piece, from: Vec2, to: Vec2) -> Site {
        let (is_north, turn) = axis(to - from);
        let building = match piece {
            Piece::Solid(module) => Building::YardFence(kit, module, is_north),
            Piece::Lenina9 => Building::Lenina9Fence,
            Piece::Wicket | Piece::Gate => {
                let east = Vec2::from_angle((turn as f32).to_radians());
                let opens = if is_north { -east } else { east.perp() };
                Building::YardGate(Gateway {
                    kit,
                    is_wide: piece == Piece::Gate,
                    is_north,
                    is_flipped: opens.dot(self.inside) < 0.0,
                    is_open: false,
                })
            }
        };
        stretched(building, from, to, turn)
    }

    /// Глухой забор везде, где он помещается.
    fn fill(&self, kit: Kit, built: &[Footing], taken: &[Footing]) -> Vec<Site> {
        let parts = self.free(built, taken).into_iter();
        parts
            .filter_map(|part| Some(part.put(kit, &layout(part.long(), &[], 0)?)))
            .flatten()
            .collect()
    }
}

/// Тянется ли отрезок на север, а не на восток, и на сколько градусов он повёрнут от этой оси.
pub(super) fn axis(way: Vec2) -> (bool, i32) {
    let degrees = way.to_angle().to_degrees().round() as i32;
    let turn = (degrees + 45).rem_euclid(90) - 45;
    ((degrees - turn).rem_euclid(180) == 90, turn)
}

/// Постройка, которая стоит посередине между двумя точками плана.
fn stretched(building: Building, from: Vec2, to: Vec2, turn: i32) -> Site {
    let size = building.size();
    let at = (from.midpoint(to) - size.as_vec2() / 2.0)
        .round()
        .as_ivec2();
    let corners = Footing::new(at, size, turn).corners();
    let low = corners.map(relief::natural).into_iter();
    Site {
        building,
        at,
        size,
        turn,
        level: low.fold(f32::MAX, f32::min).floor() as i32,
    }
}

/// `homes` — дома с участками, `built` — всё, что уже стоит.
pub(super) fn fences(homes: &[Site], built: &[Footing]) -> Vec<Site> {
    let fronts = &*FRONTS;
    let yards = yards(homes, fronts).into_iter().enumerate();
    let mut rows: Vec<_> = yards
        .flat_map(|(index, yards)| rows(yards, index, &fronts[index]))
        .collect();
    // Длинный ряд важнее: короткий за углом кончается у его забора.
    rows.sort_by_key(|row| -(row.yards.len() as i32));
    let mut placed = Vec::new();
    let mut taken = Vec::new();
    let mut kits = Vec::new();
    for row in &rows {
        let front = &fronts[row.front];
        let own: Vec<_> = row.yards.iter().flat_map(|yard| &yard.homes).collect();
        let others = homes
            .iter()
            .filter(|home| own.iter().all(|own| own.at != home.at));
        let others: Vec<_> = others.map(|home| home.footing()).collect();
        let (sites, yards) = fenced(row, front, built, &others, &taken, &mut kits);
        placed.extend(sites);
        taken.extend(yards);
    }
    placed
}

/// Забор ряда и земля его дворов. `others` — дома других рядов.
fn fenced(
    row: &Row,
    front: &Front,
    built: &[Footing],
    others: &[Footing],
    taken: &[Footing],
    kits: &mut Vec<(Kit, Vec2)>,
) -> (Vec<Site>, Vec<Footing>) {
    let corner = |along: f32, deep: f32| front.line.at(along) + front.out(along) * deep;
    let back = |borders: &[f32], deeps: [f32; 2]| Run {
        from: corner(borders[0], deeps[0]),
        to: corner(borders[1], deeps[1]),
        inside: -front.out(borders[0]),
    };
    let land = |borders: &[f32], deeps: [f32; 2]| {
        let middle = (borders[0] + borders[1]) / 2.0;
        let deep = (deeps[0] + deeps[1]) / 2.0;
        let size = Vec2::new(back(borders, deeps).long(), deep);
        let angle = front.line.way(middle).to_angle();
        let turn = angle.to_degrees().round() as i32;
        Footing::around(corner(middle, deep / 2.0), size, turn)
    };
    // Где середины квартала нет, задняя линия у всех соседей общая, на той глубине, где ей меньше всего мешают.
    let far = row
        .yards
        .iter()
        .fold(0.0_f32, |far, yard| far.max(yard.deep));
    let deeps = BEHIND.map(|behind| ((far + behind) / UNIT as f32).round() * UNIT as f32);
    let open = |deep: f32| {
        let runs = row.borders.windows(2);
        let parts = runs.flat_map(|borders| back(borders, [deep; 2]).free(built, taken));
        parts.map(|part| part.long()).sum::<f32>()
    };
    let deep = deeps
        .into_iter()
        .rev()
        .max_by(|one, other| open(*one).total_cmp(&open(*other)))
        .expect("глубины перечислены");
    // У края карты или за дорогой задний забор не встанет, тогда двор мельче.
    let is_open = |borders: &[f32], deeps: [f32; 2]| {
        let back = back(borders, deeps);
        let parts = back.free(built, &[]);
        parts.iter().map(Run::long).sum::<f32>() > back.long() * 0.7
    };
    // До середины квартала двор доходит, если не заберёт чужой дом.
    let halves: Vec<_> = row
        .borders
        .iter()
        .map(|along| to_middle(front, *along))
        .collect();
    let ends = row.borders.windows(2).zip(halves.windows(2));
    let deeps: Vec<[f32; 2]> = ends
        .zip(&row.yards)
        .map(|((borders, halves), yard)| match halves {
            [Some(one), Some(other)]
                if one.min(*other) > yard.deep + THICK
                    && is_open(borders, [*one, *other])
                    && !others
                        .iter()
                        .any(|home| home.meets(&land(borders, [*one, *other]), GAP)) =>
            {
                [*one, *other]
            }
            _ => [deep; 2],
        })
        .collect();

    let mut sites = Vec::new();
    let mut yards = Vec::new();
    let mut last = None;
    for (index, (yard, borders)) in row.yards.iter().zip(row.borders.windows(2)).enumerate() {
        let [from, to] = [borders[0], borders[1]];
        let middle = corner((from + to) / 2.0, 0.0);
        let luck = |salt| hash(0, salt, yard.homes[0].at);
        let own = is_lenina(yard);
        let kit = if own {
            Kit::Lenina
        } else {
            kit(middle, kits, luck(192))
        };
        kits.push((kit, middle));
        let nodes = front.line.nodes(from, to);
        let runs = nodes.windows(2).map(|ends| Run {
            from: corner(ends[0], 0.0),
            to: corner(ends[1], 0.0),
            inside: front.out(ends[0]),
        });
        let mut parts: Vec<_> = runs.flat_map(|run| run.free(built, taken)).collect();
        // Проёмы — в самой длинной части.
        parts.sort_by(|one, other| other.long().total_cmp(&one.long()));
        if own && let [whole] = parts[..] {
            sites.extend(lenina_front(&whole));
            parts.clear();
        }
        let mut is_closed = true;
        for part in parts {
            let gates = is_closed
                .then(|| with_gates(&part, kit, built, &luck))
                .flatten();
            is_closed &= gates.is_none();
            sites.extend(gates.unwrap_or_else(|| {
                let pieces = layout(part.long(), &[], 0).unwrap_or_default();
                part.put(kit, &pieces)
            }));
        }
        // Перегородка общая, она от того двора, который левее.
        let side = |along: f32, deep: f32| Run {
            from: corner(along, 0.0),
            to: corner(along, deep),
            inside: front.line.way(along),
        };
        if last.is_none() {
            sites.extend(side(from, deeps[index][0]).fill(kit, built, taken));
        }
        last = Some(kit);
        let next = deeps.get(index + 1).map_or(0.0, |next| next[0]);
        sites.extend(side(to, deeps[index][1].max(next)).fill(kit, built, taken));
        if own {
            let joint = if front.line.way(from).y > 0.0 {
                from + LENINA_JOINT
            } else {
                to - LENINA_JOINT
            };
            let deep = (deeps[index][0] + deeps[index][1]) / 2.0;
            sites.extend(side(joint, deep).fill(kit, built, taken));
        }
        // Забор, который уже поставили соседи с другой улицы, второй раз не нужен.
        let common: Vec<_> = taken.iter().map(|land| land.wider(COMMON)).collect();
        sites.extend(back(borders, deeps[index]).fill(kit, built, &common));
        yards.push(land(borders, deeps[index]));
    }
    (sites, yards)
}

/// Часть передней линии с калиткой, а если помещаются, и с воротами: створкам нужно место во дворе.
fn with_gates(
    part: &Run,
    kit: Kit,
    built: &[Footing],
    luck: &impl Fn(u32) -> u32,
) -> Option<Vec<Site>> {
    const TRIES: u32 = 24;
    let both = match luck(193).is_multiple_of(2) {
        true => [Piece::Wicket, Piece::Gate],
        false => [Piece::Gate, Piece::Wicket],
    };
    let sets: [&[Piece]; 3] = [&both, &[Piece::Wicket], &[Piece::Gate]];
    sets.into_iter().find_map(|ways| {
        (0..TRIES).find_map(|step| {
            let pieces = layout(part.long(), ways, luck(194).wrapping_add(step))?;
            let sites = part.put(kit, &pieces);
            let opens = |site: &Site| {
                let open = site.opened().map(|open| open.footing());
                open.is_none_or(|open| !built.iter().any(|other| other.meets(&open, ROOM)))
            };
            sites.iter().all(opens).then_some(sites)
        })
    })
}

fn lenina_front(whole: &Run) -> Vec<Site> {
    let run = if whole.way().y > 0.0 {
        *whole
    } else {
        Run {
            from: whole.to,
            to: whole.from,
            ..*whole
        }
    };
    let mut from = 0.0;
    let pieces = LENINA.map(|piece| {
        let start = from;
        from += piece.long() as f32;
        (start, piece)
    });
    run.put(Kit::Lenina, &pieces)
}

/// Комплект, которого нет у близких соседей.
fn kit(place: Vec2, kits: &[(Kit, Vec2)], luck: u32) -> Kit {
    let order = (0..KITS.len()).map(|step| KITS[(luck as usize + step) % KITS.len()]);
    let nearest = |kit: Kit| {
        let same = kits.iter().filter(move |(other, _)| *other == kit);
        let away = same.map(|(_, near)| near.distance(place));
        away.fold(SAME_NEAR, f32::min)
    };
    // При равенстве берётся последний, поэтому порядок решает удача.
    let best = order.max_by(|one, other| nearest(*one).total_cmp(&nearest(*other)));
    best.expect("комплекты есть")
}

#[cfg(test)]
mod tests {
    use super::super::SITES;
    use super::*;
    use bevy::math::IVec2;

    #[test]
    fn pieces_fill_every_length() {
        let both = [Piece::Gate, Piece::Wicket];
        for long in 32..800 {
            for ways in [&[][..], &both] {
                for luck in 0..20 {
                    let Some(pieces) = layout(long as f32, ways, luck) else {
                        assert!(!ways.is_empty() && long < 230, "{long}");
                        continue;
                    };
                    let mut passed = 0.0;
                    for (index, (from, piece)) in pieces.iter().enumerate() {
                        // Без щелей, а внахлёст — только глухие звенья.
                        assert!(*from <= passed + 0.5, "{long}: {pieces:?}");
                        if *from < passed - 0.5 {
                            let pair = [pieces[index - 1].1, *piece];
                            assert!(pair.iter().all(|piece| matches!(piece, Piece::Solid(_))));
                        }
                        passed = from + piece.long() as f32;
                    }
                    assert!((passed - long as f32).abs() <= 0.5, "{long}: {pieces:?}");
                }
            }
        }
    }

    #[test]
    fn files_agree_with_the_lengths_of_pieces() {
        for kit in KITS.into_iter().chain([Kit::Lenina]) {
            for is_north in [false, true] {
                let long = |size: IVec2| {
                    if is_north {
                        (size.y, size.x)
                    } else {
                        size.into()
                    }
                };
                for module in [Module::Short, Module::Fence] {
                    let size = Building::YardFence(kit, module, is_north).size();
                    assert_eq!(long(size), (Piece::Solid(module).long() + 8, 8), "{kit:?}");
                }
                for (is_wide, piece) in [(false, Piece::Wicket), (true, Piece::Gate)] {
                    for (is_flipped, is_open) in
                        [(false, false), (true, false), (false, true), (true, true)]
                    {
                        let gate = Building::YardGate(Gateway {
                            kit,
                            is_wide,
                            is_north,
                            is_flipped,
                            is_open,
                        });
                        let (wide, deep) = long(gate.size());
                        assert_eq!(wide, piece.long() + 8, "{kit:?}");
                        assert_eq!(deep > 8, is_open, "{kit:?}");
                    }
                }
            }
        }
        assert_eq!(
            Building::Lenina9Fence.size(),
            IVec2::new(8, Piece::Lenina9.long() + 8)
        );
    }

    fn is_piece(site: &&Site) -> bool {
        matches!(
            site.building,
            Building::YardFence(..) | Building::YardGate(_) | Building::Lenina9Fence
        )
    }

    #[test]
    fn fences_are_different_and_leave_streets_open() {
        for kit in KITS {
            let is_same = |site: &&Site| matches!(site.building, Building::YardFence(other, ..) if other == kit);
            let count = SITES.iter().filter(is_same).count();
            println!("{kit:?}: {count}");
            assert!(count > 40, "{kit:?}: {count}");
        }
        for site in SITES.iter().filter(is_piece) {
            for corner in site.footing().corners() {
                let cover = PLAN.cover(corner);
                assert!(
                    matches!(cover, Cover::Wild | Cover::Lawn | Cover::Lot),
                    "{site:?}: {cover:?}"
                );
            }
        }
    }

    /// Идём вдоль 50 лет ВЛКСМ там, где дома стоят подряд: забор, калитка или стена дома есть везде.
    #[test]
    fn fence_along_the_street_is_one_line_without_holes() {
        let streets = line::streets(&PLAN.ways);
        let from = Vec2::new(-11000.0, -5740.0);
        let away = |line: &Line| line.at(line.nearest(from)).distance(from);
        let street = streets
            .iter()
            .min_by(|one, other| away(one).total_cmp(&away(other)))
            .unwrap();
        for side in [1.0, -1.0] {
            let line = street.beside(side, FRONT);
            let ends = [from, Vec2::new(-10300.0, -5630.0)].map(|end| line.nearest(end));
            let (low, high) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
            let holes = (0..=((high - low) / 4.0) as i32).filter(|step| {
                let plan = line.at(low + *step as f32 * 4.0);
                !SITES.iter().any(|site| site.is_near(plan, 2.0))
            });
            let holes: Vec<_> = holes.collect();
            assert!(holes.is_empty(), "{side}: {holes:?}");
        }
    }

    #[test]
    fn yards_have_gates_that_are_closed_at_first() {
        let gates = SITES.iter().filter_map(|site| match site.building {
            Building::YardGate(gate) => Some(gate),
            _ => None,
        });
        let gates: Vec<_> = gates.collect();
        let wide = gates.iter().filter(|gate| gate.is_wide).count();
        println!("калиток {}, ворот {wide}", gates.len() - wide);
        assert!(wide > 30 && gates.len() - wide > 60);
        assert!(gates.iter().all(|gate| !gate.is_open));
    }

    /// Заборы сверху, север вверху: `cargo test save_yards_plan -- --ignored`.
    /// Калитки красные, ворота жёлтые.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_yards_plan() {
        const DOT: i32 = 4;
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon");
        std::fs::create_dir_all(&folder).unwrap();
        let (width, height) = (3300, 1500);
        let corner = Vec2::new(-13200.0, -1600.0);
        let mut rgb = Vec::new();
        for index in 0..width * height {
            let dot = IVec2::new(index % width, -(index / width));
            let plan = corner + (dot * DOT).as_vec2();
            let sites = super::super::SITES_NEAR.at(plan).iter();
            let near = sites.filter(|site| site.is_near(plan, 0.0));
            let color = near.map(|site| match site.building {
                Building::YardGate(gate) if gate.is_wide => [230, 200, 40],
                Building::YardGate(_) => [220, 40, 40],
                Building::YardFence(..) | Building::Lenina9Fence => [20, 30, 90],
                Building::Town(..) => [200, 120, 90],
                _ => [160, 130, 120],
            });
            rgb.extend(color.min().unwrap_or(match PLAN.cover(plan) {
                Cover::Road => [120, 120, 125],
                Cover::Sidewalk | Cover::Footpath => [215, 205, 185],
                Cover::Wild | Cover::Lawn | Cover::Lot => [120, 160, 110],
                _ => [170, 165, 160],
            }));
        }
        let mut file = format!("P6 {width} {height} 255\n").into_bytes();
        file.extend(rgb);
        std::fs::write(folder.join("yards.ppm"), file).unwrap();
    }
}
