//! Всё, что летит по воздуху: капли, снежинки, листья, песок и завитки ветра. Без ECS.
//!
//! У каждой частицы есть точка на земле и высота над ней: капля падает в своё место,
//! и там видно всплеск. Поэтому вид сверху не похож на дождь, наклеенный на экран.

use bevy::math::{IVec2, Vec2, Vec3, Vec3Swizzles};

use crate::{
    art::{
        foliage::{Foliage, Leaves},
        palette,
    },
    camera::VIEW_SIZE,
    nature::Dice,
    world::Biome,
};

use super::sky::Air;

/// Капли падают и чуть за краем экрана: оттуда их приносит ветер.
const MARGIN: f32 = 24.0;
/// Где падают капли: экран вместе с полями.
const AREA: Vec2 = Vec2::new(
    VIEW_SIZE.x as f32 + 2.0 * MARGIN,
    VIEW_SIZE.y as f32 + 2.0 * MARGIN,
);
/// Квадратов 100×100 на этой площади и отрезков по 100 точек на её левом крае.
const SQUARES: f32 = AREA.x * AREA.y / 10_000.0;
const STRETCHES: f32 = AREA.y / 100.0;
/// Частиц в секунду в самую сильную погоду: падающих на квадрат, летящих сбоку на отрезок.
const DROPS: f32 = 62.0;
const FLAKES: f32 = 9.0;
const CURLS: f32 = 0.24;
const LEAVES: f32 = 4.0;
const GRAINS: f32 = 15.0;
/// Слабее этого ветер ничего не несёт.
const BREEZE: f32 = 0.3;
const DROP_HEIGHT: f32 = 130.0;
const DROP_SPEED: f32 = 330.0;
const FLAKE_HEIGHT: f32 = 75.0;
const FLAKE_SPEED: f32 = 27.0;
const SPLASH_SECONDS: f32 = 0.14;
/// Завиток: прямой полёт, затем петля.
const CURL_SPEED: f32 = 150.0;
const CURL_STRAIGHT: f32 = 0.75;
const CURL_LOOP: f32 = 0.4;
const CURL_RADIUS: f32 = 6.0;
const CURL_TAIL: f32 = 0.42;
/// После паузы кадра частицы не появляются толпой.
const MOST: usize = 5000;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Drop,
    Flake { big: bool },
    Splash,
    Leaf(char),
    Grain,
    Curl,
}

#[derive(Debug, Clone, Copy)]
struct Piece {
    kind: Kind,
    /// Точка на земле и высота над ней.
    place: Vec3,
    velocity: Vec3,
    age: f32,
    /// Чем частица отличается от соседней, от 0 до 1.
    whim: f32,
}

#[derive(Debug, Default)]
pub struct Falling {
    pieces: Vec<Piece>,
    /// Доли ещё не появившихся частиц: дождь, снег, листья, песок, завитки.
    owed: [f32; 5],
    dice: Dice,
    /// Что с листвой вокруг: зимой ветру нечего нести.
    leaves: Leaves,
}

impl Falling {
    pub fn set_foliage(&mut self, foliage: Foliage) {
        self.leaves = foliage.leaves(0.1);
    }

    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// Проходит время. `center` — середина экрана. Возвращает точки, куда упали капли.
    pub fn advance(
        &mut self,
        seconds: f32,
        air: Air,
        wind: Vec2,
        biome: Biome,
        center: Vec2,
    ) -> Vec<Vec2> {
        self.appear(seconds, air, wind, biome, center);
        let screen = AREA;
        let mut landed = Vec::new();
        self.pieces.retain_mut(|piece| {
            piece.age += seconds;
            match piece.kind {
                Kind::Drop => {
                    piece.place += piece.velocity * seconds;
                    if piece.place.z <= 0.0 {
                        landed.push(piece.place.xy());
                        return false;
                    }
                }
                Kind::Flake { .. } => {
                    let sway = (piece.age * 2.2 + piece.whim * 6.3).sin() * 9.0;
                    let across = wind * (55.0 + 25.0 * piece.whim) + Vec2::X * sway;
                    piece.place +=
                        (across.extend(-FLAKE_SPEED * (0.8 + 0.4 * piece.whim))) * seconds;
                    // Снежинка падает долго. Когда герой убегает, она появляется с другого края.
                    let from_center = piece.place.xy() - center;
                    let turns = (from_center / screen).round();
                    piece.place -= (turns * screen).extend(0.0);
                    return piece.place.z > 0.0;
                }
                Kind::Splash => return piece.age < SPLASH_SECONDS,
                Kind::Leaf(_) | Kind::Grain => {
                    let speed = piece.velocity.xy().length();
                    let pull = wind * speed * 0.5;
                    let bob = (piece.age * 3.1 + piece.whim * 6.3).sin() * 16.0;
                    let rise = if piece.kind == Kind::Grain { 0.0 } else { bob };
                    piece.place += (piece.velocity + pull.extend(rise)) * seconds;
                    piece.place.z = piece.place.z.max(1.0);
                    return piece.place.x < center.x + screen.x / 2.0;
                }
                Kind::Curl => return piece.age < CURL_STRAIGHT + CURL_LOOP + CURL_TAIL,
            }
            true
        });
        landed
    }

    /// Капля разбилась о землю.
    pub fn splash(&mut self, at: Vec2) {
        self.push(Kind::Splash, at.extend(0.0), Vec3::ZERO);
    }

    fn push(&mut self, kind: Kind, place: Vec3, velocity: Vec3) {
        if self.pieces.len() < MOST {
            let whim = self.dice.roll();
            self.pieces.push(Piece {
                kind,
                place,
                velocity,
                age: 0.0,
                whim,
            });
        }
    }

    fn appear(&mut self, seconds: f32, air: Air, wind: Vec2, biome: Biome, center: Vec2) {
        let gale = ((air.wind - BREEZE) / (1.0 - BREEZE)).max(0.0);
        let (leaves, grains) = match biome {
            Biome::Forest => (LEAVES, 0.0),
            Biome::Beach => (0.0, GRAINS),
        };
        let rates = [
            DROPS * SQUARES * air.rain,
            FLAKES * SQUARES * air.snow,
            leaves * STRETCHES * gale * (1.0 - self.leaves.fallen),
            grains * STRETCHES * gale,
            CURLS * SQUARES * gale,
        ];
        let half = AREA / 2.0;
        for (index, rate) in rates.into_iter().enumerate() {
            self.owed[index] += rate * seconds;
            while self.owed[index] >= 1.0 {
                self.owed[index] -= 1.0;
                let dice = Vec2::new(self.dice.roll(), self.dice.roll()) * 2.0 - 1.0;
                let anywhere = center + dice * half;
                // Листья и песок прилетают из-за левого края.
                let upwind = Vec2::new(center.x - half.x, anywhere.y);
                let height = self.dice.roll();
                match index {
                    0 => {
                        let velocity = (wind * 170.0).extend(-DROP_SPEED);
                        let start = anywhere - velocity.xy() * DROP_HEIGHT / DROP_SPEED;
                        self.push(Kind::Drop, start.extend(DROP_HEIGHT), velocity);
                    }
                    1 => {
                        let big = height < 0.35;
                        self.push(
                            Kind::Flake { big },
                            anywhere.extend(FLAKE_HEIGHT),
                            Vec3::ZERO,
                        );
                    }
                    2 => {
                        let color = self.dice.pick(if self.leaves.turned > 0.5 {
                            &['%', '&', '{', ']', '}', '|']
                        } else {
                            &['%', '&', '%', 'Z', 'W', 'X']
                        });
                        let velocity = Vec3::new(70.0 + 40.0 * height, -10.0, 0.0);
                        let place = upwind.extend(8.0 + 30.0 * height);
                        self.push(Kind::Leaf(color), place, velocity);
                    }
                    3 => {
                        let velocity = Vec3::new(120.0 + 80.0 * height, -18.0, 0.0);
                        let place = upwind.extend(1.0 + 5.0 * height);
                        self.push(Kind::Grain, place, velocity);
                    }
                    _ => {
                        let start = center + dice * half * 0.75 - Vec2::X * 70.0;
                        self.push(Kind::Curl, start.extend(24.0), Vec3::ZERO);
                    }
                }
            }
        }
    }

    /// Рисует всё на картинке размером с холст. `center` — середина экрана.
    pub fn paint(&self, center: IVec2, rgba: &mut [u8]) {
        rgba.fill(0);
        let corner = center - VIEW_SIZE.as_ivec2() / 2;
        let size = VIEW_SIZE.as_ivec2();
        let mut dot = |at: Vec2, symbol: char, alpha: f32| {
            let local = at.floor().as_ivec2() - corner;
            if local.min_element() >= 0 && local.cmplt(size).all() {
                let start = ((size.y - 1 - local.y) * size.x + local.x) as usize * 4;
                let [red, green, blue, _] = palette::rgba(symbol).expect("цвет есть в палитре");
                let alpha = (alpha * 255.0) as u8;
                if rgba[start + 3] < alpha {
                    rgba[start..start + 4].copy_from_slice(&[red, green, blue, alpha]);
                }
            }
        };
        for piece in &self.pieces {
            let at = piece.place.xy() + Vec2::Y * piece.place.z;
            // Частица проступает из воздуха, а не появляется сразу.
            let fresh = (piece.age * 4.0).min(1.0);
            match piece.kind {
                Kind::Drop => {
                    let slope = piece.velocity.x / DROP_SPEED;
                    // Капля ближе к зрителю длиннее.
                    let length = 6 + (piece.whim * 4.0) as i32;
                    for step in 0..length {
                        let back = Vec2::new(-slope * step as f32, step as f32);
                        let alpha = 0.95 - 0.65 * step as f32 / length as f32;
                        dot(at + back, if step < 3 { 'w' } else { 'C' }, alpha);
                    }
                }
                Kind::Flake { big } => {
                    dot(at, 'w', 0.95 * fresh);
                    if big {
                        for side in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                            dot(at + side, 'a', 0.6 * fresh);
                        }
                    }
                }
                Kind::Splash => {
                    let far = 1.0 + (piece.age / SPLASH_SECONDS * 2.0).floor();
                    dot(at + Vec2::new(-far, far), 'C', 0.9);
                    dot(at + Vec2::new(far, far), 'C', 0.9);
                    if far < 2.0 {
                        dot(at, 'w', 0.9);
                    }
                }
                Kind::Leaf(color) => {
                    dot(piece.place.xy(), 'z', 0.3);
                    let shape: &[(f32, f32)] = match (piece.age * 7.0 + piece.whim * 4.0) as i32 % 4
                    {
                        0 => &[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (1.0, 1.0)],
                        1 => &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (2.0, 1.0)],
                        2 => &[(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)],
                        _ => &[(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (2.0, 0.0)],
                    };
                    for (x, y) in shape {
                        dot(at + Vec2::new(*x, *y), color, 1.0);
                    }
                }
                Kind::Grain => {
                    for step in 0..4 {
                        dot(at - Vec2::X * step as f32, 'I', 0.6 - 0.14 * step as f32);
                    }
                }
                Kind::Curl => {
                    for step in 0..90 {
                        let part = step as f32 / 90.0;
                        let moment = piece.age - part * CURL_TAIL;
                        if (0.0..CURL_STRAIGHT + CURL_LOOP).contains(&moment) {
                            dot(at + curl(moment, piece.whim), 'w', 0.85 * (1.0 - part));
                        }
                    }
                }
            }
        }
    }
}

/// Где кончик завитка через столько секунд: летит волной, потом закручивается вверх.
fn curl(moment: f32, whim: f32) -> Vec2 {
    let wave = |moment: f32| {
        Vec2::new(
            CURL_SPEED * moment,
            4.0 * ((moment * 5.0 + whim * 6.3).sin() - (whim * 6.3).sin()),
        )
    };
    if moment < CURL_STRAIGHT {
        return wave(moment);
    }
    let angle = (moment - CURL_STRAIGHT) / CURL_LOOP * std::f32::consts::TAU * 0.85;
    wave(CURL_STRAIGHT) + CURL_RADIUS * Vec2::new(angle.sin(), 1.0 - angle.cos())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::{Sky, Weather};

    const FRAME: f32 = 1.0 / 60.0;

    fn blow(weather: Weather, biome: Biome, seconds: f32) -> (Falling, usize) {
        let sky = Sky::settled(weather);
        let mut falling = Falling::default();
        let landed = (0..(seconds / FRAME) as usize)
            .map(|_| {
                let landed = falling.advance(FRAME, sky.air(), sky.wind(), biome, Vec2::ZERO);
                landed.len()
            })
            .sum();
        (falling, landed)
    }

    #[test]
    fn rain_reaches_the_ground_and_sunny_sky_is_empty() {
        let (_, landed) = blow(Weather::Rain, Biome::Forest, 3.0);
        let landed = landed as f32 / SQUARES;
        assert!((143.0..191.0).contains(&landed), "{landed}");
        let (falling, landed) = blow(Weather::Sun, Biome::Forest, 3.0);
        assert!(falling.is_empty() && landed == 0);
    }

    #[test]
    fn snow_stays_around_the_running_hero() {
        let sky = Sky::settled(Weather::Snow);
        let mut falling = Falling::default();
        let mut center = Vec2::ZERO;
        for _ in 0..600 {
            center.x += 76.0 * FRAME;
            falling.advance(FRAME, sky.air(), sky.wind(), Biome::Forest, center);
        }
        let ahead = |piece: &&Piece| piece.place.x > center.x + 60.0;
        let part = falling.pieces.iter().filter(ahead).count() as f32;
        let part = part / falling.pieces.len() as f32;
        assert!((0.2..0.55).contains(&part), "{part}");
    }

    #[test]
    fn wind_carries_leaves_in_the_forest_and_sand_on_the_beach() {
        for biome in [Biome::Forest, Biome::Beach] {
            let (falling, _) = blow(Weather::Wind, biome, 4.0);
            let kinds = || falling.pieces.iter().map(|piece| piece.kind);
            let leaves = kinds().any(|kind| matches!(kind, Kind::Leaf(_)));
            let sand = kinds().any(|kind| kind == Kind::Grain);
            assert_eq!(
                (leaves, sand),
                (biome == Biome::Forest, biome == Biome::Beach)
            );
        }
    }
}
