//! Огни машин: фары, красные фонари, которые вспыхивают при торможении, и поворотники.
//! Отсюда же лучи на дороге. Без ECS.

use bevy::math::Vec2;

use super::drive::Car;
use crate::{
    art::{palette, pixels::PixelSheet},
    light::{Glow, Hour},
    world::ramon::garage::Pose,
};

/// Сторона кадра: нечётная, чтобы у огня была середина.
pub const SIDE: usize = 13;

/// Какой огонь горит: номер кадра в листе.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Head,
    Tail,
    Brake,
    Blinker,
}

impl Kind {
    pub const COUNT: usize = 4;
}

/// В какую сторону мигает поворотник.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blink {
    Left,
    Right,
}

impl Blink {
    /// Круче этого — уже поворот, а не изгиб улицы: синус угла.
    const BEND: f32 = 0.45;

    /// Поворот с одного направления на другое.
    pub fn between(from: Vec2, to: Vec2) -> Option<Self> {
        match from.perp_dot(to) {
            turn if turn > Self::BEND => Some(Self::Left),
            turn if turn < -Self::BEND => Some(Self::Right),
            _ => None,
        }
    }

    /// Вправо или влево от машины.
    fn side(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

/// Огонь, который видно с нашей стороны.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    pub kind: Kind,
    /// Место на экране, по целым точкам.
    pub place: Vec2,
    /// Высота на экране, по которой он встаёт в глубину: чуть ближе кузова.
    pub floor: f32,
}

/// Горящие огни машины, повёрнутые к зрителю.
pub fn lamps(car: &Car, pose: &Pose) -> Vec<Lamp> {
    let half = car.make.size() / 2.0;
    let low = car.make.lamps();
    // Зритель видит те стороны кузова, которые смотрят вниз по экрану.
    let faces = |ahead: f32, right: f32| pose.spot(ahead, right).y < pose.spot(0.0, 0.0).y - 0.1;
    let (is_front, is_back) = (faces(1.0, 0.0), faces(-1.0, 0.0));
    let mut lamps = Vec::new();
    let mut add = |kind, ahead: f32, right: f32, height: f32| {
        let ground = pose.spot(ahead, right);
        lamps.push(Lamp {
            kind,
            place: (ground + Vec2::Y * height).floor() + 0.5,
            floor: ground.y.min(pose.floor(ground.x)) - 5.0,
        });
    };
    for side in [-1.0, 1.0] {
        if is_front {
            add(Kind::Head, half.y + 1.5, side * (half.x - 4.0), low + 2.5);
        }
        if is_back {
            let kind = if car.is_braking() {
                Kind::Brake
            } else {
                Kind::Tail
            };
            add(kind, -half.y - 1.0, side * (half.x - 2.5), low + 1.5);
        }
    }
    if let Some(blink) = car.blinker() {
        let side = blink.side();
        let is_side = faces(0.0, side);
        // Поворотник стоит на углу: его видно и спереди или сзади, и сбоку.
        if is_front || is_side {
            add(
                Kind::Blinker,
                half.y + 1.0,
                side * (half.x - 2.0),
                low + 1.0,
            );
        }
        if is_back || is_side {
            add(
                Kind::Blinker,
                -half.y - 1.0,
                side * (half.x - 2.5),
                low + 3.5,
            );
        }
    }
    lamps
}

/// Светло от машины: луч фар на дороге и немного вокруг каждого горящего огня `lamps`.
/// Днём огни горят, но ничего не освещают.
pub fn glows(car: &Car, pose: &Pose, lamps: &[Lamp], hour: Hour) -> Vec<(Vec2, Glow)> {
    /// Длина луча и его сила.
    const BEAM: (f32, f32) = (150.0, 0.95);
    if hour == Hour::Day {
        return Vec::new();
    }
    let shown = car.shown.clamp(0.0, 1.0);
    let around = lamps.iter().map(|lamp| {
        let (radius, power) = match lamp.kind {
            Kind::Head => (15.0, 1.0),
            Kind::Tail => (9.0, 0.6),
            Kind::Brake => (16.0, 0.95),
            Kind::Blinker => (15.0, 0.95),
        };
        (lamp.place, Glow::lit(radius, power * shown))
    });
    // По целым точкам: иначе темноту пришлось бы перерисовывать и без движения на экране.
    let front = pose.spot(car.make.size().y / 2.0, 0.0).round();
    let way = pose.spot(1.0, 0.0) - pose.spot(0.0, 0.0);
    let beam = Glow::beam(way, BEAM.0, BEAM.1 * shown);
    around.chain([(front, beam)]).collect()
}

/// Как выглядит огонь: цвет и радиус середины, цвет, радиус и густота ореола.
struct Look(char, f32, char, f32, u8);

/// Лист огней: яркая середина и ореол двумя ступенями, кадры в порядке [`Kind`].
pub fn sheet() -> PixelSheet {
    const LOOKS: [Look; Kind::COUNT] = [
        Look('w', 1.5, 'Э', 5.5, 110),
        Look('r', 1.2, 'r', 2.6, 110),
        Look('p', 1.5, 'r', 6.0, 200),
        Look('y', 1.5, 'o', 6.0, 200),
    ];
    let width = SIDE * Kind::COUNT;
    let mut rgba = vec![0; width * SIDE * 4];
    for (frame, Look(core, inner, halo, outer, thick)) in LOOKS.into_iter().enumerate() {
        for index in 0..SIDE * SIDE {
            let dot = Vec2::new((index % SIDE) as f32, (index / SIDE) as f32);
            let far = dot.distance(Vec2::splat((SIDE / 2) as f32));
            let (color, alpha) = match far {
                far if far <= inner => (core, 255),
                far if far <= (inner + outer) / 2.0 => (halo, thick),
                far if far <= outer => (halo, thick / 3),
                _ => continue,
            };
            let mut color = palette::rgba(color).expect("цвет огня есть в палитре");
            color[3] = alpha;
            let place = (index / SIDE * width + frame * SIDE + index % SIDE) * 4;
            rgba[place..place + 4].copy_from_slice(&color);
        }
    }
    PixelSheet {
        width,
        height: SIDE,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blinker_shows_the_side_of_the_turn() {
        assert_eq!(Blink::between(Vec2::X, Vec2::Y), Some(Blink::Left));
        assert_eq!(Blink::between(Vec2::X, -Vec2::Y), Some(Blink::Right));
        let slightly = Vec2::from_angle(0.3);
        assert_eq!(Blink::between(Vec2::X, slightly), None);
    }

    #[test]
    fn every_kind_of_lamp_has_its_own_frame() {
        let sheet = sheet();
        let middle = |kind: Kind| {
            let at = (SIDE / 2 * sheet.width + kind as usize * SIDE + SIDE / 2) * 4;
            sheet.rgba[at + 3]
        };
        for kind in [Kind::Head, Kind::Tail, Kind::Brake, Kind::Blinker] {
            assert_eq!(middle(kind), 255, "{kind:?}");
        }
    }
}
