//! Собирает персонажа из слоёв по позе. Каждый слой рисуется отдельно и ложится на прежние
//! с узкой тенью, порядок зависит от того, с какой стороны на персонажа смотрят.

use bevy::math::{IVec2, Vec2, Vec3};

use super::{
    canvas::{Cloth, Dye, FLOOR, HEIGHT, Layer, Mask, OUTLINE, WIDTH},
    finery,
    look::{Build, Hair, Look, Neckwear, Outfit, Visage, Wrap},
    masks,
    pose::{Angle, Carry, Face, Pose, View},
};
use crate::art::{
    axe::{Axe, Material},
    hero,
};

/// Середина кадра.
const MIDDLE: i32 = 16;
const HEAD_TOP: i32 = 3;
const CHEST_TOP: i32 = 20;
const HIPS: i32 = 29;
const UPPER_ARM: f32 = 4.6;
const FOREARM: f32 = 4.6;
/// Толщина голой ноги у колена и у щиколотки.
const BARE_LEG: (f32, f32) = (2.4, 2.0);
/// Земля на экране сжата по вертикали.
const TILT: f32 = 0.4;
/// Вполоборота шаг виден укороченным: столько от него остаётся вдоль экрана и поперёк.
const HALF_STEP: Vec2 = Vec2::new(0.72, 0.3);
/// Насколько вполоборота разведены ступни: ближняя ниже дальней.
const HALF_STANCE: Vec2 = Vec2::new(2.5, 0.9);

/// Слой: рисуется сам по себе, ничего не зная о соседях.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Staff,
    Locks,
    Cape,
    Carried,
    Legs,
    Torso,
    Satchel,
    Held,
    Arms,
    Mantle,
    Head,
    Scarf,
    ScarfTail,
    RaisedHands,
    FarArm,
    NearArm,
}

/// Персонаж целиком, без контура, света и тени на земле.
pub fn draw(look: &Look, pose: &Pose, view: View) -> Layer {
    let angle = view.angle();
    let pose = built(look, pose);
    let artist = Artist {
        look,
        pose: &pose,
        angle,
    };
    let order: &[Slot] = match angle {
        Angle::Front => &[
            Slot::Cape,
            Slot::Staff,
            Slot::Carried,
            Slot::Locks,
            Slot::Legs,
            Slot::Torso,
            Slot::Satchel,
            Slot::Held,
            Slot::Arms,
            Slot::Mantle,
            Slot::Head,
            Slot::Scarf,
            Slot::ScarfTail,
            Slot::RaisedHands,
        ],
        Angle::HalfFront => &[
            Slot::Cape,
            Slot::Staff,
            Slot::Carried,
            Slot::Locks,
            Slot::ScarfTail,
            Slot::FarArm,
            Slot::Legs,
            Slot::Torso,
            Slot::Satchel,
            Slot::Held,
            Slot::NearArm,
            Slot::Mantle,
            Slot::Head,
            Slot::Scarf,
            Slot::RaisedHands,
        ],
        Angle::Side => &[
            Slot::FarArm,
            Slot::Staff,
            Slot::Carried,
            Slot::Cape,
            Slot::Legs,
            Slot::Torso,
            Slot::Satchel,
            Slot::Held,
            Slot::ScarfTail,
            Slot::NearArm,
            Slot::Mantle,
            Slot::Locks,
            Slot::Head,
            Slot::Scarf,
        ],
        Angle::HalfBack => &[
            Slot::Held,
            Slot::FarArm,
            Slot::Legs,
            Slot::Torso,
            Slot::NearArm,
            Slot::Cape,
            Slot::ScarfTail,
            Slot::Carried,
            Slot::Scarf,
            Slot::Locks,
            Slot::Head,
            Slot::Staff,
        ],
        Angle::Back => &[
            Slot::Held,
            Slot::Legs,
            Slot::Torso,
            Slot::Arms,
            Slot::Cape,
            Slot::ScarfTail,
            Slot::Carried,
            Slot::Scarf,
            Slot::Locks,
            Slot::Head,
            Slot::Staff,
        ],
    };
    let mut whole = Layer::default();
    for part in order {
        whole.cover(&artist.layer(*part));
    }
    if view.is_mirrored() {
        whole.mirrored()
    } else {
        whole
    }
}

/// Поза с поправкой на рост: у маленького всё выше ног опущено.
fn built(look: &Look, pose: &Pose) -> Pose {
    let head = match look.build {
        Build::Usual => pose.head,
        // Шея короткая: выше обычного голова не поднимается.
        Build::Small => pose.head.max(IVec2::new(pose.head.x, 0)),
    };
    Pose {
        hips: pose.hips + look.build.short(),
        head,
        ..*pose
    }
}

struct Artist<'a> {
    look: &'a Look,
    pose: &'a Pose,
    angle: Angle,
}

impl Artist<'_> {
    fn layer(&self, slot: Slot) -> Layer {
        match slot {
            Slot::Staff => self.staff(),
            Slot::Locks => self.locks(),
            Slot::Cape => self.cape(),
            Slot::Carried => self.carried(),
            Slot::Legs => self.legs(),
            Slot::Torso => self.torso(),
            Slot::Satchel => self.satchel(),
            Slot::Held => self.held(),
            Slot::Arms => self.arms(),
            Slot::Mantle => self.mantle(),
            Slot::Head => self.head(),
            Slot::Scarf => self.scarf(),
            Slot::ScarfTail => self.scarf_tail(),
            Slot::RaisedHands => self.raised_hands(),
            Slot::FarArm => self.far_arm(),
            Slot::NearArm => self.near_arm(),
        }
    }

    /// Сдвиг груди от обычного места.
    fn chest(&self) -> IVec2 {
        self.pose.chest + IVec2::Y * self.pose.hips
    }

    fn head_shift(&self) -> IVec2 {
        let shift = self.chest() + self.pose.head;
        // Колпак высокий: в прыжке голова уходит в плечи, а не за край картинки.
        let highest = if self.look.has_hat { 2 } else { i32::MIN };
        shift.with_y(shift.y.max(highest))
    }

    fn is_side(&self) -> bool {
        self.angle == Angle::Side
    }

    /// Идёт вдоль экрана, хотя бы наискось: ткань отлетает влево, за спину.
    fn is_along(&self) -> bool {
        !matches!(self.angle, Angle::Front | Angle::Back)
    }

    fn legs(&self) -> Layer {
        let mut layer = Layer::default();
        let mut feet = [0, 1];
        // Дальняя нога рисуется первой.
        if self.angle == Angle::Front && self.pose.feet[0].x > self.pose.feet[1].x
            || self.angle == Angle::Back && self.pose.feet[0].x < self.pose.feet[1].x
        {
            feet.reverse();
        }
        for index in feet {
            let foot = self.pose.feet[index];
            layer.cover(&if self.is_along() {
                self.walking_leg(foot, index == 0)
            } else {
                self.facing_leg(foot, [-1.0, 1.0][index])
            });
        }
        layer
    }

    /// Нога анфас или со спины: шаг виден только тем, что ступня ниже или выше.
    fn facing_leg(&self, foot: Vec2, side: f32) -> Layer {
        let mut leg = Layer::default();
        let toward = if self.angle == Angle::Front {
            1.0
        } else {
            -1.0
        };
        let down = foot.x * toward * TILT;
        let hip = Vec2::new(
            MIDDLE as f32 + 0.5 + side * 2.4,
            (HIPS + self.pose.hips) as f32 + 0.5,
        );
        let sole = FLOOR as f32 + down - foot.y;
        let x = (hip.x + side * 0.6).floor();
        let floor = sole.round() as i32;
        if self.look.outfit == Outfit::Dress {
            let shoe = if toward > 0.0 {
                finery::SHOE_FRONT
            } else {
                finery::SHOE_BACK
            };
            let x = x - side;
            let ankle = Vec2::new(x + 0.5, sole - 1.5);
            leg.ribbon(&[hip, ankle], BARE_LEG, Cloth::Skin);
            leg.stamp(IVec2::new(x as i32 - 1, floor - 2), shoe);
            return leg;
        }
        let top = Vec2::new(x + 0.5, sole - 3.5);
        leg.ribbon(&[hip, top], (4.8, 4.0), Cloth::Pants);
        let corner = IVec2::new(x as i32 - 3 + i32::from(side > 0.0), floor - 4);
        leg.stamp(corner, masks::BOOT_FRONT);
        leg
    }

    /// Нога сбоку или вполоборота.
    fn walking_leg(&self, foot: Vec2, is_far: bool) -> Layer {
        let mut leg = Layer::default();
        // Ближняя нога вполоборота ниже дальней, а вперёд — это вниз или вверх.
        let (stance, step) = match self.angle {
            Angle::HalfFront => (Vec2::new(-1.0, 1.0), HALF_STEP),
            Angle::HalfBack => (Vec2::ONE, HALF_STEP * Vec2::new(1.0, -1.0)),
            _ => (Vec2::ZERO, Vec2::X),
        };
        let stance = stance * HALF_STANCE * if is_far { -1.0 } else { 1.0 };
        let across = 16.0 + stance.x + foot.x * step.x;
        let sole = FLOOR as f32 + stance.y + foot.x * step.y - foot.y;
        let hip = Vec2::new(16.0 + stance.x * 0.8, (HIPS + self.pose.hips) as f32);
        let floor = sole.round() as i32;
        // Кости короче вместе с ногой, иначе колено торчало бы вперёд.
        let bone = 4.4 - 0.55 * self.look.build.short() as f32;
        if self.look.outfit == Outfit::Dress {
            let ankle = Vec2::new(across, sole - 1.5);
            let knee = bend(hip, ankle, (bone + 0.6, bone + 0.6), -1.0);
            leg.ribbon(&[hip, knee, ankle], BARE_LEG, Cloth::Skin);
            let shoe = match self.angle {
                Angle::HalfBack => finery::SHOE_BACK,
                _ => finery::SHOE_SIDE,
            };
            leg.stamp(IVec2::new(across.round() as i32 - 1, floor - 2), shoe);
        } else {
            let ankle = Vec2::new(across, sole - 3.5);
            let knee = bend(hip, ankle, (bone, bone), -1.0);
            leg.ribbon(&[hip, knee, ankle], (5.0, 3.8), Cloth::Pants);
            let is_pushing = foot.y > 1.2 && foot.x < 1.0;
            let (mask, back) = match self.angle {
                _ if is_pushing => (masks::BOOT_RAISED, 2),
                Angle::HalfFront => (masks::BOOT_HALF_FRONT, 2),
                Angle::HalfBack => (masks::BOOT_HALF_BACK, 3),
                _ => (masks::BOOT_SIDE, 2),
            };
            let corner = IVec2::new(ankle.x.round() as i32 - back, floor - mask.len() as i32);
            leg.stamp(corner, mask);
        }
        if is_far { shaded(&leg) } else { leg }
    }

    fn torso(&self) -> Layer {
        let mut layer = Layer::default();
        let is_dress = self.look.outfit == Outfit::Dress;
        let (sides, top) = if is_dress {
            (&finery::BODICE, CHEST_TOP - 3)
        } else {
            (&masks::TORSO, CHEST_TOP)
        };
        let (mask, x) = sides.at(self.angle);
        let long = mask.len() as i32 - 1;
        layer.stamp_bent(IVec2::new(x, top), mask, |row| {
            // Грудь подаётся вперёд, пояс остаётся над тазом.
            let up = long - row as i32;
            let part = IVec2::new(self.pose.chest.x, self.pose.chest.y) * up;
            IVec2::new(div_round(part.x, long), div_round(part.y, long)) + IVec2::Y * self.pose.hips
        });
        if is_dress {
            let (skirt, x) = finery::SKIRT.at(self.angle);
            let corner = IVec2::new(x, top + long + 1 + self.pose.hips);
            layer.stamp_bent(corner, skirt, |row| self.trail(row, skirt, 0.3));
        }
        layer
    }

    /// Насколько ряд свободной ткани отлетел в сторону и поднялся: чем ниже, тем сильнее.
    fn trail(&self, row: usize, mask: Mask, loose: f32) -> IVec2 {
        let part = row as f32 / (mask.len() - 1) as f32;
        let away = if self.is_along() { -1.0 } else { 1.0 };
        let aside = away * self.pose.sway * loose * part.powf(1.4);
        let up = self.pose.lift as f32 * loose * part;
        IVec2::new(aside.round() as i32, -up.round() as i32)
    }

    fn satchel(&self) -> Layer {
        let mut layer = Layer::default();
        if !self.look.has_satchel {
            return layer;
        }
        let place = match self.angle {
            Angle::Side => IVec2::new(MIDDLE - 3, 28),
            Angle::HalfFront => IVec2::new(MIDDLE + 2, 27),
            _ => IVec2::new(MIDDLE + 3, 27),
        };
        let swing = i32::from(self.pose.sway.abs() > 1.2);
        let place = place + IVec2::new(-swing, self.pose.hips);
        layer.stamp(place, masks::SATCHEL);
        layer
    }

    fn mantle(&self) -> Layer {
        let mut layer = Layer::default();
        if self.look.wrap == Wrap::None {
            return layer;
        }
        let (mask, x) = match self.angle {
            Angle::Front => (masks::MANTLE_FRONT, MIDDLE - 8),
            Angle::HalfFront => (masks::MANTLE_HALF, MIDDLE - 8),
            _ => (masks::MANTLE_SIDE, MIDDLE - 7),
        };
        layer.stamp(IVec2::new(x, 18) + self.chest(), mask);
        layer
    }

    /// Плащ или шлейф платья. Чем ниже ряд, тем сильнее его уносит.
    fn cape(&self) -> Layer {
        let mut layer = Layer::default();
        if self.look.outfit == Outfit::Dress {
            let (mask, x) = finery::TRAIN.at(self.angle);
            let corner = IVec2::new(x, HIPS - 3 + self.pose.hips);
            layer.stamp_bent(corner, mask, |row| self.trail(row, mask, 0.6));
        }
        let (mask, x) = masks::CAPE.at(self.angle);
        // Короткая накидка — верхние ряды того же плаща.
        let mask = match self.look.wrap {
            Wrap::Cape => mask,
            Wrap::Mantle => &mask[..mask.len() * 5 / 9],
            Wrap::None => return layer,
        };
        let top = match self.angle {
            Angle::Front | Angle::HalfFront => 22,
            Angle::Side => 21,
            Angle::HalfBack | Angle::Back => 19,
        };
        layer.stamp_bent(IVec2::new(x, top) + self.chest(), mask, |row| {
            self.trail(row, mask, 1.0)
        });
        layer
    }

    /// Посох наискось за спиной. Анфас его закрывает тело, со спины он поверх волос.
    fn staff(&self) -> Layer {
        let mut layer = Layer::default();
        if !self.look.has_staff {
            return layer;
        }
        // Угол навершия, верх и низ древка.
        let (head, top, foot) = match self.angle {
            Angle::Front => ((3, 7), (10.0, 14.0), (26.0, 33.0)),
            Angle::HalfFront => ((13, 1), (16.9, 14.0), (7.0, 33.0)),
            Angle::Side => ((2, 8), (8.0, 15.0), (10.0, 34.0)),
            Angle::HalfBack | Angle::Back => ((3, 6), (10.0, 13.0), (22.0, 34.0)),
        };
        // На груди посох держится ремнём, поэтому движется вместе с ней.
        let shift = self.chest() - IVec2::Y * self.look.build.short();
        let ends = [Vec2::from(top), Vec2::from(foot)].map(|end| end + shift.as_vec2());
        layer.ribbon(&ends, (2.2, 2.2), Cloth::Leather);
        if self.angle != Angle::HalfFront {
            layer.stamp(IVec2::from(head) + shift, finery::STAFF_HEAD);
        }
        // Навершие у одного и того же плеча: спереди оно слева, со спины справа.
        if self.angle == Angle::Back {
            layer.mirrored()
        } else {
            layer
        }
    }

    fn arm(&self, index: usize) -> Layer {
        if !self.pose.has_arms {
            return Layer::default();
        }
        let build = self.look.build;
        let shoulder = shoulders(self.pose, self.angle, build)[index];
        arm(shoulder, self.hand(index), self.pose.elbows[index], build)
    }

    /// Куда тянется кисть.
    fn hand(&self, index: usize) -> Vec2 {
        let build = self.look.build;
        // Инструмент вполоборота держат там же, где сбоку.
        let is_holding = matches!(self.pose.carry, Carry::Hands { .. });
        let from = if is_holding && self.is_along() {
            Angle::Side
        } else {
            self.angle
        };
        shoulders(self.pose, from, build)[index] + self.pose.hands[index] * build.reach()
    }

    fn arms(&self) -> Layer {
        let mut layer = self.arm(0);
        layer.cover(&self.arm(1));
        layer
    }

    /// Рука у лица или над головой не прячется за волосами.
    fn raised_hands(&self) -> Layer {
        let mut layer = Layer::default();
        for index in 0..2 {
            if self.pose.hands[index].y < -3.0 {
                layer.cover(&self.arm(index));
            }
        }
        layer
    }

    fn far_arm(&self) -> Layer {
        shaded(&self.arm(0))
    }

    fn near_arm(&self) -> Layer {
        self.arm(1)
    }

    fn head(&self) -> Layer {
        let mut layer = Layer::default();
        let shift = self.head_shift() + IVec2::Y * HEAD_TOP;
        if let Some(visage) = self.look.gaze.visage(self.angle) {
            let x = match self.angle {
                Angle::Front => 10,
                Angle::HalfFront => 11,
                _ => 12,
            };
            let corner = shift + IVec2::new(x, 6);
            layer.stamp(corner, visage.mask);
            self.expression(&mut layer, corner, visage);
        } else if self.angle == Angle::HalfBack {
            layer.stamp(shift + IVec2::new(19, 9), masks::CHEEK);
        }
        let mut top = Layer::default();
        let (hair, x) = self.look.hair.crown().at(self.angle);
        // Макушка под колпаком не видна, иначе волосы торчали бы над полями.
        let hidden = if self.look.has_hat {
            finery::UNDER_HAT
        } else {
            0
        };
        top.stamp(shift + IVec2::new(x, hidden as i32), &hair[hidden..]);
        layer.cover(&top);
        if self.look.has_hat {
            let mut hat = Layer::default();
            let (mask, x) = finery::HAT.at(self.angle);
            hat.stamp(shift + IVec2::new(x, -3), mask);
            layer.cover(&hat);
        }
        layer
    }

    /// Длинные волосы ниже ушей: спереди за плечами, со спины поверх плаща.
    fn locks(&self) -> Layer {
        let mut layer = Layer::default();
        if let Some(locks) = self.look.hair.locks() {
            let (mask, x) = locks.at(self.angle);
            let corner = IVec2::new(x, HEAD_TOP + 12) + self.head_shift();
            let away = if self.is_along() { -1.0 } else { 1.0 };
            // До пояса волосы тяжелее: их уносит слабее.
            let loose = if self.look.hair == Hair::Flowing {
                0.04
            } else {
                0.12
            };
            layer.stamp_bent(corner, mask, |row| {
                let aside = away * self.pose.sway * loose * row as f32;
                IVec2::X * aside.round() as i32
            });
        }
        layer
    }

    fn expression(&self, layer: &mut Layer, corner: IVec2, visage: &Visage) {
        if self.pose.face == Face::Open {
            return;
        }
        let skin = Dye::new(Cloth::Skin, 2);
        for (index, left) in visage.eyes.iter().enumerate() {
            for y in visage.row..visage.row + 3 {
                for x in 0..visage.wide {
                    layer.put(corner + IVec2::new(left + x, y), skin);
                }
            }
            // Веко тянется к виску: дуга в обе стороны вместе с бровью похожа на очки.
            let is_left = index == 0 && visage.eyes.len() > 1;
            let temple = if is_left { -1 } else { visage.wide };
            let (lid, end) = match self.pose.face {
                Face::Glad => (1, 2),
                _ => (2, 1),
            };
            for x in 0..visage.wide {
                layer.put(corner + IVec2::new(left + x, visage.row + lid), OUTLINE);
            }
            layer.put(
                corner + IVec2::new(left + temple, visage.row + end),
                OUTLINE,
            );
        }
        if self.pose.face == Face::Glad
            && let Some(left) = visage.mouth
        {
            for x in left..left + 3 {
                layer.put(corner + IVec2::new(x, 7), Dye::new(Cloth::Skin, 0));
                layer.put(corner + IVec2::new(x, 8), Dye::new(Cloth::Scarf, 2));
            }
        }
    }

    fn scarf(&self) -> Layer {
        let mut layer = Layer::default();
        if self.look.neckwear == Neckwear::None {
            return layer;
        }
        let (mask, x) = if self.is_side() {
            (masks::SCARF_SIDE, MIDDLE - 5)
        } else {
            (masks::SCARF_FRONT, MIDDLE - 6)
        };
        layer.stamp(IVec2::new(x, 18) + self.chest(), mask);
        layer
    }

    /// Длинный конец шарфа: висит, а на ходу и по ветру летит волной.
    fn scarf_tail(&self) -> Layer {
        let mut layer = Layer::default();
        if self.look.neckwear != Neckwear::Scarf {
            return layer;
        }
        let root = match self.angle {
            Angle::Front => Vec2::new(19.5, 21.5),
            Angle::HalfFront => Vec2::new(11.0, 20.5),
            Angle::Side => Vec2::new(12.0, 20.5),
            Angle::HalfBack => Vec2::new(12.5, 21.0),
            Angle::Back => Vec2::new(12.5, 21.0),
        } + self.chest().as_vec2();
        let is_side = self.is_along();
        let mut points = vec![root];
        let count = if self.angle == Angle::Front { 5 } else { 6 };
        for index in 1..=count {
            let part = index as f32 / count as f32;
            let wave = ((self.pose.ripple * 2.0 - part * 0.9) * std::f32::consts::TAU).sin();
            // Вниз — 0, назад — 90 градусов.
            let stream = if is_side {
                self.pose.stream
            } else {
                self.pose.stream * 0.35
            };
            // Спереди и сзади подол уносит вправо, сбоку — за спину.
            let sway = if is_side {
                self.pose.sway * 0.1
            } else {
                self.pose.sway * -0.22
            };
            let angle = (stream * 1.45 + sway + wave * (0.10 + 0.4 * self.pose.stream) * part)
                .clamp(-0.9, 1.75);
            let way = Vec2::new(-angle.sin(), angle.cos());
            let last = points[index - 1];
            let next = last + way * 1.6;
            // Ветер не выносит конец за край картинки: там нужно место и контуру.
            points.push(next.clamp(
                Vec2::splat(3.0),
                Vec2::new(WIDTH as f32 - 3.0, HEIGHT as f32),
            ));
        }
        layer.ribbon(&points, (2.6, 3.6), Cloth::Scarf);
        // Бахрома.
        let end = points[count];
        let way = (end - points[count - 1]).normalize_or(Vec2::Y);
        for side in [-1.2, 0.6] {
            let at = (end + way * 2.4 + way.perp() * side).floor().as_ivec2();
            if (1..WIDTH - 1).contains(&at.x) {
                layer.put(at, Dye::new(Cloth::Scarf, 1));
            }
        }
        layer
    }

    /// Инструмент за спиной.
    fn carried(&self) -> Layer {
        let mut layer = Layer::default();
        if let (Carry::Back, Some(instrument)) = (self.pose.carry, self.look.instrument) {
            let (place, neck, thin) = match self.angle {
                Angle::Front => (Vec2::new(10.0, 27.5), Vec2::new(0.87, -0.5), 0.95),
                Angle::HalfFront => (Vec2::new(9.0, 27.5), Vec2::new(0.3, -0.95), 0.75),
                Angle::Side => (Vec2::new(8.5, 27.5), Vec2::new(-0.18, -0.98), 0.55),
                Angle::HalfBack => (Vec2::new(13.0, 28.0), Vec2::new(-0.35, -0.94), 0.8),
                Angle::Back => (Vec2::new(18.5, 28.0), Vec2::new(-0.8, -0.6), 0.9),
            };
            let shift = self.chest().as_vec2();
            instrument.draw(&mut layer, place + shift, neck, thin);
        }
        layer
    }

    /// Инструмент в руках.
    fn held(&self) -> Layer {
        let mut layer = Layer::default();
        if let (Carry::Hands { place, neck }, Some(instrument)) =
            (self.pose.carry, self.look.instrument)
        {
            let chest = Vec2::new(MIDDLE as f32 + 0.5, CHEST_TOP as f32 + 1.5);
            let flip = if self.angle == Angle::Back { -1.0 } else { 1.0 };
            let flip = Vec2::new(flip, 1.0);
            let place = chest + self.chest().as_vec2() + place * flip;
            let thin = if self.is_side() { 0.8 } else { 1.0 };
            instrument.draw(&mut layer, place, neck * flip, thin);
        }
        layer
    }
}

/// Плечи в порядке рук позы. Повороты влево отражаются позже, вместе со всем рисунком.
fn shoulders(pose: &Pose, angle: Angle, build: Build) -> [Vec2; 2] {
    let places = match angle {
        Angle::Front | Angle::Back => [Vec2::new(11.7, 23.0), Vec2::new(21.3, 23.0)],
        // Ближнее плечо ниже дальнего.
        Angle::HalfFront => [Vec2::new(20.4, 22.6), Vec2::new(12.0, 23.2)],
        Angle::Side => [Vec2::new(18.5, 23.0), Vec2::new(15.0, 23.0)],
        Angle::HalfBack => [Vec2::new(11.8, 22.6), Vec2::new(20.2, 23.2)],
    };
    // У маленького плечи уже и ближе к голове.
    let small = match build {
        Build::Usual => Vec2::ZERO,
        Build::Small => Vec2::new(0.12, 1.5),
    };
    let shift = pose.chest + IVec2::Y * pose.hips;
    places.map(|place| {
        let inward = (MIDDLE as f32 + 0.5 - place.x) * small.x;
        place + Vec2::new(inward, -small.y) + shift.as_vec2()
    })
}

/// Просторный рукав, собранный у запястья, и кисть.
fn arm(shoulder: Vec2, hand: Vec2, elbow: f32, build: Build) -> Layer {
    let mut layer = Layer::default();
    let (upper, forearm) = (UPPER_ARM * build.reach(), FOREARM * build.reach());
    let elbow = bend(shoulder, hand, (upper, forearm), elbow);
    let hand = elbow + (hand - elbow).clamp_length_max(forearm);
    let wide = match build {
        Build::Usual => (3.8, 3.2),
        Build::Small => (3.2, 2.8),
    };
    layer.ribbon(&[shoulder, elbow, hand], wide, Cloth::Shirt);
    layer.stamp(palm(elbow, hand), masks::HAND);
    layer
}

/// Левый верхний угол кисти.
fn palm(elbow: Vec2, hand: Vec2) -> IVec2 {
    let way = (hand - elbow).normalize_or(Vec2::Y);
    (hand + way * 1.2 - 1.5).round().as_ivec2()
}

/// Точка кисти, поднятой справа на экране, если персонаж стоит лицом к зрителю.
pub fn raised_hand(look: &Look, pose: &Pose) -> IVec2 {
    let pose = built(look, pose);
    let artist = Artist {
        look,
        pose: &pose,
        angle: Angle::Front,
    };
    artist.hand(1).floor().as_ivec2()
}

/// Обе руки на топорище. Кисти и топор берутся из общей позы героя: у всех обликов удар один.
pub fn arms_with_axe(
    look: &Look,
    pose: &Pose,
    view: View,
    arms: [[Vec3; 3]; 2],
    axe: &Axe,
) -> Layer {
    let on_picture = |place: Vec3| {
        let up = place.y * hero::TILT + place.z;
        Vec2::new(MIDDLE as f32 + 0.5 + place.x, FLOOR as f32 - up)
    };
    let mut layer = Layer::default();
    for piece in axe.pieces() {
        let cloth = match piece.material {
            Material::Wood => Cloth::Leather,
            Material::Steel => Cloth::Shirt,
        };
        let ends = [on_picture(piece.from.0), on_picture(piece.to.0)];
        layer.ribbon(&ends, (piece.from.1 * 2.0, piece.to.1 * 2.0), cloth);
    }
    let mut shoulders = shoulders(&built(look, pose), view.angle(), look.build);
    if view.is_mirrored() {
        for shoulder in &mut shoulders {
            shoulder.x = WIDTH as f32 - shoulder.x;
        }
    }
    // У героя первой идёт левая рука, а у рисунка — та, что слева на экране или дальше.
    let hands = if view == View::Front || view.is_mirrored() {
        [arms[1][2], arms[0][2]]
    } else {
        [arms[0][2], arms[1][2]]
    };
    let elbow = if view.is_mirrored() { -1.0 } else { 1.0 };
    for (shoulder, hand) in shoulders.into_iter().zip(hands) {
        layer.cover(&arm(shoulder, on_picture(hand), elbow, look.build));
    }
    layer
}

/// То, что дальше от зрителя, на ступень темнее.
fn shaded(layer: &Layer) -> Layer {
    let mut dark = layer.clone();
    for at in Layer::places() {
        if let Some(dye) = layer.get(at) {
            dark.put(at, dye.lit(-1));
        }
    }
    dark
}

/// Средний сустав между `from` и `to`. Знак `side` решает, в какую сторону он согнут.
fn bend(from: Vec2, to: Vec2, (upper, lower): (f32, f32), side: f32) -> Vec2 {
    let line = to - from;
    let long = line.length().clamp(0.5, upper + lower);
    let way = line.normalize_or(Vec2::Y);
    let near = (long * long + upper * upper - lower * lower) / (2.0 * long);
    let out = (upper * upper - near * near).max(0.0).sqrt();
    from + way * near + way.perp() * out * side
}

fn div_round(value: i32, by: i32) -> i32 {
    (value as f32 / by as f32).round() as i32
}
