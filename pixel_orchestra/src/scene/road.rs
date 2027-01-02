//! Дорога от края парка до дворца: где стоят предметы, где останавливается герой
//! и куда ведёт огонёк. Всё в точках плана. Без ECS.

use std::sync::LazyLock;

use bevy::math::Vec2;

use super::story::Place;
use crate::world::{bench_near, on_screen};

/// Отсюда герой начинает.
pub const START: Vec2 = Vec2::new(110.0, -2370.0);
/// Столбы дальней калитки.
pub const POSTS: [Vec2; 2] = [Vec2::new(77.0, -2240.0), Vec2::new(143.0, -2256.0)];
const RING: Vec2 = Vec2::new(119.0, -1381.0);
/// Двойные фонари кольца в градусах, по ходу к дворцу: ближний и дальний слева, ближний и дальний справа.
const RING_LAMPS: [f32; 4] = [225.0, 135.0, 315.0, 45.0];
/// На каком расстоянии от середины клумбы лежат листья: фонари стоят чуть дальше.
const LEAF_FAR: f32 = 124.0;
/// Чаша цветника.
pub const BOWL: Vec2 = Vec2::new(131.0, 412.0);
/// Плита перед дворцом.
pub const SLAB: Vec2 = Vec2::new(125.0, 608.0);

/// Дорожка, по которой огонёк летит впереди героя. Клумбу он огибает слева.
const PATH: [Vec2; 19] = [
    Vec2::new(110.0, -2400.0),
    Vec2::new(110.0, -2248.0),
    Vec2::new(119.0, -1721.0),
    Vec2::new(123.0, -1506.0),
    Vec2::new(31.0, -1469.0),
    Vec2::new(-5.0, -1381.0),
    Vec2::new(31.0, -1293.0),
    Vec2::new(118.0, -1256.0),
    Vec2::new(125.0, -941.0),
    Vec2::new(130.0, -797.0),
    Vec2::new(137.0, -190.0),
    Vec2::new(137.0, -88.0),
    Vec2::new(136.0, 20.0),
    Vec2::new(134.0, 236.0),
    Vec2::new(133.0, 335.0),
    Vec2::new(56.0, 340.0),
    Vec2::new(56.0, 484.0),
    Vec2::new(129.0, 490.0),
    SLAB,
];
/// На столько точек огонёк впереди героя.
const AHEAD: f32 = 110.0;

pub fn leaf(index: usize) -> Vec2 {
    RING + Vec2::from_angle(RING_LAMPS[index].to_radians()) * LEAF_FAR
}

/// Скамья с резонатором: первая после поперечной дорожки.
pub fn bench() -> Vec2 {
    static BENCH: LazyLock<Vec2> = LazyLock::new(|| bench_near(Vec2::new(100.0, -700.0)));
    *BENCH
}

/// Четыре огня перед аркой, по одному на долю.
pub fn arch_lamp(index: usize) -> Vec2 {
    Vec2::new(136.0 + 22.0 * (index as f32 - 1.5), 52.0)
}

/// Цветы у ближнего края чаши: до, ми и соль.
pub fn flower(index: usize) -> Vec2 {
    BOWL + Vec2::new(24.0 * (index as f32 - 1.0), -42.0)
}

impl Place {
    /// Куда подойти, чтобы заняться предметом.
    pub fn stand(self) -> Vec2 {
        match self {
            Self::Gate => Vec2::new(108.0, -2278.0),
            Self::Ring => Vec2::new(118.0, -1240.0),
            Self::Alley => {
                let bench = bench();
                Vec2::new(131.5, bench.y)
            }
            Self::Arch => Vec2::new(136.0, 18.0),
            Self::Garden => Vec2::new(133.0, 338.0),
            Self::Palace => SLAB,
        }
    }
}

/// То, у чего герой может нажать действие.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// Латунный круг на столбе калитки.
    Plate(usize),
    /// Лист под фонарём кольца.
    Leaf(usize),
    /// Задание целиком.
    Panel(Place),
}

impl Spot {
    pub fn all() -> impl Iterator<Item = Self> {
        let panels = Place::ALL.into_iter().filter(|place| *place != Place::Gate);
        let plates = (0..2).map(Self::Plate);
        plates
            .chain((0..4).map(Self::Leaf))
            .chain(panels.map(Self::Panel))
    }

    pub fn place(self) -> Place {
        match self {
            Self::Plate(_) => Place::Gate,
            Self::Leaf(_) => Place::Ring,
            Self::Panel(place) => place,
        }
    }

    pub fn plan(self) -> Vec2 {
        match self {
            Self::Plate(index) => POSTS[index] + Vec2::new([14.0, -14.0][index], -20.0),
            Self::Leaf(index) => leaf(index),
            Self::Panel(place) => place.stand(),
        }
    }

    fn reach(self) -> f32 {
        match self {
            Self::Plate(_) => 30.0,
            Self::Leaf(_) => 26.0,
            Self::Panel(_) => 42.0,
        }
    }

    /// Ближайшее к герою, до чего он дотягивается.
    pub fn near(hero: Vec2) -> Option<Self> {
        Self::all()
            .map(|spot| (spot, spot.plan().distance(hero)))
            .filter(|(spot, far)| *far < spot.reach())
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(spot, _)| spot)
    }

    /// Над чем висит значок действия, в точках мира.
    pub fn sign(self) -> Vec2 {
        let (plan, up) = match self {
            Self::Plate(index) => (POSTS[index], 52.0),
            Self::Leaf(index) => (leaf(index), 24.0),
            Self::Panel(Place::Ring) => (Vec2::new(150.0, -1225.0), 34.0),
            Self::Panel(Place::Alley) => (bench(), 40.0),
            Self::Panel(Place::Arch) => (arch_lamp(1).midpoint(arch_lamp(2)), 30.0),
            Self::Panel(Place::Garden) => (flower(1), 52.0),
            Self::Panel(_) => (SLAB + Vec2::new(26.0, 18.0), 30.0),
        };
        on_screen(plan) + Vec2::Y * up
    }
}

/// Сколько точек пути пройдено до ближайшего к `plan` места дорожки.
pub fn passed(plan: Vec2) -> f32 {
    let mut before = 0.0;
    let mut best = (f32::INFINITY, 0.0);
    for ends in PATH.windows(2) {
        let way = ends[1] - ends[0];
        let part = ((plan - ends[0]).dot(way) / way.length_squared()).clamp(0.0, 1.0);
        let far = plan.distance(ends[0] + way * part);
        if far < best.0 {
            best = (far, before + way.length() * part);
        }
        before += way.length();
    }
    best.1
}

fn at(passed: f32) -> Vec2 {
    let mut left = passed.max(0.0);
    for ends in PATH.windows(2) {
        let long = ends[0].distance(ends[1]);
        if left <= long {
            return ends[0].lerp(ends[1], left / long);
        }
        left -= long;
    }
    PATH[PATH.len() - 1]
}

/// Где ждёт огонёк: чуть впереди героя по дорожке к месту, но не дальше самого места.
pub fn guide(hero: Vec2, goal: Place) -> Vec2 {
    let (now, end) = (passed(hero), passed(goal.stand()));
    if (end - now).abs() <= AHEAD {
        goal.stand()
    } else {
        at(now + AHEAD * (end - now).signum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        player::{Player, along_paths},
        world::{WorldMap, along_ground, estate_around, plan_at},
    };

    /// Ведёт героя по дорожке огонька стрелками, как это делал бы игрок. Возвращает, где он оказался.
    fn follow(player: &mut Player, map: &mut WorldMap, goal: Place) -> Vec2 {
        for frame in 0..60 * 60 {
            if frame % 30 == 0 {
                estate_around(map, player.pixel_position());
            }
            let hero = plan_at(player.ground());
            if hero.distance(goal.stand()) < 8.0 {
                break;
            }
            // Держится дорожки: углы он, как и игрок, не срезает.
            let (now, end) = (passed(hero), passed(goal.stand()));
            let next = if end - now < 30.0 {
                goal.stand()
            } else {
                at(now + 24.0)
            };
            let way = next - hero;
            // Стрелки: одна из восьми сторон плана.
            let part = (way.to_angle() / std::f32::consts::FRAC_PI_4).round();
            let arrows = Vec2::from_angle(part * std::f32::consts::FRAC_PI_4);
            let wanted = along_ground(player.ground(), along_paths(arrows));
            player.walk(map, wanted, 1.0 / 60.0);
        }
        plan_at(player.ground())
    }

    #[test]
    fn spark_leads_from_the_edge_of_the_park_to_the_palace() {
        let mut map = WorldMap::new(bevy::math::IVec2::ZERO);
        let mut player = Player::new(Vec2::ZERO);
        player.place(on_screen(START));
        for goal in Place::ALL {
            let end = follow(&mut player, &mut map, goal);
            assert!(end.distance(goal.stand()) < 12.0, "{goal:?}: {end}");
            // К остальным предметам этого места тоже можно подойти.
            for spot in Spot::all().filter(|spot| spot.place() == goal) {
                let ground = on_screen(spot.plan());
                let mut other = Player::new(Vec2::ZERO);
                other.place(ground);
                let feet = bevy::math::Rect::from_center_size(ground, Vec2::new(8.0, 4.0));
                estate_around(&mut map, ground);
                assert!(!map.is_rect_blocked(feet), "{spot:?}");
                assert_eq!(Spot::near(spot.plan()), Some(spot));
            }
        }
    }

    #[test]
    fn spark_waits_ahead_and_calls_back_when_the_place_is_passed() {
        let start = passed(START);
        let ahead = passed(guide(START, Place::Ring));
        assert!((ahead - start - AHEAD).abs() < 1.0);
        let near = Place::Arch.stand() - Vec2::Y * 30.0;
        assert_eq!(guide(near, Place::Arch), Place::Arch.stand());
        let hero = Place::Arch.stand();
        assert!(passed(guide(hero, Place::Alley)) < passed(hero));
    }
}
