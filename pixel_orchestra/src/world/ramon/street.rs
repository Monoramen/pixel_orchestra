//! Покрытие улиц за усадьбой: асфальт с разметкой, узкий асфальт, грунт с колеями и тротуары.
//! Без ECS.
//!
//! Рисунок берётся из плоских атласов `assets/buildings/neighborhood/street/ground/`. Улицы на карте
//! идут под любым углом, поэтому тайлы не ставятся по сетке: прямой участок тайла тянется вдоль
//! середины улицы и поворачивает вместе с ней.

use std::sync::LazyLock;

use bevy::math::{IVec2, Vec2};

use super::plan::{Cover, PLAN};
use crate::art::{pixels::PixelSheet, sources::decode};

/// Чем покрыта улица, от худшего к лучшему: на перекрёстке лежит лучшее.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pavement {
    Country,
    Lane,
    Asphalt,
}

/// Клетка атласа, в точках плана, и клеток в его строке.
const TILE: f32 = 96.0;
const COLUMNS: i32 = 4;
/// Клетки атласа: площадка без разметки, улица с юга на север и она же с переходом.
const PAD: i32 = 0;
const STRAIGHT: i32 = 5;
const CROSSING: i32 = 16;
/// Ширина бордюра. Тротуар из атласа асфальта не нужен: настоящий идёт за полосой травы (`walks`).
const CURB: f32 = 3.0;
/// Полоса у края, которую нельзя сжимать: линия, бордюр или обочина.
const MARGIN: f32 = 12.0;
/// Западнее рынка улицы без имени идут между частными домами: здесь они грунтовые. Что на них
/// лежит на самом деле, на карте не сказано.
const COUNTRY: f32 = -5900.0;
/// Пешеходные переходы: у площади, храма, рынка, «Магнита» и перед улицей Ленина.
pub const CROSSINGS: [Vec2; 7] = [
    Vec2::new(-4470.0, -2762.0),
    Vec2::new(-3420.0, -2574.0),
    Vec2::new(-2900.0, -2380.0),
    Vec2::new(-4900.0, -4660.0),
    Vec2::new(-4400.0, -5330.0),
    Vec2::new(-12540.0, -5978.0),
    Vec2::new(-12700.0, -6250.0),
];

static ATLASES: LazyLock<[PixelSheet; 3]> = LazyLock::new(|| {
    macro_rules! atlas {
        ($name:literal) => {
            decode(include_bytes!(concat!(
                "../../../assets/buildings/neighborhood/street/ground/",
                $name,
                ".png"
            )))
        };
    }
    [atlas!("country"), atlas!("lane"), atlas!("asphalt")]
});

/// Сторона клетки у атласов дорожек и прямой участок с юга на север в них.
const SLAB: i32 = 32;
const ALONG: IVec2 = IVec2::new(SLAB, SLAB);

/// Плиты тротуара и протоптанная земля.
static WALKS: LazyLock<[PixelSheet; 2]> = LazyLock::new(|| {
    [
        decode(include_bytes!(
            "../../../assets/buildings/neighborhood/street/ground/pavers.png"
        )),
        decode(include_bytes!(
            "../../../assets/buildings/neighborhood/street/ground/dust.png"
        )),
    ]
});

/// Цвет тротуара в точке плана. Прозрачный — трава у неровного края, `None` — его здесь нет.
pub fn walk_color(plan: Vec2) -> Option<[u8; 4]> {
    let places = PLAN.walks(plan).map(|segment| {
        let long = segment.from.distance(segment.to);
        let way = (segment.to - segment.from) / long;
        let along = (plan - segment.from).dot(way);
        let from = plan - segment.from - way * along.clamp(0.0, long);
        let aside = from.length().copysign(way.perp_dot(from));
        (segment, aside, segment.passed + along)
    });
    let (segment, aside, along) =
        places.min_by(|(_, one, _), (_, other, _)| one.abs().total_cmp(&other.abs()))?;
    if aside.abs() >= segment.half {
        return None;
    }
    let sheet = &WALKS[usize::from(segment.cover == Cover::Footpath)];
    let place = Vec2::new(SLAB as f32 / 2.0 + aside, along.rem_euclid(SLAB as f32));
    let at = ALONG
        + place
            .floor()
            .as_ivec2()
            .clamp(IVec2::ZERO, IVec2::splat(SLAB - 1));
    let start = (at.y as usize * sheet.width + at.x as usize) * 4;
    Some(std::array::from_fn(|part| sheet.rgba[start + part]))
}

impl Pavement {
    /// Покрытие дороги с карты или `None`, если она шире улиц: площадь рисуется иначе.
    pub fn of(points: &[Vec2], half: f32, has_name: bool) -> Option<Self> {
        match half {
            _ if half > 27.0 => None,
            _ if has_name && half > 20.0 => Some(Self::Asphalt),
            _ if half > 20.0 && points.iter().all(|point| point.x < COUNTRY) => Some(Self::Country),
            _ => Some(Self::Lane),
        }
    }

    pub fn curb(self) -> f32 {
        if self == Self::Asphalt { CURB } else { 0.0 }
    }

    /// Сколько в атласе от середины улицы до края проезжей части.
    fn edge(self) -> f32 {
        match self {
            Self::Country => 31.0,
            Self::Lane => 37.0,
            Self::Asphalt => 33.0,
        }
    }

    fn dot(self, cell: i32, place: IVec2) -> [u8; 4] {
        let sheet = &ATLASES[self as usize];
        let side = TILE as i32;
        let place = place.clamp(IVec2::ZERO, IVec2::splat(side - 1));
        let at = IVec2::new(cell % COLUMNS, cell / COLUMNS) * side + place;
        let start = (at.y as usize * sheet.width + at.x as usize) * 4;
        std::array::from_fn(|part| sheet.rgba[start + part])
    }

    /// Точка прямой улицы: `aside` — от середины вбок, `along` — вдоль неё.
    fn straight(self, half: f32, aside: f32, along: f32, crossing: Option<f32>) -> [u8; 4] {
        // Улицы на карте уже тайла: пропадает часть ровного асфальта перед краем.
        let away = aside.abs();
        let away = if away < half - MARGIN {
            away
        } else {
            away - half + self.edge()
        };
        let x = TILE / 2.0 + away.copysign(aside);
        let (cell, along) = match crossing {
            Some(from) if self == Self::Asphalt && from.abs() < TILE / 2.0 => {
                (CROSSING, from + TILE / 2.0)
            }
            _ => (STRAIGHT, along.rem_euclid(TILE)),
        };
        self.dot(cell, Vec2::new(x, along).floor().as_ivec2())
    }

    /// Перекрёсток: ни разметки, ни бордюра.
    fn plain(self, plan: Vec2) -> [u8; 4] {
        let place = plan.floor().as_ivec2().rem_euclid(IVec2::splat(48));
        self.dot(PAD, place + 24)
    }
}

/// Улица у точки плана.
#[derive(Debug, Clone, Copy)]
struct Near {
    pavement: Pavement,
    half: f32,
    way: usize,
    /// От середины вбок, со знаком, и от начала улицы вдоль неё.
    aside: f32,
    along: f32,
    /// Улица уже кончилась: это её круглый край.
    is_past: bool,
    crossing: Option<f32>,
}

fn nearest(plan: Vec2) -> Vec<Near> {
    let mut found: Vec<Near> = Vec::new();
    for segment in PLAN.streets(plan) {
        let Some(pavement) = segment.pavement else {
            continue;
        };
        let long = segment.from.distance(segment.to);
        let way = (segment.to - segment.from) / long;
        let along = (plan - segment.from).dot(way);
        let from = plan - segment.from - way * along.clamp(0.0, long);
        let away = from.length();
        if away >= segment.half + pavement.curb() {
            continue;
        }
        let crossings = CROSSINGS.iter().filter_map(|place| {
            let on_way = (*place - segment.from).dot(way);
            let aside = (*place - segment.from).perp_dot(way).abs();
            let is_here = (0.0..long).contains(&on_way) && aside < segment.half;
            is_here.then_some(along - on_way)
        });
        let near = Near {
            pavement,
            half: segment.half,
            way: segment.way,
            aside: away.copysign(way.perp_dot(from)),
            along: segment.passed + along,
            is_past: segment.ends[0] && along < 0.0 || segment.ends[1] && along > long,
            crossing: crossings.min_by(|one, other| one.abs().total_cmp(&other.abs())),
        };
        match found.iter_mut().find(|other| other.way == near.way) {
            Some(other) if other.aside.abs() > away => *other = near,
            Some(_) => {}
            None => found.push(near),
        }
    }
    found
}

/// Цвет улицы в точке плана без света. Прозрачный — трава у неровного края, `None` — улицы нет.
pub fn color(plan: Vec2) -> Option<[u8; 4]> {
    let near = nearest(plan);
    let draw = |near: &Near| {
        let Near {
            pavement,
            half,
            aside,
            along,
            crossing,
            ..
        } = *near;
        pavement.straight(half, aside, along, crossing)
    };
    let is_on_road = |near: &&Near| near.aside.abs() < near.half;
    let roads: Vec<_> = near.iter().filter(is_on_road).collect();
    if roads.is_empty() {
        let closest = near
            .iter()
            .min_by(|one, other| one.aside.abs().total_cmp(&other.aside.abs()));
        return closest.map(draw);
    }
    // Улица на карте бывает разрезана на части: за концом одной рисунок продолжает другая.
    let going: Vec<_> = roads.iter().filter(|near| !near.is_past).collect();
    match going[..] {
        [] => roads
            .iter()
            .max_by_key(|near| near.pavement)
            .map(|near| draw(near)),
        [near] => Some(draw(near)),
        _ => {
            let best = going.iter().map(|near| near.pavement).max();
            best.map(|best| best.plain(plan))
        }
    }
}

/// Сколько от точки до ближайшей другой улицы, если она ближе клетки атласа.
pub fn is_by_junction(plan: Vec2, way: &[Vec2], gap: f32) -> bool {
    let others = PLAN.ways.iter().filter(|other| other.points != way);
    others
        .flat_map(|other| other.points.windows(2).map(|ends| (other.half, ends)))
        .any(|(half, ends)| {
            let along = ends[1] - ends[0];
            let part = ((plan - ends[0]).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            plan.distance(ends[0] + along * part) < half + gap
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::ramon::plan::Cover;

    #[test]
    fn named_streets_have_asphalt_marks_and_curbs() {
        let lenina = PLAN
            .ways
            .iter()
            .find(|way| way.points[0] == Vec2::new(-12738.0, -6010.0) && way.points.len() > 3)
            .unwrap();
        assert_eq!(lenina.pavement, Pavement::Asphalt);
        let (from, to) = (lenina.points[0], lenina.points[1]);
        let (middle, way) = (from.midpoint(to), (to - from).normalize());
        for side in [-1.0, 1.0] {
            let at = |away: f32| PLAN.cover(middle + way.perp() * away * side);
            assert_eq!(
                [at(10.0), at(28.0), at(44.0)],
                [Cover::Road, Cover::Sidewalk, Cover::Wild]
            );
        }
        for kind in [Pavement::Country, Pavement::Lane, Pavement::Asphalt] {
            assert!(PLAN.ways.iter().any(|way| way.pavement == kind), "{kind:?}");
        }
    }

    #[test]
    fn every_crossing_lies_on_an_asphalt_street_away_from_junctions() {
        for place in CROSSINGS {
            let near = nearest(place);
            assert_eq!(near.len(), 1, "{place}: {near:?}");
            assert_eq!(near[0].pavement, Pavement::Asphalt, "{place}");
            assert!(
                near[0].crossing.is_some_and(|from| from.abs() < 1.0),
                "{place}"
            );
        }
    }
}
