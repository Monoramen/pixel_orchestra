//! Высоты усадьбы: склон по данным высот, а на нём террасы, лестницы и цоколи домов. Без ECS.
//!
//! Склон взят из открытых тайлов Terrain Tiles в том же масштабе, что и план. Откуда что и что
//! придумано — в `docs/Ramon.md`.
//!
//! Карта мира остаётся картой экрана: точка на высоте рисуется выше на столько же точек.
//! Поэтому для каждой точки экрана ищется земля, которую видит зритель, а то, что закрыто
//! краем террасы, на карту не попадает вовсе.

use std::sync::LazyLock;

use bevy::math::Vec2;

use super::{
    bridge,
    plan::{Near, PLAN},
    stairs,
};
use crate::world::iso::{to_plan, to_screen};

/// Ровный двор: земля сглажена до нуля внутри и за `YARD_EDGE` точек переходит в склон.
const YARD: (Vec2, Vec2) = (Vec2::new(-130.0, 60.0), Vec2::new(440.0, 860.0));
const YARD_EDGE: f32 = 160.0;
/// Глубина ступени.
pub const TREAD: f32 = 8.0;
/// Соседние места с такой разницей высот — уже обрыв, а не лестница.
const CLIFF: f32 = 24.0;
/// Тело не поднимается над склоном выше.
const TALLEST: f32 = 160.0;

/// Террасы за дворцом и лестница между ними.
pub const UPPER: (Vec2, Vec2) = (Vec2::new(-18.0, 560.0), Vec2::new(360.0, 1016.0));
/// С севера к нижней террасе по оси дворца примыкает грот, см. `stairs`.
pub const LOWER: (Vec2, Vec2) = (Vec2::new(-18.0, 1080.0), Vec2::new(290.0, 1190.0));
pub const LOWER_LEVEL: f32 = -18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Terrace,
    Stair,
    /// Цоколь под домом: на склоне он выравнивает землю.
    Plinth,
}

/// Тело на склоне: прямоугольник с ровным или наклонным верхом.
#[derive(Debug, Clone, Copy)]
pub struct Solid {
    pub kind: Kind,
    pub low: Vec2,
    pub high: Vec2,
    /// Высота верха у юго-западного угла и на сколько он падает за точку пути.
    pub level: f32,
    pub fall: Vec2,
    /// На сколько срезаны углы: цоколь башни восьмигранный. Верх у такого тела ровный.
    pub cut: f32,
}

impl Solid {
    fn contains(&self, plan: Vec2) -> bool {
        plan.cmpge(self.low).all()
            && plan.cmplt(self.high).all()
            && is_inside_cut(plan, self.low, self.high, self.cut)
    }

    fn top(&self, plan: Vec2) -> f32 {
        self.level - self.fall.dot(plan - self.low)
    }

    /// Где луч зрения входит в тело: высота входа и верх над ней.
    fn hit(&self, ground: Vec2) -> Option<(f32, f32, bool)> {
        let by_east = self.high.x - ground.x;
        let by_south = ground.y - self.low.y;
        let (by_west, by_north) = (ground.x - self.low.x, self.high.y - ground.y);
        if by_west + by_south < self.cut || by_east + by_north < self.cut {
            return None;
        }
        // Срезанные углы на юго-востоке и на северо-западе луч проходит вдвое быстрее.
        let enter = by_east
            .min(by_south)
            .min((by_east + by_south - self.cut) / 2.0);
        let leave = (-by_west)
            .max(-by_north)
            .max((self.cut - by_west - by_north) / 2.0);
        let rate = 1.0 + self.fall.x - self.fall.y;
        let top = (self.level - self.fall.dot(ground - self.low)) / rate;
        if enter.min(top) < leave {
            return None;
        }
        if top <= enter {
            return Some((top, 0.0, false));
        }
        let place = ground + Vec2::new(enter, -enter);
        Some((enter, self.top(place) - enter, by_south < by_east))
    }
}

/// Не попадает ли место в срезанный угол прямоугольника.
pub fn is_inside_cut(plan: Vec2, low: Vec2, high: Vec2, cut: f32) -> bool {
    let near = (plan - low).min(high - plan);
    near.x + near.y >= cut
}

static SOLIDS: LazyLock<Near<Solid>> = LazyLock::new(|| {
    let mut all = terraces();
    all.extend(bridge::banks());
    all.extend(super::footprints().into_iter().map(|(low, high, cut)| {
        // Дом стоит вровень с самой высокой землёй под ним.
        let level = (0..25).map(|index| {
            let part = Vec2::new((index % 5) as f32, (index / 5) as f32) / 4.0;
            natural(low + (high - low) * part)
        });
        Solid {
            kind: Kind::Plinth,
            low,
            high,
            level: level.fold(f32::MIN, f32::max),
            fall: Vec2::ZERO,
            cut,
        }
    }));
    // Корпуса, которые стоят вплотную, — одно здание: высота у них общая.
    for index in 0..all.len() {
        let solid = all[index];
        let touching = all.iter().filter(|other| {
            let is_apart = other.low.cmpgt(solid.high).any() || solid.low.cmpgt(other.high).any();
            other.kind == Kind::Plinth && solid.kind == Kind::Plinth && !is_apart
        });
        all[index].level = touching
            .map(|other| other.level)
            .fold(solid.level, f32::max);
    }
    let mut near = Near::default();
    for solid in &all {
        near.insert(solid.low - TALLEST, solid.high + TALLEST, *solid);
    }
    near
});

fn terraces() -> Vec<Solid> {
    let flat = |(low, high), level| Solid {
        kind: Kind::Terrace,
        low,
        high,
        level,
        fall: Vec2::ZERO,
        cut: 0.0,
    };
    vec![
        flat(UPPER, 0.0),
        flat(LOWER, LOWER_LEVEL),
        Solid {
            kind: Kind::Stair,
            low: Vec2::new(LOWER.0.x, UPPER.1.y),
            high: Vec2::new(LOWER.1.x, LOWER.0.y),
            level: 0.0,
            // При уклоне один к двум ступени, уходящие от зрителя, сливаются в черту.
            // Эта лестница положе, и площадки видны.
            fall: Vec2::Y * -LOWER_LEVEL / (LOWER.0.y - UPPER.1.y),
            cut: 0.0,
        },
    ]
}

/// Тела, которые могут закрыть землю или бросить на неё тень рядом с точкой плана.
pub fn solids_near(plan: Vec2) -> &'static [Solid] {
    SOLIDS.at(plan)
}

fn smooth(part: f32) -> f32 {
    part * part * (3.0 - 2.0 * part)
}

/// Склон без построек.
pub fn natural(plan: Vec2) -> f32 {
    let away = (YARD.0 - plan).max(plan - YARD.1).max(Vec2::ZERO).length();
    let part = (away / YARD_EDGE).min(1.0);
    PLAN.height(plan) * smooth(part)
}

/// Куда и насколько круто поднимается склон.
pub fn climb(plan: Vec2) -> Vec2 {
    const STEP: f32 = 6.0;
    let along = |way: Vec2| (natural(plan + way * STEP) - natural(plan - way * STEP)) / STEP / 2.0;
    Vec2::new(along(Vec2::X), along(Vec2::Y))
}

fn solid_at(plan: Vec2) -> Option<(&'static Solid, f32)> {
    let ground = natural(plan);
    let solids = solids_near(plan).iter();
    solids
        .filter(|solid| solid.contains(plan))
        .map(|solid| (solid, solid.top(plan)))
        .filter(|(_, top)| *top > ground)
        .max_by(|one, other| one.1.total_cmp(&other.1))
}

/// Высота земли в точке плана. Ноль — двор перед дворцом.
pub fn height(plan: Vec2) -> f32 {
    let ground = bare(plan);
    stairs::floor(plan).map_or(ground, |floor| floor.max(ground))
}

/// Земля и террасы без лестниц из `stairs`.
pub fn bare(plan: Vec2) -> f32 {
    solid_at(plan).map_or_else(|| natural(plan), |(_, top)| top)
}

/// Место точки плана на экране вместе с высотой земли.
pub fn on_screen(plan: Vec2) -> Vec2 {
    to_screen(plan) + Vec2::Y * height(plan)
}

/// Вертикальная грань тела.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wall {
    pub kind: Kind,
    /// Сколько точек до верха и до земли под стеной.
    pub up: f32,
    pub down: f32,
    pub is_south: bool,
}

/// Что видно в точке экрана.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub plan: Vec2,
    pub height: f32,
    /// Стена, а не земля.
    pub wall: Option<Wall>,
}

/// Первая земля или стена на луче зрения. Луч идёт сверху вниз, на запад и на север.
pub fn seen(screen: Vec2) -> Seen {
    let ground = to_plan(screen);
    let at = |high: f32| ground + Vec2::new(high, -high);
    // Склон вдоль луча всегда положе самого луча, поэтому пересечение одно.
    let mut high = natural(ground);
    for _ in 0..8 {
        let here = natural(at(high));
        if (here - high).abs() < 0.05 {
            break;
        }
        let rate = (natural(at(high + 2.0)) - here) / 2.0 - 1.0;
        high += (here - high) / -rate.min(-0.2);
    }
    let mut wall = None;
    for solid in solids_near(at(high)) {
        let Some((hit, up, is_south)) = solid.hit(ground) else {
            continue;
        };
        if hit > high + 0.05 {
            high = hit;
            wall = (up > 1.5).then_some((solid.kind, up, is_south));
        }
    }
    for area in stairs::areas() {
        // Луч идёт на запад и на север сверху вниз, пока он над лестницей.
        let start = (area.high.x - ground.x)
            .min(ground.y - area.low.y)
            .min(area.top);
        let end = (area.low.x - ground.x)
            .max(ground.y - area.high.y)
            .max(high);
        let mut step = start;
        while step > end {
            let over = stairs::floor(at(step)).map_or(0.0, |floor| floor - step);
            if over > 0.0 {
                let is_south = start == ground.y - area.low.y;
                high = step;
                wall = (over > 1.5).then_some((Kind::Terrace, over, is_south));
                break;
            }
            step -= 0.5;
        }
    }
    let plan = at(high);
    Seen {
        plan,
        height: high,
        wall: wall.map(|(kind, up, is_south)| Wall {
            kind,
            up,
            down: high - natural(plan),
            is_south,
        }),
    }
}

/// Высота земли, которую видно в точке экрана.
pub fn height_at(screen: Vec2) -> f32 {
    seen(screen).height
}

/// Не земля, а стена или край обрыва: туда не ступить. У лестниц это решает `steps`.
pub fn is_edge(middle: Vec2) -> bool {
    const REACH: f32 = 7.0;
    let places = [
        Vec2::ZERO,
        Vec2::splat(REACH),
        Vec2::splat(-REACH),
        Vec2::new(REACH, -REACH),
        Vec2::new(-REACH, REACH),
    ];
    let seen = places.map(|shift| seen(middle + shift));
    let heights = || seen.iter().map(|seen| seen.height);
    let drop = heights().fold(f32::MIN, f32::max) - heights().fold(f32::MAX, f32::min);
    // Кромка в пару точек герою не помеха.
    drop > CLIFF
        || seen
            .iter()
            .any(|seen| seen.wall.is_some_and(|wall| wall.up + wall.down > 6.0))
}

/// Куда на экране идти, чтобы на плане шаг остался прежним: вниз по склону дорога уходит вниз.
pub fn along_ground(place: Vec2, wanted: Vec2) -> Vec2 {
    let Some(way) = to_plan(wanted).try_normalize() else {
        return wanted;
    };
    let plan = seen(place).plan;
    let climb = height(plan + way) - height(plan - way);
    // У края террасы это обрыв, а не уклон.
    if climb.abs() > 2.5 {
        return wanted;
    }
    let way = to_screen(way) + Vec2::Y * climb / 2.0;
    way.normalize_or_zero() * wanted.length()
}

/// Поверхность в точке плана.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Slope,
    Terrace,
    /// Верх цоколя: полоска вокруг дома.
    Plinth,
    /// Площадка ступени.
    Tread,
    /// Край ступени.
    Nose,
    /// Лестница или площадка из `stairs`.
    Built,
}

pub fn surface(plan: Vec2) -> Surface {
    let solid = solid_at(plan);
    let ground = solid.map_or_else(|| natural(plan), |(_, top)| top);
    if stairs::floor(plan).is_some_and(|floor| floor > ground) {
        return Surface::Built;
    }
    match solid {
        Some((solid, _)) if solid.kind == Kind::Stair => {
            let down = (plan - solid.low).dot(solid.fall.normalize()) % TREAD;
            if down >= 6.5 {
                Surface::Nose
            } else {
                Surface::Tread
            }
        }
        Some((solid, _)) if solid.kind == Kind::Terrace => Surface::Terrace,
        Some(_) => Surface::Plinth,
        None => Surface::Slope,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wing_barely_lifts_the_house_it_touches() {
        let highest = |low: Vec2, high: Vec2| {
            let parts = (0..25).map(|i| Vec2::new((i % 5) as f32, (i / 5) as f32) / 4.0);
            parts
                .map(|part| natural(low + (high - low) * part))
                .fold(f32::MIN, f32::max)
        };
        let (low, high) = (Vec2::new(-625.0, 633.0), Vec2::new(-192.0, 744.0));
        let level = height((low + high) / 2.0);
        let lift = level - highest(low, high);
        assert!((0.0..4.0).contains(&lift), "{lift}");
    }

    #[test]
    fn every_visible_place_is_found_back_from_the_screen() {
        let (mut found, mut hidden) = (0, 0);
        for x in (-1700..1700).step_by(37) {
            for y in (-3100..3300).step_by(41) {
                let plan = Vec2::new(x as f32, y as f32);
                let seen = seen(on_screen(plan));
                // То, что закрыто стеной, зритель видит ближе и выше.
                if seen.height > height(plan) + 1.0 {
                    hidden += 1;
                    continue;
                }
                assert!(seen.plan.distance(plan) < 1.5, "{plan}: {seen:?}");
                found += 1;
            }
        }
        assert!(hidden * 50 < found, "{found}, закрыто {hidden}");
    }

    #[test]
    fn plinth_of_the_tower_has_no_corners() {
        let (at, size) = (super::super::TOWER.as_vec2(), 120.0);
        let cut = super::super::Building::WaterTower.cut();
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let way = Vec2::new(x, y);
            let corner = at + way * (size / 2.0 - cut / 4.0);
            let edge = at + way * (size / 2.0 - cut / 2.0 - 2.0);
            assert_eq!(surface(corner), Surface::Slope, "{way}");
            assert_eq!(surface(edge), Surface::Plinth, "{way}");
        }
        // Всё, что видно на экране, стоит на своём месте и у срезанных углов.
        for x in (-80..80).step_by(3) {
            for y in (-80..80).step_by(3) {
                let plan = at + Vec2::new(x as f32, y as f32);
                let seen = seen(on_screen(plan));
                let is_hidden = seen.height > height(plan) + 1.0;
                assert!(
                    is_hidden || seen.plan.distance(plan) < 1.5,
                    "{plan}: {seen:?}"
                );
            }
        }
    }

    #[test]
    fn ground_is_never_steeper_than_the_line_of_sight() {
        for x in (-1900..1900).step_by(23) {
            for y in (-3400..3500).step_by(29) {
                let climb = climb(Vec2::new(x as f32, y as f32));
                assert!(climb.x - climb.y < 0.75, "{x}, {y}: {climb}");
            }
        }
    }

    #[test]
    fn terrace_wall_is_seen_from_the_east() {
        let foot = Vec2::new(LOWER.1.x, 1120.0);
        let wall = seen(to_screen(foot) + Vec2::Y * (LOWER_LEVEL - 8.0)).wall;
        assert!(
            wall.is_some_and(|wall| wall.kind == Kind::Terrace),
            "{wall:?}"
        );
    }

    #[test]
    fn arrow_leads_down_the_stairs_and_does_not_change_on_flat_ground() {
        let way = to_screen(Vec2::X).normalize();
        let flat = on_screen(Vec2::new(300.0, 500.0));
        assert!(along_ground(flat, way).distance(way) < 0.02);
        // Парадная лестница спускается на север на 15 точек за каждые 50.
        let stair = Vec2::new(136.0, 1370.0);
        let way = to_screen(Vec2::Y).normalize();
        let down = along_ground(on_screen(stair), way);
        assert!(down.y < way.y - 0.1, "{down}");
        assert!((down.length() - 1.0).abs() < 1e-4);
    }
}
