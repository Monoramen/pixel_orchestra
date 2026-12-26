//! Кот-теоретик: второй облик героя. Золотисто-жёлтый, в круглых очках, на ходу мотает хвостом.
//!
//! Поза та же, что у волшебника (`Figure`), поэтому походка общая. Плащ и колпак кот не носит,
//! но их физика не пропадает: подол плаща ведёт за собой хвост.
//! Один код рисует оба варианта: в первом точка картинки равна точке мира, во втором картинка
//! вдвое плотнее. Цвета берутся из исходного маскота как есть, без общей палитры игры:
//! у кота свои тона, и ближайший цвет палитры сдвигал бы шерсть в горчичный.

use std::f32::consts::TAU;

use bevy::math::{IVec2, Vec2, Vec3};

use super::{
    axe::{Axe, Material},
    hero::{CAPE_COLUMNS, CAPE_ROWS, Figure, GROUND_TO_CENTER, HERO_SIZE, TILT},
    painted::{Paint, Rgb, rgba},
    pixels::PixelSheet,
    style::Style,
};

/// Откуда светит: вправо, вверх, к зрителю.
const LIGHT: Vec3 = Vec3::new(-0.5, 0.68, 0.54);
/// Во сколько раз кот крупнее прежнего: такого же роста, как музыкант (около 25×40 точек).
/// Вся поза растёт от земли под лапами, поэтому пиксельные размеры тоже умножаются на него.
const ZOOM: f32 = 1.25;

/// Пять ступеней от тени к свету: глубокая тень, полутень, основа, свет, блик.
type Tones = [Rgb; 5];
/// Шерсть из промпта: `#F5B244` тень, `#FDC151` полутень, `#FFCC56` основа, `#FFD06B` свет, `#FFDB99` блик.
const FUR: Tones = [0xf5b244, 0xfdc151, 0xffcc56, 0xffd06b, 0xffdb99];
const BASE: Rgb = 0xffcc56;
const BODY: Tones = FUR;
/// Белые кончики лап: `#FCF5E9` тень, `#FFFBF4` основа, `#FFF0D6` тёплый рефлекс.
const PAWS: Tones = [0xfcf5e9, 0xfcf5e9, 0xfffbf4, 0xfffbf4, 0xfff0d6];
/// Уши и мордочка сливаются с головой: своя тень рисовала бы на ней дуги.
const FLAT_FUR: Tones = [BASE; 5];
/// Коралловая внутренняя сторона ушей.
const PINK: Rgb = 0xf98384;
const AXE_WOOD: Tones = [0x6f4a30, 0x6f4a30, 0x9a6238, 0x9a6238, 0xc99257];
const AXE_STEEL: Tones = [0x6a7488, 0x6a7488, 0xaeb8c8, 0xaeb8c8, 0xf2f8ff];
/// Охристые полоски на лбу.
const STRIPE: Rgb = 0xe69c30;
/// Линия между частями и край той части, что дальше: глубокая тень из промпта, а не чёрная.
const SEAM: Rgb = 0xe6932d;
/// Тёплый контур силуэта.
const OUTLINE: Rgb = 0xe8a038;
const EYE: Rgb = 0xfffbf4;
const PUPIL: Rgb = 0x110f0d;
/// Тёмная оправа очков и глаза-щёлки.
const RIM: Rgb = 0x1d1916;
const GLINT: Rgb = 0xfffbf4;

/// Половина ширины и высоты головы. Меньше нельзя: очки и глаза должны читаться.
const HEAD: Vec2 = Vec2::new(7.0 * ZOOM, 6.2 * ZOOM);
/// Насколько лицо сдвигается вниз, когда кот смотрит на зрителя. Меньше, чем `TILT`:
/// иначе у такой большой головы глаза уехали бы на подбородок.
const FACE_TILT: f32 = 0.12;
/// Насколько кончик хвоста уходит в сторону на ходу.
const WAG: f32 = 6.5;
/// Нос `N` и рот. Ширина чётная, середина — между двумя столбцами.
const SMALL_SMILE: [&str; 3] = ["..NN..", "#.##.#", ".#..#."];
const LARGE_SMILE: [&str; 5] = [
    "...NNNN...",
    "....NN....",
    "....##....",
    "#..#..#..#",
    ".##....##.",
];

/// Кот ниже и коренастее волшебника: ноги и туловище короче, походка та же.
/// Потом всю позу увеличивает `ZOOM` от земли, и кот получается такого же роста, как музыкант.
pub fn squat(figure: &Figure) -> Figure {
    let lower = |place: Vec3, down: f32| place - Vec3::Z * down;
    let grow = |place: Vec3| place * ZOOM;
    Figure {
        hips: grow(lower(figure.hips, 2.0)),
        chest: grow(lower(figure.chest, 3.0)),
        head: grow(lower(figure.head, 4.0)),
        legs: figure
            .legs
            .map(|[hip, knee, ankle]| [grow(lower(hip, 2.0)), grow(lower(knee, 1.0)), grow(ankle)]),
        toes: figure.toes.map(grow),
        arms: figure
            .arms
            .map(|arm| arm.map(|place| grow(lower(place, 3.0)))),
        cape: figure.cape.map(|row| row.map(grow)),
        axe: figure.axe.map(|axe| axe.lowered(3.0)),
        ..*figure
    }
}

/// Рисует кота вместе с тенью под лапами. Поза — от [`squat`].
pub fn draw(figure: &Figure, style: Style) -> PixelSheet {
    painted(figure, style).finish(!figure.airborne)
}

/// Одна тень, без кота: в прыжке она остаётся на земле.
pub fn shadow(style: Style) -> PixelSheet {
    Canvas::new(style).finish(true)
}

fn painted(figure: &Figure, style: Style) -> Canvas {
    let mut canvas = Canvas::new(style);
    canvas.tail(figure);
    canvas.legs(figure);
    canvas.body(figure);
    canvas.arms(figure.arms);
    canvas.axe(figure);
    canvas.head(figure);
    canvas.face(figure);
    canvas
}

/// Часть тела: между разными частями проходит линия.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    LeftLeg,
    RightLeg,
    Body,
    LeftArm,
    RightArm,
    AxeWood,
    AxeSteel,
    Tail,
    Head,
}

#[derive(Clone, Copy)]
struct Dot {
    color: Rgb,
    /// Насколько близко к зрителю.
    near: f32,
    part: Part,
}

struct Canvas {
    style: Style,
    side: i32,
    dots: Vec<Option<Dot>>,
}

impl Canvas {
    fn new(style: Style) -> Self {
        let side = (HERO_SIZE * style.detail()) as i32;
        Self {
            style,
            side,
            dots: vec![None; (side * side) as usize],
        }
    }

    fn detail(&self) -> f32 {
        self.style.detail() as f32
    }

    /// Точка картинки и близость к зрителю.
    fn project(&self, place: Vec3) -> (Vec2, f32) {
        let up = place.y * TILT + place.z;
        let near = place.z * TILT - place.y;
        let middle = HERO_SIZE as f32 / 2.0;
        let point = Vec2::new(middle + place.x, middle + GROUND_TO_CENTER - up);
        (point * self.detail(), near)
    }

    fn get(&self, x: i32, y: i32) -> Option<Dot> {
        let inside = (0..self.side).contains(&x) && (0..self.side).contains(&y);
        inside.then(|| self.dots[(y * self.side + x) as usize])?
    }

    fn put(&mut self, x: i32, y: i32, dot: Dot) {
        if !(0..self.side).contains(&x) || !(0..self.side).contains(&y) {
            return;
        }
        let old = &mut self.dots[(y * self.side + x) as usize];
        if old.is_none_or(|old| dot.near > old.near) {
            *old = Some(dot);
        }
    }

    /// Меняет цвет головы там, где она видна.
    fn on_head(&mut self, x: i32, y: i32, color: Rgb) {
        if let Some(dot) = self.get(x, y).filter(|dot| dot.part == Part::Head) {
            self.dots[(y * self.side + x) as usize] = Some(Dot { color, ..dot });
        }
    }

    /// Округлая часть тела между двумя точками, у каждой своя толщина.
    fn limb(
        &mut self,
        part: Part,
        (a, wide_a): (Vec3, f32),
        (b, wide_b): (Vec3, f32),
        tones: &Tones,
    ) {
        let ((from, near_a), (to, near_b)) = (self.project(a), self.project(b));
        let detail = self.detail();
        let (wide_a, wide_b) = (wide_a * ZOOM, wide_b * ZOOM);
        let line = to - from;
        let reach = Vec2::splat(wide_a.max(wide_b) * detail);
        for (x, y, point) in Paint::around((from + to) / 2.0, line.abs() / 2.0 + reach) {
            let along = (point - from).dot(line) / line.length_squared().max(1e-6);
            let along = along.clamp(0.0, 1.0);
            let radius = wide_a + (wide_b - wide_a) * along;
            let out = (point - from - line * along) / (radius * detail);
            if out.length_squared() > 1.0 {
                continue;
            }
            let bulge = (1.0 - out.length_squared()).sqrt();
            let near = near_a + (near_b - near_a) * along + bulge * radius;
            let color = shade(tones, out, bulge);
            self.put(x, y, Dot { color, near, part });
        }
    }

    /// Хвост крючком. Анфас он выглядывает сбоку, а в профиль тянется назад.
    fn tail(&mut self, figure: &Figure) {
        let forward = figure.forward;
        let back = forward.x.abs();
        // Хвост выглядывает с той стороны, где его не закрывает тело, а анфас — справа.
        // При повороте он плавно перекидывается на другую сторону.
        let wanted = (1.0 - (forward.x - 0.2) * 6.0).clamp(-1.0, 1.0);
        let left = forward.perp();
        let aside_way = left * (left.x * 4.0).clamp(-1.0, 1.0) * wanted;
        // Подол плаща отстаёт на ходу и летит по ветру, хвост — вместе с ним.
        // Дальше всё считается в единицах до увеличения, а `ZOOM` умножает результат.
        let hem = (figure.cape[CAPE_ROWS - 1][CAPE_COLUMNS / 2] - figure.hips) / ZOOM;
        let drag = (hem.truncate() + forward * 4.0).clamp_length_max(3.0);
        let root = figure.hips - (forward * 3.5 * ZOOM).extend(1.5 * ZOOM);
        // Сколько назад, вбок и вверх, толщина.
        let bones = [
            (0.0, 0.0, 0.0, 1.7),
            (1.5, 4.0, -0.8, 1.8),
            (2.0, 7.0, 0.2, 1.8),
            (2.2, 8.8, 2.8, 1.8),
            (2.0, 8.4, 5.6, 1.9),
        ];
        let count = bones.len() as f32;
        let points = std::array::from_fn::<_, 5, _>(|index| {
            let (behind, aside, up, wide) = bones[index];
            let part = index as f32 / count;
            // Стоя хвост лениво покачивается, на ходу мотается в такт шагам: взмах на два шага.
            // Кончик отстаёт от корня, поэтому хвост гнётся волной.
            let wave = (figure.clock * 2.1 - part * 2.0).sin() * part * (1.0 - figure.going);
            let wag = (figure.phase * TAU - part * 1.8).sin() * part * WAG * figure.going;
            let flat = -forward * (behind + aside * 0.8 * back)
                + aside_way * (aside * (1.0 - 0.85 * back) + wave)
                + left * wag
                + drag * part * part;
            (root + flat.extend(up + wave * 0.6) * ZOOM, wide)
        });
        for pair in points.windows(2) {
            self.limb(Part::Tail, pair[0], pair[1], &BODY);
        }
    }

    fn legs(&mut self, figure: &Figure) {
        let parts = [Part::LeftLeg, Part::RightLeg];
        for ((leg, toe), part) in figure.legs.iter().zip(figure.toes).zip(parts) {
            let [hip, knee, ankle] = *leg;
            self.limb(part, (hip, 2.3), (knee, 2.2), &BODY);
            self.limb(part, (knee, 2.2), (ankle, 1.8), &BODY);
            // Лапа короткая и округлая: шерсть до середины, дальше белый кончик.
            let toe = ankle.lerp(toe, 0.7);
            let tip = ankle.lerp(toe, 0.5);
            self.limb(part, (ankle, 1.7), (tip, 1.7), &BODY);
            self.limb(part, (tip, 1.7), (toe, 1.7), &PAWS);
        }
    }

    fn body(&mut self, figure: &Figure) {
        let belly = figure.hips - Vec3::Z * 0.8;
        self.limb(Part::Body, (belly, 5.1), (figure.chest, 4.2), &BODY);
    }

    fn arms(&mut self, arms: [[Vec3; 3]; 2]) {
        let parts = [Part::LeftArm, Part::RightArm];
        for ([shoulder, elbow, hand], part) in arms.into_iter().zip(parts) {
            self.limb(part, (shoulder, 1.8), (elbow, 1.7), &BODY);
            self.limb(part, (elbow, 1.7), (hand, 1.6), &BODY);
            let end = hand + (hand - elbow).normalize_or(Vec3::NEG_Z) * 0.6;
            self.limb(part, (end, 1.8), (end, 1.8), &PAWS);
        }
    }

    fn axe(&mut self, figure: &Figure) {
        for piece in figure.axe.iter().flat_map(Axe::pieces) {
            let (part, tones) = match piece.material {
                Material::Wood => (Part::AxeWood, &AXE_WOOD),
                Material::Steel => (Part::AxeSteel, &AXE_STEEL),
            };
            let grow = |(place, wide): (Vec3, f32)| (place * ZOOM, wide);
            self.limb(part, grow(piece.from), grow(piece.to), tones);
        }
    }

    fn head(&mut self, figure: &Figure) {
        let detail = self.detail();
        let (middle, near) = self.project(figure.head);
        for (x, y, point) in Paint::around(middle, HEAD * detail) {
            let out = (point - middle) / (HEAD * detail);
            // Не совсем овал: щёки у кота широкие.
            let far = out.x.abs().powf(2.3) + out.y.abs().powf(2.3);
            if far > 1.0 {
                continue;
            }
            let bulge = (1.0 - far).sqrt();
            let dot = Dot {
                color: shade(&FUR, out, bulge),
                near: near + bulge * HEAD.x,
                part: Part::Head,
            };
            self.put(x, y, dot);
        }
        let spot = |ahead, across, up| on_face(figure, ahead, across, up);
        // Мордочка выступает: видно в профиль.
        let muzzle = spot(0.86, 0.0, -0.4);
        self.limb(Part::Head, (muzzle, 1.9), (muzzle, 1.9), &FLAT_FUR);
        for side in [-1.0, 1.0] {
            let (root, tip) = (spot(0.0, side * 0.62, 0.62), spot(0.0, side * 0.82, 1.5));
            // Вершина ушка закруглена, а не острая.
            self.limb(Part::Head, (root, 2.5), (tip, 1.1), &FLAT_FUR);
            // Розовое видно только спереди.
            if figure.look.y < 0.2 {
                let (root, _) = self.project(root + Vec3::Z * 1.3);
                let (tip, _) = self.project(tip - Vec3::Z * 0.9);
                let half = (tip - root).abs() / 2.0 + 1.5 * detail;
                for (x, y, point) in Paint::around((root + tip) / 2.0, half) {
                    let line = tip - root;
                    let part = (point - root).dot(line) / line.length_squared();
                    let wide = (1.4 - 1.0 * part) * detail * (1.0 - 0.5 * figure.look.x.abs());
                    let far = (point - root).perp_dot(line).abs() / line.length();
                    if (0.0..=1.0).contains(&part) && far <= wide {
                        self.on_head(x, y, PINK);
                    }
                }
            }
        }
        // Три полоски на темени.
        for (across, long) in [(-0.3, 0.26), (0.0, 0.36), (0.3, 0.26)] {
            let (top, _) = self.project(spot(0.15, across, 1.0));
            let (bottom, _) = self.project(spot(0.15, across, 1.0 - long));
            let column = (top.x - 0.5 * detail).round() as i32;
            for y in top.y as i32..=bottom.y as i32 {
                for x in 0..self.style.detail() as i32 {
                    self.on_head(column + x, y, STRIPE);
                }
            }
        }
    }

    /// Очки, глаза, нос и усы ставятся точно на пиксели, иначе они мерцали бы.
    fn face(&mut self, figure: &Figure) {
        let detail = self.detail();
        for side in [-1.0, 1.0] {
            self.temple(figure, side);
        }
        for side in [-1.0, 1.0] {
            let out = turned(figure, 0.88, side * 0.47);
            // Глаз на дальней стороне головы не виден.
            if out.y > -0.1 {
                continue;
            }
            let (point, _) = self.project(on_face(figure, 0.8, side * 0.47, 0.06));
            self.lens(
                point.round(),
                side,
                (-out.y * 1.15).clamp(0.62, 1.0),
                figure,
            );
        }
        if figure.look.y > 0.15 {
            return;
        }
        let (bridge, _) = self.project(on_face(figure, 0.98, 0.0, 0.14));
        let bridge = bridge.round().as_ivec2();
        let reach = self.style.detail() as i32;
        for x in -reach..reach {
            self.on_head(bridge.x + x, bridge.y, RIM);
        }

        let smile: &[&str] = match self.style {
            Style::Classic => &SMALL_SMILE,
            Style::Painted => &LARGE_SMILE,
        };
        let (point, _) = self.project(on_face(figure, 0.98, 0.0, -0.3));
        let corner = point.round().as_ivec2() - IVec2::X * (smile[0].len() as i32 / 2);
        for (y, row) in smile.iter().enumerate() {
            for (x, symbol) in row.bytes().enumerate() {
                if symbol != b'.' {
                    self.on_head(corner.x + x as i32, corner.y + y as i32, PUPIL);
                }
            }
        }
        // Усы на щеках, которые видны.
        for side in [-1.0, 1.0] {
            for (row, long) in [(-0.46, 2.0), (-0.64, 1.5)] {
                if turned(figure, 0.45, side * 0.8).y > -0.2 {
                    continue;
                }
                let (point, _) = self.project(on_face(figure, 0.45, side * 0.8, row));
                let point = point.round().as_ivec2();
                let half = (long * detail / 2.0) as i32;
                for x in -half..half.max(1) {
                    self.on_head(point.x + x, point.y, STRIPE);
                }
            }
        }
    }

    /// Дужка очков от стекла к уху.
    fn temple(&mut self, figure: &Figure, side: f32) {
        let steps = 12 * self.style.detail();
        for step in 0..=steps {
            let angle = 0.5 + 1.0 * step as f32 / steps as f32;
            let (across, ahead) = angle.sin_cos();
            if turned(figure, ahead, across * side).y > -0.05 {
                continue;
            }
            let (point, _) = self.project(on_face(figure, ahead, across * side, 0.16));
            self.on_head(point.x.floor() as i32, point.y.round() as i32, RIM);
        }
    }

    /// Стекло очков с глазом. `turn` — во сколько раз оно сужено поворотом головы.
    fn lens(&mut self, center: Vec2, side: f32, turn: f32, figure: &Figure) {
        let (outer, inner, eye, pupil) = match self.style {
            Style::Classic => (2.6, 1.8, 1.8, Vec2::new(1.0, 1.0)),
            Style::Painted => (5.1, 3.9, 3.5, Vec2::new(1.9, 2.2)),
        };
        let (outer, inner, eye) = (outer * ZOOM, inner * ZOOM, eye * ZOOM);
        let rim = outer - inner;
        let within = |away: Vec2, radius: f32| {
            let wide = (outer * turn).round() - (outer - radius);
            (away / Vec2::new(wide.max(0.5), radius)).length_squared() <= 1.0
        };
        // Зрачки чуть сведены к носу, как на портрете.
        let inward = (figure.look.perp().x * side * (self.detail() - 1.0)).round();
        // В профиль зрачок уже и смотрит вперёд.
        let ahead = if turn < 0.8 {
            figure.look.x.signum() * 0.5 * self.detail()
        } else {
            0.0
        };
        let (inward, pupil) = (inward + ahead, pupil * Vec2::new(turn, 1.0));
        for (x, y, point) in Paint::around(center, Vec2::splat(outer)) {
            let away = point - center;
            if !within(away, outer) {
                continue;
            }
            let from_pupil = (away - Vec2::X * inward) / pupil;
            let glint = away - Vec2::new(inward - 1.0, -1.5);
            let color = if !within(away, outer - rim) {
                RIM
            } else if figure.eyes_closed {
                if (0.0..self.detail()).contains(&away.y) {
                    PUPIL
                } else {
                    BASE
                }
            } else if glint.abs().max_element() < 1.0 {
                GLINT
            } else if from_pupil.abs().max_element() <= 1.0 && from_pupil.length_squared() <= 1.3 {
                PUPIL
            } else if within(away, eye) {
                EYE
            } else {
                BASE
            };
            self.on_head(x, y, color);
        }
    }

    fn finish(self, has_shadow: bool) -> PixelSheet {
        let mut paint = Paint::new(IVec2::splat(self.side));
        for y in 0..self.side {
            for x in 0..self.side {
                let around = [(0, 1), (1, 0), (0, -1), (-1, 0)];
                let mut around = around
                    .into_iter()
                    .filter_map(|(dx, dy)| self.get(x + dx, y + dy));
                match self.get(x, y) {
                    Some(dot) => {
                        // Край той части, что дальше, темнеет: линия отделяет её от ближней.
                        let is_behind = around
                            .any(|other| other.part != dot.part && other.near > dot.near + 0.8);
                        let color = if is_behind { SEAM } else { dot.color };
                        paint.put(x, y, color);
                    }
                    None if around.next().is_some() => paint.put(x, y, OUTLINE),
                    None => {}
                }
            }
        }
        let mut sheet = paint.into_sheet();
        if !has_shadow {
            return sheet;
        }
        let detail = self.detail();
        let floor = HERO_SIZE as f32 / 2.0 + GROUND_TO_CENTER;
        let middle = Vec2::new(HERO_SIZE as f32 / 2.0 + 2.5, floor - 0.5) * detail;
        let size = Vec2::new(8.5, 3.0) * detail * ZOOM;
        for (x, y, point) in Paint::around(middle, size) {
            let start = ((y * self.side + x) * 4) as usize;
            let pixel = &mut sheet.rgba[start..start + 4];
            if ((point - middle) / size).length_squared() <= 1.0 && pixel[3] == 0 {
                let [red, green, blue, _] = rgba(SHADOW);
                pixel.copy_from_slice(&[red, green, blue, SHADOW_ALPHA]);
            }
        }
        sheet
    }
}

const SHADOW: Rgb = 0x1c1a2e;
/// Та же плотность, что у теней в `world/view.rs`.
const SHADOW_ALPHA: u8 = 153;

/// Направление от середины головы: сколько вперёд и вправо от взгляда.
fn turned(figure: &Figure, ahead: f32, across: f32) -> Vec2 {
    figure.look * ahead - figure.look.perp() * across
}

/// Место на голове: вперёд, вправо и вверх в долях её размера.
fn on_face(figure: &Figure, ahead: f32, across: f32, up: f32) -> Vec3 {
    let flat = turned(figure, ahead, across) * HEAD.x;
    figure.head + flat.extend(up * HEAD.y - flat.y * (TILT - FACE_TILT))
}

/// Основной цвет занимает почти всё, свет и тень — только края. `out` — от середины, ось Y вниз.
fn shade(tones: &Tones, out: Vec2, bulge: f32) -> Rgb {
    match Vec3::new(out.x, -out.y, bulge).dot(LIGHT) {
        light if light < -0.45 => tones[0],
        light if light < 0.02 => tones[1],
        light if light < 0.85 => tones[2],
        light if light < 0.97 => tones[3],
        _ => tones[4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{player::Player, world::drawn_map::parse};

    /// Кот прошёл в сторону `way` столько кадров и потом постоял.
    fn walked(way: Vec2, going: usize, standing: usize) -> Figure {
        let mut rows = ["........"; 8];
        rows[4] = "...@....";
        let map = parse(&rows);
        let mut player = Player::new(map.start_position());
        for _ in 0..going {
            player.walk(&map, way, 1.0 / 60.0);
        }
        for _ in 0..standing {
            player.walk(&map, Vec2::ZERO, 1.0 / 60.0);
        }
        squat(&player.figure())
    }

    /// Кот на бегу в верхней точке прыжка.
    fn jumped(way: Vec2) -> Figure {
        let mut rows = ["........"; 8];
        rows[4] = "...@....";
        let map = parse(&rows);
        let mut player = Player::new(map.start_position());
        for frame in 0..35 {
            if frame == 20 {
                player.jump();
            }
            player.walk(&map, way, 1.0 / 60.0);
        }
        squat(&player.figure())
    }

    /// Точки головы: лапы того же цвета, что глаза, не считаются.
    fn count(canvas: &Canvas, color: Rgb) -> usize {
        let dots = canvas.dots.iter().flatten();
        dots.filter(|dot| dot.part == Part::Head && dot.color == color)
            .count()
    }

    #[test]
    fn glasses_are_seen_from_the_front_and_hidden_from_behind() {
        for style in Style::ALL {
            let front = painted(&walked(Vec2::NEG_Y, 20, 30), style);
            let back = painted(&walked(Vec2::Y, 20, 30), style);
            for color in [RIM, EYE, PINK] {
                assert!(count(&front, color) >= 8, "{style:?}: {color:x}");
                assert_eq!(count(&back, color), 0, "{style:?}: {color:x}");
            }
        }
    }

    #[test]
    fn tail_wags_widely_on_the_go_and_barely_moves_at_rest() {
        // Насколько ходит из стороны в сторону середина видимого хвоста.
        let swing = |going: usize, standing: usize| {
            let middles = (0..30).map(|frame| {
                let more = if standing == 0 {
                    (frame, 0)
                } else {
                    (0, frame)
                };
                let figure = walked(Vec2::Y * 0.5, going + more.0, standing + more.1);
                let canvas = painted(&figure, Style::Painted);
                let places = canvas.dots.iter().enumerate();
                let tail: Vec<_> = places
                    .filter(|(_, dot)| dot.is_some_and(|dot| dot.part == Part::Tail))
                    .map(|(place, _)| (place as i32 % canvas.side) as f32)
                    .collect();
                tail.iter().sum::<f32>() / tail.len() as f32
            });
            let (low, high) = middles.fold((f32::MAX, f32::MIN), |(low, high), middle| {
                (low.min(middle), high.max(middle))
            });
            high - low
        };
        let (going, standing) = (swing(20, 0), swing(20, 60));
        assert!(going > 6.0 && standing < 3.0, "{going} и {standing}");
    }

    /// Кот рисуется только своими цветами из промпта, в обоих вариантах: ничего из палитры игры.
    #[test]
    fn cat_uses_only_its_own_colors() {
        let own: Vec<Rgb> = [FUR.as_slice(), PAWS.as_slice()]
            .concat()
            .into_iter()
            .chain([PINK, STRIPE, EYE, PUPIL, RIM, SEAM, OUTLINE])
            .collect();
        for style in Style::ALL {
            let sheet = draw(&walked(Vec2::NEG_Y, 20, 30), style);
            assert_eq!(
                (sheet.width, sheet.height),
                (HERO_SIZE * style.detail(), HERO_SIZE * style.detail())
            );
            for dot in sheet.rgba.chunks(4).filter(|dot| dot[3] == 255) {
                assert!(
                    own.iter().any(|color| rgba(*color) == dot),
                    "{style:?}: {dot:?}"
                );
            }
        }
    }

    /// Восемь сторон стоя, на бегу и в прыжке, оба варианта: `cargo test save_cat_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_cat_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/cat");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        for style in Style::ALL {
            let side = HERO_SIZE * style.detail();
            let mut rgb = vec![0; side * 8 * side * 5 * 3];
            for index in 0..40 {
                let (column, row) = (index % 8, index / 8);
                let way = Vec2::from_angle((column as f32 - 2.0) * std::f32::consts::FRAC_PI_4);
                let (going, standing) = [(20, 60), (28, 0), (33, 0), (38, 0), (20, 0)][row];
                let figure = if row == 4 {
                    jumped(way)
                } else {
                    walked(way, going, standing)
                };
                let sheet = draw(&figure, style);
                for (place, dot) in sheet.rgba.chunks(4).enumerate() {
                    let (x, y) = (column * side + place % side, row * side + place / side);
                    let color = if dot[3] == 255 {
                        &dot[..3]
                    } else {
                        &[76, 116, 80]
                    };
                    rgb[(y * side * 8 + x) * 3..][..3].copy_from_slice(color);
                }
            }
            let mut file = format!("P6\n{} {}\n255\n", side * 8, side * 5).into_bytes();
            file.extend(rgb);
            std::fs::write(folder.join(format!("{style:?}.ppm")), file).unwrap();
        }
    }
}
