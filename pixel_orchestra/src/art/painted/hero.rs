//! Герой варианта 2: тот же волшебник, что в варианте 1, но вдвое плотнее.
//!
//! Главное — силуэт: большая шляпа, лицо в тени, светящиеся глаза и широкий плащ поверх плеч.
//! Красится плоско, в три тона с тёмной линией между частями: от плавной светотени
//! герой похож на объёмную куклу.

use bevy::math::{IVec2, Vec2, Vec3};

use super::{Paint, Rgb};
use crate::art::{
    axe::{Axe, Material},
    hero::{CAPE_COLUMNS, CAPE_ROWS, Figure, GROUND_TO_CENTER, HAT_POINTS, HERO_SIZE, TILT},
    pixels::PixelSheet,
};

const DETAIL: f32 = super::DETAIL as f32;
const SIDE: i32 = HERO_SIZE as i32 * super::DETAIL as i32;
/// Откуда светит: вправо, вверх, к зрителю.
const LIGHT: Vec3 = Vec3::new(-0.5, 0.68, 0.54);

/// Тень, основной цвет, свет.
type Tones = [Rgb; 3];
const HAT: Tones = [0x7d1d30, 0xc23a3a, 0xec6a4c];
const BRIM: Tones = [0x9a2833, 0xd9503f, 0xf79a5c];
const CAPE: Tones = [0x74192d, 0xa82b36, 0xd04a41];
const LINING: Tones = [0x2f1428, 0x47192e, 0x5e2034];
const COAT: Tones = [0x1f2c5a, 0x32538f, 0x5686bd];
const BOOTS: Tones = [0x3f1d1c, 0x6f3625, 0x9c5432];
const GLOVES: Tones = [0x8f5a3c, 0xd19a62, 0xf3cf94];
const HAIR: Tones = [0x8f3a22, 0xd56d2c, 0xf5a94c];
const FACE: Tones = [0x1d1226, 0x271830, 0x3a2238];
const AXE_WOOD: Tones = [0x5c3626, 0x9a6238, 0xc99257];
const AXE_STEEL: Tones = [0x5d6a86, 0xa9b8cc, 0xf2f8ff];
const GOLD: Tones = [0xa8682a, 0xecb13c, 0xffe98c];
/// Глаз сверху вниз.
const EYES: [Rgb; 4] = [0xe8ffff, 0xa6f4f4, 0x5cd0e0, 0x2f7fa0];
const OUTLINE: Rgb = 0x160d1c;

const HEAD_RADIUS: f32 = 3.9;
const BRIM_SIZE: Vec2 = Vec2::new(7.6, 3.5);
/// Шляпа сидит чуть выше, чем в варианте 1: под полями видны глаза.
const HAT_LIFT: f32 = 0.8;
/// Плащ не уже этого у плеч и у подола: он накрывает и руки.
const CAPE_TOP: f32 = 11.0;
const CAPE_HEM: f32 = 18.5;
/// Во сколько раз плащ можно растянуть, чтобы он стал такой ширины.
const CAPE_STRETCH: f32 = 1.9;
/// Толщина тела под плащом: ближе к его середине ткань не подходит.
const UNDER_CAPE: f32 = 4.4;
/// Насколько анфас края подола позади середины тела.
const HEM_BEHIND: f32 = 3.4;
/// Самая низкая точка подола на картинке, от земли под героем.
const LOWEST_HEM: f32 = -0.6;

/// Рисует героя вместе с тенью под ногами.
pub fn draw(figure: &Figure) -> PixelSheet {
    painted(figure).finish(!figure.airborne)
}

/// Одна тень, без героя.
pub fn shadow() -> PixelSheet {
    Canvas::new().finish(true)
}

fn painted(figure: &Figure) -> Canvas {
    let mut canvas = Canvas::new();
    canvas.legs(figure);
    canvas.robe(figure);
    canvas.arms(figure);
    canvas.axe(figure);
    canvas.cape(figure);
    canvas.collar(figure);
    canvas.head(figure);
    canvas.hat(figure);
    canvas
}

/// Часть тела: между разными частями проходит тёмная линия.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    LeftLeg,
    RightLeg,
    Robe,
    LeftArm,
    RightArm,
    AxeWood,
    AxeSteel,
    Cape,
    Collar,
    Head,
    Hair,
    Brim,
    Hat,
}

#[derive(Clone, Copy)]
struct Dot {
    color: Rgb,
    /// Насколько близко к зрителю.
    near: f32,
    part: Part,
}

/// Точка части тела: сколько на ней света и насколько она ниже края ткани.
/// Край прогибается, как обруч, если смотреть сверху.
struct Surface {
    light: f32,
    past_edge: f32,
}

impl Surface {
    fn shade(&self, tones: &Tones) -> Rgb {
        flat(tones, self.light)
    }

    /// Ткань с золотой каймой, ниже края ничего нет.
    fn trimmed(&self, tones: &Tones, trim: f32) -> Option<Rgb> {
        match self.past_edge {
            past if past > 0.0 => None,
            past if past > -trim => Some(self.shade(&GOLD)),
            _ => Some(self.shade(tones)),
        }
    }
}

/// Основной цвет занимает почти всё, свет и тень — только края.
fn flat(tones: &Tones, light: f32) -> Rgb {
    match light {
        light if light < 0.08 => tones[0],
        light if light < 0.86 => tones[1],
        _ => tones[2],
    }
}

struct Canvas(Vec<Option<Dot>>);

impl Canvas {
    fn new() -> Self {
        Self(vec![None; (SIDE * SIDE) as usize])
    }

    fn get(&self, x: i32, y: i32) -> Option<Dot> {
        let inside = (0..SIDE).contains(&x) && (0..SIDE).contains(&y);
        inside.then(|| self.0[(y * SIDE + x) as usize])?
    }

    fn put(&mut self, x: i32, y: i32, dot: Dot) {
        if !(0..SIDE).contains(&x) || !(0..SIDE).contains(&y) {
            return;
        }
        let old = &mut self.0[(y * SIDE + x) as usize];
        if old.is_none_or(|old| dot.near > old.near) {
            *old = Some(dot);
        }
    }

    /// Округлая часть тела между двумя точками, у каждой своя толщина.
    fn limb<C: Into<Option<Rgb>>>(
        &mut self,
        part: Part,
        (a, wide_a): (Vec3, f32),
        (b, wide_b): (Vec3, f32),
        color: impl Fn(&Surface) -> C,
    ) {
        let ((from, near_a), (to, near_b)) = (project(a), project(b));
        let line = to - from;
        let reach = Vec2::splat(wide_a.max(wide_b) * DETAIL);
        for (x, y, point) in Paint::around((from + to) / 2.0, (to - from).abs() / 2.0 + reach) {
            let along = (point - from).dot(line) / line.length_squared().max(1e-6);
            let along = along.clamp(0.0, 1.0);
            let radius = wide_a + (wide_b - wide_a) * along;
            let out = (point - from - line * along) / (radius * DETAIL);
            let flat = out.length_squared();
            if flat > 1.0 {
                continue;
            }
            let bulge = (1.0 - flat).sqrt();
            // Ряды картинки идут вниз, а свет задан вверх.
            let light = Vec3::new(out.x, -out.y, bulge).dot(LIGHT);
            let near = near_a + (near_b - near_a) * along + bulge * radius;
            let way = line.normalize_or(Vec2::Y);
            let past = (point - to).dot(way);
            let across = (point - to).perp_dot(way) / (wide_b * DETAIL);
            let sag = 0.45 * wide_b * DETAIL * (1.0 - across * across).max(0.0).sqrt();
            let past_edge = past - sag;
            if let Some(color) = color(&Surface { light, past_edge }).into() {
                self.put(x, y, Dot { color, near, part });
            }
        }
    }

    /// Из-под мантии видны только высокие сапоги.
    fn legs(&mut self, figure: &Figure) {
        let parts = [Part::LeftLeg, Part::RightLeg];
        for ((leg, toe), part) in figure.legs.iter().zip(figure.toes).zip(parts) {
            let [hip, knee, ankle] = *leg;
            let boots = |surface: &Surface| surface.shade(&BOOTS);
            self.limb(part, (hip, 1.8), (knee, 1.7), boots);
            self.limb(part, (knee, 1.7), (ankle, 1.6), boots);
            self.limb(part, (ankle, 1.7), (toe, 1.5), boots);
        }
    }

    /// Мантия до колен: одна часть, подол тянется за ногами.
    fn robe(&mut self, figure: &Figure) {
        let waist = figure.hips.lerp(figure.chest, 0.3);
        for [hip, knee, _] in figure.legs {
            let top = hip.lerp(figure.hips, 0.5);
            let hem = hip.lerp(knee, 0.85);
            self.limb(Part::Robe, (top, 3.0), (hem, 3.2), |surface| {
                surface.trimmed(&COAT, 2.0)
            });
        }
        let coat = |surface: &Surface| surface.shade(&COAT);
        self.limb(Part::Robe, (figure.hips, 3.5), (waist, 3.0), coat);
        self.limb(Part::Robe, (waist, 3.0), (figure.chest, 3.5), coat);
        self.belt(figure, waist);
    }

    /// Ремень в две точки с пряжкой спереди.
    fn belt(&mut self, figure: &Figure, waist: Vec3) {
        let (middle, near) = project(waist);
        let buckle = project(waist + (figure.forward * 3.0).extend(0.0)).0.x;
        let is_front = figure.forward.y < 0.3;
        for (x, y, point) in Paint::around(middle, Vec2::new(3.4, 3.0) * DETAIL) {
            let out = (point - middle) / DETAIL;
            // Ремень прогибается вниз, как обруч, если смотреть сверху.
            let bend = 1.1 * (1.0 - (out.x / 3.4).powi(2)).max(0.0).sqrt();
            if (out.y - bend).abs() > 0.5 {
                continue;
            }
            let is_buckle = is_front && (point.x - buckle).abs() <= 1.5;
            let color = if is_buckle { GOLD[1] } else { BOOTS[0] };
            self.draw_on(Part::Robe, IVec2::new(x, y), near + 4.0, color);
        }
    }

    /// Рукава расширяются к кисти, на краю золотая полоска.
    fn arms(&mut self, figure: &Figure) {
        let parts = [Part::LeftArm, Part::RightArm];
        for ([shoulder, elbow, hand], part) in figure.arms.into_iter().zip(parts) {
            let coat = |surface: &Surface| surface.shade(&COAT);
            self.limb(part, (shoulder, 1.7), (elbow, 1.6), coat);
            let cuff = elbow.lerp(hand, 0.75);
            self.limb(part, (elbow, 1.6), (cuff, 2.0), |surface| {
                surface.trimmed(&COAT, 1.5)
            });
            let end = hand + (hand - elbow).normalize_or(Vec3::NEG_Z) * 0.7;
            let glove = |surface: &Surface| surface.shade(&GLOVES);
            self.limb(part, (end, 1.35), (end, 1.35), glove);
        }
    }

    fn axe(&mut self, figure: &Figure) {
        for piece in figure.axe.iter().flat_map(Axe::pieces) {
            let (part, tones) = match piece.material {
                Material::Wood => (Part::AxeWood, &AXE_WOOD),
                Material::Steel => (Part::AxeSteel, &AXE_STEEL),
            };
            self.limb(part, piece.from, piece.to, |surface| surface.shade(tones));
        }
    }

    fn cape(&mut self, figure: &Figure) {
        let cape = draped(figure);
        let outside = (-figure.shoulders).extend(0.0);
        // Со спины плащ всегда поверх тела, а спереди и сбоку — за ним и за рукой.
        // К подолу запас больше: там его толкают руки и ноги, а у шеи лежат волосы.
        let over =
            |down: f32| figure.shoulders.y * (3.0 + 5.0 * down) - figure.shoulders.x.powi(4) * 4.0;
        let node = |row: usize, column: usize| {
            let across =
                cape[row][(column + 1).min(CAPE_COLUMNS - 1)] - cape[row][column.saturating_sub(1)];
            let down =
                cape[(row + 1).min(CAPE_ROWS - 1)][column] - cape[row.saturating_sub(1)][column];
            let normal = across.cross(-down).normalize_or(outside);
            let place = Vec2::new(column as f32, row as f32);
            (cape[row][column], normal, place)
        };
        for row in 1..CAPE_ROWS {
            for column in 1..CAPE_COLUMNS {
                let (a, b) = (node(row - 1, column - 1), node(row - 1, column));
                let (c, d) = (node(row, column - 1), node(row, column));
                self.cloth([a, b, c], &over);
                self.cloth([b, d, c], &over);
            }
        }
    }

    /// Треугольник плаща: у вершины место, нормаль и номер столбца и ряда.
    fn cloth(&mut self, corners: [(Vec3, Vec3, Vec2); 3], over: &impl Fn(f32) -> f32) {
        let [a, b, c] = corners.map(|(place, ..)| project(place));
        let area = (b.0 - a.0).perp_dot(c.0 - a.0);
        if area.abs() < 1e-3 {
            return;
        }
        let (from, to) = (a.0.min(b.0).min(c.0), a.0.max(b.0).max(c.0));
        for (x, y, point) in Paint::around((from + to) / 2.0, (to - from) / 2.0) {
            let of_b = (point - a.0).perp_dot(c.0 - a.0) / area;
            let of_c = (b.0 - a.0).perp_dot(point - a.0) / area;
            let of_a = 1.0 - of_b - of_c;
            if of_a.min(of_b).min(of_c) < 0.0 {
                continue;
            }
            let normal = corners[0].1 * of_a + corners[1].1 * of_b + corners[2].1 * of_c;
            let place = corners[0].2 * of_a + corners[1].2 * of_b + corners[2].2 * of_c;
            let is_outside = to_viewer(normal).z >= 0.0;
            let tones = if is_outside { &CAPE } else { &LINING };
            let down = place.y / (CAPE_ROWS - 1) as f32;
            let color = if is_outside && (0.86..0.94).contains(&down) {
                GOLD[1]
            } else {
                tones[fold(place.x, down)]
            };
            let near = a.1 * of_a + b.1 * of_b + c.1 * of_c + over(down);
            let part = Part::Cape;
            self.put(x, y, Dot { color, near, part });
        }
    }

    /// Плащ лежит на плечах и застёгнут под подбородком.
    fn collar(&mut self, figure: &Figure) {
        let cloth = |surface: &Surface| surface.shade(&CAPE);
        // Верхний край плаща подшит к воротнику, иначе в щель видна мантия.
        for pair in draped(figure)[0].windows(2) {
            self.limb(Part::Collar, (pair[0], 1.6), (pair[1], 1.6), cloth);
        }
        let nape = figure.chest + (-figure.shoulders * 0.6).extend(0.9);
        let throat = figure.chest + (figure.shoulders * 2.2).extend(0.4);
        for [shoulder, ..] in figure.arms {
            let edge = shoulder + Vec3::Z * 0.1;
            self.limb(Part::Collar, (nape, 2.9), (edge, 2.3), cloth);
            self.limb(Part::Collar, (throat, 1.5), (edge, 2.3), cloth);
        }
        let clasp = figure.chest + (figure.shoulders * 3.0).extend(0.2);
        if figure.shoulders.y < 0.3 {
            let gold = |surface: &Surface| surface.shade(&GOLD);
            self.limb(Part::Collar, (clasp, 0.9), (clasp, 0.9), gold);
        }
    }

    /// Голова в тени шляпы, из-под полей торчат медные вихры.
    fn head(&mut self, figure: &Figure) {
        let center = figure.head;
        let ends = ((center, HEAD_RADIUS), (center - Vec3::Z * 0.8, HEAD_RADIUS));
        self.limb(Part::Head, ends.0, ends.1, |surface| surface.shade(&FACE));
        let right = -figure.look.perp();
        // Сколько вперёд, вправо и вверх: корень и кончик вихра, толщина у корня.
        for (root, tip, wide) in [
            ((-0.1, 0.85, 0.1), (0.1, 1.25, -0.75), 1.3),
            ((-0.55, 0.7, 0.0), (-0.7, 1.05, -1.0), 1.7),
            ((-0.85, 0.25, 0.0), (-1.1, 0.45, -1.0), 1.9),
        ] {
            for side in [-1.0, 1.0] {
                let place = |(ahead, across, up): (f32, f32, f32)| {
                    let flat = figure.look * ahead + right * across * side;
                    center + flat.extend(up) * HEAD_RADIUS
                };
                let hair = |surface: &Surface| surface.shade(&HAIR);
                self.limb(Part::Hair, (place(root), wide), (place(tip), 0.4), hair);
            }
        }
        self.eyes(figure);
    }

    /// Глаза светятся и ставятся точно на пиксели, иначе они мерцали бы.
    fn eyes(&mut self, figure: &Figure) {
        if figure.eyes_closed {
            return;
        }
        let right = -figure.look.perp();
        for side in [-1.0, 1.0] {
            let out = figure.look * 0.86 + right * side * 0.46;
            // Глаз на дальней стороне головы не виден.
            if out.y > 0.12 {
                continue;
            }
            let eye = figure.head + (out * HEAD_RADIUS).extend(-1.1);
            let (point, near) = project(eye);
            let corner = (point - Vec2::new(1.0, 2.0)).round().as_ivec2();
            for (y, color) in EYES.into_iter().enumerate() {
                for x in 0..2 {
                    let at = corner + IVec2::new(x, y as i32);
                    self.draw_on(Part::Head, at, near + 3.0, color);
                }
            }
        }
    }

    /// Меняет цвет части там, где она видна.
    fn draw_on(&mut self, part: Part, at: IVec2, near: f32, color: Rgb) {
        if self.get(at.x, at.y).is_some_and(|dot| dot.part == part) {
            self.put(at.x, at.y, Dot { color, near, part });
        }
    }

    fn hat(&mut self, figure: &Figure) {
        let (middle, near) = project(figure.hat[0] + Vec3::Z * HAT_LIFT);
        let size = BRIM_SIZE * DETAIL;
        for (x, y, point) in Paint::around(middle, size) {
            let out = (point - middle) / size;
            if out.length_squared() > 1.0 {
                continue;
            }
            // Светлая кромка со стороны света, под колпаком справа тень.
            let light = if out.length() > 0.8 && out.x < 0.35 {
                1.0
            } else if out.x > 0.45 {
                0.0
            } else {
                0.5
            };
            let color = flat(&BRIM, light);
            let near = near + 2.5 + out.y * 3.5;
            let part = Part::Brim;
            self.put(x, y, Dot { color, near, part });
        }
        let widths = [4.4, 3.3, 2.1, 0.8];
        // Колпак стоит на полях и всегда ближе к зрителю, чем их задний край.
        let lift = Vec3::new(0.0, -2.6, 2.6 * TILT + HAT_LIFT);
        for index in 1..HAT_POINTS {
            let (low, high) = (figure.hat[index - 1] + lift, figure.hat[index] + lift);
            let ends = ((low, widths[index - 1]), (high, widths[index]));
            self.limb(Part::Hat, ends.0, ends.1, |surface| surface.shade(&HAT));
        }
        self.band(middle, near);
    }

    /// Золотая лента над полями.
    fn band(&mut self, middle: Vec2, near: f32) {
        let middle = middle.floor().as_ivec2();
        for x in -9..9_i32 {
            let part = (x as f32 + 0.5) / 9.0;
            let bend = (3.4 * (1.0 - part * part).sqrt()) as i32;
            let color = match part {
                part if part < -0.35 => GOLD[2],
                part if part < 0.55 => GOLD[1],
                _ => GOLD[0],
            };
            for down in 0..2 {
                let at = middle + IVec2::new(x, bend - 1 + down);
                self.draw_on(Part::Hat, at, near + 9.0, color);
            }
        }
    }

    fn finish(self, has_shadow: bool) -> PixelSheet {
        let mut paint = Paint::new(IVec2::splat(SIDE));
        let near = [(0, 1), (1, 0), (0, -1), (-1, 0)];
        for y in 0..SIDE {
            for x in 0..SIDE {
                let around = near.map(|(dx, dy)| self.get(x + dx, y + dy));
                match self.get(x, y) {
                    Some(dot) => {
                        // Край той части, что дальше, темнеет: линия отделяет её от ближней.
                        let is_behind = around
                            .into_iter()
                            .flatten()
                            .any(|other| other.part != dot.part && other.near > dot.near + 0.8);
                        let color = if is_behind {
                            darker(dot.color)
                        } else {
                            dot.color
                        };
                        paint.put(x, y, color);
                    }
                    None if around.iter().any(Option::is_some) => paint.put(x, y, OUTLINE),
                    None => {}
                }
            }
        }
        let mut sheet = paint.into_sheet();
        if !has_shadow {
            return sheet;
        }
        let middle = Vec2::new(SIDE as f32 / 2.0 + 5.0, FLOOR - 1.0);
        for (x, y, point) in Paint::around(middle, SHADOW) {
            let start = ((y * SIDE + x) * 4) as usize;
            let pixel = &mut sheet.rgba[start..start + 4];
            if ((point - middle) / SHADOW).length_squared() <= 1.0 && pixel[3] == 0 {
                pixel.copy_from_slice(&[0x0c, 0x1a, 0x26, SHADOW_ALPHA]);
            }
        }
        sheet
    }
}

/// Ряд картинки, где находится земля под героем.
const FLOOR: f32 = (HERO_SIZE as f32 / 2.0 + GROUND_TO_CENTER) * DETAIL;
const SHADOW: Vec2 = Vec2::new(17.0, 6.0);
const SHADOW_ALPHA: u8 = 153;

/// Тот же цвет в тени контура: лиловый, а не чёрный.
fn darker(color: Rgb) -> Rgb {
    let [_, red, green, blue] = color.to_be_bytes();
    let mix = |channel: u8, shade: u16| ((u16::from(channel) * 3 + shade * 5) / 8) as u8;
    Rgb::from_be_bytes([0, mix(red, 0x22), mix(green, 0x12), mix(blue, 0x24)])
}

/// Точка картинки и близость к зрителю.
fn project(place: Vec3) -> (Vec2, f32) {
    let up = place.y * TILT + place.z;
    let near = place.z * TILT - place.y;
    let middle = Vec2::new(SIDE as f32 / 2.0, FLOOR);
    (middle + Vec2::new(place.x, -up) * DETAIL, near)
}

/// Направление в осях зрителя: вправо, вверх, к нему.
fn to_viewer(way: Vec3) -> Vec3 {
    let up = way.y * TILT + way.z;
    let near = way.z * TILT - way.y;
    Vec3::new(way.x, up, near).normalize_or(Vec3::Z)
}

/// Какой тон плаща в этом месте: складки начинаются ниже плеч и к подолу шире.
fn fold(column: f32, down: f32) -> usize {
    let side = column / (CAPE_COLUMNS - 1) as f32;
    let deep = 0.075 * down;
    let near = |middle: f32| (side - middle).abs() < deep;
    match () {
        () if near(0.27) || near(0.55) || near(0.82) => 0,
        () if near(0.12) || near(0.41) => 2,
        () => 1,
    }
}

/// Плащ поверх одежды. Физика ткани общая с вариантом 1, где тело тоньше, поэтому
/// здесь плащ расправлен до ширины плеч с руками и отодвинут от спины.
fn draped(figure: &Figure) -> [[Vec3; CAPE_COLUMNS]; CAPE_ROWS] {
    let forward = figure.shoulders;
    let right = -forward.perp();
    let height = figure.chest.z - figure.hips.z;
    // Анфас края подола не загибаются вперёд: от них остались бы тонкие полоски.
    let flat_hem = HEM_BEHIND * (-forward.y).max(0.0).powi(3);
    std::array::from_fn(|row| {
        let points = figure.cape[row];
        let down = row as f32 / (CAPE_ROWS - 1) as f32;
        let wanted = CAPE_TOP + (CAPE_HEM - CAPE_TOP) * down;
        let width = points[0].distance(points[CAPE_COLUMNS - 1]).max(1e-3);
        let stretch = (wanted / width).clamp(1.0, CAPE_STRETCH);
        let middle = points[CAPE_COLUMNS / 2];
        points.map(|point| {
            let place = middle + (point - middle) * stretch;
            let up = ((place.z - figure.hips.z) / height).clamp(0.0, 1.0);
            let spine = figure.hips.lerp(figure.chest, up).truncate();
            let from_spine = place.truncate() - spine;
            let side = from_spine.dot(right).abs().min(UNDER_CAPE);
            let round = (UNDER_CAPE * UNDER_CAPE - side * side).sqrt();
            let limit = -round.max(flat_hem * down);
            let inside = (from_spine.dot(forward) - limit).max(0.0);
            let place = place - (forward * inside).extend(0.0);
            // Ближний к зрителю угол подола не свисает на картинке ниже сапог.
            place.with_z(place.z.max(LOWEST_HEM - place.y * TILT))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{player::Player, world::drawn_map::parse};

    /// Идёт в сторону `way`, потом стоит. Проверяет кадры, где герой уже повернулся.
    fn walk(way: Vec2, mut check: impl FnMut(&Canvas)) {
        let mut rows = ["........"; 8];
        rows[4] = "...@....";
        let map = parse(&rows);
        let mut player = Player::new(map.start_position());
        let mut checked = 0;
        for frame in 0..90 {
            let wanted = if frame < 45 { way } else { Vec2::ZERO };
            player.walk(&map, wanted, 1.0 / 60.0);
            if player.facing().dot(way.normalize()) > 0.95 * TILT {
                check(&painted(&player.figure()));
                checked += 1;
            }
        }
        assert!(checked > 60, "{way}: {checked}");
    }

    #[test]
    fn body_never_shows_through_the_cape_from_behind() {
        let body = [Part::Robe, Part::LeftArm, Part::RightArm];
        // Дыра — точка тела, у которой плащ есть со всех четырёх сторон.
        // Рука рядом с плащом и мантия под волной подола — не дыры.
        let is_hole = |canvas: &Canvas, x: i32, y: i32| {
            let part = |x: i32, y: i32| canvas.get(x, y).map(|dot| dot.part);
            let cape = |x: i32, y: i32| matches!(part(x, y), Some(Part::Cape | Part::Collar));
            part(x, y).is_some_and(|part| body.contains(&part))
                && (0..x).any(|x| cape(x, y))
                && (x..SIDE).any(|x| cape(x, y))
                && (0..y).any(|y| cape(x, y))
                && (y..SIDE).any(|y| cape(x, y))
        };
        for way in [Vec2::Y * 0.3, Vec2::Y * 0.6, Vec2::Y] {
            walk(way, |canvas| {
                let mut dots = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
                let hole = dots.find(|(x, y)| is_hole(canvas, *x, *y));
                assert_eq!(hole, None, "{way}");
            });
        }
    }

    #[test]
    fn eyes_glow_from_the_front_and_are_hidden_from_behind() {
        let glowing = |canvas: &Canvas| {
            let dots = canvas.0.iter().flatten();
            dots.filter(|dot| dot.color == EYES[0]).count()
        };
        // Иногда герой моргает, поэтому хватит и части кадров.
        let mut seen = 0;
        walk(Vec2::NEG_Y * 0.4, |canvas| {
            seen += usize::from(glowing(canvas) == 4)
        });
        assert!(seen > 50, "{seen}");
        walk(Vec2::Y * 0.4, |canvas| assert_eq!(glowing(canvas), 0));
    }
}
