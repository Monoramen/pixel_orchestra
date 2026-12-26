//! Здания усадьбы и дома у дороги, собранные из объёмных тел.
//! Место: X на восток вдоль фасада, Y на север от фасада, Z вверх. Всё в точках.

use bevy::math::{IVec2, IVec3};

use super::facade::{Facade, brick};
use crate::art::palette::TRANSPARENT;
use crate::world::{
    iso::{Face, GABLED, HIPPED, Model, RIDGED, Side, leaves, shaded},
    noise::hash,
};

/// Постройка на карте.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Building {
    Palace,
    ClockTower,
    GateTower,
    /// Свод ворот: под ним проходят.
    GateArch,
    Wing,
    Fountain,
    /// Кованая решётка между кирпичными столбами.
    Fence,
    /// Кирпичный дом служб: сколько этажей и какая крыша. Конёк идёт вдоль длинной стороны.
    Service(i32, Roofing),
    WaterTower,
    /// Каменные перила над обрывом.
    Balustrade,
    /// Перила лестницы, спускаются вдоль длинной стороны.
    Rail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Roofing {
    Metal,
    RedTiles,
}

/// Высота свода ворот: герой проходит, не пригибаясь.
pub(super) const GATE_VAULT: i32 = 58;
/// Размеры основания дворца, ось входа — от западного угла.
pub(super) const PALACE: IVec2 = IVec2::new(432, 176);
pub(super) const PALACE_AXIS: i32 = 248;

impl Building {
    pub fn model(self, size: IVec2) -> Model {
        match self {
            Self::Palace => palace(),
            Self::ClockTower => clock_tower(),
            Self::GateTower => gate_tower(),
            Self::GateArch => gate_arch(size.x, size.y),
            Self::Wing => wing(),
            Self::Fountain => fountain(size.x),
            Self::Fence => fence(size),
            Self::Service(floors, kind) => service(size, floors, kind),
            Self::WaterTower => water_tower(size.x),
            Self::Balustrade => balustrade(size),
            Self::Rail => rail(size),
        }
    }

    /// Какой длины тень лежит на земле.
    pub fn shadow(self) -> f32 {
        match self {
            Self::Palace => 52.0,
            Self::ClockTower | Self::GateTower | Self::Wing => 40.0,
            Self::Service(floors, _) => 18.0 + 14.0 * floors as f32,
            Self::WaterTower => 60.0,
            Self::GateArch | Self::Fountain | Self::Rail => 0.0,
            Self::Fence | Self::Balustrade => 8.0,
        }
    }
}

fn at(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

/// Камень светлой отделки.
fn trim(face: Face, _: IVec3) -> char {
    match face {
        Face::Top => 'w',
        Face::South => 'I',
        _ => 'F',
    }
}

fn plain(top: char, south: char, east: char) -> impl Fn(Face, IVec3) -> char + 'static {
    move |face, _| match face {
        Face::Top => top,
        Face::South => south,
        _ => east,
    }
}

/// Скат: полосы от конька к карнизу или ряды черепицы.
fn roofing(kind: Roofing, height: i32) -> impl Fn(Face, IVec3) -> char + 'static {
    move |face, place| {
        let Face::Slope(side, along) = face else {
            // Щипец под двускатной крышей.
            let color = match face {
                Face::Top => 'm',
                Face::East => shaded(brick(place.y, place.z)),
                _ => brick(place.x, place.z),
            };
            return color;
        };
        let tones = match (kind, side) {
            (Roofing::Metal, Side::West) => ['i', 'm', 'x'],
            (Roofing::Metal, Side::South) => ['m', 'x', 'd'],
            (Roofing::Metal, Side::North) => ['x', 'd', 'q'],
            (Roofing::Metal, Side::East) => ['x', 'd', 'K'],
            (Roofing::RedTiles, Side::South | Side::West) => ['&', '%', 'Z'],
            (Roofing::RedTiles, _) => ['%', 'Z', 'B'],
        };
        if place.z >= height - 1 {
            return tones[0];
        }
        match kind {
            Roofing::Metal => match along % 12 {
                0 => tones[2],
                1 => tones[0],
                _ => tones[1],
            },
            _ => {
                let row = place.z / 4;
                match (place.z % 4, (along + row % 2 * 4) % 8) {
                    (0, _) | (_, 0) => tones[2],
                    (3, _) => tones[0],
                    _ => tones[1],
                }
            }
        }
    }
}

/// Тёмная плоская крыша за парапетом.
fn deck(place: IVec3) -> char {
    if place.x % 24 == 0 || place.y % 24 == 0 {
        'q'
    } else {
        'x'
    }
}

impl Model {
    fn walls(&mut self, place: IVec3, size: IVec3, south: Facade, east: Facade) {
        self.block(place, size, move |face, dot| match face {
            Face::South => south.at(dot.x, dot.z),
            Face::East => shaded(east.at(dot.y, dot.z)),
            _ => deck(dot),
        });
    }

    fn trim(&mut self, place: IVec3, size: IVec3) {
        self.block(place, size, trim);
    }

    /// Карниз, парапет и зубцы вдоль всех четырёх сторон. Крыша лежит за ними.
    fn battlement(&mut self, place: IVec3, w: i32, d: i32) {
        self.trim(place + at(-2, -2, 0), at(w + 4, d + 4, 4));
        self.block(place + at(0, 0, 4), at(w, d, 1), |_, dot| deck(dot));
        let wall = |face, dot: IVec3| match face {
            Face::South => brick(dot.x, dot.z),
            Face::East => shaded(brick(dot.y, dot.z)),
            _ => 'l',
        };
        let up = place + at(0, 0, 4);
        for (shift, size) in [
            (at(0, 0, 0), at(w, 5, 6)),
            (at(0, d - 5, 0), at(w, 5, 6)),
            (at(0, 0, 0), at(5, d, 6)),
            (at(w - 5, 0, 0), at(5, d, 6)),
        ] {
            self.block(up + shift, size, wall);
        }
        // Крайние зубцы стоят по углам, остальные делят место поровну.
        const MERLON: i32 = 9;
        let steps = |side: i32| {
            let gaps = ((side - MERLON) / 15).max(1);
            (0..=gaps).map(move |i| (side - MERLON) * i / gaps)
        };
        for x in steps(w) {
            for y in [-1, d - 5] {
                self.trim(up + at(x, y, 6), at(MERLON, 6, 8));
            }
        }
        for y in steps(d) {
            for x in [0, w - 5] {
                self.trim(up + at(x, y, 6), at(6, MERLON, 8));
            }
        }
    }

    fn cornice(&mut self, place: IVec3, w: i32, d: i32) {
        self.trim(place + at(-2, -2, 0), at(w + 4, d + 4, 4));
    }

    fn metal(&mut self, place: IVec3, size: IVec3, sides: &'static [Side]) {
        self.roof(place, size, sides, roofing(Roofing::Metal, size.z));
    }

    /// Шатёр со шпилем.
    fn spire(&mut self, place: IVec3, size: IVec3) {
        self.metal(place, size, HIPPED);
        let top = place + at(size.x / 2, size.y / 2, size.z);
        self.block(top - at(1, 1, 4), at(2, 2, 18), plain('d', 'q', 'K'));
        self.ball(top - at(3, 3, 0), at(6, 6, 6), plain('m', 'm', 'x'));
    }

    fn chimney(&mut self, place: IVec3, h: i32) {
        self.block(place, at(13, 13, h), |face, dot| match face {
            Face::East => shaded(brick(dot.y, dot.z)),
            _ => brick(dot.x, dot.z),
        });
        self.trim(place + at(-2, -2, h), at(17, 17, 4));
        self.block(place + at(2, 2, h + 4), at(9, 9, 1), plain('k', 'k', 'k'));
    }

    /// Круглый куст у стены.
    fn bush(&mut self, x: i32, y: i32, side: i32) {
        self.ball(at(x, y, -side / 4), at(side, side, side), leaves);
    }
}

fn wall(width: i32, height: i32) -> Facade {
    Facade::new(width, height)
}

fn palace() -> Model {
    let mut model = Model::default();
    main_house(&mut model);
    west_side(&mut model);
    portal(&mut model);
    east_side(&mut model);
    // Кусты вдоль цоколя, вход и окна подвала свободны.
    for (x, y, side) in [
        (66, 14, 22),
        (84, 10, 26),
        (128, 12, 24),
        (152, 8, 20),
        (168, 12, 26),
        (306, 0, 18),
        (322, -2, 22),
        (374, 0, 20),
        (400, 12, 24),
        (416, 14, 18),
    ] {
        model.bush(x, y, side);
    }
    model
}

/// Главный корпус в глубине: вальмовые крыши и трубы.
fn main_house(model: &mut Model) {
    let (w, d) = (404, 122);
    model.walls(at(14, 50, 0), at(w, d, 118), wall(w, 118), {
        let mut side = wall(d, 118);
        side.band(60);
        for x in [24, 62, 100] {
            side.window(x, 18, 18, 32);
            side.window(x, 72, 18, 28);
        }
        side
    });
    model.cornice(at(14, 50, 118), w, d);
    model.metal(at(10, 46, 122), at(w + 8, d + 8, 40), HIPPED);
    model.metal(at(158, 62, 122), at(150, 110, 56), HIPPED);
    for (x, y, z, h) in [
        (84, 122, 130, 48),
        (126, 72, 130, 44),
        (186, 142, 130, 58),
        (292, 138, 130, 56),
        (330, 76, 128, 46),
        (378, 104, 130, 40),
    ] {
        model.chimney(at(x, y, z), h);
    }
}

/// Башня с шатром, два щипца и стена со стрельчатыми окнами.
fn west_side(model: &mut Model) {
    let (w, d, h) = (60, 60, 138);
    let mut south = wall(w, h);
    south.window(30, 24, 22, 44);
    south.band(80);
    for x in [21, 39] {
        south.window(x, 92, 11, 22);
    }
    south.dentils(h - 8);
    let mut east = wall(d, h);
    east.band(80);
    east.dentils(h - 8);
    model.walls(at(0, 12, 0), at(w, d, h), south, east);
    model.battlement(at(0, 12, h), w, d);
    model.spire(at(6, 18, h + 5), at(w - 12, d - 12, 58));

    let (w, h) = (94, 84);
    let mut south = wall(w, h);
    for x in [24, 70] {
        south.window(x, 18, 19, 28);
        south.window(x, 58, 19, 25);
    }
    model.walls(at(60, 30, 0), at(w, 40, h), south, wall(40, h));
    for x in [60, 107] {
        // Белая кромка щипца — крыша чуть больше самого щипца.
        model.roof(
            at(x - 1, 26, h - 2),
            at(49, 60, 29),
            GABLED,
            |face, place| match face {
                Face::Slope(..) => roofing(Roofing::Metal, 29)(face, place),
                Face::South => 'w',
                _ => 'I',
            },
        );
        model.roof(
            at(x + 2, 25, h - 2),
            at(43, 5, 25),
            GABLED,
            |face, place| match face {
                Face::Slope(..) => 'I',
                _ => brick(place.x, place.z),
            },
        );
    }
    // Водосточная труба на стыке.
    for x in [60, 106, 151] {
        model.block(at(x, 27, 0), at(3, 3, h), plain('d', 'd', 'K'));
    }

    let (w, h) = (58, 134);
    let mut south = wall(w, h);
    for x in [16, 42] {
        south.lancet(x, 30, 14, 40);
        south.window(x, 88, 15, 26);
    }
    south.dentils(h - 8);
    model.walls(at(154, 24, 0), at(w, 60, h), south, wall(60, h));
    model.battlement(at(154, 24, h), w, 60);
}

/// Главная башня и крыльцо перед ней.
fn portal(model: &mut Model) {
    let (x, w, d, h) = (PALACE_AXIS - 42, 84, 72, 156);
    let mut south = wall(w, h);
    // Среднее окно выше боковых, белая рама поднимается ступенью.
    south.rect(42 - 12, 74, 25, 52, 'I');
    south.rect(42 - 12, 74, 1, 52, 'w');
    south.window(42, 86, 16, 34);
    for side in [16, 68] {
        south.window(side, 76, 16, 34);
    }
    south.dentils(h - 8);
    let mut east = wall(d, h);
    east.window(26, 84, 10, 46);
    east.dentils(h - 8);
    model.walls(at(x, 16, 0), at(w, d, h), south, east);
    model.battlement(at(x, 16, h), w, d);
    model.metal(at(x + 8, 24, h + 5), at(w - 16, d - 16, 34), HIPPED);

    // Крыльцо: арка, карниз и ступенчатый парапет.
    let (x, w, d, h) = (PALACE_AXIS - 38, 76, 18, 62);
    let mut south = wall(w, h);
    south.great_door(w / 2, 25, 48);
    model.walls(at(x, 2, 0), at(w, d, h), south, wall(d, h));
    model.trim(at(x - 2, 0, h), at(w + 4, d + 2, 5));
    for (from, up) in [(0, 5), (12, 9), (24, 14), (31, 20)] {
        let front = move |face, dot: IVec3| match face {
            Face::South if dot.z >= up - 3 => 'w',
            Face::South => brick(dot.x, dot.z),
            _ => trim(face, dot),
        };
        model.block(at(x + from, 1, h + 5), at(w - 2 * from, 6, up), front);
    }
    for i in [0, 62] {
        model.trim(at(x + i, 0, h + 10), at(14, 8, 7));
    }
    // Белые тумбы и ступени.
    for i in [-3, w - 9] {
        model.trim(at(x + i, -2, 0), at(12, 6, 14));
        model.trim(at(x + i + 2, -1, 14), at(8, 4, 30));
        model.trim(at(x + i, -2, 44), at(12, 6, 4));
    }
    for step in 0..3 {
        let size = at(w - 18 - step * 2, 12, 2);
        let place = at(x + 9 + step, -10 + step * 4, step * 2);
        model.block(place, size, plain('a', 'm', 'x'));
    }
}

/// Правое крыло, низкая пристройка и круглая башня за ними.
fn east_side(model: &mut Model) {
    let (x, w, d, h) = (324, 108, 140, 122);
    let mut south = wall(w, h);
    south.band(62);
    south.window(84, 74, 18, 30);
    south.window(30, 74, 18, 30);
    south.window(92, 18, 18, 32);
    south.dentils(h - 8);
    let mut east = wall(d, h);
    east.band(62);
    for x in [28, 70, 112] {
        east.window(x, 18, 20, 34);
        east.window(x, 72, 20, 32);
    }
    east.dentils(h - 8);
    model.walls(at(x, 28, 0), at(w, d, h), south, east);
    model.battlement(at(x, 28, h), w, d);
    model.metal(at(x + 9, 37, h + 5), at(w - 18, d - 18, 38), HIPPED);
    model.chimney(at(x + 14, 42, h + 6), 40);

    let (x, w, d, h) = (290, 82, 56, 66);
    let mut south = wall(w, h);
    for x in [22, 58] {
        south.window(x, 18, 18, 32);
    }
    let mut east = wall(d, h);
    east.window(26, 18, 18, 32);
    model.walls(at(x, 12, 0), at(w, d, h), south, east);
    model.battlement(at(x, 12, h), w, d);
    model.metal(at(x + 7, 19, h + 5), at(w - 14, d - 14, 26), HIPPED);

    round_tower(model, at(346, 90, 0), 76, 206);
}

fn round_tower(model: &mut Model, place: IVec3, side: i32, h: i32) {
    /// Место на окружности слева направо, в точках экрана.
    fn around(dot: IVec3, side: i32) -> i32 {
        dot.x + dot.y - side / 2
    }
    /// Тень густеет к правому краю.
    fn tone(face: Face, color: char) -> char {
        match face {
            Face::Round(out) if out.x > 0.75 => shaded(shaded(color)),
            Face::Round(out) if out.x > 0.15 => shaded(color),
            _ => color,
        }
    }
    let mut skin = wall(side, h);
    skin.lancet(side / 2 - 14, h - 56, 12, 34);
    skin.lancet(side / 2 + 20, h - 56, 12, 34);
    skin.band(h - 68);
    model.drum(place, at(side, side, h), move |face, dot| {
        tone(face, skin.at(around(dot, side), dot.z))
    });
    // Кирпичные зубчики держат широкий белый венец.
    let wide = side + 10;
    model.drum(
        place + at(-5, -5, h),
        at(wide, wide, 7),
        move |face, dot| {
            let along = around(dot, wide);
            tone(face, if along.rem_euclid(7) < 3 { 'B' } else { 'I' })
        },
    );
    let wider = side + 14;
    model.drum(
        place + at(-7, -7, h + 7),
        at(wider, wider, 12),
        move |face, dot| {
            let from = (dot - at(wider / 2, wider / 2, 0))
                .with_z(0)
                .length_squared();
            match face {
                Face::Top if from < (wider / 2 - 7).pow(2) => 'q',
                Face::Top => 'I',
                _ if dot.z == 0 => tone(face, 'B'),
                _ => tone(face, 'I'),
            }
        },
    );
    // Зубцы по кругу: направления заданы дробями, чтобы картинка была одинаковой везде.
    let radius = wider / 2 - 4;
    for (x, y) in [(100, 0), (92, 38), (71, 71), (38, 92)] {
        for (x, y) in [(x, y), (-y, x), (-x, -y), (y, -x)] {
            let middle = place
                + at(
                    side / 2 + x * radius / 100,
                    side / 2 + y * radius / 100,
                    h + 19,
                );
            model.trim(middle - at(5, 5, 0), at(10, 10, 10));
        }
    }
    let top = place + at(side / 2, side / 2, h + 19);
    model.block(top - at(1, 1, 0), at(2, 2, 44), plain('d', 'q', 'K'));
}

fn clock_tower() -> Model {
    let mut model = Model::default();
    let (side, h) = (46, 112);
    let mut south = wall(side, h);
    south.lancet(side / 2, 16, 14, 40);
    south.band(68);
    south.clock(side / 2, 91);
    let mut east = wall(side, h);
    east.lancet(side / 2, 16, 14, 40);
    east.band(68);
    east.clock(side / 2, 91);
    model.walls(at(0, 0, 0), at(side, side, h), south, east);
    model.cornice(at(0, 0, h), side, side);

    // Звонница: сквозь проёмы видно колокол.
    let (side, h) = (36, 40);
    let open = || {
        let mut facade = wall(side, h);
        facade.rect(0, 0, side, 10, 'I');
        facade.arch(side / 2, 8, 20, 28, |_, _| 'I');
        facade.arch(side / 2, 8, 16, 25, |_, _| '.');
        facade
    };
    let place = at(5, 5, 116);
    model.block(place + at(2, 2, 0), at(32, 32, 1), plain('B', 'B', 'B'));
    for (shift, size) in [
        (at(0, 0, 0), at(side, 2, h)),
        (at(0, side - 2, 0), at(side, 2, h)),
        (at(0, 0, 0), at(2, side, h)),
        (at(side - 2, 0, 0), at(2, side, h)),
    ] {
        let (south, east) = (open(), open());
        model.block(place + shift, size, move |face, dot| match face {
            Face::South => south.at(dot.x, dot.z),
            Face::East => shaded(east.at(dot.y, dot.z)),
            _ => 'x',
        });
    }
    let bell = |face, _| match face {
        Face::Round(out) if out.x > 0.3 => 'Y',
        Face::Round(_) => 'y',
        _ => 'Y',
    };
    model.drum(place + at(3, 3, 4), at(18, 18, 4), bell);
    model.drum(place + at(5, 5, 8), at(14, 14, 10), bell);
    model.battlement(place + at(0, 0, h), side, side);
    model.spire(place + at(6, 6, h + 5), at(side - 12, side - 12, 34));
    model
}

fn gate_tower() -> Model {
    let mut model = Model::default();
    let (side, h) = (46, 88);
    let face = || {
        let mut facade = wall(side, h);
        facade.lancet(side / 2, 18, 14, 40);
        facade.dentils(h - 8);
        facade
    };
    model.walls(at(0, 0, 0), at(side, side, h), face(), face());
    model.battlement(at(0, 0, h), side, side);
    model
}

/// Стена над проёмом шириной `w`: сам проём остаётся пустым.
fn gate_arch(w: i32, d: i32) -> Model {
    let mut model = Model::default();
    let h = 80;
    let mut south = wall(w, h);
    south.opening(w / 2, w / 2 - 6, GATE_VAULT);
    let mut north = wall(w, h);
    north.opening(w / 2, w / 2 - 6, GATE_VAULT);
    for (y, facade) in [(0, south), (d - 3, north)] {
        model.block(at(0, y, 0), at(w, 3, h), move |face, dot| match face {
            Face::South => facade.at(dot.x, dot.z),
            _ if dot.z < GATE_VAULT => '.',
            _ => 'Z',
        });
    }
    model.block(
        at(0, 3, GATE_VAULT + 6),
        at(w, d - 6, h - GATE_VAULT - 6),
        |_, dot| deck(dot),
    );
    model.trim(at(0, -2, h), at(w, d + 4, 4));
    // Волна белого парапета и фонарь на середине.
    for (from, up) in [(0, 4), (w / 6, 8), (w / 3, 13)] {
        model.trim(at(from, 0, h + 4), at(w - 2 * from, 6, up));
    }
    let top = at(w / 2, 3, h + 17);
    model.block(top - at(1, 1, 0), at(2, 2, 7), plain('K', 'K', 'k'));
    model.block(top + at(-4, -4, 7), at(8, 8, 11), |face, dot| match face {
        Face::South if (1..7).contains(&dot.x) => 'w',
        Face::East if (1..7).contains(&dot.y) => 'y',
        _ => 'K',
    });
    model.roof(
        top + at(-5, -5, 18),
        at(10, 10, 6),
        HIPPED,
        plain('d', 'd', 'K'),
    );
    model
}

/// Двухэтажный корпус с низкими крыльями по бокам.
fn wing() -> Model {
    let mut model = Model::default();
    for x in [0, 270] {
        let (w, d, h) = (98, 96, 54);
        let mut south = wall(w, h);
        for x in [20, 49, 78] {
            south.window(x, 16, 18, 27);
        }
        let mut east = wall(d, h);
        for x in [26, 68] {
            east.window(x, 16, 18, 27);
        }
        model.walls(at(x, 8, 0), at(w, d, h), south, east);
        model.cornice(at(x, 8, h), w, d);
        model.metal(at(x - 4, 4, h + 4), at(w + 8, d + 8, 30), HIPPED);
        model.chimney(at(x + 34, 60, h + 16), 36);
    }
    let (x, w, d, h) = (86, 196, 104, 96);
    let mut south = wall(w, h);
    south.band(50);
    for x in [20, 52, 144, 176] {
        south.window(x, 16, 18, 26);
        south.window(x, 60, 18, 25);
    }
    let mut east = wall(d, h);
    east.band(50);
    for x in [26, 76] {
        east.window(x, 60, 18, 25);
    }
    model.walls(at(x, 4, 0), at(w, d, h), south, east);
    model.cornice(at(x, 4, h), w, d);
    model.metal(at(x - 4, 0, h + 4), at(w + 8, d + 8, 42), HIPPED);
    for x in [118, 158, 206, 244] {
        model.chimney(at(x, 76, h + 12), 44);
    }
    let (w, d, h) = (48, 28, 122);
    let mut south = wall(w, h);
    south.door(w / 2, 2, 22, 44);
    south.window(w / 2, 68, 20, 30);
    south.dentils(h - 8);
    model.walls(at(160, -2, 0), at(w, d, h), south, wall(d, h));
    model.battlement(at(160, -2, h), w, d);
    model.block(at(166, -8, 0), at(36, 7, 3), plain('a', 'm', 'x'));
    model
}

/// Круглая чаша. На современной фотографии музея она занята цветником.
fn fountain(side: i32) -> Model {
    let mut model = Model::default();
    let round = |low: char, high: char| {
        move |face, dot: IVec3| match face {
            Face::Round(out) if out.x > 0.4 => shaded(low),
            Face::Round(_) if (dot.x + dot.y) % 11 == 0 => shaded(low),
            Face::Round(_) => low,
            _ => high,
        }
    };
    model.drum(at(4, 4, 0), at(side - 8, side - 8, 11), round('%', 'l'));
    model.drum(at(1, 1, 11), at(side - 2, side - 2, 4), round('I', 'w'));
    model.drum(at(8, 8, 14), at(side - 16, side - 16, 2), round('B', 'B'));
    // Ряды цветов: каждый — кочка листьев с яркой верхушкой.
    let middle = side / 2;
    for y in (12..side - 12).step_by(6) {
        for x in (12..side - 12).step_by(6) {
            let from = IVec2::new(x + 3 - middle, y + 3 - middle);
            if from.length_squared() > (middle - 12).pow(2) {
                continue;
            }
            let look = hash(0, 72, IVec2::new(x, y));
            let up = 3 + (look % 5) as i32 + (middle * middle - from.length_squared()) / 500;
            let bloom = ['r', 'o', 'y', 'w', 'p'][(look / 8 % 5) as usize];
            model.block(at(x, y, 15), at(6, 6, up), |face, dot| {
                match (face, (dot.x + dot.y + dot.z) % 3) {
                    (Face::East, _) => 'f',
                    (_, 0) => 'g',
                    _ => 'G',
                }
            });
            model.block(
                at(x + 1, y + 1, 15 + up),
                at(4, 4, 2),
                move |face, _| match face {
                    Face::East => shaded(bloom),
                    _ => bloom,
                },
            );
        }
    }
    model
}

/// Ограда усадьбы: каменный цоколь, кирпичные столбы и решётка с пиками. Тянется вдоль
/// длинной стороны `size`, на концах столбов нет. Квадратный кусок — угловой столб.
fn fence(size: IVec2) -> Model {
    let mut model = Model::default();
    if size.x == size.y {
        post(&mut model, IVec3::ZERO, size.x);
        return model;
    }
    let is_wide = size.x > size.y;
    let (long, thick) = (size.max_element(), size.min_element());
    // Место вдоль ограды, поперёк и вверх.
    let turn = |along: i32, across: i32, up: i32| match is_wide {
        true => at(along, across, up),
        false => at(across, along, up),
    };
    model.block(
        turn(0, 2, 0),
        turn(long, thick - 4, 9),
        |face, dot| match face {
            Face::Top => 'l',
            Face::South if (dot.x + dot.z / 5 * 8) % 16 == 0 || dot.z == 4 => 'd',
            Face::South => 'm',
            _ if (dot.y + dot.z / 5 * 8) % 16 == 0 || dot.z == 4 => 'K',
            _ => 'x',
        },
    );
    let gaps = (long / 72).max(1);
    let middle = move |index: i32| long * index / gaps;
    let bars = move |_: Face, dot: IVec3| {
        let along = if is_wide { dot.x } else { dot.y };
        // Вплотную к столбам пик нет.
        let is_free = (0..=gaps).all(|index| (along - middle(index)).abs() > thick / 2 + 2);
        match along % 6 {
            2 if is_free && dot.z >= 24 => 'y',
            2 if is_free => 'K',
            // Наконечник пики чуть шире прута.
            1 | 3 if is_free && dot.z == 24 => 'Y',
            _ if matches!(dot.z, 3 | 20) => 'K',
            _ => TRANSPARENT,
        }
    };
    model.block(turn(0, thick / 2, 9), turn(long, 1, 27), bars);
    for index in 1..gaps {
        post(&mut model, turn(middle(index) - thick / 2, 0, 0), thick);
    }
    model
}

/// Кирпичный столб ограды с белой шапкой и шаром.
fn post(model: &mut Model, place: IVec3, side: i32) {
    model.block(place, at(side, side, 40), |face, dot| match face {
        Face::East => shaded(brick(dot.y, dot.z)),
        _ => brick(dot.x, dot.z),
    });
    model.block(place + at(0, 0, 40), at(side, side, 3), trim);
    let ball = place + at(2, 2, 42);
    model.ball(ball, IVec3::splat(side - 4), |face, _| match face {
        Face::Round(out) if out.x > 0.2 => 'F',
        _ => 'w',
    });
}

/// Длинный кирпичный дом. Окна идут по обеим видимым сторонам, дверь — посередине длинной.
fn service(size: IVec2, floors: i32, kind: Roofing) -> Model {
    const FLOOR: i32 = 46;
    let mut model = Model::default();
    let (w, d) = (size.x - 8, size.y - 8);
    let h = 8 + FLOOR * floors;
    let is_wide = w > d;
    let facade = |width: i32, has_door: bool| {
        let mut facade = wall(width, h);
        let count = (width / 40).max(1) | i32::from(has_door);
        for floor in 0..floors {
            let up = 16 + FLOOR * floor;
            if floor > 0 {
                facade.band(up - 10);
            }
            for index in 0..count {
                let middle = width * (2 * index + 1) / (2 * count);
                if has_door && floor == 0 && index == count / 2 {
                    facade.door(middle, 2, 20, 42);
                } else {
                    facade.window(middle, up, 16, 25);
                }
            }
        }
        facade
    };
    model.walls(
        at(4, 4, 0),
        at(w, d, h),
        facade(w, is_wide),
        facade(d, !is_wide),
    );
    model.cornice(at(4, 4, h), w, d);
    let rise = size.min_element() * 2 / 5;
    let sides = if is_wide { RIDGED } else { GABLED };
    model.roof(
        at(0, 0, h + 4),
        size.extend(rise),
        sides,
        roofing(kind, rise),
    );
    let (long, across) = (size.max_element(), size.min_element());
    for part in [1, 3] {
        let along = long * part / 4 - 6;
        let place = match is_wide {
            true => at(along, across / 2 + 8, h + rise / 2),
            false => at(across / 2 - 20, along, h + rise / 2),
        };
        model.chimney(place, rise / 2 + 18);
    }
    let step = match is_wide {
        true => (at(w / 2 - 12, -2, 0), at(32, 7, 3)),
        false => (at(size.x - 5, d / 2 - 12, 0), at(7, 32, 3)),
    };
    model.block(step.0, step.1, plain('a', 'm', 'x'));
    model
}

/// Тон круглой стены: к правому краю темнее.
fn rounded(face: Face, color: char) -> char {
    match face {
        Face::Round(out) if out.x > 0.75 => shaded(shaded(color)),
        Face::Round(out) if out.x > 0.15 => shaded(color),
        _ => color,
    }
}

/// Круглая крыша из колец, которые кверху уже. `radius` даёт радиус кольца по его номеру.
fn rings(
    model: &mut Model,
    middle: IVec3,
    count: i32,
    radius: impl Fn(i32) -> i32,
    tones: [char; 4],
) {
    for index in 0..count {
        let radius = radius(index);
        let corner = middle + at(-radius, -radius, index * 2);
        model.drum(corner, at(radius * 2, radius * 2, 2), move |face, dot| {
            // Верх кольца — тоже скат: свет на нём зависит от стороны, а не от грани.
            let from = dot.truncate() - radius;
            let away = (from.x - from.y / 3) as f32 / radius.max(1) as f32;
            let speck = hash(0, 84, from.div_euclid(IVec2::splat(3))) % 100;
            let tone = (away + 1.0) * 1.9 + speck as f32 / 250.0 - 0.2;
            let tone = (tone.max(0.0) as usize).min(tones.len() - 1);
            match face {
                Face::Top => tones[tone],
                _ => tones[(tone + 1).min(tones.len() - 1)],
            }
        });
    }
}

/// Кирпичная водонапорная башня: ствол с узкими окнами, широкий бак и шатёр.
fn water_tower(side: i32) -> Model {
    let mut model = Model::default();
    let (inset, h, tank) = (10, 128, 46);
    let stem = side - 2 * inset;
    let mut skin = wall(stem * 2, h);
    for (x, y) in [(20, 24), (52, 62), (20, 86)] {
        skin.lancet(x, y, 10, 26);
    }
    skin.band(56);
    model.drum(at(inset, inset, 0), at(stem, stem, h), move |face, dot| {
        rounded(face, skin.at((dot.x + dot.y - stem / 2).max(0), dot.z))
    });
    model.drum(
        at(inset - 5, inset - 5, h),
        at(stem + 10, stem + 10, 6),
        |face, dot| {
            let along = dot.x + dot.y;
            rounded(face, if along % 8 < 4 { 'B' } else { 'I' })
        },
    );
    model.drum(at(0, 0, h + 6), at(side, side, tank), move |face, dot| {
        let along = dot.x + dot.y;
        let color = match dot.z {
            ..3 => 'I',
            _ if dot.z >= tank - 4 => 'I',
            12..32 if (along % 30 - 15).abs() < 5 => 'J',
            10..34 if (along % 30 - 15).abs() < 7 => 'I',
            _ => brick(along, dot.z),
        };
        rounded(face, color)
    });
    let middle = at(side / 2, side / 2, h + 6 + tank);
    let steps = side / 4;
    rings(
        &mut model,
        middle,
        steps,
        move |index| (side / 2 + 5) * (steps - index) / steps,
        ['i', 'm', 'x', 'd'],
    );
    let top = middle + at(0, 0, steps * 2);
    model.block(top - at(1, 1, 4), at(2, 2, 22), plain('d', 'q', 'K'));
    model.ball(top + at(-3, -3, 2), at(6, 6, 6), plain('y', 'y', 'Y'));
    model
}

/// Белая тумба с шаром: стоит на углах балюстрады и на концах перил.
fn pedestal(model: &mut Model, place: IVec3, side: i32) {
    model.trim(place, at(side, side, 20));
    model.trim(place + at(-1, -1, 20), at(side + 2, side + 2, 3));
    let ball = place + at(1, 1, 22);
    model.ball(ball, IVec3::splat(side - 2), |face, _| match face {
        Face::Round(out) if out.x > 0.2 => 'F',
        _ => 'w',
    });
}

/// Перила над обрывом: точёные столбики между тумбами.
fn balustrade(size: IVec2) -> Model {
    let mut model = Model::default();
    let is_wide = size.x > size.y;
    let (long, thick) = (size.max_element(), size.min_element());
    let turn = |along: i32, across: i32, up: i32| match is_wide {
        true => at(along, across, up),
        false => at(across, along, up),
    };
    model.trim(turn(0, 2, 0), turn(long, thick - 4, 4));
    let bars = move |_: Face, dot: IVec3| {
        let along = if is_wide { dot.x } else { dot.y };
        // Столбик шире посередине.
        match (along % 6, dot.z) {
            (1 | 2, _) | (3, 3..=6) if is_wide => 'I',
            (1 | 2, _) | (3, 3..=6) => 'F',
            _ => TRANSPARENT,
        }
    };
    model.block(turn(0, thick / 2, 4), turn(long, 1, 11), bars);
    model.trim(turn(0, 2, 15), turn(long, thick - 4, 3));
    let gaps = (long / 72).max(1);
    for index in 0..=gaps {
        let along = (long - thick) * index / gaps;
        pedestal(&mut model, turn(along, 0, 0), thick);
    }
    model
}

/// Перила лестницы: каждая ступенька перил на две ступени лестницы. Под ними та же лестница,
/// поэтому ниже неё ничего не рисуется.
fn rail(size: IVec2) -> Model {
    const RUN: i32 = 16;
    const UP: i32 = 14;
    let mut model = Model::default();
    let is_wide = size.x > size.y;
    let (long, thick) = (size.max_element(), size.min_element());
    let foot = -long / 2;
    for index in 0..long / RUN {
        let (from, top) = (index * RUN, UP - index * RUN / 2);
        let low = if is_wide { foot } else { top - UP - RUN / 2 };
        let place = if is_wide {
            at(from, 0, low)
        } else {
            at(0, from, low)
        };
        let block = if is_wide {
            at(RUN, thick, top - low)
        } else {
            at(thick, RUN, top - low)
        };
        model.block(place, block, move |face, dot| {
            let up = dot.z + low;
            let is_cap = up >= top - 4;
            match face {
                Face::Top => 'w',
                _ if !is_wide && up < -(from + dot.y) / 2 => TRANSPARENT,
                Face::South if is_cap => 'I',
                _ if is_cap => 'F',
                Face::South => brick(from + dot.x, dot.z),
                _ if is_wide => shaded(brick(dot.y, dot.z)),
                _ => shaded(brick(from + dot.y, up - foot)),
            }
        });
    }
    // Тумба внизу стоит на нижней площадке.
    let end = if is_wide {
        at(long - thick, 0, foot)
    } else {
        at(0, long - thick, foot + thick / 2)
    };
    pedestal(&mut model, end, thick);
    model
}
