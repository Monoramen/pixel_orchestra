//! Живность для изометрии. Каждый зверь — объёмное тело из шаров: его поворачивают на восемь
//! сторон, освещают сверху слева и обводят тёмным контуром, как здания и большие деревья.
//! Тень — то же тело, положенное на землю. Без ECS.

use std::f32::consts::{FRAC_PI_4, TAU};

use bevy::math::{Vec2, Vec3};

use super::{
    animals::{AnimalKind, Pose},
    palette::TRANSPARENT,
    pixels::{PixelSheet, Symbols, build_sheet},
    plants::Ramp,
};

/// Сторона кадра в пикселях.
pub const BEAST_SIZE: usize = 40;
/// Сколько точек от нижнего края кадра до точки, на которой зверь стоит.
pub const BEAST_FLOOR: f32 = 12.0;
/// Столько сторон, и столько же колонок в листе. Нулевая — вправо, дальше против часовой стрелки.
pub const HEADINGS: usize = 8;
/// Кадров в одном круге шага или взмаха.
pub const PHASES: usize = 4;
/// Покой, испуг, круг движения и тень.
const ROWS: usize = PHASES + 3;

/// Строит тело зверя для кадра.
type Build = fn(Act) -> Body;

/// Кто живёт в усадьбе и рисуется здесь. Порядок совпадает с рядами листа.
/// Светлячок — просто огонёк, он со всех сторон одинаков и берётся из `animals`.
const BEASTS: [(AnimalKind, Build); 14] = [
    (AnimalKind::Fox, fox),
    (AnimalKind::Hare, hare),
    (AnimalKind::Squirrel, squirrel),
    (AnimalKind::Hedgehog, hedgehog),
    (AnimalKind::Snail, snail),
    (AnimalKind::Robin, robin),
    (AnimalKind::Butterfly, butterfly),
    (AnimalKind::Ladybird, ladybird),
    (AnimalKind::Dragonfly, dragonfly),
    (AnimalKind::Bee, bee),
    (AnimalKind::Fly, fly),
    (AnimalKind::Pigeon, pigeon),
    (AnimalKind::Crow, crow),
    (AnimalKind::Magpie, magpie),
];

/// Что зверь делает в кадре.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Act {
    Rest,
    Alert,
    /// Угол в круге шага или взмаха.
    Go(f32),
}

/// Место кадра в листе или `None`, если объёмного рисунка у животного нет.
pub fn frame(kind: AnimalKind, pose: Pose, phase: usize, heading: usize) -> Option<usize> {
    let row = match pose {
        Pose::Rest => 0,
        Pose::Alert => 1,
        Pose::Step | Pose::SecondStep => 2 + phase,
    };
    Some((row_of(kind)? + row) * HEADINGS + heading)
}

pub fn shadow_frame(kind: AnimalKind, heading: usize) -> Option<usize> {
    Some((row_of(kind)? + ROWS - 1) * HEADINGS + heading)
}

fn row_of(kind: AnimalKind) -> Option<usize> {
    let place = BEASTS.iter().position(|(beast, _)| *beast == kind)?;
    Some(place * ROWS)
}

/// Куда на экране смотрит тот, кто сделал шаг `step`. Земля сжата по высоте вдвое.
/// Пока поворот невелик, сторона остаётся прежней: на границе зверь иначе дрожал бы.
pub fn heading(step: Vec2, before: usize) -> usize {
    let turn = (step.y * 2.0).atan2(step.x) / FRAC_PI_4;
    let away = (turn - before as f32 + 4.0).rem_euclid(HEADINGS as f32) - 4.0;
    if step == Vec2::ZERO || away.abs() < 0.7 {
        return before;
    }
    (turn.round() as i32).rem_euclid(HEADINGS as i32) as usize
}

pub fn sheet() -> PixelSheet {
    let circle = (0..PHASES).map(|phase| Act::Go(phase as f32 / PHASES as f32 * TAU));
    let acts: Vec<_> = [Act::Rest, Act::Alert].into_iter().chain(circle).collect();
    let mut frames = Vec::with_capacity(BEASTS.len() * ROWS * HEADINGS);
    for (_, body) in BEASTS {
        for act in &acts {
            let body = body(*act);
            frames.extend((0..HEADINGS).map(|heading| body.picture(heading)));
        }
        let body = body(Act::Rest);
        frames.extend((0..HEADINGS).map(|heading| body.shadow(heading)));
    }
    build_sheet(&frames, HEADINGS)
}

const RED_FUR: Ramp = ['B', 'Z', '%', '&', 'h'];
const WHITE_FUR: Ramp = ['x', 'i', 'a', 'w', 'w'];
const DARK_FUR: Ramp = ['z', 'z', 'B', 'B', 'b'];
const HARE_FUR: Ramp = ['B', 'b', 'D', 't', 'S'];
const SPINES: Ramp = ['z', 'B', 'B', 'b', 'D'];
const SNOUT: Ramp = ['b', 'D', 'H', 'h', 'h'];
const SHELL: Ramp = ['B', 'b', 't', 'S', 's'];
const SLIME: Ramp = ['x', 'm', 'l', 'a', 'w'];
const FEATHERS: Ramp = ['B', 'B', 'b', 'D', 't'];
const BREAST: Ramp = ['Z', '%', '&', '&', 'h'];
const SHIELD: Ramp = ['Z', 'Z', '%', '%', '&'];
const BLACK: Ramp = ['k', 'k', 'z', 'z', 'K'];
/// Чёрное перо с синим отливом.
const SOOT: Ramp = ['k', 'z', 'K', '=', '+'];

/// Шар тела. Оси: X вперёд, Y влево, Z вверх, начало на земле под серединой зверя.
struct Ball {
    at: Vec3,
    radius: f32,
    ramp: Ramp,
    /// Плоское, как крыло: тон задан и от света не зависит.
    flat: Option<f32>,
}

#[derive(Default)]
struct Body {
    balls: Vec<Ball>,
    /// Глаза и нос: одна точка, видная, если её не закрыло тело.
    dots: Vec<(Vec3, char)>,
    /// Мелочь без контура: тёмный край был бы толще её самой.
    is_tiny: bool,
}

fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

impl Body {
    fn ball(&mut self, at: Vec3, radius: f32, ramp: &Ramp) {
        self.balls.push(Ball {
            at,
            radius,
            ramp: *ramp,
            flat: None,
        });
    }

    /// Туловище, лапа, ухо или хвост: ряд шаров, который меняет толщину от начала к концу.
    fn limb(&mut self, from: Vec3, to: Vec3, wide: (f32, f32), ramp: &Ramp) {
        let steps = (from.distance(to) * 2.0).ceil().max(1.0) as i32;
        for step in 0..=steps {
            let part = step as f32 / steps as f32;
            let radius = wide.0 + (wide.1 - wide.0) * part;
            self.ball(from.lerp(to, part), radius, ramp);
        }
    }

    /// То же тело, но мельче: насекомые и улитка рядом с героем должны быть крошечными.
    fn scaled(mut self, size: f32) -> Self {
        for ball in &mut self.balls {
            ball.at *= size;
            ball.radius *= size;
        }
        for (place, _) in &mut self.dots {
            *place *= size;
        }
        self
    }

    fn tiny(self, size: f32) -> Self {
        Self {
            is_tiny: true,
            ..self.scaled(size)
        }
    }

    fn dot(&mut self, at: Vec3, color: char) {
        self.dots.push((at, color));
    }

    /// Крыло: веер из точек от `root`. `raised` — угол над землёй, `side` 1 — левое.
    fn wing(&mut self, root: Vec3, side: f32, raised: f32, shape: &Wing) {
        let (up, out) = raised.sin_cos();
        let steps = (shape.long * 1.6).ceil() as i32;
        for along in 0..=steps {
            let part = along as f32 / steps as f32;
            // Шире всего крыло у двух третей длины.
            let half = shape.wide * (0.45 + 0.9 * part - 0.75 * part * part);
            let rows = (half * 1.6).ceil() as i32;
            for row in -rows..=rows {
                let across = row as f32 / rows as f32;
                let reach = part * shape.long;
                let forward = part * shape.sweep + across * half;
                let place = root + at(forward, side * out * reach, up * reach);
                let is_rim = part > 0.86;
                self.balls.push(Ball {
                    at: place,
                    radius: 0.7,
                    ramp: shape.ramp,
                    flat: Some(if is_rim { 0.0 } else { 2.0 + part * 1.4 }),
                });
            }
        }
    }

    /// Четыре лапы. Наискось шагают вместе: левая передняя с правой задней.
    fn legs(&mut self, legs: &Legs, act: Act) {
        for (x, side) in [
            (legs.front, 1.0),
            (legs.front, -1.0),
            (legs.back, 1.0),
            (legs.back, -1.0),
        ] {
            let (mut swing, mut lift) = (0.0, 0.0);
            if let Act::Go(turn) = act {
                let is_second = (x == legs.front) == (side > 0.0);
                let turn = turn + if is_second { TAU / 2.0 } else { 0.0 };
                swing = turn.sin() * legs.stride;
                lift = turn.cos().max(0.0) * legs.stride * 0.4;
            }
            let hip = at(x, side * legs.apart, legs.high);
            let paw = at(x + swing, side * legs.apart, 0.7 + lift);
            let knee = hip.lerp(paw, 0.5);
            self.limb(hip, knee, (legs.thick * 1.4, legs.thick), &legs.fur);
            self.limb(knee, paw, (legs.thick, legs.thick * 0.9), &legs.sock);
        }
    }
}

struct Wing {
    long: f32,
    wide: f32,
    /// На сколько конец крыла впереди корня.
    sweep: f32,
    ramp: Ramp,
}

struct Legs {
    front: f32,
    back: f32,
    apart: f32,
    high: f32,
    thick: f32,
    stride: f32,
    fur: Ramp,
    sock: Ramp,
}

const SIDES: [f32; 2] = [1.0, -1.0];

/// Точка экрана: вправо и вверх от места зверя, и насколько она близко к зрителю.
fn project(place: Vec3, heading: usize) -> Vec3 {
    let ground = Vec2::from_angle(heading as f32 * FRAC_PI_4).rotate(place.truncate());
    Vec3::new(
        ground.x,
        ground.y * 0.5 + place.z * 0.87,
        place.z * 0.5 - ground.y * 0.87,
    )
}

/// Точки кадра внутри овала вместе с местом в нём от −1 до 1, ось Y вверх.
fn oval(center: Vec2, size: Vec2) -> impl Iterator<Item = (usize, Vec2)> {
    let middle = Vec2::new(BEAST_SIZE as f32 / 2.0, BEAST_SIZE as f32 - BEAST_FLOOR);
    let center = middle + center * Vec2::new(1.0, -1.0);
    let (from, to) = ((center - size).floor(), (center + size).ceil());
    let rows = from.y as i32..to.y as i32;
    rows.flat_map(move |y| (from.x as i32..to.x as i32).map(move |x| (x, y)))
        .filter(|(x, y)| (0..BEAST_SIZE as i32).contains(x) && (0..BEAST_SIZE as i32).contains(y))
        .map(move |(x, y)| {
            let part = (Vec2::new(x as f32, y as f32) + 0.5 - center) / size;
            let index = y as usize * BEAST_SIZE + x as usize;
            (index, part * Vec2::new(1.0, -1.0))
        })
        .filter(|(_, part)| part.length_squared() <= 1.0)
}

/// Тон точки и насколько она близко к зрителю.
#[derive(Clone, Copy)]
struct Seen {
    near: f32,
    tone: f32,
    ramp: Ramp,
}

/// Насколько ближе должен быть сосед, чтобы отбросить на точку тень.
const STEP: f32 = 2.6;

impl Body {
    fn picture(&self, heading: usize) -> Symbols {
        let light = Vec3::new(-0.5, 0.75, 0.45).normalize();
        let mut seen: Vec<Option<Seen>> = vec![None; BEAST_SIZE * BEAST_SIZE];
        for ball in &self.balls {
            let center = project(ball.at, heading);
            // Тонкая лапка не должна пропасть между точками.
            let size = Vec2::splat(ball.radius.max(0.6));
            for (index, part) in oval(center.truncate(), size) {
                let out = part.extend((1.0 - part.length_squared()).sqrt());
                let near = center.z + ball.radius * out.z;
                if seen[index].is_none_or(|other| other.near < near) {
                    let tone = ball.flat.unwrap_or(1.7 + 2.3 * out.dot(light));
                    seen[index] = Some(Seen {
                        near,
                        tone,
                        ramp: ball.ramp,
                    });
                }
            }
        }
        let side = BEAST_SIZE as i32;
        let near = |index: usize| {
            let (x, y) = ((index % BEAST_SIZE) as i32, (index / BEAST_SIZE) as i32);
            [(0, -1), (-1, 0), (1, 0), (0, 1)].map(|(i, j)| {
                let (x, y) = (x + i, y + j);
                let inside = (0..side).contains(&x) && (0..side).contains(&y);
                inside.then(|| seen[(y * side + x) as usize]).flatten()
            })
        };
        let mut colors: Vec<char> = (0..seen.len())
            .map(|index| match seen[index] {
                Some(dot) => {
                    let mut others = near(index).into_iter().flatten();
                    let is_behind = others.any(|other| other.near > dot.near + STEP);
                    let tone = dot.tone - if is_behind { 1.4 } else { 0.0 };
                    dot.ramp[tone.clamp(0.0, 4.0) as usize]
                }
                None if !self.is_tiny && near(index).iter().any(Option::is_some) => 'z',
                None => TRANSPARENT,
            })
            .collect();
        for (place, color) in &self.dots {
            let center = project(*place, heading);
            let x = (BEAST_SIZE as f32 / 2.0 + center.x).floor() as usize;
            let y = (BEAST_SIZE as f32 - BEAST_FLOOR - center.y).floor() as usize;
            let index = y * BEAST_SIZE + x;
            if seen[index].is_some_and(|dot| dot.near < center.z + 0.8) {
                colors[index] = *color;
            }
        }
        colors.chunks(BEAST_SIZE).map(<[char]>::to_vec).collect()
    }

    /// Тело, положенное на землю. Солнце слева, поэтому высокое ложится правее.
    fn shadow(&self, heading: usize) -> Symbols {
        let lowest = self.balls.iter().map(|ball| ball.at.z - ball.radius);
        let lowest = lowest.fold(f32::MAX, f32::min);
        let mut frame = vec![vec![TRANSPARENT; BEAST_SIZE]; BEAST_SIZE];
        for ball in &self.balls {
            let high = ball.at.z - lowest;
            let center = project(ball.at.with_z(0.0), heading).truncate();
            let size = Vec2::new(1.0, 0.55) * ball.radius.max(0.9);
            for (index, _) in oval(center + Vec2::X * high * 0.4, size) {
                frame[index / BEAST_SIZE][index % BEAST_SIZE] = 'z';
            }
        }
        frame
    }
}

fn fox(act: Act) -> Body {
    let mut body = Body::default();
    let (head, tail);
    if act == Act::Alert {
        // Села и смотрит, хвост вокруг лап.
        body.limb(at(-3.0, 0.0, 3.6), at(2.0, 0.0, 9.0), (3.8, 2.6), &RED_FUR);
        body.limb(at(2.6, 0.0, 6.0), at(3.0, 0.0, 9.0), (2.0, 1.9), &WHITE_FUR);
        for side in SIDES {
            body.limb(
                at(3.2, side * 1.4, 6.0),
                at(4.4, side * 1.4, 0.8),
                (1.1, 0.9),
                &DARK_FUR,
            );
            body.limb(
                at(-2.0, side * 2.6, 2.4),
                at(1.5, side * 2.8, 0.9),
                (2.0, 0.9),
                &RED_FUR,
            );
        }
        head = at(3.8, 0.0, 13.0);
        tail = [at(-6.0, 0.5, 1.8), at(-7.0, 4.0, 1.8), at(-3.0, 6.0, 1.8)];
    } else {
        let bob = match act {
            Act::Go(turn) => (turn * 2.0).cos() * 0.5,
            _ => 0.0,
        };
        body.limb(
            at(-5.0, 0.0, 7.0 + bob),
            at(4.0, 0.0, 7.4 - bob),
            (2.7, 3.1),
            &RED_FUR,
        );
        body.limb(at(5.4, 0.0, 6.4), at(6.4, 0.0, 8.0), (2.2, 1.9), &WHITE_FUR);
        body.limb(at(4.0, 0.0, 8.4), at(7.0, 0.0, 10.6), (2.5, 2.2), &RED_FUR);
        body.legs(
            &Legs {
                front: 4.2,
                back: -5.2,
                apart: 1.7,
                high: 5.6,
                thick: 0.95,
                stride: 3.2,
                fur: RED_FUR,
                sock: DARK_FUR,
            },
            act,
        );
        head = at(8.0, 0.0, 11.6);
        tail = match act {
            Act::Go(turn) => {
                let wag = turn.sin() * 1.2;
                [
                    at(-7.0, 0.0, 7.6),
                    at(-10.5, wag, 8.6),
                    at(-14.0, wag * 1.6, 8.4),
                ]
            }
            _ => [at(-7.0, 0.0, 7.0), at(-9.6, 0.0, 4.2), at(-12.8, 0.0, 3.0)],
        };
    }
    body.limb(tail[0], tail[1], (1.5, 2.4), &RED_FUR);
    body.limb(tail[1], tail[2], (2.4, 1.9), &RED_FUR);
    let tip = tail[2] + (tail[2] - tail[1]).normalize() * 1.2;
    body.ball(tip, 1.6, &WHITE_FUR);

    body.ball(head, 2.9, &RED_FUR);
    body.limb(
        head + at(1.8, 0.0, -0.8),
        head + at(5.0, 0.0, -1.5),
        (1.7, 0.8),
        &WHITE_FUR,
    );
    body.limb(
        head + at(2.0, 0.0, 0.3),
        head + at(4.4, 0.0, -0.7),
        (1.5, 0.7),
        &RED_FUR,
    );
    body.dot(head + at(5.8, 0.0, -1.2), 'k');
    for side in SIDES {
        let ear = head + at(-0.4, side * 1.7, 2.0);
        body.limb(ear, ear + at(-0.3, side * 0.5, 1.9), (1.2, 0.8), &RED_FUR);
        body.ball(ear + at(-0.3, side * 0.6, 3.0), 0.6, &DARK_FUR);
        body.dot(head + at(2.2, side * 1.7, 0.9), 'k');
    }
    body
}

fn hare(act: Act) -> Body {
    let mut body = Body::default();
    let (head, ears);
    match act {
        Act::Go(turn) => {
            // Тело то вытянуто в прыжке, то сжато перед ним.
            let long = turn.sin() * 1.5;
            body.limb(
                at(-3.0 - long, 0.0, 5.0),
                at(2.4 + long, 0.0, 5.6),
                (3.3, 2.5),
                &HARE_FUR,
            );
            for side in SIDES {
                let hip = at(-3.6 - long, side * 1.9, 4.2);
                let heel = at(-4.2 - long * 2.8, side * 1.9, 1.4 + long.max(0.0) * 0.6);
                body.limb(hip, heel, (2.0, 0.9), &HARE_FUR);
                let toe = heel + at(if long > 0.0 { -1.6 } else { 2.4 }, 0.0, -0.4);
                body.limb(heel, toe, (0.9, 0.8), &HARE_FUR);
                let front = at(3.0 + long, side * 1.2, 4.0);
                let paw = at(3.4 + long * 2.6, side * 1.2, 0.9 + long.max(0.0) * 0.8);
                body.limb(front, paw, (1.0, 0.8), &HARE_FUR);
            }
            body.ball(at(-6.6 - long, 0.0, 6.0), 1.4, &WHITE_FUR);
            head = at(5.4 + long, 0.0, 8.2);
            ears = at(-5.2, 0.7, 2.0);
        }
        _ => {
            // Сидит столбиком, а от испуга вытягивается.
            let up = if act == Act::Alert { 3.0 } else { 0.0 };
            body.ball(at(-2.2, 0.0, 3.9), 3.7, &HARE_FUR);
            body.limb(
                at(-1.4, 0.0, 4.6),
                at(2.0 - up * 0.3, 0.0, 7.2 + up),
                (3.4, 2.4),
                &HARE_FUR,
            );
            for side in SIDES {
                body.limb(
                    at(-1.6, side * 2.3, 2.6),
                    at(2.0, side * 2.5, 0.8),
                    (2.2, 0.8),
                    &HARE_FUR,
                );
                body.limb(
                    at(2.6, side, 5.6 + up),
                    at(3.6, side, 0.9 + up * 1.4),
                    (1.0, 0.8),
                    &HARE_FUR,
                );
            }
            body.ball(at(-5.8, 0.0, 2.8), 1.5, &WHITE_FUR);
            head = at(3.0 - up * 0.2, 0.0, 10.2 + up);
            ears = at(-1.4 + up * 0.4, 1.0, 5.8);
        }
    }
    body.ball(head, 2.4, &HARE_FUR);
    body.ball(head + at(1.7, 0.0, -0.7), 1.5, &SNOUT);
    body.dot(head + at(3.3, 0.0, -0.3), 'B');
    for side in SIDES {
        let ear = head + at(-0.6, side * 1.1, 1.8);
        let tip = ear + ears * at(1.0, side, 1.0);
        body.limb(ear, tip, (1.0, 0.8), &HARE_FUR);
        body.limb(
            ear.lerp(tip, 0.35) + at(0.6, 0.0, 0.0),
            ear.lerp(tip, 0.7) + at(0.6, 0.0, 0.0),
            (0.6, 0.6),
            &SNOUT,
        );
        body.ball(tip, 0.7, &DARK_FUR);
        body.dot(head + at(1.2, side * 2.0, 0.7), 'k');
    }
    body
}

fn squirrel(act: Act) -> Body {
    let mut body = Body::default();
    let (head, tail);
    match act {
        Act::Go(turn) => {
            let long = turn.sin();
            body.limb(
                at(-2.4 - long, 0.0, 3.4),
                at(2.0 + long, 0.0, 3.8),
                (2.1, 1.8),
                &RED_FUR,
            );
            for side in SIDES {
                body.limb(
                    at(-2.6 - long, side * 1.2, 2.8),
                    at(-2.8 - long * 2.4, side * 1.3, 0.7),
                    (1.3, 0.7),
                    &RED_FUR,
                );
                body.limb(
                    at(2.2 + long, side, 2.8),
                    at(2.4 + long * 2.2, side, 0.7),
                    (0.8, 0.7),
                    &RED_FUR,
                );
            }
            head = at(4.4 + long, 0.0, 5.6);
            let wave = turn.cos();
            tail = [
                at(-4.2 - long, 0.0, 4.2),
                at(-7.0 - long, 0.0, 5.4 + wave),
                at(-10.4 - long, 0.0, 5.0 - wave),
            ];
        }
        _ => {
            let up = if act == Act::Alert { 1.6 } else { 0.0 };
            body.limb(
                at(-1.0, 0.0, 2.7),
                at(1.0, 0.0, 5.6 + up),
                (2.6, 1.8),
                &RED_FUR,
            );
            body.limb(
                at(1.6, 0.0, 3.2),
                at(2.0, 0.0, 5.4 + up),
                (1.5, 1.2),
                &WHITE_FUR,
            );
            for side in SIDES {
                body.limb(
                    at(-0.6, side * 1.7, 1.8),
                    at(2.0, side * 1.9, 0.7),
                    (1.5, 0.7),
                    &RED_FUR,
                );
                body.limb(
                    at(2.0, side * 1.1, 5.0 + up),
                    at(3.6, side * 0.6, 4.4 + up),
                    (0.7, 0.6),
                    &RED_FUR,
                );
            }
            head = at(2.4, 0.0, 8.2 + up);
            tail = [at(-3.4, 0.0, 2.0), at(-5.4, 0.0, 6.8), at(-4.0, 0.0, 11.6)];
        }
    }
    body.limb(tail[0], tail[1], (1.2, 2.2), &RED_FUR);
    body.limb(tail[1], tail[2], (2.2, 1.7), &RED_FUR);
    body.ball(
        tail[2] + (tail[2] - tail[1]).normalize() + at(-0.8, 0.0, 0.0),
        1.4,
        &BREAST,
    );
    body.ball(head, 2.0, &RED_FUR);
    body.ball(head + at(1.4, 0.0, -0.6), 1.2, &SNOUT);
    body.dot(head + at(2.7, 0.0, -0.3), 'k');
    for side in SIDES {
        let ear = head + at(-0.4, side * 1.2, 1.7);
        body.limb(ear, ear + at(-0.4, side * 0.3, 1.8), (0.7, 0.6), &DARK_FUR);
        body.dot(head + at(1.1, side * 1.6, 0.6), 'k');
    }
    body
}

fn hedgehog(act: Act) -> Body {
    let mut body = Body::default();
    let is_ball = act == Act::Alert;
    let (from, to) = if is_ball {
        (at(-0.6, 0.0, 4.0), at(0.6, 0.0, 4.0))
    } else {
        (at(-2.6, 0.0, 3.8), at(1.4, 0.0, 3.8))
    };
    body.limb(from, to, (3.8, 3.5), &SPINES);
    // Иголки ровно расходятся по спине, у свёрнутого — во все стороны.
    const COUNT: i32 = 90;
    for index in 0..COUNT {
        let height = 1.0 - (index as f32 + 0.5) / COUNT as f32 * if is_ball { 1.8 } else { 1.15 };
        let ring = (1.0 - height * height).sqrt();
        let turn = Vec2::from_angle(index as f32 * 2.4) * ring;
        let way = Vec3::new(turn.x, turn.y, height);
        if !is_ball && way.x > 0.75 {
            continue;
        }
        let along = (0.5 + way.x * 0.8).clamp(0.0, 1.0);
        let root = from.lerp(to, along) + way * 3.6;
        let lean = if is_ball {
            Vec3::ZERO
        } else {
            at(-0.7, 0.0, 0.0)
        };
        let bright = 1.6 + (index % 3) as f32 * 0.8 + height;
        spine(&mut body, root, root + way * 1.3 + lean, bright);
    }
    if is_ball {
        return body;
    }
    body.legs(
        &Legs {
            front: 2.0,
            back: -3.0,
            apart: 2.0,
            high: 1.6,
            thick: 0.8,
            stride: 1.6,
            fur: SNOUT,
            sock: SNOUT,
        },
        act,
    );
    body.limb(at(4.0, 0.0, 3.0), at(6.6, 0.0, 2.4), (2.3, 1.0), &SNOUT);
    body.dot(at(7.6, 0.0, 2.8), 'k');
    for side in SIDES {
        body.ball(at(3.8, side * 1.9, 4.6), 0.8, &SNOUT);
        body.dot(at(5.6, side * 1.4, 3.8), 'k');
    }
    body
}

fn spine(body: &mut Body, from: Vec3, to: Vec3, tone: f32) {
    for (place, tone) in [(from, tone - 1.0), (to, tone)] {
        body.balls.push(Ball {
            at: place,
            radius: 0.6,
            ramp: ['B', 'b', 'D', 't', 'S'],
            flat: Some(tone),
        });
    }
}

fn snail(act: Act) -> Body {
    let mut body = Body::default();
    let long = match act {
        Act::Go(turn) => turn.sin() * 0.7,
        _ => 0.0,
    };
    let is_hidden = act == Act::Alert;
    let reach = if is_hidden { 1.6 } else { 4.4 + long };
    body.limb(
        at(-reach * 1.2, 0.0, 0.7),
        at(reach, 0.0, 1.0),
        (0.7, 1.3),
        &SLIME,
    );
    if !is_hidden {
        body.limb(
            at(reach, 0.0, 1.2),
            at(reach + 1.2, 0.0, 2.8),
            (1.3, 1.2),
            &SLIME,
        );
        for side in SIDES {
            let tip = at(reach + 2.6, side * 1.7, 6.0);
            body.limb(at(reach + 1.2, side * 0.6, 3.2), tip, (0.55, 0.55), &SLIME);
            body.dot(tip + at(0.0, 0.0, 0.4), 'k');
        }
    }
    let shell = at(-0.8, 0.0, 4.4);
    body.ball(shell, 3.7, &SHELL);
    // Завиток на обоих боках.
    for step in 0..20 {
        let turn = step as f32 * 0.42;
        let part = 0.85 - step as f32 / 26.0;
        let spot = Vec2::from_angle(turn) * part * 3.0;
        let deep = (3.7_f32 * 3.7 - spot.length_squared()).max(0.0).sqrt();
        for side in SIDES {
            body.balls.push(Ball {
                at: shell + at(spot.x, side * deep, spot.y),
                radius: 0.5,
                ramp: SHELL,
                flat: Some(1.0),
            });
        }
    }
    body.scaled(0.5)
}

/// Угол крыла над землёй в круге взмаха.
fn flap(turn: f32, low: f32, high: f32) -> f32 {
    low + (high - low) * (0.5 + 0.5 * turn.cos())
}

fn robin(act: Act) -> Body {
    let mut body = Body::default();
    let flies = matches!(act, Act::Go(_));
    let up = if flies { 1.0 } else { 0.0 };
    body.limb(
        at(-1.4, 0.0, 4.6 + up),
        at(0.8, 0.0, 4.8 + up),
        (2.1, 2.5),
        &FEATHERS,
    );
    body.ball(at(1.4, 0.0, 4.3 + up), 2.3, &BREAST);
    body.ball(at(0.2, 0.0, 3.4 + up), 2.0, &WHITE_FUR);
    body.ball(at(2.0, 0.0, 7.6 + up), 2.0, &FEATHERS);
    body.ball(at(2.9, 0.0, 7.0 + up), 1.5, &BREAST);
    body.limb(
        at(-3.0, 0.0, 4.8 + up),
        at(-6.0, 0.0, 5.2 + up * 0.4),
        (1.1, 0.8),
        &FEATHERS,
    );
    body.dot(at(4.7, 0.0, 7.4 + up), 'K');
    for side in SIDES {
        body.dot(at(3.2, side * 1.4, 8.4 + up), 'k');
        if let Act::Go(turn) = act {
            let wing = Wing {
                long: 7.0,
                wide: 2.6,
                sweep: -2.0,
                ramp: ['B', 'b', 'b', 'D', 't'],
            };
            body.wing(at(0.2, side * 1.6, 6.4), side, flap(turn, -0.6, 1.1), &wing);
            continue;
        }
        body.limb(
            at(0.6, side * 2.0, 5.4),
            at(-3.4, side * 1.4, 4.6),
            (1.3, 0.7),
            &DARK_FUR,
        );
        // Второй кадр на земле — короткий шажок.
        let step = if act == Act::Alert { side * 1.4 } else { 0.0 };
        body.limb(
            at(0.2, side * 0.9, 2.4),
            at(0.6 + step, side * 1.0, 0.5),
            (0.5, 0.5),
            &BLACK,
        );
    }
    body
}

fn butterfly(act: Act) -> Body {
    let mut body = Body::default();
    let raised = match act {
        Act::Go(turn) => flap(turn, 0.05, 1.35),
        Act::Rest => 0.5,
        Act::Alert => 1.4,
    };
    body.limb(at(-2.4, 0.0, 3.0), at(1.8, 0.0, 3.4), (0.6, 0.8), &BLACK);
    let wings = ['B', 'Z', '%', '&', 'S'];
    for side in SIDES {
        let root = at(0.4, side * 0.4, 3.4);
        let fore = Wing {
            long: 6.0,
            wide: 2.8,
            sweep: 2.2,
            ramp: wings,
        };
        body.wing(root, side, raised, &fore);
        let hind = Wing {
            long: 4.4,
            wide: 2.4,
            sweep: -2.4,
            ramp: wings,
        };
        body.wing(root - at(1.4, 0.0, 0.0), side, raised * 0.92, &hind);
        body.limb(
            at(2.2, side * 0.3, 3.8),
            at(4.0, side * 1.4, 5.2),
            (0.4, 0.4),
            &BLACK,
        );
    }
    body.tiny(0.7)
}

fn ladybird(act: Act) -> Body {
    let mut body = Body::default();
    let (up, open) = match act {
        Act::Go(_) => (1.0, 1.5),
        _ => (0.0, 0.0),
    };
    let shell = |side: f32| at(-0.4, side * (0.5 + open), 1.4 + up + open * 0.7);
    if let Act::Go(turn) = act {
        body.limb(at(-2.0, 0.0, 1.9), at(1.0, 0.0, 2.0), (1.0, 1.1), &BLACK);
        for side in SIDES {
            let wing = Wing {
                long: 4.0,
                wide: 1.3,
                sweep: -1.6,
                ramp: ['x', 'i', 'l', 'a', 'w'],
            };
            body.wing(at(-0.8, side, 2.6), side, flap(turn, -0.3, 0.7), &wing);
        }
    }
    for side in SIDES {
        body.ball(shell(side), 2.2 - open * 0.3, &SHIELD);
        for (x, y, z) in [(-1.0, 1.4, 1.5), (0.9, 1.2, 1.6)] {
            body.dot(shell(side) + at(x, side * y, z), 'k');
        }
    }
    body.ball(at(2.0, 0.0, 1.3 + up), 1.3, &BLACK);
    for side in SIDES {
        body.dot(at(2.9, side * 0.9, 2.2 + up), 'a');
    }
    body.tiny(0.8)
}

/// Чем одна птица отличается от другой.
struct Plumage {
    size: f32,
    back: Ramp,
    head: Ramp,
    breast: Ramp,
    belly: Ramp,
    /// Сложенное крыло и крыло в полёте.
    wing: Ramp,
    tail: Ramp,
    long_tail: f32,
    beak: Ramp,
    long_beak: f32,
    eye: char,
    legs: Ramp,
}

const PIGEON: Plumage = Plumage {
    size: 1.15,
    back: ['+', '*', '$', '#', '#'],
    head: ['=', '+', '+', '*', '$'],
    breast: ['+', 'n', 'P', 'P', '$'],
    belly: ['*', '$', '#', '#', '^'],
    wing: ['+', '$', '#', '#', '^'],
    tail: ['=', '+', '*', '*', '$'],
    long_tail: 3.4,
    beak: ['K', 'K', 'x', 'i', 'a'],
    long_beak: 1.0,
    eye: 'Y',
    legs: BREAST,
};

/// Ворона чёрная не вся: спина и грудь у неё пепельные.
const CROW: Plumage = Plumage {
    size: 1.5,
    back: ['q', 'x', 'i', 'i', 'l'],
    head: SOOT,
    breast: ['q', 'x', 'i', 'i', 'l'],
    belly: ['q', 'x', 'x', 'i', 'i'],
    wing: SOOT,
    tail: SOOT,
    long_tail: 3.4,
    beak: SOOT,
    long_beak: 2.2,
    eye: 'l',
    legs: BLACK,
};

const MAGPIE: Plumage = Plumage {
    size: 1.25,
    back: SOOT,
    head: SOOT,
    breast: SOOT,
    belly: WHITE_FUR,
    wing: ['z', 'U', 'L', 'M', 'w'],
    tail: ['k', 'z', 'U', 'n', 'M'],
    long_tail: 8.0,
    beak: SOOT,
    long_beak: 1.6,
    eye: 'l',
    legs: BLACK,
};

fn pigeon(act: Act) -> Body {
    bird(act, &PIGEON)
}

fn crow(act: Act) -> Body {
    bird(act, &CROW)
}

fn magpie(act: Act) -> Body {
    let mut body = bird(act, &MAGPIE);
    if !matches!(act, Act::Go(_)) {
        // Белое плечо видно и на сложенном крыле.
        for side in SIDES {
            body.limb(
                at(0.8, side * 2.7, 7.0),
                at(-1.6, side * 2.6, 6.8),
                (1.1, 0.8),
                &WHITE_FUR,
            );
        }
    }
    body
}

/// Птица крупнее зарянки. Во втором кадре она настороже: вытянула шею и сделала шаг.
fn bird(act: Act, look: &Plumage) -> Body {
    let mut body = Body::default();
    let size = look.size;
    let flies = matches!(act, Act::Go(_));
    let is_alert = act == Act::Alert;
    let put = |x: f32, y: f32, z: f32| at(x, y, z) * size;
    let wide = |from: f32, to: f32| (from * size, to * size);

    body.limb(
        put(-1.8, 0.0, 4.4),
        put(0.8, 0.0, 5.0),
        wide(1.9, 2.2),
        &look.back,
    );
    body.ball(put(1.3, 0.0, 4.6), 2.0 * size, &look.breast);
    body.ball(put(-0.2, 0.0, 3.5), 1.7 * size, &look.belly);
    let tail = put(-3.0, 0.0, 4.5);
    let drop = if flies { 0.0 } else { -0.25 * look.long_tail };
    let tip = tail + at(-look.long_tail, 0.0, drop);
    body.limb(tail, tip, wide(1.0, 0.7), &look.tail);

    let head = match act {
        Act::Go(_) => put(3.0, 0.0, 6.0),
        Act::Alert => put(2.9, 0.0, 8.2),
        Act::Rest => put(2.2, 0.0, 7.4),
    };
    body.limb(put(1.4, 0.0, 5.6), head, wide(1.6, 1.4), &look.head);
    let beak = head + at(1.3 * size, 0.0, -0.2);
    body.limb(
        beak,
        beak + at(look.long_beak, 0.0, -0.3),
        (0.8, 0.55),
        &look.beak,
    );
    for side in SIDES {
        body.dot(head + at(0.7, side * 1.1, 0.5) * size, look.eye);
        if let Act::Go(turn) = act {
            let wing = Wing {
                long: 7.0 * size,
                wide: 2.6 * size,
                sweep: -2.0 * size,
                ramp: look.wing,
            };
            body.wing(
                put(0.4, side * 1.5, 5.6),
                side,
                flap(turn, -0.6, 1.0),
                &wing,
            );
            continue;
        }
        body.limb(
            put(0.6, side * 1.7, 5.2),
            put(-3.8, side * 0.9, 4.2),
            wide(1.3, 0.6),
            &look.wing,
        );
        let step = if is_alert { side * 1.2 } else { 0.0 };
        body.limb(
            put(0.0, side * 0.9, 2.2),
            put(0.5 + step, side, 0.0) + Vec3::Z * 0.5,
            (0.6, 0.6),
            &look.legs,
        );
    }
    body
}

/// Прозрачные крылья насекомых.
const GLASS: Ramp = ['m', 'C', 'O', 'O', 'w'];

fn dragonfly(act: Act) -> Body {
    const TAIL: Ramp = ['U', 'n', 'u', 'c', 'c'];
    const CHEST: Ramp = ['J', 'n', 'M', 'N', 'O'];
    let mut body = Body::default();
    let raised = match act {
        Act::Go(turn) => flap(turn, -0.15, 0.55),
        _ => 0.15,
    };
    body.limb(at(-10.0, 0.0, 4.6), at(-1.0, 0.0, 4.6), (1.1, 1.2), &TAIL);
    body.limb(at(-0.6, 0.0, 5.2), at(1.8, 0.0, 5.2), (1.5, 1.4), &CHEST);
    body.ball(at(3.4, 0.0, 4.0), 1.3, &CHEST);
    for side in SIDES {
        body.dot(at(4.2, side * 1.1, 4.4), 'n');
        for (x, sweep) in [(1.4, 1.6), (-0.4, -1.6)] {
            let wing = Wing {
                long: 7.5,
                wide: 0.4,
                sweep: sweep * 1.6,
                ramp: GLASS,
            };
            body.wing(at(x, side * 0.9, 4.8), side, raised, &wing);
        }
    }
    body.tiny(0.55)
}

fn bee(act: Act) -> Body {
    const HONEY: Ramp = ['B', 'Y', 'Y', 'y', 'y'];
    let mut body = Body::default();
    for (index, x) in [-2.6, -1.7, -0.8, 0.1].into_iter().enumerate() {
        let ramp = if index % 2 == 0 { &BLACK } else { &HONEY };
        body.ball(at(x, 0.0, 3.2), 1.2 + 0.12 * index as f32, ramp);
    }
    body.ball(at(1.3, 0.0, 3.4), 1.5, &['b', 'Y', 'Y', 'S', 's']);
    body.ball(at(2.8, 0.0, 3.2), 1.0, &BLACK);
    insect_wings(&mut body, act, at(0.6, 0.8, 4.4), 3.6);
    body.tiny(0.8)
}

fn fly(act: Act) -> Body {
    let mut body = Body::default();
    let gloss = ['k', 'z', 'K', 'x', 'm'];
    body.limb(at(-1.2, 0.0, 2.8), at(0.8, 0.0, 3.0), (1.1, 1.1), &gloss);
    for side in SIDES {
        body.ball(at(1.7, side * 0.6, 3.1), 0.7, &['R', 'Z', 'Z', '%', '%']);
    }
    insect_wings(&mut body, act, at(0.2, 0.6, 3.8), 2.8);
    body.tiny(0.75)
}

/// Пара коротких крыльев от `root`, левое задано, правое — отражение.
fn insect_wings(body: &mut Body, act: Act, root: Vec3, long: f32) {
    let raised = match act {
        Act::Go(turn) => flap(turn, 0.0, 1.0),
        _ => 0.4,
    };
    let wing = Wing {
        long,
        wide: 1.1,
        sweep: -1.8,
        ramp: GLASS,
    };
    for side in SIDES {
        body.wing(root * at(1.0, side, 1.0), side, raised, &wing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beasts_fit_their_frames_and_look_different_from_every_side() {
        let sheet = sheet();
        let rows = BEASTS.len() * ROWS;
        assert_eq!(
            (sheet.width, sheet.height),
            (HEADINGS * BEAST_SIZE, rows * BEAST_SIZE)
        );
        let last = shadow_frame(AnimalKind::Magpie, HEADINGS - 1);
        assert_eq!(last, Some(rows * HEADINGS - 1));
        let edge = BEAST_SIZE - 1;
        for (kind, body) in BEASTS {
            for act in [Act::Rest, Act::Alert, Act::Go(0.0), Act::Go(TAU / 4.0)] {
                let body = body(act);
                let views: Vec<_> = (0..HEADINGS).map(|side| body.picture(side)).collect();
                for (side, view) in views.iter().enumerate() {
                    let is_empty = |row: &[char]| row.iter().all(|dot| *dot == TRANSPARENT);
                    let fits = is_empty(&view[0])
                        && is_empty(&view[edge])
                        && view.iter().all(|row| is_empty(&[row[0], row[edge]]));
                    assert!(fits, "{kind:?}, {act:?}, {side}");
                    let is_ball = kind == AnimalKind::Hedgehog && act == Act::Alert;
                    let next = &views[(side + 1) % HEADINGS];
                    // Мелочь из нескольких точек отличается хотя бы через сторону.
                    let after = &views[(side + 2) % HEADINGS];
                    let turns = view != next || body.is_tiny && view != after;
                    assert!(is_ball || turns, "{kind:?}, {act:?}, {side}");
                }
            }
        }
    }

    #[test]
    fn paths_of_the_estate_lead_to_diagonal_views() {
        // Дорожки идут под 2:1, на земле это ровно четверти круга.
        for (step, side) in [
            (Vec2::new(2.0, 0.0), 0),
            (Vec2::new(2.0, 1.0), 1),
            (Vec2::new(0.0, 1.0), 2),
            (Vec2::new(-2.0, 1.0), 3),
            (Vec2::new(-2.0, -1.0), 5),
            (Vec2::new(2.0, -1.0), 7),
        ] {
            for before in 0..HEADINGS {
                assert_eq!(heading(step, before), side, "{step}, {before}");
            }
        }
        // Чуть дальше границы между сторонами поворота ещё нет.
        assert_eq!(heading(Vec2::from_angle(0.45) * Vec2::new(1.0, 0.5), 0), 0);
        assert_eq!(heading(Vec2::ZERO, 6), 6);
    }

    #[test]
    fn flat_frames_remain_only_for_those_who_have_no_volume() {
        assert_eq!(frame(AnimalKind::Firefly, Pose::Rest, 0, 0), None);
        assert_eq!(frame(AnimalKind::Fox, Pose::Rest, 3, 5), Some(5));
        let running = frame(AnimalKind::Hare, Pose::SecondStep, 3, 0);
        assert_eq!(running, Some((ROWS + 5) * HEADINGS));
    }

    /// Рядом с голубем насекомые крошечные, и стрекоза среди них не великан.
    #[test]
    fn insects_and_snails_are_much_smaller_than_birds() {
        let dots = |build: Build| {
            let views = (0..HEADINGS).map(|side| build(Act::Rest).picture(side));
            let count = |view: Symbols| {
                view.concat()
                    .iter()
                    .filter(|dot| **dot != TRANSPARENT)
                    .count()
            };
            views.map(count).max().unwrap()
        };
        let bird = dots(pigeon);
        for (kind, build) in BEASTS {
            let is_small = matches!(
                kind,
                AnimalKind::Snail
                    | AnimalKind::Butterfly
                    | AnimalKind::Ladybird
                    | AnimalKind::Dragonfly
                    | AnimalKind::Bee
                    | AnimalKind::Fly
            );
            if is_small {
                assert!(dots(build) * 2 < bird, "{kind:?}: {} и {bird}", dots(build));
            }
        }
    }
}
