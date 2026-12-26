//! Рыжий кот: второй облик героя. Ходит на четырёх лапах, голова почти в полроста, глаза большие.
//!
//! Походка та же, что у всех (`Figure`): лапы идут наискось парами, задняя левая вместе с передней правой.
//! С топором и с палочкой дирижёра кот садится на задние лапы, а передние берут руки общей позы.
//!
//! Тело собрано из эллипсоидов и рисуется по точкам лучом камеры. Узор шерсти задан на самом теле,
//! поэтому полоски, грудка и мордочка поворачиваются вместе с ним. Глаза и рот — готовые рисунки:
//! на такой величине по точкам они бы мерцали. Плаща кот не носит, но подол ведёт за собой хвост.

use std::f32::consts::{PI, TAU};

use bevy::math::{IVec2, Mat3, Vec2, Vec3};

use super::{
    axe::{Axe, Material},
    hero::{CAPE_COLUMNS, CAPE_ROWS, Figure, GROUND_TO_CENTER, HERO_SIZE, TILT},
    painted::{self, Paint, Rgb, rgba},
    pixels::PixelSheet,
    style::Style,
};

/// Синус и косинус наклона камеры: мы смотрим на кота сверху наискось.
const CAMERA: Vec2 = Vec2::new(0.866, 0.5);
/// Откуда светит: вправо, вверх, к зрителю.
const LIGHT: Vec3 = Vec3::new(-0.5, 0.68, 0.54);

/// Тень, основа, свет.
type Tones = [Rgb; 3];
const FUR: Tones = [0xec9a22, 0xfcb431, 0xffc850];
const STRIPES: Tones = [0xc9720f, 0xdf8512, 0xe89420];
const CREAM: Tones = [0xf2c266, 0xffe092, 0xffeaae];
const PAWS: Tones = [0xd9cfcb, 0xffffff, 0xffffff];
const AXE_WOOD: Tones = [0x6f4a30, 0x9a6238, 0xc99257];
const AXE_STEEL: Tones = [0x6a7488, 0xaeb8c8, 0xf2f8ff];
const PINK: Rgb = 0xf58593;
const MOUTH: Rgb = 0xa8202c;
const INK: Rgb = 0x17100e;
const WHITE: Rgb = 0xffffff;
/// Контур силуэта и линия между частями тела.
const OUTLINE: Rgb = 0x4a2a12;
const WHISKER: Rgb = 0xa8713a;
const SEAM: Rgb = 0xb5650f;

/// Размеры половин: вперёд, вбок, вверх.
const HEAD: Vec3 = Vec3::new(8.6, 10.2, 8.8);
const BODY: Vec3 = Vec3::new(9.8, 8.7, 7.8);
/// Ширина уха ребром к зрителю.
const EAR: f32 = 7.0;
/// Где у стоящего кота таз, плечи и голова: вперёд и вверх.
const HIPS: Vec2 = Vec2::new(-6.0, 10.0);
const HEAD_STANDING: Vec2 = Vec2::new(4.6, 22.6);
/// Где голова у сидящего.
const HEAD_SITTING: Vec2 = Vec2::new(-0.5, 23.6);
/// Насколько туловище поднято, когда кот сидит.
const SITTING: f32 = 1.15;
/// Выше этой точки над землёй кончики ушей не поднимаются, ниже второй лапы не опускаются.
const HIGHEST_EAR: f32 = 37.5;
const LOWEST_PAW: f32 = -3.6;
/// Насколько кончик хвоста уходит в сторону на ходу.
const WAG: f32 = 5.0;
/// Во сколько раз размашистее общей позы движутся руки кота с топором.
const REACH: f32 = 1.25;

/// Глаз: `k` чёрный, `W` блик, `w` белок. Чем сильнее он повёрнут, тем уже.
const WIDE_EYE: [&str; 5] = ["wkkkw", "kWWkk", "kWkkk", "kkkkk", "wkkkw"];
const TURNED_EYE: [&str; 5] = [".kkw", "kWkk", "kWkk", "kkkk", ".kkw"];
const NARROW_EYE: [&str; 5] = ["wk", "Wk", "kk", "kk", "wk"];
/// Нос `p` и открытый рот: анфас, вполоборота и в профиль, вправо.
const SMILE: [&str; 5] = ["...pp...", "k..kk..k", ".kkrrkk.", "..kppk..", "...kk..."];
const HALF_SMILE: [&str; 5] = ["...pp.", "k..kk.", ".kkrrk", "..kppk", "...kk."];
const SIDE_SMILE: [&str; 4] = ["..pp", "...k", ".krr", "..kk"];

/// Руки и топор общей позы, опущенные под рост кота.
pub fn squat(figure: &Figure) -> Figure {
    Figure {
        arms: figure
            .arms
            .map(|arm| arm.map(|place| (place - Vec3::Z * 3.0) * REACH)),
        axe: figure.axe.map(|axe| axe.lowered(3.6).held_by_larger(REACH)),
        ..*figure
    }
}

/// Рисует кота вместе с тенью под лапами. Поза — от [`squat`].
/// `sitting`: 0 — на четырёх лапах, 1 — сидит, а передние лапы заняты.
pub fn draw(figure: &Figure, sitting: f32, style: Style) -> PixelSheet {
    dense(painted(figure, sitting).finish(!figure.airborne), style)
}

/// Пиксель картинки варианта 1, в который попадает точка позы.
pub fn on_picture(place: Vec3) -> IVec2 {
    (middle() + on_screen(place).truncate() * Vec2::new(1.0, -1.0))
        .floor()
        .as_ivec2()
}

/// Одна тень, без кота: в прыжке она остаётся на земле.
pub fn shadow(style: Style) -> PixelSheet {
    dense(Canvas::new().finish(true), style)
}

fn dense(sheet: PixelSheet, style: Style) -> PixelSheet {
    match style {
        Style::Classic => sheet,
        Style::Painted => painted::enlarge(&sheet),
    }
}

/// Точка картинки, от которой считаются места на экране: земля под котом.
fn middle() -> Vec2 {
    Vec2::splat(HERO_SIZE as f32 / 2.0) + Vec2::Y * GROUND_TO_CENTER
}

/// Из осей мира в оси экрана: вправо, вверх, к зрителю.
fn camera() -> Mat3 {
    Mat3::from_cols(
        Vec3::X,
        Vec3::new(0.0, CAMERA.y, -CAMERA.x),
        Vec3::new(0.0, CAMERA.x, CAMERA.y),
    )
}

/// Точка общей позы героя на экране: земля у неё сжата в `TILT` раз, высота — нет.
fn on_screen(place: Vec3) -> Vec3 {
    Vec3::new(
        place.x,
        place.y * TILT + place.z,
        place.z * CAMERA.y - place.y * CAMERA.x,
    )
}

/// Оси части тела на экране: вперёд, вправо и вверх. `pitch` поднимает её перед.
fn frame(forward: Vec2, pitch: f32) -> Mat3 {
    let (sin, cos) = pitch.sin_cos();
    let ahead = (forward * cos).extend(sin);
    let up = (forward * -sin).extend(cos);
    camera() * Mat3::from_cols(ahead, ahead.cross(up), up)
}

fn painted(figure: &Figure, sitting: f32) -> Canvas {
    let mut canvas = Canvas::new();
    let cat = Cat::new(figure, sitting);
    cat.tail(&mut canvas);
    cat.body(&mut canvas);
    cat.paws(&mut canvas);
    cat.axe(&mut canvas);
    cat.head(&mut canvas);
    cat.face(&mut canvas);
    canvas
}

/// Часть тела: между разными частями проходит линия.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// Задние левая и правая, передние левая и правая.
    Leg(usize),
    Body,
    AxeWood,
    AxeSteel,
    Tail,
    Head,
    Ear,
}

#[derive(Clone, Copy)]
struct Dot {
    color: Rgb,
    /// Насколько близко к зрителю.
    near: f32,
    part: Part,
}

/// Эллипсоид: место на экране, оси и половины размеров вдоль них.
struct Blob {
    center: Vec3,
    axes: Mat3,
    size: Vec3,
}

impl Blob {
    fn ball(center: Vec3, radius: f32) -> Self {
        Self {
            center,
            axes: Mat3::IDENTITY,
            size: Vec3::splat(radius),
        }
    }
}

struct Canvas {
    dots: Vec<Option<Dot>>,
    /// Усы торчат за контур.
    whiskers: Vec<IVec2>,
}

const SIDE: i32 = HERO_SIZE as i32;

impl Canvas {
    fn new() -> Self {
        Self {
            dots: vec![None; HERO_SIZE * HERO_SIZE],
            whiskers: Vec::new(),
        }
    }

    fn get(&self, x: i32, y: i32) -> Option<Dot> {
        let inside = (0..SIDE).contains(&x) && (0..SIDE).contains(&y);
        inside.then(|| self.dots[(y * SIDE + x) as usize])?
    }

    fn put(&mut self, x: i32, y: i32, dot: Dot) {
        if !(0..SIDE).contains(&x) || !(0..SIDE).contains(&y) {
            return;
        }
        let old = &mut self.dots[(y * SIDE + x) as usize];
        if old.is_none_or(|old| dot.near > old.near) {
            *old = Some(dot);
        }
    }

    /// Меняет цвет головы там, где она видна.
    fn on_head(&mut self, at: IVec2, color: Rgb) {
        if let Some(dot) = self.get(at.x, at.y).filter(|dot| dot.part == Part::Head) {
            self.dots[(at.y * SIDE + at.x) as usize] = Some(Dot { color, ..dot });
        }
    }

    /// `coat` выбирает краску по направлению от середины в осях самой части, длина 1.
    fn blob(&mut self, part: Part, blob: &Blob, coat: impl Fn(Vec3) -> Tones) {
        let Blob { center, axes, size } = blob;
        let into = axes.transpose();
        let ray = into * Vec3::Z / *size;
        let place = middle() + center.truncate() * Vec2::new(1.0, -1.0);
        for (x, y, point) in Paint::around(place, Vec2::splat(size.max_element())) {
            let away = (point - place) * Vec2::new(1.0, -1.0);
            let from = into * away.extend(0.0) / *size;
            // Ближняя к зрителю точка луча на поверхности.
            let (a, b, c) = (ray.dot(ray), from.dot(ray), from.length_squared() - 1.0);
            let inside = b * b - a * c;
            if inside < 0.0 {
                continue;
            }
            let near = (inside.sqrt() - b) / a;
            let way = from + ray * near;
            let normal = (*axes * (way / *size)).normalize();
            let color = shade(&coat(way), normal);
            let near = center.z + near;
            self.put(x, y, Dot { color, near, part });
        }
    }

    /// Округлая часть между двумя точками, у каждой своя толщина. `coat` получает долю пути.
    fn limb(
        &mut self,
        part: Part,
        (from, wide_from): (Vec3, f32),
        (to, wide_to): (Vec3, f32),
        coat: impl Fn(f32) -> Tones,
    ) {
        let steps = (from.distance(to) * 1.5).ceil().max(1.0);
        for step in 0..=steps as i32 {
            let along = step as f32 / steps;
            let radius = wide_from + (wide_to - wide_from) * along;
            let tones = coat(along);
            self.blob(part, &Blob::ball(from.lerp(to, along), radius), |_| tones);
        }
    }

    /// Плоский треугольник.
    fn triangle(&mut self, corners: [Vec3; 3], part: Part, color: Rgb) {
        let [a, b, c] = corners
            .map(|corner| (middle() + corner.truncate() * Vec2::new(1.0, -1.0)).extend(corner.z));
        let area = (b - a).truncate().perp_dot((c - a).truncate());
        if area.abs() < 0.1 {
            return;
        }
        let (low, high) = (a.min(b).min(c).truncate(), a.max(b).max(c).truncate());
        for (x, y, point) in Paint::around((low + high) / 2.0, (high - low) / 2.0) {
            let part_b = (point - a.truncate()).perp_dot((c - a).truncate()) / area;
            let part_c = (b - a).truncate().perp_dot(point - a.truncate()) / area;
            if part_b < 0.0 || part_c < 0.0 || part_b + part_c > 1.0 {
                continue;
            }
            let near = a.z + (b.z - a.z) * part_b + (c.z - a.z) * part_c;
            self.put(x, y, Dot { color, near, part });
        }
    }

    /// Рисунок поверх головы. Нарисован лицом вправо.
    fn stamp(&mut self, corner: IVec2, picture: &[&str], is_mirrored: bool) {
        for (y, row) in picture.iter().enumerate() {
            for (x, symbol) in row.bytes().enumerate() {
                let color = match symbol {
                    b'k' => INK,
                    b'w' | b'W' => WHITE,
                    b'p' => PINK,
                    b'r' => MOUTH,
                    _ => continue,
                };
                let x = if is_mirrored { row.len() - 1 - x } else { x };
                self.on_head(corner + IVec2::new(x as i32, y as i32), color);
            }
        }
    }

    fn finish(self, has_shadow: bool) -> PixelSheet {
        let mut paint = Paint::new(IVec2::splat(SIDE));
        for y in 0..SIDE {
            for x in 0..SIDE {
                let around = [(0, 1), (1, 0), (0, -1), (-1, 0)];
                let mut around = around
                    .into_iter()
                    .filter_map(|(dx, dy)| self.get(x + dx, y + dy));
                match self.get(x, y) {
                    Some(dot) => {
                        // Край той части, что дальше, темнеет: линия отделяет её от ближней.
                        let is_behind = around.any(|other| {
                            // Ухо растёт из головы: линия есть, только когда оно поверх неё.
                            let is_ear = dot.part == Part::Ear && other.part == Part::Head;
                            other.part != dot.part && !is_ear && other.near > dot.near + 1.5
                        });
                        let color = if is_behind { SEAM } else { dot.color };
                        paint.put(x, y, color);
                    }
                    None if around.next().is_some() => paint.put(x, y, OUTLINE),
                    None => {}
                }
            }
        }
        for at in self.whiskers {
            if at.min_element() >= 1
                && at.max_element() < SIDE - 1
                && paint.get(at.x, at.y).is_none()
            {
                paint.put(at.x, at.y, WHISKER);
            }
        }
        let mut sheet = paint.into_sheet();
        if !has_shadow {
            return sheet;
        }
        let place = middle() + Vec2::new(2.0, 0.0);
        let size = Vec2::new(12.5, 4.5);
        for (x, y, point) in Paint::around(place, size) {
            let start = ((y * SIDE + x) * 4) as usize;
            let pixel = &mut sheet.rgba[start..start + 4];
            if ((point - place) / size).length_squared() <= 1.0 && pixel[3] == 0 {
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

/// Кот в позе: где что находится на экране.
struct Cat<'a> {
    figure: &'a Figure,
    sitting: f32,
    /// Таз и оси туловища.
    hips: Vec3,
    body: Mat3,
    head: Vec3,
    /// Оси головы.
    face: Mat3,
}

impl<'a> Cat<'a> {
    fn new(figure: &'a Figure, sitting: f32) -> Self {
        let forward = figure.forward;
        let lean = (figure.chest - figure.hips).truncate();
        // На бегу спина качается: то перед выше, то зад.
        let gallop = (figure.phase * TAU).sin() * 0.09 * figure.run * figure.going;
        let leap = (figure.climb * 0.004).clamp(-0.22, 0.22);
        let body = frame(forward, SITTING * sitting + gallop + leap);
        let bob = Vec3::Y * (figure.hips.z - 10.6) * 0.6;
        let on_ground = |place: Vec2| camera() * (forward * place.x).extend(place.y);
        let hips = on_ground(HIPS) + bob;

        // Анфас мордочка приподнята, со спины опущена: иначе ушей над головой почти не видно.
        let nod = 0.12 - 0.32 * figure.look.y + 0.5 * (gallop + leap);
        let face = frame(figure.look, nod);
        let breath = (figure.clock * 2.4).sin() * 0.5 * (1.0 - figure.going);
        let lean = camera() * (lean * 0.5).extend(0.0);
        let mut head = on_ground(HEAD_STANDING.lerp(HEAD_SITTING, sitting)) + bob + lean;
        head.y += breath + leap * 5.0;
        let ears = [-1.0, 1.0].map(|side| (head + face * ear(side)[2]).y);
        head.y -= (ears[0].max(ears[1]) - HIGHEST_EAR).max(0.0);
        // Голова стоит на целых пикселях, иначе черты лица дрожали бы.
        head = head.truncate().round().extend(head.z);
        Self {
            figure,
            sitting,
            hips,
            body,
            head,
            face,
        }
    }

    fn body(&self, canvas: &mut Canvas) {
        let center = self.hips + self.body * Vec3::new(5.4, 0.0, 0.0);
        let blob = Blob {
            center,
            axes: self.body,
            size: BODY,
        };
        canvas.blob(Part::Body, &blob, |way| {
            // Полоски поперёк спины, к бокам они сходят на нет.
            let row = (way.x * 4.4 + 0.3).rem_euclid(1.5);
            let is_striped = row < 0.62 && way.x < 0.55 && way.z > -0.05 && way.y.abs() < 0.9;
            if way.x > 0.5 && way.y.abs() < 0.62 && way.z < 0.75 {
                CREAM
            } else if is_striped {
                STRIPES
            } else {
                FUR
            }
        });
    }

    /// Задние лапы, потом передние. Наискось лежащие лапы идут вместе.
    fn paws(&self, canvas: &mut Canvas) {
        let figure = self.figure;
        let forward = figure.forward;
        let right = -forward.perp();
        let sides = [(0, -1.0), (1, 1.0)];
        for (index, side) in sides {
            for is_front in [false, true] {
                let pair = if is_front { 1 - index } else { index };
                let foot = figure.legs[pair][2];
                // Стоя лапы ровно под котом: своя расстановка ног героя ему не нужна.
                let step = foot.truncate().dot(forward) * figure.going;
                let lift = (foot.z - 1.2).max(0.0);
                let base = if is_front { 5.6 } else { -6.4 };
                let spread = if is_front { 5.0 } else { 5.8 + self.sitting };
                let place = forward * base + right * side * spread;
                let mut ground = camera() * place.extend(2.0);
                // Земля мира сжата не так, как у камеры кота: шаг идёт по меркам земли.
                ground += on_screen((forward * step).extend(lift));
                ground.y = ground.y.max(LOWEST_PAW + 2.0);
                let along = if is_front { 9.6 } else { 0.0 };
                let joint = self.hips + self.body * Vec3::new(along, side * 4.8, -1.5);

                let busy = if is_front { self.sitting } else { 0.0 };
                let hand = on_screen(figure.arms[index][2]);
                let paw = ground.lerp(hand, busy);
                let part = Part::Leg(index + if is_front { 2 } else { 0 });
                let wide = if is_front { 2.9 } else { 3.2 };
                canvas.limb(part, (joint, wide), (paw, 2.4), |along| {
                    if along > 0.72 {
                        PAWS
                    } else if (0.45..0.6).contains(&along) {
                        STRIPES
                    } else {
                        FUR
                    }
                });
                let toes = Blob {
                    center: paw + frame(forward, 0.0) * Vec3::X * 0.9 * (1.0 - busy),
                    axes: frame(forward, 0.0),
                    size: Vec3::new(3.3, 2.8, 2.3).lerp(Vec3::splat(2.6), busy),
                };
                canvas.blob(part, &toes, |_| PAWS);
            }
        }
    }

    /// Хвост крючком вверх. Анфас и со спины он выглядывает сбоку, а в профиль тянется назад.
    fn tail(&self, canvas: &mut Canvas) {
        let figure = self.figure;
        let forward = figure.forward;
        let right = -forward.perp();
        // При повороте хвост плавно перекидывается на ту сторону, где его не закрывает тело.
        let wanted = (1.0 - (forward.x - 0.2) * 6.0).clamp(-1.0, 1.0);
        let aside_way = right * forward.y * wanted;
        // Подол плаща отстаёт на ходу и летит по ветру, хвост — вместе с ним.
        let hem = figure.cape[CAPE_ROWS - 1][CAPE_COLUMNS / 2] - figure.hips;
        let drag = (hem.truncate() + forward * 4.0).clamp_length_max(2.0);
        // Сколько назад, вбок и вверх от таза.
        let bones = [
            (2.0, 0.0, 1.0),
            (6.0, 5.0, 1.0),
            (8.6, 9.5, 3.2),
            (9.0, 11.6, 6.4),
            (8.4, 12.8, 9.4),
            (10.0, 14.6, 11.6),
        ];
        let last = (bones.len() - 1) as f32;
        let points = std::array::from_fn::<_, 6, _>(|index| {
            let (behind, aside, up) = bones[index];
            let part = index as f32 / last;
            // Стоя хвост лениво покачивается, на ходу мотается в такт шагам: взмах на два шага.
            // Кончик отстаёт от корня, поэтому хвост гнётся волной.
            let wave = (figure.clock * 2.1 - part * 2.0).sin() * part * (1.0 - figure.going);
            let wag = (figure.phase * TAU - part * 1.8).sin() * part * WAG * figure.going;
            let flat = -forward * behind + aside_way * aside + right * (wag + wave) + drag * part;
            let mut place = self.hips + camera() * flat.extend(up + wave * 0.5);
            // Хвост никогда не выходит за край картинки.
            let edge = SIDE as f32 / 2.0 - 4.5;
            place.x = place.x.clamp(-edge, edge);
            place
        });
        for (index, pair) in points.windows(2).enumerate() {
            canvas.limb(Part::Tail, (pair[0], 2.2), (pair[1], 2.2), |along| {
                let part = index as f32 + along;
                if part > 4.3 {
                    CREAM
                } else if (part * 1.5).fract() < 0.4 {
                    STRIPES
                } else {
                    FUR
                }
            });
        }
    }

    fn axe(&self, canvas: &mut Canvas) {
        for piece in self.figure.axe.iter().flat_map(Axe::pieces) {
            let (part, tones) = match piece.material {
                Material::Wood => (Part::AxeWood, AXE_WOOD),
                Material::Steel => (Part::AxeSteel, AXE_STEEL),
            };
            let end = |(place, wide): (Vec3, f32)| (on_screen(place), wide);
            canvas.limb(part, end(piece.from), end(piece.to), |_| tones);
        }
    }

    fn head(&self, canvas: &mut Canvas) {
        let blob = Blob {
            center: self.head,
            axes: self.face,
            size: HEAD,
        };
        canvas.blob(Part::Head, &blob, |way| {
            let across = way.y.abs();
            // Три полоски от лба к затылку, средняя длиннее.
            let is_on_top = if across < 0.09 {
                way.z > 0.42 || way.x < 0.0 && way.z > 0.1
            } else {
                (0.22..0.36).contains(&across) && (way.z > 0.6 || way.x < 0.0 && way.z > 0.35)
            };
            // По две на щеках.
            let is_on_cheek =
                across > 0.82 && ((-0.12..0.06).contains(&way.z) || (-0.5..-0.32).contains(&way.z));
            if way.x > 0.35 && way.z < -0.2 - across * 0.2 && across < 0.8 {
                CREAM
            } else if is_on_top || is_on_cheek {
                STRIPES
            } else {
                FUR
            }
        });
        // Мордочка чуть выступает: видно в профиль.
        let muzzle = Blob {
            center: self.head + self.face * Vec3::new(7.2, 0.0, -3.8),
            axes: self.face,
            size: Vec3::new(3.0, 4.8, 3.0),
        };
        canvas.blob(Part::Head, &muzzle, |_| CREAM);
        for side in [-1.0, 1.0] {
            let [inner, outer, tip] = ear(side).map(|corner| self.head + self.face * corner);
            let normal = (tip - inner).cross(outer - inner) * side;
            // В профиль ближнее ухо лежит поверх головы.
            let over = if normal.z > 0.0 {
                (self.face * Vec3::Y * side).z.max(0.0) * self.figure.look.x.powi(4) * 9.0
            } else {
                0.0
            };
            let [inner, outer, tip] = [inner, outer, tip].map(|corner| corner + Vec3::Z * over);
            // Ухо не плоское: ребром к зрителю оно тоже видно.
            let thin = ((EAR - (outer.x - inner.x).abs()) / 2.0).max(0.0);
            let shift = Vec3::X * thin * (outer.x - inner.x).signum();
            let corners = [inner - shift, outer + shift, tip];
            let [inner, outer, _] = corners;
            canvas.triangle(corners, Part::Ear, FUR[1]);
            // Розовое видно, только когда ухо повёрнуто к зрителю.
            if normal.z > 0.0 {
                let middle = (inner + outer + tip) / 3.0;
                let pink = corners.map(|corner| middle.lerp(corner, 0.68) + Vec3::Z * 0.2);
                canvas.triangle(pink, Part::Ear, PINK);
            }
        }
    }

    /// Точка на голове в заданную сторону и то, насколько она повёрнута к зрителю.
    fn on_face(&self, aside: f32, up: f32) -> (Vec2, f32) {
        let way = Vec3::new(aside.cos() * up.cos(), aside.sin() * up.cos(), up.sin());
        let place = self.head + self.face * (way * HEAD);
        let point = middle() + place.truncate() * Vec2::new(1.0, -1.0);
        (point, (self.face * (way / HEAD)).normalize().z)
    }

    fn face(&self, canvas: &mut Canvas) {
        let look = self.figure.look;
        let is_left = look.x < 0.0;
        // В профиль глаз отступает от края, чтобы под ним поместился рот.
        let aside = PI / 5.2 + 0.42 * look.x.powi(8);
        for side in [-1.0, 1.0] {
            let (point, turn) = self.on_face(side * aside, 0.12 * look.x.powi(8));
            let eye: &[&str] = match turn {
                turn if turn > 0.62 => &WIDE_EYE,
                turn if turn > 0.33 => &TURNED_EYE,
                turn if turn > 0.08 => &NARROW_EYE,
                _ => continue,
            };
            let wide = eye[0].len() as i32;
            let corner = (point - Vec2::new(wide as f32, 5.0) / 2.0)
                .round()
                .as_ivec2();
            if self.figure.eyes_closed {
                for x in 0..wide {
                    let is_end = wide > 2 && (x == 0 || x == wide - 1);
                    canvas.on_head(corner + IVec2::new(x, 2 + i32::from(is_end)), INK);
                }
            } else {
                canvas.stamp(corner, eye, is_left && wide < 5);
            }
        }
        // Вполоборота и в профиль усы сбивали бы контур морды.
        let whiskers = if look.x.abs() < 0.38 {
            [-0.12, -0.4].as_slice()
        } else {
            &[]
        };
        for (side, up) in whiskers.iter().flat_map(|up| [(-1.0, *up), (1.0, *up)]) {
            let (point, _) = self.on_face(side * 1.2, up);
            let out = (point.x - middle().x - self.head.x).signum() as i32;
            let mut at = point.floor().as_ivec2();
            while canvas.get(at.x, at.y).is_some() {
                at.x += out;
            }
            // Первая точка за краем — контур.
            let long = [1, 2].map(|step| at + IVec2::X * out * step);
            canvas.whiskers.extend(long);
        }
        let (point, turn) = self.on_face(0.0, -0.36);
        if turn < -0.6 || look.y > 0.3 {
            return;
        }
        let smile: &[&str] = match look.x.abs() {
            x if x < 0.38 => &SMILE,
            x if x < 0.9 => &HALF_SMILE,
            _ => &SIDE_SMILE,
        };
        let wide = smile[0].len() as f32;
        // Повёрнутый рот не симметричен: под носом его передний край. В профиль нос на самом краю.
        let (shift, down) = match smile[0].len() {
            8 => (0.0, -1.0),
            6 => (look.x.signum(), -1.0),
            _ => (-look.x.signum(), 1.0),
        };
        let corner = Vec2::new(point.x - wide / 2.0 - shift, point.y + down);
        canvas.stamp(corner.round().as_ivec2(), smile, is_left);
    }
}

/// Углы уха в осях головы: у темени, у виска и кончик.
fn ear(side: f32) -> [Vec3; 3] {
    [
        Vec3::new(2.6, side * 2.2, 7.8),
        Vec3::new(-2.6, side * 9.4, 3.0),
        Vec3::new(-0.4, side * 8.4, 13.6),
    ]
}

/// Основной цвет занимает почти всё, свет и тень — только края.
fn shade(tones: &Tones, normal: Vec3) -> Rgb {
    match normal.dot(LIGHT) {
        light if light < -0.22 => tones[0],
        light if light < 0.9 => tones[1],
        _ => tones[2],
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

    /// Точки головы и ушей: лапы того же цвета, что белки глаз, не считаются.
    fn count(canvas: &Canvas, color: Rgb) -> usize {
        let dots = canvas.dots.iter().flatten();
        dots.filter(|dot| matches!(dot.part, Part::Head | Part::Ear) && dot.color == color)
            .count()
    }

    #[test]
    fn face_is_seen_from_the_front_and_hidden_from_behind() {
        let front = painted(&walked(Vec2::NEG_Y, 20, 30), 0.0);
        let back = painted(&walked(Vec2::Y, 20, 30), 0.0);
        for color in [INK, WHITE, PINK] {
            assert!(count(&front, color) >= 8, "{color:x}");
            assert_eq!(count(&back, color), 0, "{color:x}");
        }
    }

    #[test]
    fn cat_walks_on_four_paws_and_sits_to_free_the_front_ones() {
        let mut figure = walked(Vec2::X, 20, 30);
        // Кисти подняты, как на замахе.
        figure.arms = figure
            .arms
            .map(|arm| arm.map(|place| place + Vec3::Z * 8.0));
        let lowest = |sitting: f32, leg: usize| {
            let canvas = painted(&figure, sitting);
            let dots = canvas.dots.iter().enumerate();
            dots.filter(|(_, dot)| dot.is_some_and(|dot| dot.part == Part::Leg(leg)))
                .map(|(place, _)| place as i32 / SIDE)
                .max()
                .expect("ближние лапы видны")
        };
        // Ближние к зрителю: правая задняя и правая передняя.
        assert!(lowest(0.0, 1) >= 36 && lowest(0.0, 3) >= 36);
        assert!(lowest(1.0, 1) >= 36 && lowest(1.0, 3) < 36);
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
                let canvas = painted(&figure, 0.0);
                let places = canvas.dots.iter().enumerate();
                let tail: Vec<_> = places
                    .filter(|(_, dot)| dot.is_some_and(|dot| dot.part == Part::Tail))
                    .map(|(place, _)| (place as i32 % SIDE) as f32)
                    .collect();
                tail.iter().sum::<f32>() / tail.len() as f32
            });
            let (low, high) = middles.fold((f32::MAX, f32::MIN), |(low, high), middle| {
                (low.min(middle), high.max(middle))
            });
            high - low
        };
        let (going, standing) = (swing(20, 0), swing(20, 60));
        assert!(going > 3.0 && standing < 3.0, "{going} и {standing}");
    }

    /// Кот рисуется только своими цветами, в обоих вариантах: ничего из палитры игры.
    #[test]
    fn cat_uses_only_its_own_colors() {
        let own: Vec<Rgb> = [FUR, STRIPES, CREAM, PAWS]
            .concat()
            .into_iter()
            .chain([WHISKER, PINK, MOUTH, INK, WHITE, SEAM, OUTLINE])
            .collect();
        for style in Style::ALL {
            let sheet = draw(&walked(Vec2::NEG_Y, 20, 30), 0.0, style);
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

    /// Восемь сторон стоя, на бегу, в прыжке и сидя, оба варианта: `cargo test save_cat_pictures -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_cat_pictures() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/cat");
        std::fs::create_dir_all(&folder).unwrap();
        println!("{}", folder.canonicalize().unwrap().display());
        for style in Style::ALL {
            let side = HERO_SIZE * style.detail();
            let mut rgb = vec![0; side * 8 * side * 6 * 3];
            for index in 0..48 {
                let (column, row) = (index % 8, index / 8);
                let way = Vec2::from_angle((column as f32 - 2.0) * std::f32::consts::FRAC_PI_4);
                let (going, standing) =
                    [(20, 60), (28, 0), (33, 0), (38, 0), (20, 0), (20, 60)][row];
                let figure = if row == 4 {
                    jumped(way)
                } else {
                    walked(way, going, standing)
                };
                let sheet = draw(&figure, f32::from(row == 5), style);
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
            let mut file = format!("P6\n{} {}\n255\n", side * 8, side * 6).into_bytes();
            file.extend(rgb);
            std::fs::write(folder.join(format!("{style:?}.ppm")), file).unwrap();
        }
    }
}
