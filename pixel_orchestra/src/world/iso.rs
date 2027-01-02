//! Изометрия 2:1: план в точках на восток и север поворачивается на четверть круга и сжимается
//! по высоте. Здание собирается из объёмных тел, видно их южную и восточную стороны. Без ECS.
//!
//! Точка плана — это точка экрана вправо, поэтому рисунок фасада ложится на грань без искажений.

mod above;

use bevy::math::{IVec2, IVec3, Vec2, Vec3};

use super::noise::hash;
use crate::art::{
    palette::{self, TRANSPARENT},
    pixels::PixelSheet,
};
pub use above::Above;

/// Картинка постройки делится на столбцы такой ширины: у каждого своё место в глубину.
pub const STRIP: u32 = 16;

/// Место точки плана на экране. Ось Y вверх.
pub fn to_screen(plan: Vec2) -> Vec2 {
    Vec2::new(plan.x + plan.y, (plan.y - plan.x) / 2.0)
}

/// Какая точка плана лежит на земле под точкой экрана.
pub fn to_plan(screen: Vec2) -> Vec2 {
    Vec2::new(screen.x / 2.0 - screen.y, screen.x / 2.0 + screen.y)
}

/// Чем тело повёрнуто к зрителю.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Face {
    South,
    East,
    Top,
    /// Скошенный угол восьмигранной башни: смотрит на юго-восток, прямо на зрителя.
    /// Число — место вдоль грани в точках экрана, слева направо.
    Corner(i32),
    /// Скат крыши: сторона, куда он опускается, и расстояние вдоль карниза.
    Slope(Side, i32),
    /// Скат восьмигранного шатра: куда он опускается, место вдоль карниза от середины ската
    /// и сколько точек до ребра.
    Tent(IVec2, i32, i32),
    /// Кривая поверхность и её наклон к зрителю.
    Round(Vec3),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    South,
    East,
    North,
    West,
}

pub const HIPPED: &[Side] = &[Side::South, Side::East, Side::North, Side::West];
/// Конёк идёт с юга на север, щипцы смотрят на юг и на север.
pub const GABLED: &[Side] = &[Side::East, Side::West];
/// Конёк идёт с запада на восток.
pub const RIDGED: &[Side] = &[Side::South, Side::North];

enum Shape {
    Block,
    Drum,
    Ball,
    /// Башня со срезанными углами: сколько точек стороны ушло на срез.
    Octagon(f32),
    /// Конус остриём вверх.
    Cone,
    /// Скаты и крутизна каждого: на сколько точек он поднимается за точку к середине.
    Roof(&'static [Side], f32),
    /// Восьмискатный шатёр: на сколько точек стороны срезаны углы.
    Tent(f32),
    /// Столбики в точку толщиной: у каждого своя высота от низа тела.
    Field(Heights),
    /// Плоский рисунок лицом к зрителю, строки сверху вниз. Он стоит на середине низа тела
    /// и ближе к зрителю на столько точек.
    Picture(Vec<Vec<char>>, f32),
}

/// Поворот тела на плане: `low` и `high` у него — до поворота, вокруг точки `pivot`.
#[derive(Clone, Copy)]
struct Turn {
    pivot: Vec2,
    /// Куда на плане смотрит ось X тела.
    way: Vec2,
}

impl Turn {
    /// Направление плана в осях тела.
    fn local_way(self, way: Vec2) -> Vec2 {
        Vec2::new(self.way.dot(way), self.way.perp_dot(way))
    }

    /// Точка плана в осях тела.
    fn local(self, plan: Vec2) -> Vec2 {
        self.pivot + self.local_way(plan - self.pivot)
    }

    /// Обратно: точка тела на плане.
    fn world(self, dot: Vec2) -> Vec2 {
        self.pivot + self.way.rotate(dot - self.pivot)
    }
}

/// Высота столбика по его месту от юго-западного угла. Ноль — столбика нет.
type Heights = Box<dyn Fn(IVec2) -> i32>;

/// Цвет точки тела по её месту от юго-западного нижнего угла. `TRANSPARENT` — проём насквозь.
type Skin = Box<dyn Fn(Face, IVec3) -> char>;

struct Solid {
    low: Vec3,
    high: Vec3,
    shape: Shape,
    skin: Skin,
    /// Поворачиваются только брусья, скаты и столбики: у круглого рисунок один.
    turn: Option<Turn>,
    /// Тонкая работа, вроде кованой решётки: контур шириной в точку закрасил бы её целиком.
    is_fine: bool,
}

/// Луч зрения: точка на земле и куда он уходит за точку высоты — на восток и на юг.
#[derive(Clone, Copy)]
struct Ray {
    ground: Vec2,
    step: Vec2,
}

impl Ray {
    fn new(ground: Vec2) -> Self {
        let step = Vec2::new(1.0, -1.0);
        Self { ground, step }
    }

    fn at(self, high: f32) -> Vec3 {
        (self.ground + self.step * high).extend(high)
    }
}

/// Отрезок луча внутри тела. Зритель смотрит с верхнего конца.
struct Span {
    from: f32,
    to: f32,
    face: Face,
}

impl Span {
    /// Оставляет ту часть, где `rate * high <= limit`.
    fn cut(&mut self, rate: f32, limit: f32, face: Face) {
        if rate > 0.0 {
            if limit / rate < self.to {
                (self.to, self.face) = (limit / rate, face);
            }
        } else if rate < 0.0 {
            self.from = self.from.max(limit / rate);
        } else if limit < 0.0 {
            self.to = f32::MIN;
        }
    }

    /// Корни `high² * square + 2 * high * half + free <= 0`.
    fn cut_round(&mut self, square: f32, half: f32, free: f32, face: impl Fn(f32) -> Face) {
        let inside = half * half - square * free;
        if inside < 0.0 {
            self.to = f32::MIN;
            return;
        }
        let root = inside.sqrt();
        self.from = self.from.max((-half - root) / square);
        let to = (-half + root) / square;
        if to < self.to {
            (self.to, self.face) = (to, face(to));
        }
    }
}

impl Solid {
    /// Высота, на которой луч входит в тело, и грань.
    fn hit(&self, ray: Ray) -> Option<(f32, Face)> {
        let ray = self.local(ray);
        let Ray { ground, step } = ray;
        let (low, high) = (self.low, self.high);
        if let Shape::Picture(rows, near) = &self.shape {
            let middle = (low + high) / 2.0;
            let up = (ground.y - ground.x - middle.y + middle.x) / (step.x - step.y);
            // Снег ложится на рисунок, как на шар.
            let part = (up - middle.z) / (rows.len() as f32 / 2.0);
            return Some((up + near, Face::Round(Vec3::Z * (0.2 + 0.9 * part))));
        }
        let mut span = Span {
            from: low.z,
            to: high.z,
            face: Face::Top,
        };
        span.cut(step.x, high.x - ground.x, Face::East);
        span.cut(-step.x, ground.x - low.x, Face::East);
        span.cut(-step.y, ground.y - low.y, Face::South);
        span.cut(step.y, high.y - ground.y, Face::South);
        let middle = (low + high) / 2.0;
        let radius = (high.x - low.x) / 2.0;
        let from = ground - middle.truncate();
        match &self.shape {
            Shape::Block | Shape::Picture(..) => {}
            Shape::Drum => {
                let free = from.length_squared() - radius * radius;
                span.cut_round(step.length_squared(), from.dot(step), free, |high| {
                    Face::Round((ray.at(high) - middle).with_z(0.0) / radius)
                });
            }
            Shape::Ball => {
                // Высота шара своя, поэтому он бывает приплюснутым.
                let squash = radius / ((high.z - low.z) / 2.0);
                let square = step.length_squared() + squash * squash;
                let half = from.dot(step) - middle.z * squash * squash;
                let free = from.length_squared() + (middle.z * squash).powi(2) - radius * radius;
                span.cut_round(square, half, free, |high| {
                    let out = ray.at(high) - middle;
                    Face::Round(out.with_z(out.z * squash) / radius)
                });
            }
            Shape::Octagon(cut) => {
                let cut = *cut;
                let (from, to) = (ground - low.truncate(), high.truncate() - ground);
                span.cut(step.x - step.y, to.x + from.y - cut, Face::Corner(0));
                span.cut(step.y - step.x, from.x + to.y - cut, Face::Corner(0));
                // Эти два среза луч задевает, только когда тело повёрнуто.
                span.cut(-step.x - step.y, from.x + from.y - cut, Face::Corner(0));
                span.cut(step.x + step.y, to.x + to.y - cut, Face::Corner(0));
            }
            Shape::Cone => {
                // Радиус убывает с высотой в `narrow` раз. Конус круче луча зрения,
                // поэтому луч проходит его насквозь один раз.
                let narrow = radius / (high.z - low.z);
                let square = step.length_squared() - narrow * narrow;
                let half = from.dot(step) + narrow * narrow * high.z;
                let free = from.length_squared() - (narrow * high.z).powi(2);
                span.cut_round(square, half, free, |up| {
                    let out = (ray.at(up) - middle).with_z(0.0);
                    Face::Round(out.normalize_or_zero())
                });
            }
            Shape::Roof(sides, steep) => {
                for side in *sides {
                    // Как далеко точка луча от карниза и как это меняется с высотой.
                    let (start, away) = match side {
                        Side::South => (ground.y - low.y, step.y),
                        Side::North => (high.y - ground.y, -step.y),
                        Side::West => (ground.x - low.x, step.x),
                        Side::East => (high.x - ground.x, -step.x),
                    };
                    span.cut(
                        1.0 - away * steep,
                        low.z + start * steep,
                        Face::Slope(*side, 0),
                    );
                }
            }
            Shape::Tent(cut) => {
                let rise = high.z - low.z;
                // Все восемь скатов сходятся в одной точке над серединой.
                for (way, reach) in tent_ways(radius, *cut) {
                    let out = way.as_vec2();
                    let steep = rise / reach;
                    span.cut(
                        1.0 + steep * out.dot(step),
                        low.z + steep * (reach - out.dot(from)),
                        Face::Tent(way, 0, 0),
                    );
                }
            }
            Shape::Field(heights) => return self.hit_field(ray, span, heights),
        }
        (span.to > span.from).then_some((span.to, span.face))
    }

    /// Луч спускается от столбика к столбику, на запад и на север.
    fn hit_field(&self, ray: Ray, span: Span, heights: &Heights) -> Option<(f32, Face)> {
        /// Не даёт застрять на границе столбиков.
        const NUDGE: f32 = 1e-3;
        let Span {
            from,
            to: mut high,
            mut face,
        } = span;
        while high > from {
            let place = (ray.at(high) - self.low).truncate();
            let cell = Vec2::new(place.x - NUDGE, place.y + NUDGE).floor();
            let top = self.low.z + heights(cell.as_ivec2()) as f32;
            if top >= high {
                return Some((high, face));
            }
            // Сколько высоты осталось до соседнего столбика на западе и на севере.
            let west = (place.x - cell.x) / ray.step.x;
            let north = (cell.y + 1.0 - place.y) / -ray.step.y;
            let next = high - west.min(north).max(NUDGE);
            if top > next.max(from) {
                return Some((top, Face::Top));
            }
            face = if west < north {
                Face::East
            } else {
                Face::South
            };
            high = next;
        }
        None
    }

    fn up(&self, face: Face) -> Up {
        match face {
            Face::Top => Up::Flat,
            Face::Slope(Side::South | Side::West, _) => Up::Lit,
            Face::Slope(..) => Up::Shaded,
            Face::Tent(way, ..) if way.x < 0 || way == IVec2::NEG_Y => Up::Lit,
            Face::Tent(..) => Up::Shaded,
            // У конуса наклон считается только вбок, но снег на нём держится.
            Face::Round(out) if matches!(self.shape, Shape::Cone) => {
                if out.x < 0.35 {
                    Up::Lit
                } else {
                    Up::Shaded
                }
            }
            Face::Round(out) if out.z > 0.75 => Up::Flat,
            Face::Round(out) if out.z > 0.45 => Up::Shaded,
            _ => Up::No,
        }
    }

    fn color(&self, ray: Ray, high: f32, face: Face) -> char {
        if let Shape::Picture(rows, _) = &self.shape {
            let tilt = ray.step.x.recip();
            let (from, to) = self.frame(tilt);
            let at = to_screen(ray.ground) * Vec2::new(1.0, tilt);
            let (row, column) = ((to.y - at.y).floor(), (at.x - from.x).floor());
            return rows[row as usize][column as usize];
        }
        let ray = self.local(ray);
        // Чуть вглубь тела: на самой грани округление выбирало бы соседнюю точку.
        let place = ray.at(high);
        let (inside, size) = (place - self.low, self.high - self.low);
        let inside = inside.max(Vec3::ZERO).min(size - 0.01).as_ivec3();
        let face = match face {
            Face::Slope(side, _) => {
                let along = match side {
                    Side::South | Side::North => inside.x,
                    Side::East | Side::West => inside.y,
                };
                Face::Slope(side, along)
            }
            Face::Corner(_) => {
                let cut = match self.shape {
                    Shape::Octagon(cut) => cut,
                    _ => 0.0,
                };
                let along = place.x - self.low.x + place.y - self.low.y;
                Face::Corner((along - (self.high.x - self.low.x) + cut).floor() as i32)
            }
            Face::Tent(way, ..) => {
                let from = place.truncate() - ((self.low + self.high) / 2.0).truncate();
                let out = way.as_vec2();
                let along = out.perp_dot(from);
                // Скат ограничен рёбрами под углом в шестнадцатую долю круга.
                let edge = out.dot(from) * (std::f32::consts::PI / 8.0).tan() - along.abs();
                Face::Tent(way, along.floor() as i32, edge.max(0.0) as i32)
            }
            face => face,
        };
        (self.skin)(face, inside)
    }
}

/// Куда опускаются скаты шатра и как далеко до карниза в этих шагах: по диагонали шаг
/// длиннее точки. `radius` — половина стороны основания.
fn tent_ways(radius: f32, cut: f32) -> impl Iterator<Item = (IVec2, f32)> {
    let ways = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ];
    ways.into_iter().map(move |(x, y)| {
        let is_corner = x * y != 0;
        let reach = if is_corner {
            2.0 * radius - cut
        } else {
            radius
        };
        (IVec2::new(x, y), reach)
    })
}

/// Ложится ли на точку снег и как она освещена.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Up {
    No,
    Flat,
    Lit,
    Shaded,
}

/// Нарисованная постройка. Все строки идут сверху вниз.
#[derive(Clone)]
pub struct Drawn {
    pub sheet: PixelSheet,
    /// Высота каждой точки над основанием.
    pub highs: Vec<f32>,
    pub ups: Vec<Up>,
    /// Цвета до контура и теней.
    pub colors: Vec<char>,
    /// Левый нижний угол картинки на экране относительно юго-западного угла основания.
    pub low: IVec2,
}

/// Здание или другая постройка. Место отсчитывается от юго-западного угла основания.
#[derive(Default)]
pub struct Model(Vec<Solid>);

impl Model {
    fn add(
        &mut self,
        at: IVec3,
        size: IVec3,
        shape: Shape,
        skin: impl Fn(Face, IVec3) -> char + 'static,
    ) {
        self.0.push(Solid {
            low: at.as_vec3(),
            high: (at + size).as_vec3(),
            shape,
            skin: Box::new(skin),
            turn: None,
            is_fine: false,
        });
    }

    /// Последнее добавленное тело остаётся без контура и не темнит то, что за ним.
    pub fn fine(&mut self) {
        if let Some(solid) = self.0.last_mut() {
            solid.is_fine = true;
        }
    }

    /// Ставит на место `at` другую постройку целиком.
    pub fn join(&mut self, at: IVec3, other: Model) {
        let shift = at.as_vec3();
        self.0.extend(other.0.into_iter().map(|solid| Solid {
            low: solid.low + shift,
            high: solid.high + shift,
            turn: solid.turn.map(|turn| Turn {
                pivot: turn.pivot + shift.truncate(),
                ..turn
            }),
            ..solid
        }));
    }

    /// Поворачивает постройку на плане вокруг точки `middle` на угол до 45°: дальше стали бы
    /// видны стороны, для которых нет рисунка. Брусья, скаты и столбики поворачиваются сами,
    /// а квадратное и круглое только переезжает: столбы и стёкла фонарей остаются вдоль осей.
    pub fn turned(self, middle: Vec2, degrees: i32) -> Self {
        debug_assert!(degrees.abs() <= 45, "слишком большой поворот: {degrees}");
        if degrees == 0 {
            return self;
        }
        let way = Vec2::from_angle((degrees as f32).to_radians());
        let solids = self.0.into_iter().map(|mut solid| {
            let size = (solid.high - solid.low).truncate();
            let turns = match solid.shape {
                Shape::Block | Shape::Octagon(_) => size.x != size.y,
                Shape::Roof(..) | Shape::Field(_) => true,
                _ => false,
            };
            let turn = solid.turn.unwrap_or(Turn {
                pivot: (solid.low + solid.high).truncate() / 2.0,
                way: Vec2::X,
            });
            let pivot = middle + way.rotate(turn.pivot - middle);
            let mut shift = pivot - turn.pivot;
            if turns || solid.turn.is_some() {
                let way = way.rotate(turn.way);
                solid.turn = Some(Turn { pivot, way });
            } else {
                shift = shift.round();
            }
            solid.low += shift.extend(0.0);
            solid.high += shift.extend(0.0);
            solid
        });
        Self(solids.collect())
    }

    pub fn block(&mut self, at: IVec3, size: IVec3, skin: impl Fn(Face, IVec3) -> char + 'static) {
        self.add(at, size, Shape::Block, skin);
    }

    /// Стоячий цилиндр, вписанный в `size`.
    pub fn drum(&mut self, at: IVec3, size: IVec3, skin: impl Fn(Face, IVec3) -> char + 'static) {
        self.add(at, size, Shape::Drum, skin);
    }

    pub fn ball(&mut self, at: IVec3, size: IVec3, skin: impl Fn(Face, IVec3) -> char + 'static) {
        self.add(at, size, Shape::Ball, skin);
    }

    /// Башня со срезанными на `cut` точек углами.
    pub fn octagon(
        &mut self,
        at: IVec3,
        size: IVec3,
        cut: i32,
        skin: impl Fn(Face, IVec3) -> char + 'static,
    ) {
        self.add(at, size, Shape::Octagon(cut as f32), skin);
    }

    /// Шатёр в восемь скатов над восьмигранником: углы срезаны на `cut`, остриё над серединой.
    pub fn tent(
        &mut self,
        at: IVec3,
        size: IVec3,
        cut: i32,
        skin: impl Fn(Face, IVec3) -> char + 'static,
    ) {
        debug_assert!(size.z * 2 < size.x - cut, "шатёр круче луча зрения: {size}");
        self.add(at, size, Shape::Tent(cut as f32), skin);
    }

    /// Конус с основанием, вписанным в `size`. Высота — не меньше трёх четвертей радиуса:
    /// более пологий луч зрения пересекал бы дважды.
    pub fn cone(&mut self, at: IVec3, size: IVec3, skin: impl Fn(Face, IVec3) -> char + 'static) {
        debug_assert!(size.z * 8 >= size.x * 3, "конус слишком пологий: {size}");
        self.add(at, size, Shape::Cone, skin);
    }

    /// Крыша, которая достигает высоты `size.z` на коньке.
    pub fn roof(
        &mut self,
        at: IVec3,
        size: IVec3,
        sides: &'static [Side],
        skin: impl Fn(Face, IVec3) -> char + 'static,
    ) {
        let half = match sides {
            GABLED => size.x,
            RIDGED => size.y,
            _ => size.x.min(size.y),
        };
        let steep = 2.0 * size.z as f32 / half as f32;
        self.add(at, size, Shape::Roof(sides, steep), skin);
    }

    /// Тело любой формы без навесов: `heights` — высота каждой точки его основания.
    pub fn field(
        &mut self,
        at: IVec3,
        size: IVec3,
        heights: impl Fn(IVec2) -> i32 + 'static,
        skin: impl Fn(Face, IVec3) -> char + 'static,
    ) {
        self.add(at, size, Shape::Field(Box::new(heights)), skin);
    }

    /// Рисунок лицом к зрителю: `at` — середина его нижнего края.
    pub fn picture(&mut self, at: IVec3, rows: Vec<Vec<char>>, near: f32) {
        let size = IVec3::new(0, 0, rows.len() as i32);
        self.add(at, size, Shape::Picture(rows, near), |_, _| TRANSPARENT);
    }

    /// Рисует постройку. Второе число — левый нижний угол картинки на экране
    /// относительно юго-западного угла основания.
    #[cfg(test)]
    pub fn draw(&self) -> (PixelSheet, IVec2) {
        let drawn = self.draw_deep();
        (drawn.sheet, drawn.low)
    }

    /// То же и всё, что известно о каждой точке картинки.
    pub fn draw_deep(&self) -> Drawn {
        self.draw_at_tilt(1.0)
    }

    /// Меньше единицы — взгляд с более низкой точки. Сжимаем только план,
    /// высоту стен и рисунок фасада оставляем в точках модели.
    pub(super) fn draw_at_tilt(&self, tilt: f32) -> Drawn {
        debug_assert!(tilt > 0.0 && tilt <= 1.0);
        let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
        for solid in &self.0 {
            let (from, to) = solid.frame(tilt);
            low = low.min(from);
            high = high.max(to);
        }
        let (low, high) = (low.floor().as_ivec2(), high.ceil().as_ivec2());
        let size = high - low;
        let size = size.with_x((size.x as u32).next_multiple_of(STRIP) as i32);
        let mut seen = vec![(f32::MIN, TRANSPARENT); (size.x * size.y) as usize];
        let mut ups = vec![Up::No; seen.len()];
        let mut fine = vec![false; seen.len()];
        for solid in &self.0 {
            let (from, to) = solid.frame(tilt);
            for y in from.y.floor() as i32..to.y.ceil() as i32 {
                for x in from.x.floor() as i32..to.x.ceil() as i32 {
                    // Доля точки подобрана так, чтобы лучи не шли ровно по стыкам тел.
                    let at = Vec2::new(x as f32 + 0.5, (y as f32 + 0.3) / tilt);
                    let mut ray = Ray::new(to_plan(at));
                    ray.step /= tilt;
                    let Some((high, face)) = solid.hit(ray) else {
                        continue;
                    };
                    let place = ((y - low.y) * size.x + x - low.x) as usize;
                    // То, что добавлено позже, ложится поверх лежащего вровень.
                    if high < seen[place].0 - 0.01 {
                        continue;
                    }
                    let color = solid.color(ray, high, face);
                    if color != TRANSPARENT {
                        seen[place] = (high, color);
                        fine[place] = solid.is_fine;
                        // Вода и стекло снега не держат.
                        let is_wet = "JLMNOcuUC".contains(color);
                        ups[place] = if is_wet { Up::No } else { solid.up(face) };
                    }
                }
            }
        }
        let width = size.x as usize;
        let rows = || seen.chunks_exact(width).rev().flatten();
        Drawn {
            sheet: outlined(&seen, &fine, size),
            highs: rows().map(|(high, _)| *high).collect(),
            ups: ups.chunks_exact(width).rev().flatten().copied().collect(),
            colors: rows().map(|(_, color)| *color).collect(),
            low,
        }
    }
}

impl Solid {
    /// Луч в осях тела.
    fn local(&self, ray: Ray) -> Ray {
        match self.turn {
            Some(turn) => Ray {
                ground: turn.local(ray.ground),
                step: turn.local_way(ray.step),
            },
            None => ray,
        }
    }

    /// Углы основания на плане.
    fn corners(&self) -> [Vec2; 4] {
        let (low, high) = (self.low, self.high);
        [
            (low.x, low.y),
            (high.x, low.y),
            (high.x, high.y),
            (low.x, high.y),
        ]
        .map(|(x, y)| {
            let dot = Vec2::new(x, y);
            self.turn.map_or(dot, |turn| turn.world(dot))
        })
    }

    /// Прямоугольник на экране, в который помещается тело.
    fn frame(&self, tilt: f32) -> (Vec2, Vec2) {
        let (low, high) = (self.low, self.high);
        let project = |at| to_screen(at) * Vec2::new(1.0, tilt);
        if let Shape::Picture(rows, _) = &self.shape {
            let foot = project(low.truncate()) + Vec2::Y * low.z;
            let size = Vec2::new(rows[0].len() as f32, rows.len() as f32);
            let from = foot - Vec2::X * (size.x / 2.0).floor();
            return (from, from + size);
        }
        let corners = self.corners().map(project);
        let from = corners.into_iter().fold(Vec2::MAX, Vec2::min);
        let to = corners.into_iter().fold(Vec2::MIN, Vec2::max);
        (from + Vec2::Y * low.z, to + Vec2::Y * high.z)
    }
}

/// Насколько ближе должен быть сосед, чтобы отбросить на точку тень.
const STEP: f32 = 7.0;

/// Тёмный край у силуэта и линия тени там, где за выступом видна дальняя стена.
/// Тонкая работа (`fine`) остаётся как нарисована.
fn outlined(seen: &[(f32, char)], fine: &[bool], size: IVec2) -> PixelSheet {
    let at = |x: i32, y: i32| {
        let inside = (0..size.x).contains(&x) && (0..size.y).contains(&y);
        inside
            .then(|| seen[(y * size.x + x) as usize])
            .filter(|(_, color)| *color != TRANSPARENT)
    };
    let is_fine = |x: i32, y: i32| fine[(y * size.x + x) as usize];
    let mut rgba = Vec::with_capacity(seen.len() * 4);
    for y in (0..size.y).rev() {
        for x in 0..size.x {
            let color = at(x, y).map_or(TRANSPARENT, |(high, color)| {
                if is_fine(x, y) {
                    return color;
                }
                let ways = [(-1, 0), (1, 0), (0, 1), (0, -1)];
                let near = ways.map(|(i, j)| {
                    let other = at(x + i, y + j)?;
                    // Решётка перед стеной тени на неё не бросает.
                    Some(if is_fine(x + i, y + j) {
                        (high, color)
                    } else {
                        other
                    })
                });
                if near.iter().any(Option::is_none) {
                    palette::outline(color)
                } else if near.iter().flatten().any(|(other, _)| *other > high + STEP) {
                    shaded(shaded(color))
                } else {
                    color
                }
            });
            rgba.extend(palette::rgba(color).expect("цвет постройки есть в палитре"));
        }
    }
    PixelSheet {
        width: size.x as usize,
        height: size.y as usize,
        rgba,
    }
}

/// Тот же материал на стороне, куда солнце не попадает.
pub fn shaded(color: char) -> char {
    match color {
        'w' => 'Ч',
        'I' | 'Ч' => 'Ш',
        'Ш' => 'Щ',
        'ё' | 'Ы' | 'Ь' => 'Ъ',
        'Ъ' | ')' => 'Ё',
        'Ё' => 'B',
        '^' => '~',
        '~' => '!',
        '!' => '@',
        '@' => '<',
        '(' => ')',
        'Щ' => 'x',
        'S' => 'E',
        'E' => 'D',
        's' => 'S',
        'l' => 'm',
        'a' => 'i',
        'i' => 'x',
        'm' => 'x',
        'x' => 'q',
        'd' => 'K',
        'q' => 'K',
        '<' => 'z',
        '&' | 'H' => '%',
        'h' => 'H',
        'Г' | 'Д' => 'Л',
        '%' => 'Й',
        'Ж' | 'Л' => 'П',
        'И' => 'Ц',
        'Б' | 'П' => 'Ф',
        'Й' => 'П',
        'Z' | 'Ф' | 'Ц' => 'B',
        'Ю' => 'Я',
        'Я' => 'И',
        '#' => '$',
        '$' => '*',
        '*' => '+',
        '+' => '=',
        't' => 'b',
        'b' => 'B',
        'N' => 'M',
        'M' => 'L',
        'L' => 'J',
        'X' => 'W',
        'W' => 'V',
        'V' => 'T',
        'j' => 'g',
        'g' => 'G',
        'G' => 'f',
        'y' => 'Y',
        'Y' => 'b',
        'o' => '%',
        'r' => 'R',
        'c' => 'u',
        'u' => 'U',
        'e' => 'n',
        'B' | '=' | 'K' | 'J' | 'T' | 'f' | 'n' => 'z',
        other => other,
    }
}

/// Листва: пучки в пять тонов, к свету ярче.
pub fn leaves(face: Face, at: IVec3) -> char {
    const TONES: [char; 8] = ['T', 'T', 'б', 'V', 'в', 'W', 'г', 'X'];
    let light = match face {
        Face::Top => 3.0,
        Face::South => 1.7,
        Face::East | Face::Corner(_) => 0.8,
        Face::Slope(..) | Face::Tent(..) => 2.0,
        // Свет падает с запада и сверху.
        Face::Round(out) => 1.7 + out.dot(Vec3::new(-0.9, -0.3, 1.5)),
    };
    let tuft = IVec2::new(at.x + at.y, at.z + at.y);
    let spot = hash(0, 71, tuft.div_euclid(IVec2::new(3, 2))) % 100;
    let tone = light + spot as f32 / 62.0 - 0.6;
    let place = tone.max(0.0) * TONES.len() as f32 / 5.0;
    TONES[(place as usize).min(TONES.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_and_screen_agree() {
        for plan in [Vec2::ZERO, Vec2::new(16.0, 0.0), Vec2::new(-40.0, 26.0)] {
            assert_eq!(to_plan(to_screen(plan)), plan);
        }
        // Клетка плана занимает на экране столько же места, сколько тайл мира.
        let (east, north) = (to_screen(Vec2::X * 16.0), to_screen(Vec2::Y * 16.0));
        assert_eq!(east.perp_dot(north), 256.0);
    }

    fn colors(model: &Model) -> (PixelSheet, impl Fn(i32, i32) -> [u8; 4]) {
        let (sheet, low) = model.draw();
        let (rgba, width, height) = (sheet.rgba.clone(), sheet.width as i32, sheet.height as i32);
        (sheet, move |x: i32, y: i32| {
            let (column, row) = (x - low.x, height - 1 - (y - low.y));
            let start = ((row * width + column) * 4) as usize;
            rgba[start..start + 4].try_into().unwrap()
        })
    }

    #[test]
    fn block_shows_its_south_east_and_top() {
        let mut model = Model::default();
        model.block(IVec3::ZERO, IVec3::new(32, 32, 20), |face, _| match face {
            Face::South => '%',
            Face::East => 'Z',
            _ => 'x',
        });
        let (sheet, color) = colors(&model);
        assert_eq!((sheet.width, sheet.height), (64, 52));
        let is = |symbol| palette::rgba(symbol).unwrap();
        assert_eq!(color(16, 2), is('%'));
        assert_eq!(color(48, 2), is('Z'));
        assert_eq!(color(32, 20), is('x'));
        assert_eq!(color(1, 30)[3], 0);
    }

    #[test]
    fn lower_view_shortens_the_ground_but_preserves_wall_height() {
        let mut model = Model::default();
        model.block(IVec3::ZERO, IVec3::new(32, 32, 20), |face, _| match face {
            Face::Top => 'x',
            _ => '%',
        });
        let low = model.draw_at_tilt(0.25);
        assert_eq!((low.sheet.width, low.sheet.height), (64, 28));
        let column = low.colors.chunks_exact(64).map(|row| row[16]);
        assert_eq!(column.filter(|color| *color == '%').count(), 20);
    }

    #[test]
    fn cone_narrows_to_a_point_and_octagon_loses_its_corners() {
        let is = |symbol| palette::rgba(symbol).unwrap();
        let mut model = Model::default();
        model.cone(IVec3::ZERO, IVec3::new(32, 32, 40), |_, _| '%');
        let (_, color) = colors(&model);
        let width = |y: i32| (0..64).filter(|x| color(*x, y)[3] > 0).count();
        assert!(width(0) > 38 && width(20) < 30 && width(38) <= 4);
        assert!((1..39).all(|y| width(y) >= width(y + 1)));

        let mut model = Model::default();
        model.octagon(
            IVec3::ZERO,
            IVec3::new(32, 32, 20),
            8,
            |face, _| match face {
                Face::South => '%',
                Face::Corner(_) => 'Ж',
                Face::East => 'Z',
                _ => 'x',
            },
        );
        let (_, color) = colors(&model);
        for (x, y, symbol) in [(16, 4, '%'), (32, 4, 'Ж'), (48, 4, 'Z'), (32, 24, 'x')] {
            assert_eq!(color(x, y), is(symbol), "{x}, {y}");
        }
        assert_eq!(color(4, 10)[3], 0);
    }

    #[test]
    fn drawing_on_the_corner_goes_dot_by_dot_from_left_to_right() {
        let mut model = Model::default();
        let skin = |face, _: IVec3| match face {
            Face::Corner(along) if along % 2 == 0 => 'Ж',
            Face::Corner(along) if (0..16).contains(&along) => '%',
            Face::Corner(_) => 'k',
            _ => 'x',
        };
        model.octagon(IVec3::ZERO, IVec3::new(32, 32, 20), 8, skin);
        let (_, color) = colors(&model);
        for x in 25..39 {
            let symbol = if x % 2 == 0 { 'Ж' } else { '%' };
            assert_eq!(color(x, 4), palette::rgba(symbol).unwrap(), "{x}");
        }
    }

    #[test]
    fn slopes_of_the_tent_meet_above_the_middle() {
        let mut model = Model::default();
        model.tent(IVec3::ZERO, IVec3::new(64, 64, 16), 19, |face, _| {
            let Face::Tent(way, ..) = face else {
                return 'k';
            };
            match (way.x, way.y) {
                (0, -1) => '%',
                (1, -1) => 'Ж',
                (1, 0) => 'Z',
                _ => 'x',
            }
        });
        let (_, color) = colors(&model);
        // Середина основания — в точке (64, 0) экрана, остриё на 16 точек выше.
        for (x, y, symbol) in [(64, 12, 'Ж'), (40, 0, '%'), (88, 0, 'Z'), (64, 19, 'x')] {
            assert_eq!(color(x, y), palette::rgba(symbol).unwrap(), "{x}, {y}");
        }
    }

    #[test]
    fn field_of_equal_heights_looks_like_a_block() {
        let size = IVec3::new(24, 16, 20);
        let skin = |face: Face, _: IVec3| match face {
            Face::South => '%',
            Face::East => 'Z',
            _ => 'x',
        };
        let (mut block, mut field) = (Model::default(), Model::default());
        block.block(IVec3::ZERO, size, skin);
        field.field(IVec3::ZERO, size, move |_| size.z, skin);
        assert_eq!(block.draw().0.rgba, field.draw().0.rgba);
        // Две ступени: у нижней видны верх и южная грань верхней.
        let mut steps = Model::default();
        steps.field(
            IVec3::ZERO,
            size,
            |place| if place.y < 8 { 10 } else { 20 },
            skin,
        );
        let (_, color) = colors(&steps);
        let is = |symbol| palette::rgba(symbol).unwrap();
        assert_eq!(color(12, 0), is('%'));
        assert_eq!(color(16, 6), is('x'));
        assert_eq!(color(20, 14), is('%'));
    }

    #[test]
    fn turned_block_keeps_its_length_and_its_drawing() {
        let skin = |face: Face, dot: IVec3| match face {
            Face::South if dot.x < 20 => '%',
            Face::South => 'Ж',
            Face::East => 'Z',
            _ => 'x',
        };
        let size = IVec3::new(40, 10, 12);
        let model = || {
            let mut model = Model::default();
            model.block(IVec3::ZERO, size, skin);
            model
        };
        let middle = Vec2::new(20.0, 5.0);
        assert_eq!(
            model().draw().0.rgba,
            model().turned(middle, 0).draw().0.rgba
        );
        // Лицом прямо на зрителя: на экране ровная полоса, а боков не видно.
        let turned = model().turned(middle, 45);
        let (sheet, color) = colors(&turned);
        let is = |symbol| palette::rgba(symbol).unwrap();
        let bottom = (middle.y - middle.x) / 2.0 - 5.0 * std::f32::consts::FRAC_1_SQRT_2;
        let row = bottom as i32 + 5;
        let count = |symbol| (-3..53).filter(|x| color(*x, row) == is(symbol)).count();
        assert!((25..=29).contains(&count('%')), "{}", count('%'));
        assert!((25..=29).contains(&count('Ж')), "{}", count('Ж'));
        assert_eq!(count('Z'), 0);
        assert!(sheet.width >= 56);
    }

    #[test]
    fn hole_shows_what_stands_behind_and_later_blocks_do_not_hide_nearer_ones() {
        let mut model = Model::default();
        // Стена с проёмом на юге, за ней к северу вторая.
        model.block(IVec3::new(0, 0, 0), IVec3::new(32, 4, 40), |_, at| {
            if at.z < 24 && (8..24).contains(&at.x) {
                '.'
            } else {
                '%'
            }
        });
        model.block(IVec3::new(0, 8, 0), IVec3::new(32, 4, 40), |_, _| 'u');
        let (_, color) = colors(&model);
        let is = |symbol| palette::rgba(symbol).unwrap();
        assert_eq!(color(16, 4), is('u'));
        assert_eq!(color(16, 24), is('%'));
    }
}
