//! Земля чанка в варианте 2: вдвое плотнее, с уступом под дёрном, пеной и мелководьем.
//!
//! Местность берётся из того же [`Terrain`], по которому считаются следы и волны,
//! поэтому граница на картинке и в игре одна. Здесь она только сглаживается.
//! Внутри файла ось Y направлена вниз, как у картинки.

use std::sync::LazyLock;

use bevy::math::{IVec2, Vec2};

use super::{
    TILE_SIZE,
    map::{Chunk, Ground},
    noise::{chance, hash},
    terrain::{CLIFF_HEIGHT, MARGIN, Material, SIDE, Terrain},
};
use crate::art::{
    cliff,
    ground::blades,
    painted::{
        DETAIL, LEAVES, Rgb,
        ground::{
            CLIFF, FOAM, FORD, GRASS, GRAVEL, PATH, SAND, SIDE as SWATCH_SIDE, SWATCHES, Swatch,
            WATER, noise,
        },
        rgba,
    },
    pixels::PixelSheet,
};

const ZOOM: i32 = DETAIL as i32;
/// Сторона картинки чанка.
const WIDTH: i32 = SIDE * ZOOM;
/// Полоса соседних чанков вокруг: крайняя точка `Terrain` нужна для сглаживания.
const BORDER: i32 = (MARGIN - 1) * ZOOM;
const FULL: i32 = WIDTH + 2 * BORDER;
/// Дальше этого расстояния до берега вода одинаковая.
const FAR: u8 = 22;
/// Травинки стоят над тропой снизу и свисают на неё сверху.
const BLADES_UP: i32 = 8;
const BLADES_DOWN: i32 = 4;
/// Ширина каменного края вокруг дёрна наверху скалы, в точках.
const RIM: i32 = 9;
/// Дёрн свисает с обрыва.
const OVERHANG: i32 = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Path,
    Gravel,
    Grass,
    Sand,
    Water,
    Ford,
    Rock,
    Cliff,
}

impl Kind {
    fn is_land(self) -> bool {
        !matches!(self, Self::Water | Self::Ford)
    }

    fn is_rock(self) -> bool {
        matches!(self, Self::Rock | Self::Cliff)
    }
}

/// Местность каждой точки картинки и вокруг неё.
struct Ground2x<'a> {
    terrain: &'a Terrain,
    /// Место левой верхней точки картинки в мире.
    corner: IVec2,
    kinds: Vec<Kind>,
    /// Сколько точек вверх и вниз до дёрна.
    grass_above: Vec<u8>,
    grass_below: Vec<u8>,
    /// На сколько ступеней темнее точки в тени скал. Пусто, если скал нет.
    shades: Vec<u8>,
    /// Сколько точек от воды до берега и от песка до воды. Пусто, если воды нет.
    to_edge: Vec<u8>,
}

/// Две картинки, если на чанке есть вода, иначе одна.
pub fn paint(terrain: &Terrain, chunk: &Chunk) -> Vec<PixelSheet> {
    let ground = Ground2x::new(terrain);
    let square = || (0..WIDTH * WIDTH).map(|index| IVec2::new(index % WIDTH, index / WIDTH));
    let mut first: Vec<Rgb> = square().map(|at| ground.color(at)).collect();
    let mut frames = Vec::new();
    if terrain.has_water() {
        // Во втором кадре меняется только вода.
        let mut second = first.clone();
        for (at, dot) in square().zip(&mut second) {
            if !ground.at(at).is_land() {
                *dot = ground.water(at, ground.corner + at, 1);
            }
        }
        frames.push(second);
    }
    draw_details(chunk, &mut first);
    if let Some(second) = frames.first_mut() {
        draw_details(chunk, second);
    }
    frames.insert(0, first);
    frames
        .into_iter()
        .map(|dots| PixelSheet {
            width: WIDTH as usize,
            height: WIDTH as usize,
            rgba: dots.into_iter().flat_map(rgba).collect(),
        })
        .collect()
}

fn place(at: IVec2) -> usize {
    let at = at + BORDER;
    (at.y * FULL + at.x) as usize
}

impl<'a> Ground2x<'a> {
    fn new(terrain: &'a Terrain) -> Self {
        let kinds = smoothed(terrain);
        let corner = IVec2::new(terrain.corner.x, -(terrain.corner.y + SIDE)) * ZOOM;
        let to_edge = if terrain.has_water() {
            distances(&kinds)
        } else {
            Vec::new()
        };
        Self {
            terrain,
            corner,
            grass_above: far_from(&kinds, |kind| kind == Kind::Grass, false),
            grass_below: far_from(&kinds, |kind| kind == Kind::Grass, true),
            shades: if terrain.has_rocks() {
                shades(&kinds)
            } else {
                Vec::new()
            },
            kinds,
            to_edge,
        }
    }

    #[inline]
    fn at(&self, at: IVec2) -> Kind {
        self.kinds[place(at)]
    }

    fn color(&self, at: IVec2) -> Rgb {
        let world = self.corner + at;
        match self.at(at) {
            Kind::Grass => self.grass(at, world),
            Kind::Gravel => self.bare(at, world, &SWATCHES.gravel, &GRAVEL),
            Kind::Path => self.bare(at, world, &SWATCHES.path, &PATH),
            Kind::Sand => self.bare(at, world, &SWATCHES.sand, &SAND),
            Kind::Water | Kind::Ford => self.water(at, world, 0),
            Kind::Rock => self.plateau(at, world),
            Kind::Cliff => self.cliff(at, world),
        }
    }

    /// На сколько ступеней темнее точка в тени скалы.
    fn shade(&self, at: IVec2) -> i32 {
        let shade = self.shades.get(place(at));
        shade.map_or(0, |shade| i32::from(*shade))
    }

    /// Верх скалы: дёрн, по краю светлые камни, к обрыву дёрн свисает.
    fn plateau(&self, at: IVec2, world: IVec2) -> Rgb {
        if self
            .first(at, IVec2::Y, 4, |kind| kind == Kind::Cliff)
            .is_some()
        {
            return GRASS[5];
        }
        let is_out = |kind: Kind| !kind.is_rock();
        let edge = [-IVec2::Y, IVec2::X, -IVec2::X]
            .into_iter()
            .filter_map(|step| self.first(at, step, RIM + 3, is_out))
            .min();
        // Камни выходят наружу местами, между ними дёрн доходит до самого края.
        let wide = shore(world).rim;
        let tone = SWATCHES.grass.at(world);
        match edge {
            Some(1) => CLIFF[0],
            Some(far) if far <= wide.min(RIM) => color(&CLIFF, cliff::tone(world) + 1),
            Some(far) if wide > 1 && far <= wide.min(RIM) + 2 => GRASS[1],
            Some(..=4) => color(&GRASS, tone + 1),
            _ => color(&GRASS, tone),
        }
    }

    /// Обрыв: каменная кладка, сверху травинки, снизу тень и трава подножия.
    fn cliff(&self, at: IVec2, world: IVec2) -> Rgb {
        let below = i32::from(self.grass_below[place(at)]);
        if below <= BLADES_UP {
            let up = blades(world, BLADES_UP);
            if below <= up {
                return color(&GRASS, 1 + (3 * below + up - 1) / up);
            }
        }
        // Нижние точки картинки: одна точка мира — две точки картинки.
        let local = IVec2::new(at.x.div_euclid(ZOOM), SIDE - 1 - at.y.div_euclid(ZOOM));
        let high = self.terrain.above_foot(local) * ZOOM;
        let from_top = CLIFF_HEIGHT * ZOOM - high;
        // Дёрн свисает только у верхнего края, если над обрывом есть плато.
        let mut under_turf = false;
        if from_top <= OVERHANG + 5 {
            let up = self.first(at, -IVec2::Y, OVERHANG + 6, |kind| kind != Kind::Cliff);
            let has_turf = up.is_some_and(|up| self.at(at - IVec2::Y * up) == Kind::Rock);
            let hang = 2 + blades(world + IVec2::X * 32, OVERHANG);
            if has_turf && from_top <= hang {
                return color(&GRASS, if from_top + 2 > hang { 2 } else { 4 });
            }
            under_turf = has_turf && from_top <= hang + 3;
        }
        let is_out = |kind: Kind| !kind.is_rock();
        if is_out(self.at(at + IVec2::X)) || is_out(self.at(at - IVec2::X)) || high <= 2 {
            return CLIFF[0];
        }
        let mut tone = cliff::tone(world);
        if under_turf {
            tone -= 2;
        }
        // Верхние камни на свету, нижние уходят в тень.
        tone += match high {
            ..=6 => -2,
            7..=22 => -1,
            23..=46 => 0,
            _ => 1,
        };
        // Правый бок отвёрнут от света.
        if self.first(at, IVec2::X, 7, is_out).is_some() {
            tone -= 1;
        }
        color(&CLIFF, tone)
    }

    /// Сколько точек до другой местности в сторону `step`, если она не дальше `reach`.
    fn first(
        &self,
        at: IVec2,
        step: IVec2,
        reach: i32,
        wanted: impl Fn(Kind) -> bool,
    ) -> Option<i32> {
        (1..=reach).find(|far| wanted(self.at(at + step * *far)))
    }

    fn grass(&self, at: IVec2, world: IVec2) -> Rgb {
        let is_edge = |kind| kind != Kind::Grass;
        let tone = SWATCHES.grass.at(world) - self.shade(at);
        // Нижний край дёрна свисает светлой бахромой, верхний в тени.
        if let Some(down) = self.first(at, IVec2::Y, 5, is_edge) {
            let lit = [5, 6, 5, 4, 4][(down - 1) as usize];
            let ragged = chance(0, 260, IVec2::new(world.x & 255, 0)) < 0.6;
            return GRASS[if ragged { lit } else { lit - 1 } as usize];
        }
        let is_side = is_edge(self.at(at + IVec2::X)) || is_edge(self.at(at - IVec2::X));
        color(&GRASS, if is_side { tone - 1 } else { tone })
    }

    /// Травинка соседнего дёрна, которая закрывает эту точку: ступень от корня к кончику.
    fn blade(&self, at: IVec2, world: IVec2) -> Option<i32> {
        let (above, below) = (self.grass_above[place(at)], self.grass_below[place(at)]);
        if i32::from(below) <= BLADES_UP {
            let up = blades(world, BLADES_UP);
            if i32::from(below) <= up {
                return Some(2 + (3 * i32::from(below) + up - 1) / up);
            }
        }
        let hangs = i32::from(above) <= BLADES_DOWN
            && i32::from(above) <= blades(world + IVec2::X * 64, BLADES_DOWN);
        hangs.then_some(4 - i32::from(above) / 2)
    }

    /// Тропа или песок: травинки, под ними уступ и тень дёрна, у воды мокрая полоса.
    fn bare(&self, at: IVec2, world: IVec2, swatch: &Swatch, ramp: &[Rgb]) -> Rgb {
        if let Some(blade) = self.blade(at, world) {
            return color(&GRASS, blade);
        }
        let mut tone = swatch.at(world) - self.shade(at);
        match self.grass_above[place(at)] {
            ..=4 => return ramp[0],
            5..=7 => return ramp[1],
            8..=12 => tone -= 1,
            _ => {}
        }
        let is_grass = |kind| kind == Kind::Grass;
        if is_grass(self.at(at + IVec2::X)) || is_grass(self.at(at - IVec2::X)) {
            tone -= 2;
        }
        if self.at(at) == Kind::Sand && !self.to_edge.is_empty() {
            match i32::from(self.to_edge[place(at)]) + shore(world).wet {
                0..5 => tone -= 3,
                5..10 => tone -= 2,
                10..15 => tone -= 1,
                _ => {}
            }
        }
        color(ramp, tone.max(1))
    }

    fn water(&self, at: IVec2, world: IVec2, frame: usize) -> Rgb {
        let edge = i32::from(self.to_edge[place(at)]);
        let mut tone = SWATCHES.water[frame].at(world) - self.shade(at);
        // Брод виден по светлому дну, к глубине он темнеет.
        if self.at(at) == Kind::Ford {
            let sides = [IVec2::X, IVec2::Y, -IVec2::X, -IVec2::Y];
            let is_deep = |kind| kind == Kind::Water;
            let near_deep = sides
                .iter()
                .any(|step| self.first(at, *step, 5, is_deep).is_some());
            tone += if near_deep { 1 } else { 2 };
        }
        if edge >= i32::from(FAR) {
            return color(&WATER, tone);
        }
        // Пена повторяет берег: близко почти сплошная линия, дальше рваная.
        let shore = shore(world);
        let (near, far) = (shore.near + frame as i32, shore.far - frame as i32);
        match edge {
            edge if edge == near => {
                if shore.is_thin {
                    WATER[6]
                } else {
                    FOAM
                }
            }
            edge if edge < near => WATER[5],
            edge if edge == far && shore.has_second => WATER[7],
            edge if edge < far => color(&WATER, tone + 2),
            _ => color(&WATER, tone + 1),
        }
    }
}

/// Как изгибаются линии у берега и у края плато в этой точке мира.
#[derive(Clone, Copy)]
struct Shore {
    /// Где линии пены, в точках от берега.
    near: i32,
    far: i32,
    is_thin: bool,
    has_second: bool,
    /// Насколько ближе к воде кончается мокрый песок.
    wet: i32,
    /// Ширина камней по краю плато.
    rim: i32,
}

/// Считается один раз: шум на каждую точку берега был бы заметен рывком.
static SHORES: LazyLock<Vec<Shore>> = LazyLock::new(|| {
    (0..SWATCH_SIDE * SWATCH_SIDE)
        .map(|index| IVec2::new(index % SWATCH_SIDE, index / SWATCH_SIDE))
        .map(|at| {
            let wave = |salt, spot| noise(salt, at, IVec2::splat(spot));
            Shore {
                near: 3 + (3.0 * wave(264, 32)) as i32,
                far: 11 + (7.0 * wave(265, 64)) as i32,
                is_thin: wave(266, 16) < 0.3,
                has_second: wave(267, 16) > 0.44,
                wet: (4.0 * wave(261, 16)) as i32,
                rim: (2.6 * RIM as f32 * (wave(262, 32) - 0.42)) as i32,
            }
        })
        .collect()
});

fn shore(world: IVec2) -> Shore {
    let at = world & (SWATCH_SIDE - 1);
    SHORES[(at.y * SWATCH_SIDE + at.x) as usize]
}

/// Считает образцы заранее: при первом чанке был бы рывок.
pub fn prepare() {
    LazyLock::force(&SWATCHES);
    LazyLock::force(&SHORES);
    cliff::prepare();
}

/// Сколько точек вверх или вниз до ближайшей местности `wanted`, не больше 255.
fn far_from(kinds: &[Kind], wanted: impl Fn(Kind) -> bool, down: bool) -> Vec<u8> {
    let full = FULL as usize;
    let mut far = vec![u8::MAX; kinds.len()];
    let mut line = vec![u8::MAX; full];
    for row in 0..full {
        let row = if down { full - 1 - row } else { row };
        let start = row * full;
        for ((steps, kind), dot) in line
            .iter_mut()
            .zip(&kinds[start..])
            .zip(&mut far[start..start + full])
        {
            *steps = if wanted(*kind) {
                0
            } else {
                steps.saturating_add(1)
            };
            *dot = *steps;
        }
    }
    far
}

/// Тень скал: под обрывом и справа от него, свет падает сверху слева.
fn shades(kinds: &[Kind]) -> Vec<u8> {
    let mut beside = u8::MAX;
    far_from(kinds, Kind::is_rock, false)
        .into_iter()
        .zip(kinds)
        .enumerate()
        .map(|(index, (under, kind))| {
            if index.is_multiple_of(FULL as usize) {
                beside = u8::MAX;
            }
            beside = if kind.is_rock() {
                0
            } else {
                beside.saturating_add(1)
            };
            match (under, beside) {
                (1..=5, _) => 2,
                (6..=12, _) | (_, 1..=10) => 1,
                _ => 0,
            }
        })
        .collect()
}

fn color(ramp: &[Rgb], tone: i32) -> Rgb {
    ramp[(tone.max(0) as usize).min(ramp.len() - 1)]
}

/// Удваивает местность и срезает лесенки на косых границах.
fn smoothed(terrain: &Terrain) -> Vec<Kind> {
    let kind = |x: i32, y: i32| match terrain.material(IVec2::new(x, SIDE - 1 - y)) {
        Material::Path => Kind::Path,
        Material::Gravel => Kind::Gravel,
        Material::Grass => Kind::Grass,
        Material::Sand => Kind::Sand,
        Material::Water => Kind::Water,
        Material::Ford => Kind::Ford,
        Material::Rock => Kind::Rock,
        Material::Cliff => Kind::Cliff,
    };
    let mut kinds = vec![Kind::Grass; (FULL * FULL) as usize];
    for y in -(MARGIN - 1)..SIDE + MARGIN - 1 {
        for x in -(MARGIN - 1)..SIDE + MARGIN - 1 {
            let own = kind(x, y);
            let (up, down) = (kind(x, y - 1), kind(x, y + 1));
            let (left, right) = (kind(x - 1, y), kind(x + 1, y));
            let is_corner = up != down && left != right;
            for (dx, dy, a, b) in [
                (0, 0, up, left),
                (1, 0, up, right),
                (0, 1, down, left),
                (1, 1, down, right),
            ] {
                let new = if is_corner && a == b { a } else { own };
                kinds[place(IVec2::new(x, y) * ZOOM + IVec2::new(dx, dy))] = new;
            }
        }
    }
    kinds
}

/// Расстояние от воды до суши и от суши до воды в два прохода, не дальше `FAR`.
/// Брод — тоже вода, а скала — берег.
fn distances(kinds: &[Kind]) -> Vec<u8> {
    let start = FAR * 3 + 2;
    let is_land: Vec<_> = kinds.iter().map(|kind| kind.is_land()).collect();
    let mut far = vec![start; kinds.len()];
    // Прямой шаг — три трети точки, шаг наискось — четыре. Крайние точки не нужны.
    let full = FULL as usize;
    let steps = [(1, 3), (full, 3), (full + 1, 4), (full - 1, 4)];
    let inner = |row: usize| row * full + 1..(row + 1) * full - 1;
    let mut visit = |index: usize, neighbour: &dyn Fn(usize) -> usize| {
        let own = is_land[index];
        let mut best = far[index];
        for (step, long) in steps {
            let near = neighbour(step);
            let from = if is_land[near] == own { far[near] } else { 0 };
            best = best.min(from + long);
        }
        far[index] = best;
    };
    for index in (1..full - 1).flat_map(inner) {
        visit(index, &|step| index - step);
    }
    for index in (1..full - 1).flat_map(inner).rev() {
        visit(index, &|step| index + step);
    }
    far.into_iter().map(|thirds| (thirds + 1) / 3).collect()
}

/// Высокая трава, цветы, ракушки и камни брода: в варианте 1 это тайлы, а здесь часть картинки.
fn draw_details(chunk: &Chunk, dots: &mut [Rgb]) {
    const SIDE_OF_TILE: i32 = TILE_SIZE as i32 * ZOOM;
    for (local, cell) in chunk.cells() {
        let corner = IVec2::new(local.x * SIDE_OF_TILE, WIDTH - (local.y + 1) * SIDE_OF_TILE);
        let mut put = |x: i32, y: i32, color: Rgb| {
            if (0..SIDE_OF_TILE).contains(&x) && (0..SIDE_OF_TILE).contains(&y) {
                let at = corner + IVec2::new(x, y);
                dots[(at.y * WIDTH + at.x) as usize] = color;
            }
        };
        let look = hash(0, 270, local);
        match cell.ground {
            Ground::TallGrass => {
                for (index, center) in [(8, 13), (22, 18), (11, 28)].into_iter().enumerate() {
                    draw_tuft(&mut put, look + index as u32, center.into());
                }
            }
            Ground::Flowers => {
                for (index, center) in [(8, 9), (22, 14), (6, 25), (23, 28)]
                    .into_iter()
                    .enumerate()
                {
                    draw_flower(&mut put, look + index as u32, center.into());
                }
            }
            Ground::Ford => {
                for index in 0..SIDE_OF_TILE * SIDE_OF_TILE {
                    let at = IVec2::new(index % SIDE_OF_TILE, index / SIDE_OF_TILE);
                    if let Some(tone) = cliff::ford_stone(look, at) {
                        put(at.x, at.y, FORD[tone as usize]);
                    }
                }
            }
            Ground::Shells => {
                draw_shell(&mut put, IVec2::new(8, 9));
                draw_starfish(&mut put, IVec2::new(22, 22));
            }
            _ => {}
        }
    }
}

/// Куст травинок веером. `root` — середина основания.
fn draw_tuft(put: &mut impl FnMut(i32, i32, Rgb), seed: u32, root: IVec2) {
    for blade in -4..=4_i32 {
        let tall = 5 + (6.0 * chance(seed, 271, IVec2::new(blade, 0))) as i32 - blade.abs() / 2;
        for up in 0..tall {
            let bend = blade * up / 7;
            let light = match up {
                0 => 1,
                up if up + 2 >= tall => 6,
                up if up * 2 > tall => 5,
                _ => 3 + i32::from(blade < 0),
            };
            put(root.x + blade + bend, root.y - up, GRASS[light as usize]);
        }
    }
    for x in -4..=5 {
        put(root.x + x, root.y + 1, GRASS[1]);
    }
}

fn draw_flower(put: &mut impl FnMut(i32, i32, Rgb), seed: u32, head: IVec2) {
    const PETALS: [[Rgb; 2]; 3] = [
        [0xfff4e2, 0xd9b9b4],
        [0xf6b3bf, 0xc87590],
        [0xcfc6f2, 0x8f83c4],
    ];
    let [light, dark] = PETALS[(chance(seed, 272, IVec2::ZERO) * 3.0) as usize];
    for down in 1..7 {
        put(head.x, head.y + down, LEAVES[if down > 4 { 2 } else { 4 }]);
    }
    for (x, y, color) in [(-2, 4, 4), (-1, 5, 3), (1, 5, 4), (2, 3, 5), (2, 4, 4)] {
        put(head.x + x, head.y + y, LEAVES[color]);
    }
    for (x, y, color) in [
        (0, -2, light),
        (-2, 0, light),
        (2, 0, dark),
        (0, 2, dark),
        (-1, -1, light),
        (1, -1, light),
        (-1, 1, dark),
        (1, 1, dark),
        (-1, 0, light),
        (1, 0, light),
        (0, -1, light),
        (0, 1, light),
        (0, 0, 0xf2b63c),
    ] {
        put(head.x + x, head.y + y, color);
    }
}

/// Гребешок: рёбра веером от замка.
fn draw_shell(put: &mut impl FnMut(i32, i32, Rgb), center: IVec2) {
    const RAMP: [Rgb; 4] = [0x7a4450, 0xc77f86, 0xf0b4ae, 0xffe6d6];
    for y in -5..=5 {
        for x in -6..=6 {
            let from_hinge = Vec2::new(x as f32, y as f32 - 4.0);
            let far = from_hinge.length();
            if far > 9.3 || from_hinge.y > -from_hinge.x.abs() * 0.75 + 0.8 {
                continue;
            }
            let rib = ((from_hinge.to_angle() * 6.0).sin() > 0.0) as usize;
            let step = if far > 8.2 {
                0
            } else {
                2 + rib - usize::from(x > 3)
            };
            put(center.x + x, center.y + y, RAMP[step]);
        }
    }
}

fn draw_starfish(put: &mut impl FnMut(i32, i32, Rgb), center: IVec2) {
    const RAMP: [Rgb; 4] = [0x7c3224, 0xc8613a, 0xee9455, 0xffcf8c];
    for y in -7..=7 {
        for x in -7..=7 {
            let out = Vec2::new(x as f32, y as f32);
            // Пять лучей: край тем дальше, чем ближе угол к середине луча.
            let turn = (out.to_angle() + 0.3) * 5.0 / std::f32::consts::TAU;
            let from_ray = (turn - turn.round()).abs() * 2.0;
            let reach = 7.4 - 5.0 * from_ray.powf(0.6);
            let step = match out.length() - reach {
                gap if gap > 0.6 => continue,
                gap if gap > -0.5 => 0,
                _ if from_ray < 0.22 && (x + y) % 2 == 0 => 3,
                _ if x + y > 2 => 1,
                _ => 2,
            };
            put(center.x + x, center.y + y, RAMP[step]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::CHUNK_SIZE;

    fn motley(tile: IVec2) -> Ground {
        [
            Ground::Grass,
            Ground::Path,
            Ground::Sand,
            Ground::Water,
            Ground::Ford,
            Ground::Rock,
        ][hash(1, 1, tile) as usize % 6]
    }

    #[test]
    fn center_of_a_tile_keeps_its_own_ground() {
        let terrain = Terrain::new(IVec2::new(-3, 2), motley);
        let ground = Ground2x::new(&terrain);
        for index in 0..CHUNK_SIZE * CHUNK_SIZE {
            let tile = IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE);
            let side = TILE_SIZE as i32 * ZOOM;
            let up = tile * side + side / 2;
            let kind = ground.at(IVec2::new(up.x, WIDTH - 1 - up.y));
            let wanted = motley(IVec2::new(-3, 2) * CHUNK_SIZE + tile);
            let same = match wanted {
                Ground::Grass => Kind::Grass,
                Ground::Path => Kind::Path,
                Ground::Sand => Kind::Sand,
                Ground::Water => Kind::Water,
                Ground::Ford => Kind::Ford,
                _ => Kind::Rock,
            };
            let kind = if kind.is_rock() { Kind::Rock } else { kind };
            assert_eq!(kind, same, "{tile}");
        }
    }

    #[test]
    fn neighbour_chunks_agree_on_their_border() {
        let left = Terrain::new(IVec2::new(-1, 0), motley);
        let left = Ground2x::new(&left);
        for (coord, step) in [(IVec2::ZERO, IVec2::X), (IVec2::new(-1, -1), IVec2::Y)] {
            let other = Terrain::new(coord, motley);
            let other = Ground2x::new(&other);
            for along in 0..WIDTH {
                for across in 0..2 {
                    let there = step * across + step.yx() * along;
                    assert_eq!(left.at(there + step * WIDTH), other.at(there));
                    let (a, b) = (place(there + step * WIDTH), place(there));
                    assert_eq!(left.to_edge[a], other.to_edge[b], "{there}");
                }
            }
        }
    }

    use bevy::math::Vec2Swizzles as _;
}
