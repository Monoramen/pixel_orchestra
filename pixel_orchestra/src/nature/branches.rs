//! Обломанные ветки. Ветка — две тяжёлые точки на жёстком стержне: каждый конец сам падает,
//! отскакивает и цепляется за землю, поэтому ветка кувыркается без отдельного расчёта вращения.
//! Без ECS.

use bevy::math::{IVec2, Vec2, Vec3, Vec3Swizzles};

use super::{
    Dice,
    leaves::{Bed, Walker},
};
use crate::world::tile_at;

const GRAVITY: f32 = 300.0;
const AIR: f32 = 0.7;
/// Самый длинный шаг расчёта.
const STEP_SECONDS: f32 = 1.0 / 120.0;
/// Какая часть скорости остаётся после удара о землю: вверх и вбок.
const BOUNCE: f32 = 0.38;
const GRIP: f32 = 0.65;
/// Медленнее этого конец не отскакивает, а ложится.
const SOFT: f32 = 28.0;
/// Как быстро останавливается то, что скользит по земле.
const FRICTION: f32 = 7.0;
/// Что осталось от скорости после удара о ствол, и какой высоты ствол.
const WALL_BOUNCE: f32 = 0.45;
const WALL_HEIGHT: f32 = 16.0;
/// Обе точки медленнее этого: ветка легла.
const STILL: f32 = 5.0;
/// Как далеко и с какой скорости герой задевает ветку ногами.
const KICK: Vec2 = Vec2::new(8.0, 6.0);
const KICK_SPEED: f32 = 25.0;
const RIVER_SPEED: f32 = 13.0;
const LIFE_SECONDS: f32 = 30.0;
const SEA_SECONDS: f32 = 6.0;
/// За столько секунд до конца ветка начинает исчезать.
pub const FADE_SECONDS: f32 = 2.5;
const MOST_BRANCHES: usize = 100;

#[derive(Debug, Clone, Copy)]
struct End {
    place: Vec3,
    velocity: Vec3,
}

#[derive(Debug, Clone)]
pub struct Branch {
    ends: [End; 2],
    length: f32,
    /// Цвет листьев на тонком конце.
    pub leaf: char,
    /// Чанк, вместе с которым ветка исчезает.
    home: IVec2,
    pub life: f32,
    resting: bool,
    is_afloat: bool,
}

/// Откуда и куда летят обломанные ветки.
pub struct Snap<'a> {
    pub center: Vec3,
    pub push: Vec3,
    pub length: f32,
    pub count: usize,
    pub leaves: &'a [char],
    pub home: IVec2,
}

#[derive(Debug, Default)]
pub struct Branches(Vec<Branch>);

impl Branches {
    pub fn iter(&self) -> impl Iterator<Item = &Branch> {
        self.0.iter()
    }

    pub fn snap(&mut self, snap: &Snap, dice: &mut Dice) {
        for _ in 0..snap.count {
            if self.0.len() == MOST_BRANCHES {
                self.0.remove(0);
            }
            let mut random = || dice.roll() * 2.0 - 1.0;
            let axis = Vec3::new(random(), random(), random() * 0.6).normalize_or(Vec3::X);
            let length = snap.length * (1.0 + 0.3 * random());
            let center = snap.center + Vec3::new(random(), random(), random()) * 4.0;
            let push = snap.push * (1.0 + 0.4 * random())
                + Vec3::new(random() * 30.0, random() * 22.0, random() * 15.0);
            // Концы летят в разные стороны: ветка вращается.
            let spin = axis.any_orthonormal_vector() * 55.0 * random();
            let end = |side: f32| End {
                place: (center + axis * side * length / 2.0).max(Vec3::new(
                    f32::MIN,
                    f32::MIN,
                    0.0,
                )),
                velocity: push + spin * side,
            };
            self.0.push(Branch {
                ends: [end(-1.0), end(1.0)],
                length,
                leaf: dice.pick(snap.leaves),
                home: snap.home,
                life: LIFE_SECONDS * (0.8 + 0.4 * dice.roll()),
                resting: false,
                is_afloat: false,
            });
        }
    }

    /// Оставляет только ветки загруженных чанков.
    pub fn keep_homes(&mut self, loaded: impl Fn(IVec2) -> bool) {
        self.0.retain(|branch| loaded(branch.home));
    }

    /// Проходит время. `is_wall` — стоит ли на тайле дерево, камень или скала.
    /// Возвращает, где ветки упали в воду.
    pub fn advance(
        &mut self,
        seconds: f32,
        walker: &Walker,
        bed: impl Fn(Vec2) -> Bed,
        is_wall: impl Fn(IVec2) -> bool,
    ) -> Vec<Vec2> {
        let mut splashes = Vec::new();
        for branch in &mut self.0 {
            branch.life -= seconds;
            branch.kick(walker);
            if !branch.resting {
                let steps = (seconds / STEP_SECONDS).ceil();
                for _ in 0..steps as u32 {
                    branch.step(seconds / steps, &is_wall);
                }
            }
            if branch.top() > 1.0 {
                continue;
            }
            let was_afloat = branch.is_afloat;
            branch.float(seconds, bed(branch.middle().xy()));
            if branch.is_afloat && !was_afloat {
                splashes.push(branch.middle().xy());
            }
        }
        self.0.retain(|branch| branch.life > 0.0);
        splashes
    }
}

impl Branch {
    pub fn places(&self) -> [Vec3; 2] {
        self.ends.map(|end| end.place)
    }

    pub fn middle(&self) -> Vec3 {
        (self.ends[0].place + self.ends[1].place) / 2.0
    }

    /// Высота верхнего конца.
    pub fn top(&self) -> f32 {
        self.ends[0].place.z.max(self.ends[1].place.z)
    }

    fn kick(&mut self, walker: &Walker) {
        let speed = walker.velocity.length();
        // Уже отброшенную ветку второй раз не толкает.
        if speed < KICK_SPEED || !self.resting {
            return;
        }
        for end in &mut self.ends {
            let away = end.place.xy() - walker.ground;
            let force = 1.0 - (away / KICK).length();
            if force > 0.0 {
                let across = walker.velocity * 0.7 + away.normalize_or(Vec2::Y) * 15.0;
                end.velocity = across.extend(speed * (0.4 + 0.5 * force));
                self.resting = false;
            }
        }
    }

    fn step(&mut self, seconds: f32, is_wall: &impl Fn(IVec2) -> bool) {
        for end in &mut self.ends {
            end.velocity.z -= GRAVITY * seconds;
            end.velocity *= (-AIR * seconds).exp();
            end.travel(seconds, is_wall);
        }
        self.straighten();
        for end in &mut self.ends {
            end.touch_ground(seconds);
        }
        let is_still = |end: &End| end.place.z <= 0.0 && end.velocity.length() < STILL;
        if self.ends.iter().all(is_still) {
            self.resting = true;
            self.ends[0].velocity = Vec3::ZERO;
            self.ends[1].velocity = Vec3::ZERO;
        }
    }

    /// Возвращает стержню длину и гасит скорость, которая его растягивает.
    fn straighten(&mut self) {
        let [a, b] = &mut self.ends;
        let gap = b.place - a.place;
        let way = gap.normalize_or(Vec3::X);
        let fix = way * (gap.length() - self.length) / 2.0;
        a.place += fix;
        b.place -= fix;
        let pull = way * (b.velocity - a.velocity).dot(way) / 2.0;
        a.velocity += pull;
        b.velocity -= pull;
    }

    fn float(&mut self, seconds: f32, bed: Bed) {
        self.is_afloat = !matches!(bed, Bed::Dry);
        match bed {
            Bed::Dry => {}
            Bed::River(flow) => {
                for end in &mut self.ends {
                    end.velocity = Vec3::ZERO;
                    end.place += (flow * RIVER_SPEED * seconds).extend(0.0);
                }
            }
            Bed::Sea => self.life = self.life.min(SEA_SECONDS),
        }
    }
}

impl End {
    /// Летит по осям отдельно: от ствола отскакивает только та скорость, что была к нему.
    fn travel(&mut self, seconds: f32, is_wall: &impl Fn(IVec2) -> bool) {
        let is_inside = is_wall(tile_at(self.place.xy()));
        for axis in [Vec3::X, Vec3::Y] {
            let next = self.place + axis * self.velocity.dot(axis) * seconds;
            // Ветка, которая упала с самого дерева, из-под него выбирается свободно.
            if !is_inside && next.z < WALL_HEIGHT && is_wall(tile_at(next.xy())) {
                self.velocity -= axis * self.velocity.dot(axis) * (1.0 + WALL_BOUNCE);
            } else {
                self.place = next;
            }
        }
        self.place.z += self.velocity.z * seconds;
    }

    fn touch_ground(&mut self, seconds: f32) {
        if self.place.z > 0.0 {
            return;
        }
        self.place.z = 0.0;
        if self.velocity.z < -SOFT {
            self.velocity *= Vec3::new(GRIP, GRIP, -BOUNCE);
        } else {
            let slow = (-FRICTION * seconds).exp();
            self.velocity *= Vec3::new(slow, slow, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn walker(ground: Vec2, velocity: Vec2) -> Walker {
        Walker {
            ground,
            velocity,
            hem: [(Vec3::splat(1e4), Vec3::ZERO); 5],
            wind: Vec2::ZERO,
        }
    }

    fn snapped(push: Vec3, count: usize) -> Branches {
        let mut branches = Branches::default();
        let snap = Snap {
            center: Vec3::new(8.0, 8.0, 24.0),
            push,
            length: 8.0,
            count,
            leaves: &['V'],
            home: IVec2::ZERO,
        };
        branches.snap(&snap, &mut Dice::default());
        branches
    }

    fn live(branches: &mut Branches, frames: usize, wall: impl Fn(IVec2) -> bool) {
        let nobody = walker(Vec2::splat(1e4), Vec2::ZERO);
        for _ in 0..frames {
            branches.advance(FRAME, &nobody, |_| Bed::Dry, &wall);
        }
    }

    #[test]
    fn branches_bounce_tumble_and_come_to_rest() {
        let mut branches = snapped(Vec3::new(40.0, 0.0, 30.0), 20);
        let (mut bounces, mut was_falling) = (0, [false; 20]);
        for _ in 0..240 {
            live(&mut branches, 1, |_| false);
            for (branch, was_falling) in branches.iter().zip(&mut was_falling) {
                let [a, b] = branch.places();
                assert!(a.z >= 0.0 && b.z >= 0.0, "ветка под землёй");
                assert!((a.distance(b) - branch.length).abs() < 1.5, "ветка тянется");
                let rise = branch.ends[0].velocity.z + branch.ends[1].velocity.z;
                bounces += usize::from(*was_falling && rise > 0.0);
                *was_falling = rise < 0.0;
            }
        }
        assert!(bounces >= 20, "{bounces}");
        assert!(branches.iter().all(|branch| branch.resting));
        assert!(branches.iter().all(|branch| branch.top() < 0.1));
    }

    #[test]
    fn trunk_stops_low_branches() {
        let mut branches = snapped(Vec3::new(120.0, 0.0, -80.0), 20);
        // Стена деревьев справа.
        live(&mut branches, 200, |tile| tile.x >= 3);
        let farthest = branches.iter().map(|branch| branch.middle().x);
        let farthest = farthest.fold(0.0, f32::max);
        assert!(farthest < 52.0, "{farthest}");
    }

    #[test]
    fn hero_kicks_a_lying_branch_and_brook_carries_it() {
        let mut branches = snapped(Vec3::ZERO, 1);
        live(&mut branches, 200, |_| false);
        let lying = branches.0[0].middle();
        let hero = walker(lying.xy() - Vec2::X * 2.0, Vec2::X * 70.0);
        branches.advance(FRAME, &hero, |_| Bed::Dry, |_| false);
        assert!(!branches.0[0].resting);
        live(&mut branches, 120, |_| false);
        assert!(branches.0[0].middle().x > lying.x + 5.0);

        let before = branches.0[0].middle();
        let nobody = walker(Vec2::splat(1e4), Vec2::ZERO);
        let mut splashes = 0;
        for _ in 0..60 {
            let river = |_| Bed::River(Vec2::Y);
            splashes += branches.advance(FRAME, &nobody, river, |_| false).len();
        }
        assert_eq!(splashes, 1);
        assert!(branches.0[0].middle().y > before.y + 10.0);
    }

    #[test]
    fn branches_do_not_pile_up_forever() {
        let mut branches = snapped(Vec3::ZERO, MOST_BRANCHES * 2);
        assert_eq!(branches.0.len(), MOST_BRANCHES);
        live(&mut branches, 60 * 40, |_| false);
        assert!(branches.0.is_empty());
    }
}
