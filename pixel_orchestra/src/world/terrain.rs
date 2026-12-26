//! Земля чанка одной картинкой: границы местностей плавные, а не по клеткам.
//!
//! Цвет пикселя берётся из образца той местности, которой вокруг больше. Точка перед этим
//! сдвигается шумом, но не дальше `MAX_SHIFT`, поэтому середина клетки всегда своя
//! и видимая вода совпадает с непроходимой.

use std::sync::LazyLock;

use bevy::math::{IVec2, Vec2};

use super::map::{CHUNK_SIZE, Ground, TILE_SIZE};
use crate::art::{
    cliff,
    ground::{SWATCH_SIZE, Swatch, blades, pixel, tiled_noise},
    palette,
    pixels::PixelSheet,
};

const TILE: i32 = TILE_SIZE as i32;
/// Сторона картинки чанка в пикселях.
pub(super) const SIDE: i32 = CHUNK_SIZE * TILE;
/// На сколько пикселей шум изгибает границу.
const MAX_SHIFT: f32 = 3.0;
/// Каймы у границ смотрят на столько пикселей вокруг, в том числе в соседний чанк.
/// Больше всего нужно пене в `painted_land`. Вместе с `MAX_SHIFT` это не больше клетки.
pub(super) const MARGIN: i32 = 13;
/// Насколько травинки заходят на тропу или песок: стоят снизу и свисают сверху.
const BLADES_UP: i32 = 4;
const BLADES_DOWN: i32 = 2;
/// Сколько клеток соседних чанков влияет на картинку. Больше всего нужно обрыву:
/// его подошва бывает ниже нижней каймы.
const RING: i32 = 5;
const RING_SIDE: i32 = CHUNK_SIZE + 2 * RING;

/// Что нарисовано на земле. При равенстве побеждает первый.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Path,
    Gravel,
    Grass,
    Sand,
    Water,
    Ford,
    /// Верх скалы: дёрн с каменным краем.
    Rock,
    /// Обрыв под южным краем скалы. Клетки такой нет, его находит `Terrain`.
    Cliff,
}

/// Из чего бывают клетки.
const MATERIALS: [Material; 7] = [
    Material::Path,
    Material::Gravel,
    Material::Grass,
    Material::Sand,
    Material::Water,
    Material::Ford,
    Material::Rock,
];

impl Material {
    fn of(ground: Ground) -> Self {
        match ground {
            Ground::Grass | Ground::TallGrass | Ground::Flowers => Self::Grass,
            Ground::Path => Self::Path,
            Ground::Gravel => Self::Gravel,
            Ground::Sand | Ground::Shells => Self::Sand,
            Ground::Water => Self::Water,
            Ground::Ford => Self::Ford,
            Ground::Rock => Self::Rock,
        }
    }
}

/// Какая местность в каждом пикселе чанка и в полосе `MARGIN` вокруг него.
pub struct Terrain {
    /// Левый нижний пиксель чанка в мире.
    pub(super) corner: IVec2,
    materials: Vec<Material>,
    /// Сколько пикселей от песка до моря, только внутри чанка. Пусто, если моря рядом нет.
    shore: Vec<u8>,
    /// На сколько пикселей точка обрыва выше его подошвы. Место то же, что в `materials`,
    /// вне обрыва ноль. Пусто, если скал рядом нет.
    cliffs: Vec<u8>,
}

/// Высота обрыва в пикселях.
pub const CLIFF_HEIGHT: i32 = 35;

/// Дальше этого от моря песок считается сухим.
const FAR_FROM_SEA: u8 = 32;

impl Terrain {
    /// `ground` получает координаты тайла мира, в том числе из соседних чанков.
    pub fn new(coord: IVec2, ground: impl Fn(IVec2) -> Ground) -> Self {
        let origin = coord * CHUNK_SIZE;
        let cells: Vec<_> = (0..RING_SIDE * RING_SIDE)
            .map(|index| IVec2::new(index % RING_SIDE, index / RING_SIDE) - RING)
            .map(|local| Material::of(ground(origin + local)))
            .collect();

        let width = SIDE + 2 * MARGIN;
        let own = |local: IVec2| {
            let shift = wobble(origin * TILE + local);
            strongest(&cells, local.as_vec2() + 0.5 + shift)
        };
        let mut materials: Vec<_> = (0..width * width)
            .map(|index| own(IVec2::new(index % width, index / width) - MARGIN))
            .collect();
        let cliffs = if cells.contains(&Material::Rock) {
            find_cliffs(&mut materials, own)
        } else {
            Vec::new()
        };
        let mut terrain = Self {
            corner: origin * TILE,
            materials,
            shore: Vec::new(),
            cliffs,
        };
        if cells.contains(&Material::Water) {
            terrain.shore = (0..SIDE * SIDE)
                .map(|index| IVec2::new(index % SIDE, index / SIDE))
                .map(|local| match terrain.material(local) {
                    Material::Sand => {
                        let point = local.as_vec2() + 0.5 + wobble(terrain.corner + local);
                        distance_to_sea(&cells, point)
                    }
                    _ => FAR_FROM_SEA,
                })
                .collect();
        }
        terrain
    }

    /// Есть ли здесь вода, в том числе мелкая у брода.
    pub fn has_water(&self) -> bool {
        let mut materials = self.materials.iter();
        materials.any(|material| matches!(material, Material::Water | Material::Ford))
    }

    /// Сколько пикселей от песка до моря или `None`, если далеко.
    pub fn to_sea(&self, local: IVec2) -> Option<u8> {
        let distance = *self.shore.get((local.y * SIDE + local.x) as usize)?;
        (distance < FAR_FROM_SEA).then_some(distance)
    }

    pub fn has_rocks(&self) -> bool {
        !self.cliffs.is_empty()
    }

    /// Пиксель чанка, ось Y вверх.
    pub fn material(&self, local: IVec2) -> Material {
        self.materials[place(local)]
    }

    /// На сколько пикселей точка обрыва выше его подошвы, от 1 до `CLIFF_HEIGHT`. Не обрыв — ноль.
    pub fn above_foot(&self, local: IVec2) -> i32 {
        self.cliffs
            .get(place(local))
            .map_or(0, |high| i32::from(*high))
    }

    /// Картинка чанка. У воды два кадра, их различает `water`.
    pub fn paint(&self, swatches: &PixelSheet, water: Swatch) -> PixelSheet {
        let mut rgba = Vec::with_capacity((SIDE * SIDE * 4) as usize);
        for y in (0..SIDE).rev() {
            for x in 0..SIDE {
                let local = IVec2::new(x, y);
                let color = self.edge(local).and_then(palette::rgba).unwrap_or_else(|| {
                    let swatch = match self.material(local) {
                        Material::Path => Swatch::Path,
                        Material::Gravel => {
                            use crate::art::painted::{
                                ground::{GRAVEL, SWATCHES},
                                rgba,
                            };
                            let at = self.corner + local;
                            let tone = SWATCHES.gravel.at(IVec2::new(at.x, -at.y));
                            return rgba(GRAVEL[tone as usize]);
                        }
                        Material::Grass => Swatch::Grass,
                        Material::Sand => Swatch::Sand,
                        Material::Water => water,
                        Material::Ford => Swatch::Ford,
                        Material::Rock | Material::Cliff => Swatch::Grass,
                    };
                    let world = self.corner + local;
                    pixel(swatches, swatch, IVec2::new(world.x, -world.y))
                });
                rgba.extend(color);
            }
        }
        PixelSheet {
            width: SIDE as usize,
            height: SIDE as usize,
            rgba,
        }
    }

    /// Закрыта ли тропа или песок травинками с соседнего дёрна.
    fn under_blades(&self, local: IVec2) -> bool {
        let world = self.corner + local;
        let at = IVec2::new(world.x, -world.y);
        let grass = |up| self.material(local + IVec2::Y * up) == Material::Grass;
        (1..=blades(at, BLADES_UP)).any(|down| grass(-down))
            || (1..=blades(at + IVec2::X * 64, BLADES_DOWN)).any(grass)
    }

    /// Камень обрыва: к подошве темнее, у края светлее.
    fn stone(&self, local: IVec2) -> char {
        const RAMP: [char; cliff::TONES] = ['Q', 'B', '5', '6', '7', '8', '9'];
        let world = self.corner + local;
        let shade = match self.above_foot(local) {
            1 => return 'Q',
            ..=5 => -1,
            high if high >= CLIFF_HEIGHT - 1 => 1,
            _ => 0,
        };
        let tone = cliff::tone(IVec2::new(world.x, -world.y) * 2) + shade;
        RAMP[tone.clamp(0, RAMP.len() as i32 - 1) as usize]
    }

    /// Цвет каймы на границе двух местностей.
    fn edge(&self, local: IVec2) -> Option<char> {
        use Material::{Cliff, Ford, Grass, Gravel, Path, Rock, Sand, Water};
        let near = |x, y| self.material(local + IVec2::new(x, y));
        let touches = |other, distance| {
            [(0, 1), (0, -1), (1, 0), (-1, 0)]
                .into_iter()
                .any(|(x, y)| near(x * distance, y * distance) == other)
        };
        let land = |x, y| ![Water, Ford].contains(&near(x, y));
        let is_rock = |material| matches!(material, Rock | Cliff);
        let shaded = || near(0, 1) == Grass || self.under_blades(local + IVec2::Y);
        match self.material(local) {
            Cliff => Some(self.stone(local)),
            // Каменный край вокруг дёрна наверху скалы.
            Rock if near(0, -1) == Cliff => Some('4'),
            Rock if !is_rock(near(0, 1)) || !is_rock(near(1, 0)) || !is_rock(near(-1, 0)) => {
                Some('Q')
            }
            Rock if !is_rock(near(0, 3)) || !is_rock(near(3, 0)) || !is_rock(near(-3, 0)) => {
                Some('8')
            }
            // Тень под обрывом.
            Grass | Path | Gravel | Sand if near(0, 2) == Cliff => Some('T'),
            // Пена у кромки берега и мелководье за ней.
            Water if land(0, 1) => Some('O'),
            Water if land(0, 3) || land(2, 0) || land(-2, 0) => Some('N'),
            Water if land(0, 4) || land(4, 0) || land(-4, 0) => Some('M'),
            // Мокрый песок.
            Sand if touches(Water, 1) || touches(Water, 2) => Some('D'),
            // Рваный край дёрна: травинки, под ними линия тени.
            Path | Gravel | Sand if self.under_blades(local) => {
                Some(if near(0, -1) == Grass { '2' } else { '1' })
            }
            Path if shaded() => Some('5'),
            Path if touches(Grass, 1) => Some('6'),
            Sand if shaded() => Some('A'),
            Sand if touches(Grass, 1) => Some('D'),
            Grass if near(0, -1) != Grass => Some('1'),
            _ => None,
        }
    }
}

fn place(local: IVec2) -> usize {
    let place = local + MARGIN;
    (place.y * (SIDE + 2 * MARGIN) + place.x) as usize
}

/// Нижняя часть скалы становится обрывом. Возвращает высоту каждой его точки над подошвой.
/// `own` говорит, какая местность ниже каймы.
fn find_cliffs(materials: &mut [Material], own: impl Fn(IVec2) -> Material) -> Vec<u8> {
    let mut cliffs = vec![0; materials.len()];
    for x in -MARGIN..SIDE + MARGIN {
        let is_rock = |y| own(IVec2::new(x, y)) == Material::Rock;
        let mut high = (1..=CLIFF_HEIGHT)
            .take_while(|down| is_rock(-MARGIN - down))
            .count() as i32;
        for y in -MARGIN..SIDE + MARGIN {
            let at = place(IVec2::new(x, y));
            if materials[at] != Material::Rock {
                high = 0;
                continue;
            }
            high += 1;
            if high <= CLIFF_HEIGHT {
                materials[at] = Material::Cliff;
                cliffs[at] = high as u8;
            }
        }
    }
    cliffs
}

/// Сдвиги точек внутри одного образца: дальше они повторяются.
static SHIFTS: LazyLock<Vec<Vec2>> = LazyLock::new(shifts);

fn shifts() -> Vec<Vec2> {
    let axis = |salt, at| {
        let noise = 0.65 * tiled_noise(salt, at, IVec2::splat(16))
            + 0.35 * tiled_noise(salt + 1, at, IVec2::splat(4));
        // Шум редко доходит до краёв, поэтому растягивается и обрезается.
        ((noise - 0.5) * 3.5).clamp(-1.0, 1.0) * MAX_SHIFT
    };
    (0..SWATCH_SIZE * SWATCH_SIZE)
        .map(|index| IVec2::new(index % SWATCH_SIZE, index / SWATCH_SIZE))
        .map(|at| Vec2::new(axis(30, at), axis(32, at)))
        .collect()
}

/// На сколько шум сдвигает точку мира, не дальше `MAX_SHIFT`.
pub fn wobble(at: IVec2) -> Vec2 {
    let place = at.rem_euclid(IVec2::splat(SWATCH_SIZE));
    SHIFTS[(place.y * SWATCH_SIZE + place.x) as usize]
}

/// Расстояние от точки чанка до ближайшего тайла моря.
fn distance_to_sea(cells: &[Material], point: Vec2) -> u8 {
    let tile = (point / TILE_SIZE).floor().as_ivec2();
    let mut nearest = f32::from(FAR_FROM_SEA);
    let reach = i32::from(FAR_FROM_SEA) / TILE;
    for y in -reach..=reach {
        for x in -reach..=reach {
            let near = tile + IVec2::new(x, y);
            let place = near + RING;
            let inside = place.min_element() >= 0 && place.max_element() < RING_SIDE;
            if inside && cells[(place.y * RING_SIDE + place.x) as usize] == Material::Water {
                let corner = near.as_vec2() * TILE_SIZE;
                let gap = point - point.clamp(corner, corner + TILE_SIZE);
                nearest = nearest.min(gap.length());
            }
        }
    }
    nearest as u8
}

/// Местность с наибольшим весом среди девяти клеток вокруг точки.
fn strongest(cells: &[Material], point: Vec2) -> Material {
    let point = point / TILE_SIZE;
    let tile = point.floor();
    let part = point - tile;
    let middle = tile.as_ivec2() + RING;
    // Квадратичный сплайн: веса плавно меняются и в сумме дают единицу.
    let weights = |t: f32| {
        [
            0.5 * (1.0 - t) * (1.0 - t),
            0.75 - (t - 0.5) * (t - 0.5),
            0.5 * t * t,
        ]
    };
    let (columns, rows) = (weights(part.x), weights(part.y));

    let mut totals = [0.0; MATERIALS.len()];
    for (y, row) in rows.into_iter().enumerate() {
        let start = ((middle.y - 1 + y as i32) * RING_SIDE + middle.x - 1) as usize;
        for (column, cell) in columns.into_iter().zip(&cells[start..]) {
            totals[*cell as usize] += row * column;
        }
    }
    let mut best = 0;
    for index in 1..totals.len() {
        if totals[index] > totals[best] {
            best = index;
        }
    }
    MATERIALS[best]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{art::ground, world::noise::hash};

    /// Худший случай: каждая клетка случайная, без больших пятен.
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
    fn center_of_a_tile_always_shows_its_own_ground() {
        for coord in [IVec2::ZERO, IVec2::new(-3, 2)] {
            let terrain = Terrain::new(coord, motley);
            for y in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let tile = IVec2::new(x, y);
                    let ground = motley(coord * CHUNK_SIZE + tile);
                    let center = tile * TILE + TILE / 2;
                    let material = match terrain.material(center) {
                        Material::Cliff => Material::Rock,
                        material => material,
                    };
                    assert_eq!(material, Material::of(ground), "{tile}");
                }
            }
        }
    }

    #[test]
    fn neighbour_chunks_agree_on_their_border() {
        let left = Terrain::new(IVec2::new(-1, 0), motley);
        for (coord, step) in [(IVec2::ZERO, IVec2::X), (IVec2::new(-1, 1), IVec2::Y)] {
            let other = Terrain::new(coord, motley);
            for along in 0..SIDE {
                for across in -MARGIN..MARGIN {
                    let there = step * across + step.perp().abs() * along;
                    assert_eq!(left.material(there + step * SIDE), other.material(there));
                    assert_eq!(
                        left.above_foot(there + step * SIDE),
                        other.above_foot(there)
                    );
                }
            }
        }
    }

    #[test]
    fn cliff_stands_only_at_the_southern_foot_of_a_rock() {
        let terrain = Terrain::new(IVec2::ZERO, |tile| {
            let inside = (4..12).contains(&tile.x) && (5..11).contains(&tile.y);
            if inside { Ground::Rock } else { Ground::Grass }
        });
        let column = |y| terrain.material(IVec2::new(8 * TILE, y));
        let foot = (0..SIDE).find(|y| column(*y) != Material::Grass).unwrap();
        assert!((foot - 5 * TILE).abs() <= TILE / 2);
        for up in 0..CLIFF_HEIGHT {
            assert_eq!(column(foot + up), Material::Cliff);
            assert_eq!(terrain.above_foot(IVec2::new(8 * TILE, foot + up)), up + 1);
        }
        assert_eq!(column(foot + CLIFF_HEIGHT), Material::Rock);
        assert_eq!(
            terrain.above_foot(IVec2::new(8 * TILE, foot + CLIFF_HEIGHT)),
            0
        );
        assert!(!Terrain::new(IVec2::ZERO, |_| Ground::Grass).has_rocks());
    }

    #[test]
    fn picture_covers_the_whole_chunk() {
        let terrain = Terrain::new(IVec2::ZERO, motley);
        let picture = terrain.paint(&ground::sheet(), Swatch::Water);
        assert_eq!((picture.width, picture.height), (256, 256));
        assert_eq!(picture.rgba.len(), 256 * 256 * 4);
        assert!(
            picture
                .rgba
                .iter()
                .skip(3)
                .step_by(4)
                .all(|alpha| *alpha == 255)
        );
        assert!(terrain.has_water());
        assert!(!Terrain::new(IVec2::ZERO, |_| Ground::Sand).has_water());
    }
}
