//! Поза персонажа на каждый кадр каждого движения. Чистые таблицы и функции: один и тот же кадр
//! всегда даёт одну и ту же позу, поэтому пропорции и пятна цвета не дрожат.

use std::f32::consts::TAU;

use bevy::math::{IVec2, Vec2};

/// Куда персонаж повёрнут на экране.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum View {
    Front,
    FrontRight,
    Right,
    BackRight,
    Back,
    BackLeft,
    Left,
    FrontLeft,
}

/// Нарисованная сторона. Повороты влево — отражения поворотов вправо.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Angle {
    Front,
    /// Вполоборота лицом к зрителю.
    HalfFront,
    Side,
    /// Вполоборота спиной к зрителю.
    HalfBack,
    Back,
}

impl View {
    /// По кругу против часовой стрелки, если смотреть сверху.
    pub const ALL: [Self; 8] = [
        Self::Front,
        Self::FrontRight,
        Self::Right,
        Self::BackRight,
        Self::Back,
        Self::BackLeft,
        Self::Left,
        Self::FrontLeft,
    ];

    /// Ближайшая из восьми сторон. Ось Y — от зрителя.
    pub fn of(forward: Vec2) -> Self {
        let from_front = forward.to_angle() / (TAU / 8.0) + 2.0;
        Self::ALL[from_front.round().rem_euclid(8.0) as usize % 8]
    }

    pub fn angle(self) -> Angle {
        match self {
            Self::Front => Angle::Front,
            Self::FrontRight | Self::FrontLeft => Angle::HalfFront,
            Self::Right | Self::Left => Angle::Side,
            Self::BackRight | Self::BackLeft => Angle::HalfBack,
            Self::Back => Angle::Back,
        }
    }

    pub fn is_mirrored(self) -> bool {
        matches!(self, Self::BackLeft | Self::Left | Self::FrontLeft)
    }

    /// Идёт вдоль экрана, хотя бы наискось: шаг и наклон видны сбоку.
    pub fn is_side(self) -> bool {
        !matches!(self, Self::Front | Self::Back)
    }
}

/// Что персонаж делает.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Clip {
    Idle,
    Walk,
    Run,
    /// Первые [`DRAW_FRAMES`] кадра достаёт инструмент, остальные восемь играет по кругу.
    Play,
    Interact,
    Listen,
    Celebrate,
    Jump,
    /// Дирижирует, стоя лицом к зрителю. Круг — два удара.
    Conduct,
    /// Номер кадра — наклон вперёд, считая от единицы: удар ведёт общая поза героя.
    Chop,
    /// Переносит вес на одну ногу и постукивает носком.
    Wait,
    /// Два притопа с попеременным взмахом рук.
    Dance,
}

/// Столько кадров музыкант достаёт инструмент, и столько же убирает.
pub const DRAW_FRAMES: usize = 4;
/// Столько кадров в круге игры: бой вниз и бой вверх.
pub const STRUM_FRAMES: usize = 8;

impl Clip {
    pub const ALL: [Self; 12] = [
        Self::Idle,
        Self::Walk,
        Self::Run,
        Self::Play,
        Self::Interact,
        Self::Listen,
        Self::Celebrate,
        Self::Jump,
        Self::Conduct,
        Self::Chop,
        Self::Wait,
        Self::Dance,
    ];

    pub fn frames(self) -> usize {
        match self {
            Self::Idle | Self::Interact | Self::Listen => 6,
            Self::Walk | Self::Run | Self::Celebrate | Self::Conduct => 8,
            Self::Play => DRAW_FRAMES + STRUM_FRAMES,
            Self::Jump => 3,
            Self::Chop => 5,
            Self::Wait | Self::Dance => 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Open,
    /// Веки опущены: моргает или слушает.
    Shut,
    /// Глаза-дуги и открытая улыбка.
    Glad,
}

/// Где инструмент.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Carry {
    Back,
    /// Середина корпуса относительно груди и направление грифа.
    Hands {
        place: Vec2,
        neck: Vec2,
    },
}

/// Поза в точках кадра. Повороты влево — отражения поворотов вправо.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Насколько таз и грудь ниже обычного и насколько грудь подалась вперёд.
    pub hips: i32,
    pub chest: IVec2,
    /// Голова относительно груди.
    pub head: IVec2,
    pub face: Face,
    /// Сначала дальняя рука, потом ближняя; спереди и сзади — левая и правая на экране.
    /// Кисть относительно плеча и куда смотрит локоть.
    pub hands: [Vec2; 2],
    /// Руки заняты топором: их кладут на готовое тело отдельно.
    pub has_arms: bool,
    pub elbows: [f32; 2],
    /// Сколько ступня впереди таза и сколько над землёй.
    pub feet: [Vec2; 2],
    /// Насколько подол и конец шарфа отлетают назад (сбоку) или вбок и насколько подол поднят.
    pub sway: f32,
    pub lift: i32,
    /// 0 — шарф висит, 1 — летит по воздуху. `ripple` — место волны на нём, в оборотах.
    pub stream: f32,
    pub ripple: f32,
    pub carry: Carry,
}

const REST: [Vec2; 2] = [Vec2::new(-1.5, 8.0), Vec2::new(1.5, 8.0)];

impl Pose {
    fn standing(view: View) -> Self {
        let hands = if view.is_side() {
            [Vec2::new(2.0, 7.5), Vec2::new(0.5, 8.0)]
        } else {
            REST
        };
        // Вполоборота ступни и так разведены: ближняя ниже дальней.
        let stand = if view.angle() == Angle::Side {
            1.4
        } else {
            0.0
        };
        Self {
            hips: 0,
            chest: IVec2::ZERO,
            head: IVec2::ZERO,
            face: Face::Open,
            hands,
            has_arms: true,
            elbows: if view.is_side() {
                [1.0; 2]
            } else {
                [1.0, -1.0]
            },
            feet: [Vec2::new(stand, 0.0), Vec2::new(-stand, 0.0)],
            sway: 0.0,
            lift: 0,
            stream: 0.0,
            ripple: 0.0,
            carry: Carry::Back,
        }
    }

    /// Поза кадра `frame`. Номер за концом движения считается по кругу.
    pub fn of(clip: Clip, frame: usize, view: View) -> Self {
        let frame = frame % clip.frames();
        let part = frame as f32 / clip.frames() as f32;
        let mut pose = Self::standing(view);
        pose.ripple = part;
        match clip {
            Clip::Idle => pose.breathe(frame),
            Clip::Walk => pose.step(frame, view, &WALK),
            Clip::Run => pose.step(frame, view, &RUN),
            Clip::Play => pose.play(frame, view),
            Clip::Interact => pose.reach(frame, view),
            Clip::Listen => pose.listen(frame, view),
            Clip::Celebrate => pose.celebrate(frame, view),
            Clip::Jump => pose.jump(frame, view),
            Clip::Conduct => pose.conduct(part),
            Clip::Chop => pose.chop(frame, view),
            Clip::Wait => pose.wait(frame, view),
            Clip::Dance => pose.dance(frame, view),
        }
        pose
    }

    /// Ветер вдоль экрана уносит подол и шарф. Сбоку он дует в спину или в лицо.
    pub fn blow(&mut self, breeze: f32, view: View) {
        let along = if view.is_side() && !view.is_mirrored() {
            -breeze
        } else {
            breeze
        };
        self.sway += along * if view.is_side() { 0.9 } else { 1.2 };
        self.stream = (self.stream + 0.16 * breeze.abs()).min(1.0);
    }

    pub fn close_eyes(&mut self) {
        if self.face == Face::Open {
            self.face = Face::Shut;
        }
    }

    fn chop(&mut self, frame: usize, view: View) {
        self.has_arms = false;
        let lean = frame as i32 - 1;
        if view.is_side() {
            self.chest.x = lean;
            self.head.x = lean / 2;
            self.feet = [Vec2::new(2.5, 0.0), Vec2::new(-2.5, 0.0)];
        }
        self.chest.y = i32::from(lean > 1);
        self.sway = -0.5 * lean as f32;
    }

    fn breathe(&mut self, frame: usize) {
        // Вдох поднимает грудь, голова отстаёт на кадр.
        self.chest.y = [0, 0, 1, 1, 1, 0][frame];
        self.head.y = [0, 0, -1, 0, 0, 1][frame];
        self.sway = [0.0, 0.4, 0.8, 1.0, 0.8, 0.4][frame];
        let up = [0.0, 0.0, 0.0, 0.5, 0.5, 0.0][frame];
        self.hands = self.hands.map(|hand| hand - Vec2::Y * up);
    }

    fn step(&mut self, frame: usize, view: View, gait: &Steps) {
        let phase = frame as f32 / 8.0;
        for (index, foot) in self.feet.iter_mut().enumerate() {
            *foot = gait.foot(phase + 0.5 * index as f32);
        }
        self.hips = gait.bob[frame % 4];
        self.chest = if view.is_side() {
            IVec2::X * gait.lean
        } else {
            IVec2::ZERO
        };
        // Голова догоняет тело на кадр позже: виден вес.
        self.head.y = gait.bob[(frame + 3) % 4] - gait.bob[frame % 4];
        self.head.y = self.head.y.clamp(-1, 1);
        self.head.x = if view.is_side() { gait.lean / 2 } else { 0 };
        for (index, hand) in self.hands.iter_mut().enumerate() {
            // Рука идёт навстречу ноге со своей стороны.
            let swing = -(TAU * (phase + 0.5 * index as f32 + 0.07)).cos() * gait.swing;
            *hand = if view.is_side() {
                Vec2::new(
                    swing + gait.bend * 0.45,
                    8.0 - swing.abs() * 0.25 - gait.bend,
                )
            } else {
                let out = REST[index].x;
                // Кисть, что впереди, спереди видна ниже и ближе к середине.
                let toward = if view == View::Front { swing } else { -swing };
                Vec2::new(
                    out - out.signum() * swing.max(0.0) * 0.5,
                    8.0 + toward * 0.35 - gait.bend * 0.55,
                )
            };
        }
        let beat = (TAU * phase * 2.0).sin();
        self.sway = if view.is_side() {
            gait.drag + beat * 0.6
        } else {
            (TAU * phase).sin() * gait.drag * 0.4
        };
        self.lift = gait.flare + i32::from(beat > 0.5);
        self.stream = gait.stream;
    }

    fn play(&mut self, frame: usize, view: View) {
        let is_side = view.is_side();
        let held = if is_side {
            Carry::Hands {
                place: Vec2::new(1.0, 6.5),
                neck: Vec2::new(0.68, -0.73),
            }
        } else {
            Carry::Hands {
                place: Vec2::new(-2.5, 6.5),
                neck: Vec2::new(0.9, -0.42),
            }
        };
        if frame < DRAW_FRAMES {
            // Рука уходит за плечо, берёт гриф, проносит инструмент вперёд.
            let up = if is_side {
                [(-2.0, -5.0), (-3.5, -7.0), (3.0, -4.0), (4.5, 2.0)]
            } else {
                [(4.0, -4.0), (4.2, -6.0), (3.5, -2.0), (1.5, 2.4)]
            };
            self.hands[1] = up[frame].into();
            if !is_side && frame < 2 {
                self.elbows[1] = 1.0;
            }
            self.chest.y = [0, -1, 0, 1][frame];
            self.sway = [0.0, 0.8, 1.6, 0.8][frame];
            self.carry = match (frame, is_side) {
                (0 | 1, _) => Carry::Back,
                (2, true) => Carry::Hands {
                    place: Vec2::new(-0.5, 3.5),
                    neck: Vec2::new(0.35, -0.94),
                },
                (2, false) => Carry::Hands {
                    place: Vec2::new(-1.0, 5.0),
                    neck: Vec2::new(0.6, -0.8),
                },
                _ => held,
            };
            if frame == 3 {
                self.hands[0] = if is_side { (3.0, 6.0) } else { (3.0, 6.5) }.into();
            }
            return;
        }
        let frame = frame - DRAW_FRAMES;
        // Бой вниз на первом кадре, бой вверх на пятом, между ними кисть плавно возвращается.
        let strum = [2.4, 1.2, 0.0, -1.2, -2.0, -1.0, 0.0, 1.2][frame];
        let nod = [1, 1, 0, 0, 1, 0, 0, 0][frame];
        self.chest.y = nod;
        self.head = IVec2::new([0, 0, 1, 1, 0, 0, -1, -1][frame] * i32::from(!is_side), 0);
        self.face = if (2..7).contains(&frame) {
            Face::Shut
        } else {
            Face::Open
        };
        self.carry = held;
        let fret = [0.0, 0.0, 0.0, 0.0, 1.2, 1.2, 1.2, 1.2][frame];
        self.hands = if is_side {
            [
                Vec2::new(4.6 - fret * 0.6, 0.6 + fret * 0.7),
                Vec2::new(2.8 + strum * 0.4, 6.2 + strum * 0.7),
            ]
        } else {
            [
                Vec2::new(4.5 + strum * 0.35, 6.5 + strum * 0.75),
                Vec2::new(0.6 - fret, 2.4 + fret * 0.5),
            ]
        };
        self.elbows = if is_side { [1.0, 1.0] } else { [1.0, -1.0] };
        self.sway = (TAU * frame as f32 / 8.0).sin() * 0.8;
        self.ripple = frame as f32 / 8.0;
    }

    fn reach(&mut self, frame: usize, view: View) {
        // Присел, потянулся, коснулся, задержался, отпустил.
        let far = [0.0, 0.5, 1.0, 1.0, 0.7, 0.2][frame];
        self.hips = [0, 1, 1, 1, 1, 0][frame];
        self.head.y = [0, 0, 1, 1, 0, 0][frame];
        let goal = match view.angle() {
            Angle::Front => Vec2::new(-1.0, 5.0),
            Angle::HalfFront => Vec2::new(7.0, 5.0),
            Angle::Side => Vec2::new(8.0, 1.5),
            Angle::HalfBack => Vec2::new(5.5, -3.0),
            Angle::Back => Vec2::new(0.0, -4.0),
        };
        self.hands[1] = self.hands[1].lerp(goal, far);
        if view.is_side() {
            self.chest.x = [0, 1, 2, 2, 1, 0][frame];
            self.feet = [Vec2::new(2.5, 0.0), Vec2::new(-2.0, 0.0)];
        }
        self.sway = -far;
    }

    fn listen(&mut self, frame: usize, view: View) {
        // Ладонь у уха, голова чуть наклонена и медленно покачивается.
        self.hands[1] = if view.is_side() {
            Vec2::new(-1.5, -7.0)
        } else {
            Vec2::new(4.0, -6.0)
        };
        self.elbows[1] = if view.is_side() { -1.0 } else { 1.0 };
        self.head = IVec2::new([1, 1, 1, 0, 0, 1][frame], [0, 0, 1, 1, 1, 0][frame]);
        self.face = Face::Shut;
        self.sway = [0.0, 0.4, 0.8, 1.0, 0.8, 0.4][frame];
    }

    fn wait(&mut self, frame: usize, view: View) {
        // Взгляд на носок, два коротких притопа и взгляд вдаль.
        let lean = [0, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0, 0, 0, 0][frame];
        let tap = [
            0., 0., 0., 0., 1., 3., 2., 0., 1., 3., 2., 0., 0., 0., 0., 0.,
        ][frame];
        let side = view.is_side();
        self.chest.x = if side { lean } else { -lean };
        self.head.y = i32::from((3..=10).contains(&frame));
        self.head.x = i32::from((11..=14).contains(&frame));
        self.feet[1] += Vec2::new(1.5 * lean as f32, tap);
        let hip = if side { (-2.0, 5.0) } else { (2.0, 5.0) };
        self.hands[0] = self.hands[0].lerp(hip.into(), lean as f32 * 0.5);
        self.hands[1].y -= tap * 0.45;
        self.sway = lean as f32 * 0.6;
        if frame == 2 || frame == 11 {
            self.face = Face::Shut;
        }
    }

    fn dance(&mut self, frame: usize, view: View) {
        // На сильную долю приседаем, на слабую выносим колено и противоположную руку.
        let step = frame % 8;
        let leg = frame / 8;
        let lift = [0., 0.2, 0.65, 1., 1., 0.7, 0.3, 0.][step];
        let swing = (TAU * self.ripple).sin();
        self.hips = [1, 0, -1, -1, -1, 0, 0, 1][step];
        // В профиль перенос веса виден слабее. Голова немного отстаёт.
        let width = if view.is_side() { 1.0 } else { 2.0 };
        self.chest.x = (width * swing).round() as i32;
        self.head.x = (TAU * self.ripple - 0.7).sin().round() as i32;
        self.feet[leg] = Vec2::new(5.0, 6.0) * lift;
        self.feet[1 - leg] = Vec2::new(-1.5 * lift, 0.0);
        let out = match view.angle() {
            Angle::HalfFront => [1.0, -1.0],
            _ => [-1.0, 1.0],
        };
        for (i, sign) in out.into_iter().enumerate() {
            let wave = if i == leg { -swing.abs() } else { swing.abs() };
            self.hands[i] = Vec2::new(sign * (7.5 - wave.abs() * 3.0), 1.0 - 7.0 * wave);
            self.elbows[i] = sign;
        }
        self.face = Face::Glad;
        self.sway = -2.0 * swing;
        self.stream = 0.3 + lift * 0.3;
        self.lift = (lift * 2.0) as i32;
    }

    fn celebrate(&mut self, frame: usize, view: View) {
        // Присел, подпрыгнул с поднятыми руками, приземлился, ещё раз вскинул кулаки.
        let up = [0, -1, -2, -2, -1, 0, 0, 0][frame];
        self.hips = up + [2, 0, 0, 0, 0, 2, 1, 0][frame];
        let high = [0.2, 0.8, 1.0, 1.0, 0.9, 0.7, 1.0, 0.8][frame];
        // Вполоборота лицом дальняя рука справа на экране, а спиной — слева.
        let goals = match view.angle() {
            Angle::Side => [Vec2::new(4.5, -7.0), Vec2::new(2.0, -8.0)],
            Angle::HalfFront => [Vec2::new(4.5, -7.0), Vec2::new(-4.5, -7.0)],
            _ => [Vec2::new(-4.5, -7.0), Vec2::new(4.5, -7.0)],
        };
        for (hand, goal) in self.hands.iter_mut().zip(goals) {
            *hand = hand.lerp(goal, high);
        }
        self.elbows = match view.angle() {
            Angle::Side => [1.0; 2],
            Angle::HalfFront => [1.0, -1.0],
            _ => [-1.0, 1.0],
        };
        // Сам прыжок невысок: голове нужен запас до края кадра, поэтому поджаты ноги.
        let off = -up as f32 * 1.8;
        self.feet = [
            Vec2::new(1.0, off),
            Vec2::new(-1.0, off + f32::from(u8::from(up < -1))),
        ];
        self.face = Face::Glad;
        self.lift = [0, 0, 1, 2, 2, 1, 0, 0][frame];
        self.stream = [0.0, 0.0, 0.2, 0.5, 0.5, 0.2, 0.0, 0.0][frame];
    }

    /// Руки разведены и качаются навстречу друг другу.
    fn conduct(&mut self, part: f32) {
        let swing = (TAU * part).sin() * 2.2;
        self.hands = [Vec2::new(-6.0, -1.5 - swing), Vec2::new(6.0, -1.5 + swing)];
        self.elbows = [-1.0, 1.0];
        self.chest.y = i32::from(part >= 0.5);
        self.sway = swing * 0.3;
    }

    fn jump(&mut self, frame: usize, view: View) {
        // Взлёт, верх, падение.
        self.feet = [
            Vec2::new(2.0, [0.5, 2.5, 1.0][frame]),
            Vec2::new(-1.5, [0.0, 3.0, 1.5][frame]),
        ];
        self.hands = if view.is_side() {
            [Vec2::new(5.0, 2.0), Vec2::new(-4.0, 3.5)]
        } else {
            [Vec2::new(-4.5, 3.0), Vec2::new(4.5, 3.0)]
        };
        self.lift = [0, 1, 3][frame];
        self.sway = [0.5, 1.5, 1.0][frame];
        self.stream = [0.1, 0.5, 0.8][frame];
    }
}

/// Походка: всё, чем бег отличается от шага.
struct Steps {
    /// Сколько ступня проходит по земле и какую часть цикла она на ней стоит.
    reach: f32,
    duty: f32,
    lift: f32,
    /// Насколько таз ниже обычного на каждом кадре шага.
    bob: [i32; 4],
    lean: i32,
    /// Размах рук и насколько они согнуты.
    swing: f32,
    bend: f32,
    drag: f32,
    flare: i32,
    stream: f32,
}

/// Вес переносится на ногу на втором кадре, над опорной ногой тело выше всего.
const WALK: Steps = Steps {
    reach: 9.0,
    duty: 0.62,
    lift: 2.2,
    bob: [0, 1, 0, -1],
    lean: 0,
    swing: 3.2,
    bend: 0.0,
    drag: 1.4,
    flare: 0,
    stream: 0.35,
};
const RUN: Steps = Steps {
    reach: 11.0,
    duty: 0.37,
    lift: 4.6,
    bob: [1, 1, -1, -1],
    lean: 2,
    swing: 3.8,
    bend: 5.0,
    drag: 4.0,
    flare: 2,
    stream: 0.9,
};

impl Steps {
    /// Сколько ступня впереди таза и сколько над землёй.
    fn foot(&self, phase: f32) -> Vec2 {
        let phase = phase.fract();
        if phase < self.duty {
            return Vec2::new(self.reach * (0.5 - phase / self.duty), 0.0);
        }
        let part = (phase - self.duty) / (1.0 - self.duty);
        let ahead = part * part * (3.0 - 2.0 * part) - 0.5;
        let height = (TAU / 2.0 * part.powf(0.7)).sin() * self.lift;
        Vec2::new(self.reach * ahead, height)
    }
}
