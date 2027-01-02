//! Растения и грибы из сцены `tools/ramon/scenes/Ramon.blend`.
//!
//! Из Blender приходит не готовый кадр, а слои: ствол, тонкие ветки, листва, цветы и плоды. Кадр на любой
//! день года собирается из них здесь: листья желтеют и облетают по [`Leaves`], как и у нарисованных кодом.
//! Листы делает `cargo test export_ramon_plants -- --ignored`, что откуда берётся — в `tools/ramon/plants.ron`.

use std::sync::LazyLock;

use bevy::math::IVec2;

use super::{
    foliage::{Crown, Leaves, speck},
    grand::GRAND_SIZE,
    palette::{PALETTE, TRANSPARENT},
    pixels::{SPRITE_SIZE, Symbols},
    plants::{Frame, PLANT_SIZE, Plant, step},
    shrubs::SHRUB_SIZE,
    sources::decode,
};

/// Ряды листа сверху вниз.
const LAYERS: usize = 5;
/// Порядок колонок в листе подлеска и берега.
const FLORA: [Plant; 15] = [
    Plant::LilyOfTheValley,
    Plant::Anemones,
    Plant::WaterLily,
    Plant::LilyPads,
    Plant::Toadstools,
    Plant::BrownMushrooms,
    Plant::Chanterelles,
    Plant::Fern,
    Plant::FernSecond,
    Plant::Cattail,
    Plant::CattailSecond,
    Plant::LymeGrass,
    Plant::LymeGrassSecond,
    Plant::Seaweed,
    Plant::SeaweedSecond,
];

static TREES: LazyLock<Vec<Model>> =
    LazyLock::new(|| read(include_bytes!("../../assets/plants/trees.png"), GRAND_SIZE));
static SHRUBS: LazyLock<Vec<Model>> =
    LazyLock::new(|| read(include_bytes!("../../assets/plants/shrubs.png"), SHRUB_SIZE));
static WILD: LazyLock<Vec<Model>> =
    LazyLock::new(|| read(include_bytes!("../../assets/plants/flora.png"), PLANT_SIZE));
static GRASS: LazyLock<Vec<Model>> =
    LazyLock::new(|| read(include_bytes!("../../assets/plants/grass.png"), SPRITE_SIZE));

/// Одно растение по слоям. Все слои — кадры одного размера.
pub(super) struct Model {
    /// Своя удача листьев у каждого растения.
    seed: u32,
    wood: Symbols,
    /// Ветки тоньше точки: без контура, видны, только когда листва поредела.
    twigs: Frame,
    leaves: Symbols,
    flowers: Symbols,
    fruit: Symbols,
    /// Цвета листвы этой модели от тени к свету.
    green: Vec<char>,
    /// Свет каждого из этих цветов для осенних рядов: чем больше листьев темнее его, тем он светлее.
    shares: Vec<f32>,
}

/// Дерево по номеру колонки в листе [`super::grand`].
pub(super) fn tree(column: usize) -> &'static Model {
    &TREES[column]
}

/// Куст или цветы по номеру колонки в листе [`super::shrubs`].
pub(super) fn shrub(column: usize) -> &'static Model {
    &SHRUBS[column]
}

pub(super) fn grass(tall: bool) -> &'static Symbols {
    &GRASS[usize::from(tall)].leaves
}

fn wild_model(plant: Plant) -> &'static Model {
    let place = FLORA.iter().position(|one| *one == plant);
    &WILD[place.expect("у этого растения есть модель")]
}

/// Семейка из трёх грибов. Осенью они исчезают по одному, начиная с самого маленького.
pub(super) fn mushrooms(plant: Plant, count: usize) -> Symbols {
    let model = wild_model(plant);
    let mut frame = Frame(model.leaves.clone());
    for layer in [&model.wood, &model.flowers, &model.fruit]
        .into_iter()
        .take(count)
    {
        for (at, dot) in dots(layer) {
            frame.put(at.x, at.y, dot);
        }
    }
    frame.0
}

pub(super) fn wild(plant: Plant) -> Symbols {
    if matches!(plant, Plant::Toadstools | Plant::BrownMushrooms) {
        return mushrooms(plant, 3);
    }
    let model = wild_model(plant);
    model.drawn(&model.same(Leaves::default()), false)
}

fn read(png: &[u8], side: usize) -> Vec<Model> {
    let sheet = decode(png);
    assert_eq!(sheet.height, side * LAYERS, "в листе моделей не те ряды");
    let layer = |column: usize, row: usize| -> Symbols {
        let line = |y: usize| {
            let start = ((row * side + y) * sheet.width + column * side) * 4;
            let dots = sheet.rgba[start..start + side * 4].chunks_exact(4);
            dots.map(symbol).collect()
        };
        (0..side).map(line).collect()
    };
    let model = |column| {
        let leaves = layer(column, 2);
        let green = ramp(&leaves);
        Model {
            seed: column as u32 + 1,
            wood: layer(column, 0),
            twigs: Frame(layer(column, 1)),
            shares: shares(&leaves, &green),
            green,
            leaves,
            flowers: layer(column, 3),
            fruit: layer(column, 4),
        }
    };
    (0..sheet.width / side).map(model).collect()
}

/// Символ палитры по цвету точки.
fn symbol(dot: &[u8]) -> char {
    if dot[3] == 0 {
        return TRANSPARENT;
    }
    let color = u32::from_be_bytes([0, dot[0], dot[1], dot[2]]);
    let known = PALETTE.iter().find(|(_, rgb)| *rgb == color);
    known
        .unwrap_or_else(|| panic!("цвета {color:06x} нет в палитре"))
        .0
}

/// Какие цвета есть в слое, от тени к свету.
fn ramp(layer: &Symbols) -> Vec<char> {
    let bright = |symbol: &char| {
        let [red, green, blue, _] = super::palette::rgba(*symbol).expect("цвет из палитры");
        u32::from(red) * 3 + u32::from(green) * 6 + u32::from(blue)
    };
    let mut colors: Vec<char> = layer.iter().flatten().copied().collect();
    colors.retain(|symbol| *symbol != TRANSPARENT);
    colors.sort_by_key(|symbol| (bright(symbol), *symbol));
    colors.dedup();
    colors
}

/// Свет от 0 до 5 для каждого цвета листвы: половина листьев темнее середины осеннего ряда.
fn shares(leaves: &Symbols, green: &[char]) -> Vec<f32> {
    let count = |color: char| dots(leaves).filter(|(_, dot)| *dot == color).count() as f32;
    let all = dots(leaves).count().max(1) as f32;
    let mut darker = 0.0;
    let share = |color: &char| {
        let own = count(*color);
        darker += own;
        (darker - own / 2.0) / all * 4.4
    };
    green.iter().map(share).collect()
}

/// Удача листа: ветка желтеет и редеет почти вся сразу, а не по точке. Поровну от 0 до 1.
fn luck(seed: u32, at: IVec2) -> f32 {
    let sum = (speck(seed, at) + speck(seed + 90, at / 3)) / 2.0;
    if sum < 0.5 {
        2.0 * sum * sum
    } else {
        1.0 - 2.0 * (1.0 - sum) * (1.0 - sum)
    }
}

/// Точки слоя, в которых что-то нарисовано.
fn dots(layer: &Symbols) -> impl Iterator<Item = (IVec2, char)> {
    layer.iter().enumerate().flat_map(|(y, row)| {
        let filled = row
            .iter()
            .enumerate()
            .filter(|(_, dot)| **dot != TRANSPARENT);
        filled.map(move |(x, dot)| (IVec2::new(x as i32, y as i32), *dot))
    })
}

impl Model {
    /// Листва этой модели, которая осенью берёт цвета `autumn`.
    pub fn autumn<'a>(&'a self, autumn: &'a [char], leaves: Leaves) -> Crown<'a> {
        Crown {
            summer: &self.green,
            autumn,
            leaves,
        }
    }

    /// Та же листва круглый год: хвоя, или осенью она того же цвета, что летом.
    pub fn same(&self, leaves: Leaves) -> Crown<'_> {
        self.autumn(&self.green, leaves)
    }

    /// Кадр на один день. Низкой мелочи контур не нужен: газон от него рябит.
    pub fn drawn(&self, crown: &Crown, has_outline: bool) -> Symbols {
        let mut frame = Frame(self.wood.clone());
        for (at, dot) in dots(&self.leaves) {
            let luck = luck(self.seed, at);
            let Some((colors, light)) = crown.leaf(luck) else {
                continue;
            };
            let place = self.green.iter().position(|green| *green == dot);
            let place = place.expect("ряд собран из этого же слоя");
            let tone = if luck < crown.leaves.turned {
                self.shares[place]
            } else {
                (place as f32 + 0.5) * 5.0 / self.green.len() as f32
            };
            frame.put(at.x, at.y, step(colors, tone + light));
        }
        // Цветок и ягода крупнее листа: пропадают целиком, а не по точке.
        let whole = |salt, at: IVec2| speck(self.seed + salt, at / 2);
        for (at, dot) in dots(&self.flowers) {
            if crown.leaves.blooms(whole(50, at)) {
                frame.put(at.x, at.y, dot);
            }
        }
        let mut frame = if has_outline {
            let bare = Frame(self.wood.clone());
            Frame(frame.finished(self.seed, bare, &self.twigs, crown))
        } else {
            frame
        };
        for (at, dot) in dots(&self.fruit) {
            if whole(70, at) < crown.leaves.berries {
                frame.put(at.x, at.y, dot);
            }
        }
        frame.0
    }
}

#[cfg(test)]
mod export;
