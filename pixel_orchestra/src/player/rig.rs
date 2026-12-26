//! Тело героя: шаг, наклон, поворот. Из них получается поза для рисования. Без ECS.
//!
//! Шаг считается от пройденного пути, а не от времени: пока ступня на земле,
//! она отъезжает назад ровно с той скоростью, с которой герой идёт вперёд.
//! Поэтому ноги не скользят на любой скорости. Оси те же, что в `cloth`.

use std::f32::consts::{PI, TAU};

use bevy::math::{Vec2, Vec3};

use super::{
    cloth::{Air, Cape, Hat, Wearer, right_of},
    movement::FULL_SPEED,
    swing::{Grip, Swing},
};
use crate::art::{
    axe::Axe,
    hero::{CAPE_COLUMNS, Figure, TILT},
};

/// Самый длинный шаг расчёта: на более длинных ткань дрожит.
const STEP_SECONDS: f32 = 1.0 / 120.0;

const THIGH: f32 = 5.0;
const SHIN: f32 = 5.0;
const ANKLE: f32 = 1.2;
const UPPER_ARM: f32 = 3.8;
const FOREARM: f32 = 3.6;
/// Высота бёдер стоя и на бегу: на бегу колени согнуты.
const STANDING_HIPS: f32 = 10.6;
const RUNNING_HIPS: f32 = 9.7;
const SPINE: f32 = 6.6;
const HIP_WIDTH: f32 = 1.9;
const SHOULDER_WIDTH: f32 = 3.5;

/// Как быстро поворачиваются тело и голова. Голова первой смотрит, куда идти.
const BODY_TURN: f32 = 11.0;
const LOOK_TURN: f32 = 20.0;

/// Насколько корпус наклонён вперёд на полной скорости и при разгоне.
const RUN_LEAN: f32 = 2.0;
const PUSH_LEAN: f32 = 0.004;
/// Пружина наклона: чуть перелетает, поэтому при остановке виден вес.
const LEAN_STIFFNESS: f32 = 190.0;
const LEAN_DAMPING: f32 = 17.0;

/// На этой высоте поза прыжка уже полная, ниже она плавно переходит в обычную.
const FULL_JUMP_POSE: f32 = 7.0;
/// Насколько в прыжке поджаты ступни.
const TUCK: f32 = 3.0;

/// Как часто герой моргает и на сколько закрывает глаза.
const BLINK_EVERY: f32 = 3.7;
const BLINK_SECONDS: f32 = 0.13;

/// Походка на данной скорости: от спокойного шага до лёгкого бега.
#[derive(Debug, Clone, Copy)]
struct Gait {
    /// Сколько пикселей проходит герой за два шага.
    stride: f32,
    /// Какую часть цикла ступня стоит на земле. Меньше половины — бег с полётом.
    duty: f32,
    lift: f32,
    /// 0 — шаг, 1 — бег.
    run: f32,
    /// 0 — стоит, 1 — идёт.
    going: f32,
}

impl Gait {
    fn at(speed: f32) -> Self {
        let part = (speed / FULL_SPEED).clamp(0.0, 1.0);
        let run = smooth(0.45, 0.95, part);
        let duty = mix(0.62, 0.37, run);
        Self {
            stride: mix(8.0, 11.0, part) / duty,
            duty,
            lift: mix(1.8, 3.6, run),
            run,
            going: smooth(0.0, 0.3, part),
        }
    }

    /// Место ступни: сколько впереди бёдер и сколько над землёй.
    fn foot(&self, phase: f32) -> (f32, f32) {
        let reach = self.stride * self.duty;
        let phase = phase.rem_euclid(1.0);
        if phase < self.duty {
            return (reach * (0.5 - phase / self.duty), 0.0);
        }
        let part = (phase - self.duty) / (1.0 - self.duty);
        // Пятка сначала поднимается, потом нога выносится вперёд.
        let height = (PI * part.powf(0.8)).sin() * self.lift;
        (reach * (smooth(0.0, 1.0, part) - 0.5), height)
    }

    /// Высота бёдер: в шаге герой выше всего над опорной ногой, на бегу — в полёте.
    fn bob(&self, phase: f32) -> f32 {
        let over_foot = (2.0 * TAU * (phase - self.duty / 2.0)).cos();
        over_foot * mix(0.4, -1.1, self.run) * self.going
    }
}

/// Что случилось с героем за кадр.
#[derive(Debug, Clone, Copy, Default)]
pub struct Motion {
    pub velocity: Vec2,
    pub acceleration: Vec2,
    /// Куда просят идти. Если никуда, герой смотрит туда же, куда смотрел.
    pub wanted: Vec2,
    /// Ветер: направление на экране, длина от 0 до 1.
    pub wind: Vec2,
    /// Высота над землёй в конце кадра.
    pub height: f32,
    /// Удар топором.
    pub swing: Swing,
}

#[derive(Debug, Clone)]
pub struct Rig {
    heading: f32,
    look: f32,
    /// Место в цикле из двух шагов, от 0 до 1.
    phase: f32,
    speed: f32,
    lean: Vec2,
    lean_velocity: Vec2,
    clock: f32,
    cape: Cape,
    hat: Hat,
    /// Какие ступни встали на землю за последний кадр: левая, правая.
    landed: [bool; 2],
    /// Высота над землёй.
    height: f32,
    /// Как быстро она меняется.
    climb: f32,
    /// Ветер на экране за последний кадр.
    breeze: Vec2,
    swing: Swing,
    /// С какого плеча герой бьёт: 1 — с правого, −1 — с левого.
    side: f32,
}

impl Rig {
    /// Герой стоит лицом к зрителю.
    pub fn new() -> Self {
        let south = -PI / 2.0;
        let bones = Bones::new(south, south, 0.0, 0.0, Vec2::ZERO, 0.0, 0.0);
        let wearer = bones.wearer();
        Self {
            heading: south,
            look: south,
            phase: 0.0,
            speed: 0.0,
            lean: Vec2::ZERO,
            lean_velocity: Vec2::ZERO,
            clock: 0.0,
            cape: Cape::new(&wearer),
            hat: Hat::new(&wearer),
            landed: [false; 2],
            height: 0.0,
            climb: 0.0,
            breeze: Vec2::ZERO,
            swing: Swing::default(),
            side: 1.0,
        }
    }

    pub fn advance(&mut self, motion: Motion, seconds: f32) {
        self.landed = [false; 2];
        if seconds <= 0.0 {
            return;
        }
        self.swing = motion.swing;
        if self.swing.is_planted() {
            // Замах идёт с того плеча, что дальше от зрителя: перед телом топора не видно.
            let is_right_near = right_of(self.heading()).y < -0.3;
            self.side = if is_right_near { -1.0 } else { 1.0 };
        }
        let steps = (seconds / STEP_SECONDS).ceil();
        let was_airborne = self.height > 0.0;
        let rise = (motion.height - self.height) / steps;
        for _ in 0..steps as u32 {
            self.step(motion, rise, seconds / steps);
        }
        self.climb = (motion.height - self.height) / seconds;
        self.breeze = motion.wind;
        self.height = motion.height;
        // Приземляется на обе ноги.
        if was_airborne && self.height <= 0.0 {
            self.landed = [true; 2];
        }
    }

    fn step(&mut self, motion: Motion, rise: f32, seconds: f32) {
        self.clock += seconds;
        // Земля на экране сжата по вертикали: путь вверх и вниз на самом деле длиннее.
        let on_ground = Vec2::new(1.0, 1.0 / TILT);
        if motion.wanted != Vec2::ZERO {
            let goal = (motion.wanted * on_ground).to_angle();
            self.heading = turn(self.heading, goal, BODY_TURN * seconds);
            self.look = turn(self.look, goal, LOOK_TURN * seconds);
        }

        let ground = motion.velocity * on_ground;
        self.speed = motion.velocity.length();
        let before = self.phase;
        // В воздухе ноги не шагают.
        if self.height <= 0.0 && motion.height <= 0.0 {
            self.phase += ground.length() * seconds / Gait::at(self.speed).stride;
        }
        // Левая ступня встаёт в начале цикла, правая — в середине.
        self.landed[0] |= self.phase >= 1.0;
        self.landed[1] |= before < 0.5 && self.phase >= 0.5;
        self.phase = self.phase.fract();

        let goal = motion.velocity / FULL_SPEED * RUN_LEAN + motion.acceleration * PUSH_LEAN;
        let force = (goal - self.lean) * LEAN_STIFFNESS - self.lean_velocity * LEAN_DAMPING;
        self.lean_velocity += force * seconds;
        self.lean += self.lean_velocity * seconds;

        let wearer = self.bones().wearer();
        let air = Air {
            shift: (ground * seconds).extend(rise),
            flutter: (self.speed / FULL_SPEED + 0.5 * motion.wind.length()).min(1.0),
            clock: self.clock,
            wind: (motion.wind * on_ground).extend(0.0),
        };
        self.cape.step(&wearer, air, seconds);
        self.hat.step(&wearer, air, seconds);
    }

    fn bones(&self) -> Bones {
        let grip = self.swing.grip();
        let ahead = self.heading();
        // Со спины наклон поднимает голову на картинке: сильный вынес бы колпак за край.
        let lean = grip.lean * (1.0 - 0.6 * ahead.y.max(0.0));
        Bones::new(
            self.heading,
            self.look,
            self.phase,
            self.speed,
            self.lean + ahead * lean,
            self.clock,
            grip.twist * self.side,
        )
    }

    /// Поза для рисования. `rest` — часть пикселя, потерянная при округлении места:
    /// её получают только ступни, чтобы стоять на земле неподвижно.
    pub fn figure(&self, rest: Vec2) -> Figure {
        let bones = self.bones();
        let gait = Gait::at(self.speed);
        let rest = (rest / Vec2::new(1.0, TILT)).extend(0.0) * gait.going;
        let forward = Vec2::from_angle(self.heading);
        let ahead = forward.extend(0.0);
        let across = right_of(forward).extend(0.0);

        let air = smooth(0.0, FULL_JUMP_POSE, self.height);

        // Нога и рука с одной стороны: сначала левая, потом правая.
        let sides = [(-1.0, self.phase), (1.0, self.phase + 0.5)];
        let legs = sides.map(|(side, phase)| {
            let (along, height) = gait.foot(phase);
            let stand = if side < 0.0 { 0.5 } else { -0.4 };
            let foot = ahead * mix(stand, along, gait.going)
                + across * side * HIP_WIDTH * 1.1
                + Vec3::Z * (ANKLE + mix(height * gait.going, TUCK, air));
            let hip = bones.hips + across * side * HIP_WIDTH;
            bend(hip, foot + rest, THIGH, SHIN, ahead)
        });
        let toes = std::array::from_fn(|index| {
            let (_, height) = gait.foot(sides[index].1);
            // Поднятая ступня смотрит носком вниз.
            let down = -height * 0.45 * gait.going;
            legs[index][2] + ahead * 2.6 + Vec3::Z * (down - 0.2)
        });

        let shoulders = bones.shoulders.extend(0.0);
        let shoulder_side = right_of(bones.shoulders).extend(0.0);
        let arms = sides.map(|(side, phase)| {
            // Рука идёт навстречу ноге со своей стороны.
            let swing = -((phase - gait.duty / 2.0 + 0.25) * TAU).sin() * gait.going;
            let shoulder = bones.chest + shoulder_side * side * SHOULDER_WIDTH;
            let angle = swing * mix(0.5, 0.95, gait.run) - 0.1;
            let elbow = shoulder + shoulders * angle.sin() * UPPER_ARM + shoulder_side * side * 0.8
                - Vec3::Z * angle.cos() * UPPER_ARM;
            let angle = angle + mix(0.25, 1.35, gait.run * gait.going) + 0.25 * swing;
            let hand = elbow + shoulders * angle.sin() * FOREARM - Vec3::Z * angle.cos() * FOREARM;
            // В прыжке руки взлетают в стороны.
            let aside = shoulder_side * side * air;
            let elbow = elbow + aside * 1.2 + Vec3::Z * air;
            let hand = hand + aside * 2.6 + Vec3::Z * 3.0 * air;
            [shoulder, elbow, hand]
        });
        let grip = self.swing.grip();
        let arms = with_axe(arms, &grip, bones.chest, (forward, self.side));
        let right = right_of(forward) * self.side;
        let axe = (grip.size > 0.0).then(|| {
            let (way, edge) = axe_ways(&grip, forward, right);
            let trail = self.swing.trail().map(|grips| {
                grips.map(|grip| {
                    let (way, _) = axe_ways(&grip, forward, right);
                    (
                        Axe::blade(axe_hand(&grip, bones.chest, forward, right), way),
                        way,
                    )
                })
            });
            Axe {
                hand: arms[leading_arm(self.side)][2],
                way,
                edge,
                size: grip.size,
                trail,
            }
        });

        Figure {
            hips: bones.hips,
            chest: bones.chest,
            head: bones.head,
            forward,
            shoulders: bones.shoulders,
            look: bones.look,
            legs,
            toes,
            arms,
            hat: self.hat.places(),
            cape: self.cape.places(),
            eyes_closed: self.clock % BLINK_EVERY > BLINK_EVERY - BLINK_SECONDS,
            clock: self.clock,
            phase: self.phase,
            going: gait.going,
            run: gait.run,
            climb: self.climb,
            breeze: self.breeze,
            axe,
            airborne: self.height > 0.0,
        }
    }
}

impl Rig {
    /// Где на земле встали ступни за последний кадр, относительно героя.
    pub fn footfalls(&self) -> impl Iterator<Item = Vec2> {
        let gait = Gait::at(self.speed);
        let forward = Vec2::from_angle(self.heading);
        let (along, _) = gait.foot(0.0);
        [-1.0, 1.0]
            .into_iter()
            .zip(self.landed)
            .filter(|(_, landed)| *landed)
            .map(move |(side, _)| forward * along + right_of(forward) * side * HIP_WIDTH * 1.1)
    }

    /// Куда герой повёрнут.
    pub fn heading(&self) -> Vec2 {
        Vec2::from_angle(self.heading)
    }

    /// Подол плаща: места относительно героя и скорости относительно земли.
    pub fn hem(&self) -> [(Vec3, Vec3); CAPE_COLUMNS] {
        self.cape.hem()
    }

    /// Волшебник дирижирует: руки подняты и качаются в такт. `beat` — номер удара с дробью.
    pub fn conducting(&self, beat: f32) -> Figure {
        let mut figure = self.figure(Vec2::ZERO);
        for arm in &mut figure.arms {
            // Герой стоит лицом к зрителю: его левая рука на экране справа.
            let side = arm[0].x.signum();
            let swing = (beat * PI).sin() * side;
            let elbow = arm[0] + Vec3::new(side * 3.7, -1.2, -0.4 + swing * 0.5);
            let hand = elbow + Vec3::new(side * 2.9, -1.0, 2.0 + swing * 1.0);
            *arm = [arm[0], elbow, hand];
        }
        figure
    }
}

/// Середина тела: от неё зависят и ноги с руками, и ткань.
struct Bones {
    hips: Vec3,
    chest: Vec3,
    head: Vec3,
    shoulders: Vec2,
    look: Vec2,
}

impl Bones {
    /// `turned` — на сколько плечи повёрнуты влево из-за удара топором.
    fn new(
        heading: f32,
        look: f32,
        phase: f32,
        speed: f32,
        lean: Vec2,
        clock: f32,
        turned: f32,
    ) -> Self {
        let gait = Gait::at(speed);
        let height = mix(STANDING_HIPS, RUNNING_HIPS, gait.run) + gait.bob(phase);
        // Плечи поворачиваются навстречу ногам.
        let twist = ((phase - gait.duty / 2.0 + 0.25) * TAU).sin() * mix(0.12, 0.3, gait.run);
        let breath = (clock * 2.4).sin() * 0.35 * (1.0 - gait.going);

        let hips = Vec3::Z * height - (lean * 0.2).extend(0.0);
        let chest = hips + lean.extend(SPINE - lean.length_squared() * 0.05 + breath);
        let head = chest + (lean * 0.45).extend(4.6);
        Self {
            hips,
            chest,
            head: on_pixel(head),
            shoulders: Vec2::from_angle(heading + twist * gait.going + turned),
            look: Vec2::from_angle(look),
        }
    }

    fn wearer(&self) -> Wearer {
        Wearer {
            hips: self.hips,
            chest: self.chest,
            shoulders: self.shoulders,
            look: self.look,
            hat: self.head + Vec3::Z * 2.0,
        }
    }
}

/// Какая рука держит конец топорища.
fn leading_arm(side: f32) -> usize {
    usize::from(side > 0.0)
}

/// Где ведущая кисть, когда обе руки держат топор. `right` — в сторону ведущего плеча.
fn axe_hand(grip: &Grip, chest: Vec3, forward: Vec2, right: Vec2) -> Vec3 {
    chest + (forward * grip.hand.x + right * grip.hand.y).extend(grip.hand.z)
}

/// Куда смотрят топорище и лезвие. Топор ходит в наклонной плоскости: от ведущего плеча вперёд.
fn axe_ways(grip: &Grip, forward: Vec2, right: Vec2) -> (Vec3, Vec3) {
    let ahead = forward.extend(0.0);
    let aloft = (right.extend(0.0) + Vec3::Z).normalize();
    let (up, along) = grip.angle.sin_cos();
    (ahead * along + aloft * up, ahead * up - aloft * along)
}

/// Руки тянутся к топорищу: ведущая у конца, другая ближе к обуху.
fn with_axe(
    arms: [[Vec3; 3]; 2],
    grip: &Grip,
    chest: Vec3,
    (forward, side): (Vec2, f32),
) -> [[Vec3; 3]; 2] {
    if grip.hold <= 0.0 {
        return arms;
    }
    let right = right_of(forward) * side;
    let held = axe_hand(grip, chest, forward, right);
    let (way, _) = axe_ways(grip, forward, right);
    let leading = leading_arm(side);
    std::array::from_fn(|index| {
        let [shoulder, elbow, hand] = arms[index];
        let is_leading = index == leading;
        let goal = if is_leading { held } else { held + way * 3.0 };
        let outward = if is_leading { right } else { -right };
        let aside = (outward * 0.6).extend(-1.0);
        let [_, bent, held] = bend(shoulder, goal, UPPER_ARM, FOREARM, aside);
        [
            shoulder,
            elbow.lerp(bent, grip.hold),
            hand.lerp(held, grip.hold),
        ]
    })
}

/// Сдвигает точку так, чтобы на экране она попала ровно на пиксель:
/// лицо и шляпа не мерцают при ходьбе.
fn on_pixel(place: Vec3) -> Vec3 {
    let up = place.y * TILT + place.z;
    Vec3::new(place.x.round(), place.y, place.z + up.round() - up)
}

/// Нога из двух костей. Колено сгибается в сторону `knee`.
fn bend(hip: Vec3, foot: Vec3, thigh: f32, shin: f32, knee: Vec3) -> [Vec3; 3] {
    let line = foot - hip;
    let length = line.length().clamp(0.5, (thigh + shin) * 0.995);
    let along = line.normalize_or(Vec3::NEG_Z);
    let foot = hip + along * length;
    let near = (length * length + thigh * thigh - shin * shin) / (2.0 * length);
    let out = (thigh * thigh - near * near).max(0.0).sqrt();
    let side = (knee - along * knee.dot(along)).normalize_or(knee);
    [hip, hip + along * near + side * out, foot]
}

/// Плавный поворот к углу `goal` короткой дорогой. Разворот кругом идёт
/// через лицо к зрителю, а не через спину.
fn turn(angle: f32, goal: f32, amount: f32) -> f32 {
    let mut way = (goal - angle + PI).rem_euclid(TAU) - PI;
    if way.abs() > 3.0 && (angle + way / 2.0).sin() > 0.0 {
        way -= way.signum() * TAU;
    }
    (angle + way * (1.0 - (-amount).exp()) + PI).rem_euclid(TAU) - PI
}

fn mix(from: f32, to: f32, part: f32) -> f32 {
    from + (to - from) * part
}

/// Плавный переход от 0 до 1 между `from` и `to`.
fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn moving(velocity: Vec2) -> Motion {
        Motion {
            velocity,
            acceleration: Vec2::ZERO,
            wanted: velocity.normalize_or_zero(),
            ..Motion::default()
        }
    }

    #[test]
    fn each_foot_lands_once_per_stride() {
        let mut rig = Rig::new();
        let motion = Motion {
            velocity: Vec2::X * FULL_SPEED,
            wanted: Vec2::X,
            ..Default::default()
        };
        let (seconds, frame) = (3.0, 1.0 / 60.0);
        let mut count = 0;
        for _ in 0..180 {
            rig.advance(motion, frame);
            count += rig.footfalls().count();
        }
        let strides = FULL_SPEED * seconds / Gait::at(FULL_SPEED).stride;
        assert!((count as f32 - 2.0 * strides).abs() <= 1.0, "{count}");
        rig.advance(Motion::default(), frame);
        assert_eq!(rig.footfalls().count(), 0);
    }

    #[test]
    fn jumping_feet_make_no_steps_and_land_together() {
        let mut rig = Rig::new();
        let mut motion = moving(Vec2::X * FULL_SPEED);
        rig.advance(motion, FRAME);
        for height in [3.0, 9.0, 14.0, 9.0, 3.0].repeat(4) {
            motion.height = height;
            rig.advance(motion, FRAME);
            assert_eq!(rig.footfalls().count(), 0);
            assert!(rig.figure(Vec2::ZERO).airborne);
        }
        motion.height = 0.0;
        rig.advance(motion, FRAME);
        assert_eq!(rig.footfalls().count(), 2);
        assert!(!rig.figure(Vec2::ZERO).airborne);
    }

    #[test]
    fn planted_foot_does_not_slide_in_any_direction() {
        for direction in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y, Vec2::ONE] {
            for speed in [40.0, FULL_SPEED] {
                let velocity = direction.normalize() * speed;
                let mut rig = Rig::new();
                rig.advance(moving(velocity), 2.0);
                let mut position = Vec2::ZERO;
                let mut planted: Option<Vec2> = None;
                let mut steps = 0;
                for _ in 0..120 {
                    rig.advance(moving(velocity), FRAME);
                    position += velocity * FRAME;
                    let rest = position - position.round();
                    let ankle = rig.figure(rest).legs[0][2];
                    if rig.phase >= Gait::at(speed).duty {
                        planted = None;
                        continue;
                    }
                    let on_screen = ankle.truncate() * Vec2::new(1.0, TILT) + position.round();
                    let start = *planted.get_or_insert_with(|| {
                        steps += 1;
                        on_screen
                    });
                    let slip = on_screen.distance(start);
                    assert!(slip < 1.0, "{velocity}: ступня уехала на {slip}");
                }
                assert!(steps > 2);
            }
        }
    }

    #[test]
    fn pose_has_no_jumps_when_starting_turning_and_stopping() {
        let mut rig = Rig::new();
        let mut velocity = Vec2::ZERO;
        let mut old = rig.figure(Vec2::ZERO);
        for frame in 0..240 {
            let wanted = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::ZERO][frame / 60];
            let next = super::super::movement::change_speed(velocity, wanted, FRAME);
            let motion = Motion {
                velocity: next,
                acceleration: (next - velocity) / FRAME,
                wanted,
                ..Motion::default()
            };
            velocity = next;
            rig.advance(motion, FRAME);
            let new = rig.figure(Vec2::ZERO);
            for (a, b) in [(old.head, new.head), (old.chest, new.chest)] {
                assert!(a.distance(b) < 2.0, "кадр {frame}: {a} → {b}");
            }
            for leg in 0..2 {
                let (a, b) = (old.legs[leg][2], new.legs[leg][2]);
                assert!(a.distance(b) < 4.0, "кадр {frame}: {a} → {b}");
            }
            old = new;
        }
    }

    #[test]
    fn full_turn_goes_through_the_face() {
        let mut angle: f32 = 0.0;
        for _ in 0..200 {
            angle = turn(angle, PI, 0.1);
            assert!(angle.sin() < 0.01);
        }
        assert!(angle.cos() < -0.99);
    }

    #[test]
    fn run_has_flight_and_walk_does_not() {
        assert!(Gait::at(FULL_SPEED).duty < 0.5);
        assert!(Gait::at(FULL_SPEED * 0.4).duty > 0.5);
    }
}
