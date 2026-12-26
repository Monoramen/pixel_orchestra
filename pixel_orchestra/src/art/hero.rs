//! Герой: волшебник в красной шляпе и плаще, лицо в тени, глаза светятся.
//!
//! Кадров нет. Поза приходит объёмными точками, части тела рисуются как округлые
//! фигуры со светом сверху слева и сразу переводятся в цвета палитры.
//! Оси позы: X вправо, Y от зрителя, Z вверх; ноль — земля под героем.

use bevy::math::{IVec2, Vec2, Vec3};

use super::{
    axe::{Axe, Material},
    palette,
    pixels::{PixelSheet, Symbols, build_sheet, soft_outline},
};

/// Сторона картинки. Вокруг героя есть место для развевающегося плаща.
pub const HERO_SIZE: usize = 48;
/// Рост вместе со шляпой.
pub const HERO_HEIGHT: f32 = 32.0;
/// Насколько середина картинки выше земли под ногами.
pub const GROUND_TO_CENTER: f32 = 16.0;
/// Во сколько раз земля на экране сжата по вертикали: мы смотрим сверху наискось.
pub const TILT: f32 = 0.8;

pub const CAPE_ROWS: usize = 6;
pub const CAPE_COLUMNS: usize = 5;
pub const HAT_POINTS: usize = 4;

const SIDE: i32 = HERO_SIZE as i32;
/// Столбец и ряд картинки, где находится земля под героем.
const MIDDLE: f32 = HERO_SIZE as f32 / 2.0;
const FLOOR: f32 = HERO_SIZE as f32 / 2.0 + GROUND_TO_CENTER;

/// Откуда светит: вправо, вверх, к зрителю.
const LIGHT: Vec3 = Vec3::new(-0.5, 0.68, 0.54);
/// Та же плотность, что у теней в `world/view.rs`.
const SHADOW_ALPHA: u8 = 153;
const SHADOW_SIZE: Vec2 = Vec2::new(8.0, 2.8);

/// Пять ступеней от тени к свету: тень лиловая, свет тёплый, чёрного в тени нет.
type Ramp = [char; 5];
const HAT: Ramp = ['B', 'R', 'r', 'r', 'o'];
const BRIM: Ramp = ['B', 'R', 'r', 'o', 'Y'];
const CAPE: Ramp = ['B', 'R', 'R', 'R', 'r'];
const LINING: Ramp = ['z', 'z', 'B', 'B', 'R'];
const COAT: Ramp = ['z', 'K', 'q', 'x', 'i'];
const SLEEVE: Ramp = ['K', 'q', 'x', 'x', 'i'];
const PANTS: Ramp = ['z', 'z', 'K', 'q', 'x'];
const BOOTS: Ramp = ['z', 'B', 'b', 'b', 't'];
const GLOVES: Ramp = ['B', 'b', 't', 'S', 's'];
const AXE_WOOD: Ramp = ['B', 'b', 't', 't', 'S'];
const AXE_STEEL: Ramp = ['d', 'm', 'l', 'l', 'w'];
const FACE: Ramp = ['H', 'H', 'h', 'h', 'h'];

const HEAD_RADIUS: f32 = 4.2;
const BRIM_RADIUS: f32 = 8.2;

/// Высоты на картинке, от земли: (высота в позе, высота на картинке), по возрастанию.
/// Ноги — 10 рядов до таза, туловище — 14, голова с колпаком — 16 вместе с контуром.
/// Конус колпака короче, поля тоньше, лицо открыто между полями и воротником.
const STRETCH: [(f32, f32); 5] = [
    (0.0, 0.0),
    (10.6, 10.0),
    (17.2, 23.0),
    (24.0, 30.5),
    (37.1, 37.0),
];

/// Поза героя. У ног и рук сначала левая, потом правая.
#[derive(Debug, Clone, Copy)]
pub struct Figure {
    pub hips: Vec3,
    pub chest: Vec3,
    pub head: Vec3,
    /// Куда повёрнуты таз, плечи и голова, длина 1.
    pub forward: Vec2,
    pub shoulders: Vec2,
    pub look: Vec2,
    /// Бедро, колено, щиколотка.
    pub legs: [[Vec3; 3]; 2],
    pub toes: [Vec3; 2],
    /// Плечо, локоть, кисть.
    pub arms: [[Vec3; 3]; 2],
    /// От полей к кончику.
    pub hat: [Vec3; HAT_POINTS],
    /// Ряды от плеч к подолу.
    pub cape: [[Vec3; CAPE_COLUMNS]; CAPE_ROWS],
    pub eyes_closed: bool,
    /// Секунд с начала: по ним покачивается то, что живёт само, например хвост кота.
    pub clock: f32,
    /// Место в цикле из двух шагов, от 0 до 1.
    pub phase: f32,
    /// 0 — стоит, 1 — идёт.
    pub going: f32,
    /// 0 — шаг, 1 — бег.
    pub run: f32,
    /// Скорость по высоте в прыжке, вверх — больше нуля.
    pub climb: f32,
    /// Ветер: направление на экране, длина от 0 до 1.
    pub breeze: Vec2,
    /// Топор в правой руке, если он вынут.
    pub axe: Option<Axe>,
    /// В прыжке тень рисуется отдельно: она остаётся на земле.
    pub airborne: bool,
}

/// Рисует героя вместе с тенью под ногами.
pub fn draw(figure: &Figure) -> PixelSheet {
    let mut canvas = Canvas::new();
    for (leg, toe) in figure.legs.iter().zip(figure.toes) {
        let [hip, knee, ankle] = *leg;
        canvas.limb((hip, 2.0), (knee, 1.6), &PANTS);
        let boot = knee.lerp(ankle, 0.45);
        canvas.limb((knee, 1.6), (boot, 1.4), &PANTS);
        canvas.limb((boot, 1.6), (ankle, 1.5), &BOOTS);
        canvas.limb((ankle, 1.5), (toe, 1.2), &BOOTS);
    }
    let waist = figure.hips.lerp(figure.chest, 0.25);
    // Полы куртки, пояс и грудь.
    canvas.limb((figure.hips - Vec3::Z * 1.2, 3.0), (waist, 2.6), &COAT);
    canvas.limb((waist, 2.7), (figure.chest, 3.3), &COAT);
    canvas.belt(figure, waist);
    for [shoulder, elbow, hand] in figure.arms {
        canvas.limb((shoulder, 1.7), (elbow, 1.4), &SLEEVE);
        canvas.limb((elbow, 1.4), (hand, 1.2), &SLEEVE);
        canvas.limb((hand, 1.4), (hand, 1.4), &GLOVES);
    }
    for piece in figure.axe.iter().flat_map(Axe::pieces) {
        let ramp = match piece.material {
            Material::Wood => &AXE_WOOD,
            Material::Steel => &AXE_STEEL,
        };
        canvas.limb(piece.from, piece.to, ramp);
    }
    canvas.cape(figure);
    // Воротник плаща и застёжка.
    let collar = figure.chest + Vec3::Z * 0.9;
    let nape = collar - (figure.shoulders * 0.8).extend(-0.6);
    canvas.limb((collar, 2.9), (nape, 2.7), &CAPE);
    let clasp = collar + (figure.shoulders * 3.4).extend(0.0);
    canvas.dot(clasp, 'y');

    canvas.limb(
        (figure.head, HEAD_RADIUS),
        (figure.head - Vec3::Z * 0.8, HEAD_RADIUS),
        &FACE,
    );
    canvas.eyes(figure);
    canvas.hat(figure);
    canvas.finish(!figure.airborne)
}

/// Одна тень, без героя.
pub fn shadow() -> PixelSheet {
    Canvas::new().finish(true)
}

#[derive(Clone, Copy)]
struct Pixel {
    symbol: char,
    /// Насколько близко к зрителю.
    near: f32,
}

struct Canvas(Vec<Pixel>);

impl Canvas {
    fn new() -> Self {
        let empty = Pixel {
            symbol: palette::TRANSPARENT,
            near: f32::NEG_INFINITY,
        };
        Self(vec![empty; HERO_SIZE * HERO_SIZE])
    }

    fn put(&mut self, x: i32, y: i32, near: f32, symbol: char) {
        if !(0..SIDE).contains(&x) || !(0..SIDE).contains(&y) {
            return;
        }
        let pixel = &mut self.0[(y * SIDE + x) as usize];
        if near > pixel.near {
            *pixel = Pixel { symbol, near };
        }
    }

    /// Округлая часть тела между двумя точками, у каждой своя толщина.
    fn limb(&mut self, (a, wide_a): (Vec3, f32), (b, wide_b): (Vec3, f32), ramp: &Ramp) {
        let ((from, near_a), (to, near_b)) = (project(a), project(b));
        let line = to - from;
        let widest = wide_a.max(wide_b);
        let bounds = (from.min(to) - widest, from.max(to) + widest);
        for (x, y, point) in pixels(bounds) {
            let along = (point - from).dot(line) / line.length_squared().max(1e-6);
            let along = along.clamp(0.0, 1.0);
            let radius = wide_a + (wide_b - wide_a) * along;
            let out = (point - from - line * along) / radius;
            let flat = out.length_squared();
            if flat > 1.0 {
                continue;
            }
            let bulge = (1.0 - flat).sqrt();
            // Ряды картинки идут вниз, а свет задан вверх.
            let light = Vec3::new(out.x, -out.y, bulge).dot(LIGHT);
            let near = near_a + (near_b - near_a) * along + bulge * radius;
            self.put(x, y, near, shade(ramp, light));
        }
    }

    fn dot(&mut self, place: Vec3, symbol: char) {
        let (point, near) = project(place);
        self.put(point.x.floor() as i32, point.y.floor() as i32, near, symbol);
    }

    fn triangle(&mut self, corners: [(Vec3, Vec3); 3], outside: Vec3) {
        let [a, b, c] = corners.map(|(place, _)| project(place));
        let area = (b.0 - a.0).perp_dot(c.0 - a.0);
        if area.abs() < 1e-3 {
            return;
        }
        let bounds = (a.0.min(b.0).min(c.0), a.0.max(b.0).max(c.0));
        for (x, y, point) in pixels(bounds) {
            let of_b = (point - a.0).perp_dot(c.0 - a.0) / area;
            let of_c = (b.0 - a.0).perp_dot(point - a.0) / area;
            let of_a = 1.0 - of_b - of_c;
            if of_a < 0.0 || of_b < 0.0 || of_c < 0.0 {
                continue;
            }
            let normal = corners[0].1 * of_a + corners[1].1 * of_b + corners[2].1 * of_c;
            let seen = to_viewer(normal.normalize_or(outside));
            let near = a.1 * of_a + b.1 * of_b + c.1 * of_c;
            // Видна либо внешняя сторона, либо подкладка.
            let symbol = if seen.z >= 0.0 {
                shade(&CAPE, seen.dot(LIGHT))
            } else {
                shade(&LINING, (-seen).dot(LIGHT))
            };
            self.put(x, y, near, symbol);
        }
    }

    /// Тонкий ремень с пряжкой спереди.
    fn belt(&mut self, figure: &Figure, waist: Vec3) {
        for step in -6..=6 {
            let out = figure.forward.rotate(Vec2::from_angle(step as f32 * 0.26));
            let symbol = if step == 0 { 'y' } else { 'b' };
            self.dot(waist + (out * 3.4).extend(-0.6), symbol);
        }
    }

    fn cape(&mut self, figure: &Figure) {
        let cape = &figure.cape;
        let outside = (-figure.shoulders).extend(0.0);
        let node = |row: usize, column: usize| {
            let across =
                cape[row][(column + 1).min(CAPE_COLUMNS - 1)] - cape[row][column.saturating_sub(1)];
            let down =
                cape[(row + 1).min(CAPE_ROWS - 1)][column] - cape[row.saturating_sub(1)][column];
            // Столбцы идут слева направо, если смотреть со спины.
            (cape[row][column], across.cross(-down).normalize_or(outside))
        };
        for row in 1..CAPE_ROWS {
            for column in 1..CAPE_COLUMNS {
                let (a, b) = (node(row - 1, column - 1), node(row - 1, column));
                let (c, d) = (node(row, column - 1), node(row, column));
                self.triangle([a, b, c], outside);
                self.triangle([b, d, c], outside);
            }
            // Кромка: плащ не исчезает, когда виден с ребра.
            for column in [0, CAPE_COLUMNS - 1] {
                let (a, b) = (cape[row - 1][column], cape[row][column]);
                self.limb((a, 0.6), (b, 0.6), &CAPE);
            }
        }
    }

    fn eyes(&mut self, figure: &Figure) {
        if figure.eyes_closed {
            return;
        }
        let right = -figure.look.perp();
        for side in [-1.0, 1.0] {
            let out = figure.look * 0.86 + right * side * 0.5;
            // Глаз на дальней стороне головы не виден.
            if out.y > 0.12 {
                continue;
            }
            let eye = figure.head + (out * HEAD_RADIUS).extend(-1.0);
            let (point, near) = project(eye);
            let (x, y) = (point.x.floor() as i32, point.y.floor() as i32);
            self.put(x, y, near + 3.0, 'C');
            self.put(x, y - 1, near + 3.0, 'c');
        }
    }

    fn hat(&mut self, figure: &Figure) {
        let base = figure.hat[0];
        let (middle, near) = project(base);
        let size = Vec2::new(BRIM_RADIUS, BRIM_RADIUS * 0.42);
        for (x, y, point) in pixels((middle - size, middle + size)) {
            let part = (point - middle) / size;
            if part.length_squared() > 1.0 {
                continue;
            }
            // Свет падает на левый задний край полей, передний край темнее.
            let light = 0.55 - part.x * 0.35 - part.y * 0.3;
            self.put(x, y, near + 2.5 + part.y * 3.5, shade(&BRIM, light));
        }
        let widths = [3.9, 3.0, 1.9, 0.8];
        // Колпак стоит на полях и всегда ближе к зрителю, чем их задний край.
        let lift = Vec3::new(0.0, -2.6, 2.6 * TILT + 2.0);
        for index in 1..HAT_POINTS {
            self.limb(
                (figure.hat[index - 1] + lift, widths[index - 1]),
                (figure.hat[index] + lift, widths[index]),
                &HAT,
            );
        }
        // Золотая лента над полями.
        for x in -4..4 {
            let down = i32::from((-3..3).contains(&x));
            let (x, y) = (middle.x.floor() as i32 + x, middle.y.floor() as i32 + down);
            let symbol = if x < middle.x as i32 { 'y' } else { 'Y' };
            self.put(x, y, near + 8.0, symbol);
        }
    }

    fn finish(self, has_shadow: bool) -> PixelSheet {
        let rows: Symbols = self
            .0
            .chunks(HERO_SIZE)
            .map(|row| row.iter().map(|pixel| pixel.symbol).collect())
            .collect();
        let mut sheet = build_sheet(&[soft_outline(&outlined(rows))], 1);
        if !has_shadow {
            return sheet;
        }
        let shadow = pixels((Vec2::ZERO, Vec2::splat(HERO_SIZE as f32 - 1.0)));
        for (x, y, point) in shadow {
            let part = (point - Vec2::new(MIDDLE + 3.0, FLOOR - 0.5)) / SHADOW_SIZE;
            let pixel = &mut sheet.rgba[(y * SIDE + x) as usize * 4..][..4];
            if part.length_squared() <= 1.0 && pixel[3] == 0 {
                pixel.copy_from_slice(&palette::rgba('z').expect("цвет тени есть в палитре"));
                pixel[3] = SHADOW_ALPHA;
            }
        }
        sheet
    }
}

/// Тёмный контур снаружи фигуры.
fn outlined(rows: Symbols) -> Symbols {
    let filled = |x: i32, y: i32| {
        (0..SIDE).contains(&x)
            && (0..SIDE).contains(&y)
            && rows[y as usize][x as usize] != palette::TRANSPARENT
    };
    let mut result = rows.clone();
    for (y, row) in result.iter_mut().enumerate() {
        for (x, symbol) in row.iter_mut().enumerate() {
            let (x, y) = (x as i32, y as i32);
            let near = [(0, 1), (1, 0), (0, -1), (-1, 0)];
            if !filled(x, y) && near.iter().any(|(dx, dy)| filled(x + dx, y + dy)) {
                *symbol = 'k';
            }
        }
    }
    result
}

/// Пиксель картинки, в который попадает точка позы.
pub fn on_picture(place: Vec3) -> IVec2 {
    project(place).0.floor().as_ivec2()
}

/// Высота на картинке по кусочкам `STRETCH`. Монотонна, поэтому присед и прыжок читаются как раньше.
pub fn stretch(up: f32) -> f32 {
    let pair = STRETCH
        .windows(2)
        .find(|pair| up <= pair[1].0)
        .unwrap_or(&STRETCH[STRETCH.len() - 2..]);
    let ((from_x, from_y), (to_x, to_y)) = (pair[0], pair[1]);
    from_y + (up - from_x) * (to_y - from_y) / (to_x - from_x)
}

/// Точка картинки и близость к зрителю.
fn project(place: Vec3) -> (Vec2, f32) {
    let up = stretch(place.y * TILT + place.z);
    let near = place.z * TILT - place.y;
    (Vec2::new(MIDDLE + place.x, FLOOR - up), near)
}

/// Направление в осях зрителя: вправо, вверх, к нему.
fn to_viewer(direction: Vec3) -> Vec3 {
    let up = direction.y * TILT + direction.z;
    let near = direction.z * TILT - direction.y;
    Vec3::new(direction.x, up, near).normalize_or(Vec3::Z)
}

/// Пиксели внутри прямоугольника и их середины.
fn pixels((from, to): (Vec2, Vec2)) -> impl Iterator<Item = (i32, i32, Vec2)> {
    let limit = Vec2::splat(HERO_SIZE as f32 - 1.0);
    let from = from.floor().clamp(Vec2::ZERO, limit).as_ivec2();
    let to = to.floor().clamp(Vec2::ZERO, limit).as_ivec2();
    (from.y..=to.y).flat_map(move |y| {
        (from.x..=to.x).map(move |x| (x, y, Vec2::new(x as f32 + 0.5, y as f32 + 0.5)))
    })
}

fn shade(ramp: &Ramp, light: f32) -> char {
    let step = match light {
        light if light < -0.05 => 0,
        light if light < 0.3 => 1,
        light if light < 0.62 => 2,
        light if light < 0.9 => 3,
        _ => 4,
    };
    ramp[step]
}
