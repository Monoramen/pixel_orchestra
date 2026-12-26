//! Собирает музыканта из слоёв по позе. Каждый слой рисуется отдельно и ложится на прежние
//! с узкой тенью, порядок зависит от того, с какой стороны на музыканта смотрят.

use bevy::math::{IVec2, Vec2, Vec3};

use super::{
    canvas::{Cloth, Dye, FLOOR, HEIGHT, Layer, OUTLINE, WIDTH},
    look::{Hair, Look, Neckwear, Wrap},
    masks,
    pose::{Carry, Face, Pose, View},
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
/// Земля на экране сжата по вертикали.
const TILT: f32 = 0.4;

/// Слой: рисуется сам по себе, ничего не зная о соседях.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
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
    let artist = Artist { look, pose, view };
    let order: &[Slot] = match view {
        View::Front => &[
            Slot::Cape,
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
        View::Back => &[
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
        ],
        View::Left | View::Right => &[
            Slot::FarArm,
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
    };
    let mut whole = Layer::default();
    for part in order {
        whole.cover(&artist.layer(*part));
    }
    if view == View::Left {
        whole.mirrored()
    } else {
        whole
    }
}

struct Artist<'a> {
    look: &'a Look,
    pose: &'a Pose,
    view: View,
}

impl Artist<'_> {
    fn layer(&self, slot: Slot) -> Layer {
        match slot {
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
        self.chest() + self.pose.head
    }

    fn shoulders(&self) -> [Vec2; 2] {
        shoulders(self.pose, self.view)
    }

    fn legs(&self) -> Layer {
        let mut layer = Layer::default();
        let mut feet = [0, 1];
        // Дальняя нога рисуется первой.
        if self.view == View::Front && self.pose.feet[0].x > self.pose.feet[1].x
            || self.view == View::Back && self.pose.feet[0].x < self.pose.feet[1].x
        {
            feet.reverse();
        }
        for index in feet {
            let mut leg = Layer::default();
            let foot = self.pose.feet[index];
            let side = [-1.0, 1.0][index];
            if self.view.is_side() {
                self.side_leg(&mut leg, foot, index == 0);
            } else {
                let toward = if self.view == View::Front { 1.0 } else { -1.0 };
                let down = foot.x * toward * TILT;
                let hip = Vec2::new(
                    MIDDLE as f32 + 0.5 + side * 2.4,
                    (HIPS + self.pose.hips) as f32 + 0.5,
                );
                let sole = FLOOR as f32 + down - foot.y;
                let x = (hip.x + side * 0.6).floor();
                let top = Vec2::new(x + 0.5, sole - 3.5);
                leg.ribbon(&[hip, top], (4.8, 4.0), Cloth::Pants);
                let corner = IVec2::new(
                    x as i32 - 3 + i32::from(side > 0.0),
                    sole.round() as i32 - 4,
                );
                leg.stamp(corner, masks::BOOT_FRONT);
            }
            layer.cover(&leg);
        }
        layer
    }

    fn side_leg(&self, leg: &mut Layer, foot: Vec2, is_far: bool) {
        let hip = Vec2::new(16.0, (HIPS + self.pose.hips) as f32);
        let ankle = Vec2::new(16.0 + foot.x, FLOOR as f32 - 3.5 - foot.y);
        let knee = bend(hip, ankle, (4.4, 4.4), -1.0);
        leg.ribbon(&[hip, knee, ankle], (5.0, 3.8), Cloth::Pants);
        let is_pushing = foot.y > 1.2 && foot.x < 1.0;
        let (mask, across) = if is_pushing {
            (masks::BOOT_RAISED, 2)
        } else {
            (masks::BOOT_SIDE, 2)
        };
        let corner = IVec2::new(
            ankle.x.round() as i32 - across,
            (FLOOR as f32 - foot.y).round() as i32 - mask.len() as i32,
        );
        leg.stamp(corner, mask);
        if is_far {
            *leg = shaded(leg);
        }
    }

    fn torso(&self) -> Layer {
        let mut layer = Layer::default();
        let (mask, x) = match self.view {
            View::Front => (masks::TORSO_FRONT, MIDDLE - 5),
            View::Back => (masks::TORSO_BACK, MIDDLE - 5),
            _ => (masks::TORSO_SIDE, MIDDLE - 4),
        };
        let long = mask.len() as i32 - 1;
        layer.stamp_bent(IVec2::new(x, CHEST_TOP), mask, |row| {
            // Грудь подаётся вперёд, пояс остаётся над тазом.
            let up = long - row as i32;
            let part = IVec2::new(self.pose.chest.x, self.pose.chest.y) * up;
            IVec2::new(div_round(part.x, long), div_round(part.y, long)) + IVec2::Y * self.pose.hips
        });
        layer
    }

    fn satchel(&self) -> Layer {
        let mut layer = Layer::default();
        if !self.look.has_satchel {
            return layer;
        }
        let place = if self.view.is_side() {
            IVec2::new(MIDDLE - 3, 28)
        } else {
            IVec2::new(MIDDLE + 3, 27)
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
        let (mask, x) = if self.view == View::Front {
            (masks::MANTLE_FRONT, MIDDLE - 8)
        } else {
            (masks::MANTLE_SIDE, MIDDLE - 7)
        };
        layer.stamp(IVec2::new(x, 18) + self.chest(), mask);
        layer
    }

    /// Плащ. Чем ниже ряд, тем сильнее его уносит.
    fn cape(&self) -> Layer {
        let mut layer = Layer::default();
        if self.look.wrap == Wrap::None {
            return layer;
        }
        let (mask, corner) = match self.view {
            View::Front => (masks::CAPE_FRONT, IVec2::new(MIDDLE - 7, 22)),
            View::Back => (masks::CAPE_BACK, IVec2::new(MIDDLE - 7, 19)),
            _ => (masks::CAPE_SIDE, IVec2::new(MIDDLE - 9, 21)),
        };
        // Короткая накидка — верхние ряды того же плаща.
        let mask = match self.look.wrap {
            Wrap::Mantle => &mask[..mask.len() * 5 / 9],
            _ => mask,
        };
        let long = (mask.len() - 1) as f32;
        let away = if self.view.is_side() { -1.0 } else { 1.0 };
        layer.stamp_bent(corner + self.chest(), mask, |row| {
            let part = row as f32 / long;
            let aside = away * self.pose.sway * part.powf(1.4);
            let up = self.pose.lift as f32 * part;
            IVec2::new(aside.round() as i32, -up.round() as i32)
        });
        layer
    }

    fn arm(&self, index: usize) -> Layer {
        if !self.pose.has_arms {
            return Layer::default();
        }
        let shoulder = self.shoulders()[index];
        arm(
            shoulder,
            shoulder + self.pose.hands[index],
            self.pose.elbows[index],
        )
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
        let hair = self.look.hair.crown();
        let (face, hair, face_at, hair_at) = match self.view {
            View::Front => (Some(masks::FACE_FRONT), hair.front, 10, 7),
            View::Back => (None, hair.back, 0, 7),
            _ => (Some(masks::FACE_SIDE), hair.side, 12, 6),
        };
        if let Some(face) = face {
            let corner = shift + IVec2::new(face_at, 6);
            layer.stamp(corner, face);
            self.expression(&mut layer, corner);
        }
        let mut top = Layer::default();
        top.stamp(shift + IVec2::X * hair_at, hair);
        layer.cover(&top);
        layer
    }

    /// Длинные волосы ниже ушей: спереди за плечами, со спины поверх плаща.
    fn locks(&self) -> Layer {
        let mut layer = Layer::default();
        if self.look.hair == Hair::Long {
            let (mask, x) = match self.view {
                View::Front => (masks::LOCKS_FRONT, 6),
                View::Back => (masks::LOCKS_BACK, 8),
                _ => (masks::LOCKS_SIDE, 6),
            };
            let away = if self.view.is_side() { -1.0 } else { 1.0 };
            let corner = IVec2::new(x, HEAD_TOP + 12) + self.head_shift();
            layer.stamp_bent(corner, mask, |row| {
                let aside = away * self.pose.sway * 0.12 * row as f32;
                IVec2::X * aside.round() as i32
            });
        }
        layer
    }

    fn expression(&self, layer: &mut Layer, corner: IVec2) {
        if self.pose.face == Face::Open {
            return;
        }
        let skin = Dye::new(Cloth::Skin, 2);
        let eyes: &[i32] = if self.view.is_side() { &[6] } else { &[3, 8] };
        for left in eyes {
            for y in 3..6 {
                for x in 0..2 {
                    layer.put(corner + IVec2::new(left + x, y), skin);
                }
            }
            // Веко тянется к виску: дуга в обе стороны вместе с бровью похожа на очки.
            let temple = if *left == 3 { -1 } else { 2 };
            let (lid, end) = match self.pose.face {
                Face::Glad => (4, 5),
                _ => (5, 4),
            };
            for (x, y) in [(0, lid), (1, lid), (temple, end)] {
                layer.put(corner + IVec2::new(left + x, y), OUTLINE);
            }
        }
        if self.pose.face == Face::Glad && !self.view.is_side() {
            for x in 5..8 {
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
        let (mask, x) = if self.view.is_side() {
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
        let root = match self.view {
            View::Front => Vec2::new(19.5, 21.5),
            View::Back => Vec2::new(12.5, 21.0),
            _ => Vec2::new(12.0, 20.5),
        } + self.chest().as_vec2();
        let is_side = self.view.is_side();
        let mut points = vec![root];
        let count = if self.view == View::Front { 5 } else { 6 };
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
            let (place, neck, thin) = match self.view {
                View::Front => (Vec2::new(10.0, 27.5), Vec2::new(0.87, -0.5), 0.95),
                View::Back => (Vec2::new(18.5, 28.0), Vec2::new(-0.8, -0.6), 0.9),
                _ => (Vec2::new(8.5, 27.5), Vec2::new(-0.18, -0.98), 0.55),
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
            let flip = if self.view == View::Back { -1.0 } else { 1.0 };
            let flip = Vec2::new(flip, 1.0);
            let place = chest + self.chest().as_vec2() + place * flip;
            let thin = if self.view.is_side() { 0.8 } else { 1.0 };
            instrument.draw(&mut layer, place, neck * flip, thin);
        }
        layer
    }
}

/// Плечи в порядке рук позы. Вид слева отражается позже, вместе со всем рисунком.
fn shoulders(pose: &Pose, view: View) -> [Vec2; 2] {
    let places = if view.is_side() {
        [Vec2::new(18.5, 23.0), Vec2::new(15.0, 23.0)]
    } else {
        [Vec2::new(11.7, 23.0), Vec2::new(21.3, 23.0)]
    };
    let shift = pose.chest + IVec2::Y * pose.hips;
    places.map(|place| place + shift.as_vec2())
}

/// Просторный рукав, собранный у запястья, и кисть.
fn arm(shoulder: Vec2, hand: Vec2, elbow: f32) -> Layer {
    let mut layer = Layer::default();
    let elbow = bend(shoulder, hand, (UPPER_ARM, FOREARM), elbow);
    let hand = elbow + (hand - elbow).clamp_length_max(FOREARM);
    layer.ribbon(&[shoulder, elbow, hand], (3.8, 3.2), Cloth::Shirt);
    let way = (hand - elbow).normalize_or(Vec2::Y);
    let palm = (hand + way * 1.2 - 1.5).round().as_ivec2();
    layer.stamp(palm, masks::HAND);
    layer
}

/// Обе руки на топорище. Кисти и топор берутся из общей позы героя: у всех обликов удар один.
pub fn arms_with_axe(pose: &Pose, view: View, arms: [[Vec3; 3]; 2], axe: &Axe) -> Layer {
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
    let mut shoulders = shoulders(pose, view);
    if view == View::Left {
        for shoulder in &mut shoulders {
            shoulder.x = WIDTH as f32 - shoulder.x;
        }
    }
    // У героя первой идёт левая рука, а у рисунка — та, что слева на экране или дальше.
    let hands = if matches!(view, View::Front | View::Left) {
        [arms[1][2], arms[0][2]]
    } else {
        [arms[0][2], arms[1][2]]
    };
    let elbow = if view == View::Left { -1.0 } else { 1.0 };
    for (shoulder, hand) in shoulders.into_iter().zip(hands) {
        layer.cover(&arm(shoulder, on_picture(hand), elbow));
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
