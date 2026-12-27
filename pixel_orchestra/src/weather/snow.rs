//! Снег на земле и на кронах, и как растения качаются от ветра. Без ECS.

use std::sync::LazyLock;

use bevy::math::{IVec2, ivec2};

use crate::{
    art::{
        band_area,
        foliage::Foliage,
        grand::{self, GRAND_COLUMNS, GRAND_SIZE},
        in_bands, palette,
        pixels::{SPRITE_SIZE, dither},
        plants::{PLANT_COLUMNS, PLANT_SIZE, Plant},
        shrubs::{self, SHRUB_COLUMNS, SHRUB_SIZE, Shrub},
        tiles::{self, TileSprite},
    },
    camera::VIEW_SIZE,
    world::{CHUNK_SIZE, Ground, Lands, Material, TILE_SIZE, WorldMap, chunk_of, noise},
};

/// Узор снега повторяется через столько пикселей. Степень двойки.
const SIDE: i32 = 256;
/// Тропу снег закрывает хуже: по ней ходят, и её должно быть видно.
const ON_PATH: f32 = 0.62;

/// Узоры снега на квадрате `SIDE` × `SIDE`.
struct Drifts {
    /// Сколько снега должно выпасть, чтобы пиксель побелел, от 0 до 1.
    depths: Vec<f32>,
    /// Цвет снега: сугробы освещены сверху слева.
    colors: Vec<[u8; 4]>,
}

static DRIFTS: LazyLock<Drifts> = LazyLock::new(|| {
    let square = || (0..SIDE * SIDE).map(|index| ivec2(index % SIDE, index / SIDE));
    let spots = |salt, at, side| noise::tiled(salt, at, ivec2(side, side / 2), IVec2::splat(SIDE));
    let depth = |at| 0.5 * spots(100, at, 32) + 0.25 * spots(101, at, 8) + 0.2 * dither(at);
    let height = |at| 0.75 * spots(103, at, 64) + 0.25 * spots(104, at, 16);
    let color = |at: IVec2| {
        let slope = height(at) - height(at + ivec2(-3, 3));
        let symbol = match slope + (dither(at) - 0.5) * 0.03 {
            slope if slope > 0.0 => 'w',
            slope if slope > -0.055 => 'a',
            _ => 'l',
        };
        palette::rgba(symbol).expect("цвет есть в палитре")
    };
    Drifts {
        depths: square().map(depth).collect(),
        colors: square().map(color).collect(),
    }
});

/// Где в клетке высокой травы и цветов есть травинки: они торчат из снега. Ось Y вверх.
static BLADES: LazyLock<[Vec<bool>; 2]> = LazyLock::new(|| {
    let sheet = tiles::sheet();
    [TileSprite::TallGrass, TileSprite::Flowers].map(|sprite| {
        let blade = |index: usize| {
            let (x, y) = (index % SPRITE_SIZE, SPRITE_SIZE - 1 - index / SPRITE_SIZE);
            let left = sprite.index() as usize * SPRITE_SIZE;
            sheet.rgba[(y * sheet.width + left + x) * 4 + 3] > 0
        };
        (0..SPRITE_SIZE * SPRITE_SIZE).map(blade).collect()
    })
});

/// Считает узоры заранее, пока игра загружается: на ходу был бы рывок.
pub fn prepare() {
    LazyLock::force(&DRIFTS);
    LazyLock::force(&BLADES);
}

fn place(at: IVec2) -> usize {
    let place = at & (SIDE - 1);
    (place.y * SIDE + place.x) as usize
}

fn depth(at: IVec2) -> f32 {
    DRIFTS.depths[place(at)]
}

/// Лежит ли снег в этом пикселе мира, если всего его выпало `lying`.
pub fn lies(ground: Ground, material: Material, at: IVec2, lying: f32) -> bool {
    let share = match material {
        Material::Path | Material::Gravel => ON_PATH,
        Material::Grass | Material::Rock => 1.0,
        // С обрыва снег осыпается.
        Material::Sand | Material::Water | Material::Ford | Material::Cliff => return false,
    };
    if depth(at) >= lying * share {
        return false;
    }
    let blades = match ground {
        Ground::TallGrass => &BLADES[0],
        Ground::Flowers => &BLADES[1],
        _ => return true,
    };
    let inside = at.rem_euclid(IVec2::splat(TILE_SIZE as i32));
    !blades[inside.y as usize * SPRITE_SIZE + inside.x as usize]
}

/// Снег в этом пикселе мира: сколько его должно выпасть и какого он цвета.
pub fn drift(at: IVec2) -> (f32, [u8; 4]) {
    (depth(at), DRIFTS.colors[place(at)])
}

/// Сколько снега должно выпасть, чтобы он скрыл лист в этой точке травы или дорожки.
pub fn hides_from(is_path: bool, at: IVec2) -> f32 {
    depth(at) / if is_path { ON_PATH } else { 1.0 }
}

/// Рисует снег на земле экрана с серединой в `center`.
pub fn paint(map: &WorldMap, lands: &Lands, lying: f32, center: IVec2, rgba: &mut [u8]) {
    in_bands(rgba, VIEW_SIZE.x as usize, |first, band| {
        band.fill(0);
        let (corner, size) = band_area(center, first, band);
        paint_piece(map, lands, lying, corner, size, band);
    });
}

/// Снег на куске мира. `corner` — его левый нижний пиксель.
fn paint_piece(
    map: &WorldMap,
    lands: &Lands,
    lying: f32,
    corner: IVec2,
    size: IVec2,
    rgba: &mut [u8],
) {
    let side = TILE_SIZE as i32;
    let rim = palette::rgba('i').expect("цвет есть в палитре");
    let first = corner.div_euclid(IVec2::splat(side));
    let last = (corner + size - 1).div_euclid(IVec2::splat(side));
    for y in first.y..=last.y {
        for x in first.x..=last.x {
            let tile = ivec2(x, y);
            let start = tile * side;
            let Some((land, local)) = lands.at(start) else {
                continue;
            };
            let cell = map.chunk(chunk_of(tile));
            let cell = cell.and_then(|chunk| chunk.cell(tile.rem_euclid(IVec2::splat(CHUNK_SIZE))));
            let Some(ground) = cell.map(|cell| cell.ground) else {
                continue;
            };
            for index in 0..side * side {
                let inside = ivec2(index % side, index / side);
                let at = start + inside;
                let screen = at - corner;
                if screen.min_element() < 0 || screen.cmpge(size).any() {
                    continue;
                }
                if !lies(ground, land.terrain.material(local + inside), at, lying) {
                    continue;
                }
                // Нижний край сугроба в тени.
                let is_rim = depth(at - IVec2::Y) >= lying;
                let pixel = if is_rim {
                    rim
                } else {
                    DRIFTS.colors[place(at)]
                };
                let dot = ((size.y - 1 - screen.y) * size.x + screen.x) as usize * 4;
                rgba[dot..dot + 4].copy_from_slice(&pixel);
            }
        }
    }
}

/// Как сейчас выглядят растения. Пока значение то же, лист перерисовывать не нужно.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dress {
    /// Сколько снега на кронах, от 0 до `MOST_SNOW`.
    snow: u8,
    /// На сколько точек ветер отклонил верх каждого растения.
    leans: [u8; PLANT_COLUMNS],
    /// На голых ветвях снега меньше, чем на листьях.
    foliage: Foliage,
}

const MOST_SNOW: u8 = 6;
/// Во столько раз сильнее гнутся большие деревья и толще снег на них.
const GRAND_DETAIL: usize = 2;

impl Default for Dress {
    /// Тихо и без снега: лист такой, каким нарисован.
    fn default() -> Self {
        Self {
            snow: 0,
            leans: [0; PLANT_COLUMNS],
            foliage: Foliage::default(),
        }
    }
}

impl Dress {
    /// `wind` — сила ветра от 0 до 1.
    pub fn new(lying: f32, wind: f32, time: f32) -> Self {
        let leans = std::array::from_fn(|index| {
            if !bends(index) {
                return 0;
            }
            // Соседние виды качаются не в такт.
            let wave = 0.5 + 0.5 * (time * 4.0 + index as f32 * 1.7).sin();
            (wind * (1.0 + 1.6 * wave)).round() as u8
        });
        Self {
            snow: (lying * f32::from(MOST_SNOW)).round() as u8,
            leans,
            foliage: Foliage::default(),
        }
    }

    /// Те же снег и ветер, но листва по времени года.
    pub fn with_foliage(self, foliage: Foliage) -> Self {
        Self { foliage, ..self }
    }

    /// На сколько пикселей ветер сдвинул точку дерева на высоте `height`.
    pub fn sway(&self, tree: Plant, height: f32, is_grand: bool) -> f32 {
        let (side, detail) = if is_grand {
            (GRAND_SIZE, GRAND_DETAIL)
        } else {
            (PLANT_SIZE, 1)
        };
        let lean = f32::from(self.leans[tree.index()]);
        (lean * height / side as f32 * detail as f32).round()
    }

    /// Лист растений в снегу и на ветру. `base` — лист, каким он нарисован,
    /// `detail` — во сколько раз он плотнее мира.
    pub fn draw(&self, base: &[u8], detail: usize) -> Vec<u8> {
        self.draw_frames(
            base,
            PLANT_SIZE * detail,
            PLANT_COLUMNS,
            detail,
            |_| false,
            |_| false,
        )
    }

    /// То же для листа больших деревьев: снега на них вдвое больше, и гнутся они сильнее.
    pub fn draw_grand(&self, base: &[u8]) -> Vec<u8> {
        let is_shadow = |index| index == grand::shadow_column();
        let is_bare = |index| grand::is_bare(index, self.foliage);
        self.draw_frames(
            base,
            GRAND_SIZE,
            GRAND_COLUMNS,
            GRAND_DETAIL,
            is_shadow,
            is_bare,
        )
    }

    /// То же для кустов и цветов изометрии.
    pub fn draw_shrubs(&self, base: &[u8]) -> Vec<u8> {
        let is_bare = |index| shrubs::is_bare(index, self.foliage);
        self.draw_frames(
            base,
            SHRUB_SIZE,
            SHRUB_COLUMNS,
            1,
            Shrub::is_shadow,
            is_bare,
        )
    }

    /// `is_shadow` отвечает, тень ли в этой колонке: её ни снег, ни ветер не трогают.
    fn draw_frames(
        &self,
        base: &[u8],
        side: usize,
        columns: usize,
        detail: usize,
        is_shadow: impl Fn(usize) -> bool,
        is_bare: impl Fn(usize) -> bool,
    ) -> Vec<u8> {
        let width = side * columns;
        let mut sheet = vec![0; base.len()];
        for index in 0..columns {
            let (is_shadow, is_bare) = (is_shadow(index), is_bare(index));
            let lean = if is_shadow { 0 } else { self.leans[index] };
            for y in 0..side {
                // Корни стоят на месте, верхушка уходит дальше всего.
                let height = (side - y) as f32 / side as f32;
                let shift = f32::from(lean) * height * detail as f32;
                let shift = shift.round() as usize;
                for x in 0..side - shift {
                    let from = (y * width + index * side + x) * 4;
                    let pixel = &base[from..from + 4];
                    if pixel[3] > 0 {
                        let snowy = (!is_shadow)
                            .then(|| {
                                self.snowy(base, (side, columns), detail, is_bare, index, x, y)
                            })
                            .flatten();
                        let to = from + shift * 4;
                        sheet[to..to + 4].copy_from_slice(
                            &snowy.unwrap_or([pixel[0], pixel[1], pixel[2], pixel[3]]),
                        );
                    }
                }
            }
        }
        sheet
    }

    /// Цвет снега на этой точке растения, если он там лежит.
    #[expect(clippy::too_many_arguments, reason = "место точки в листе")]
    fn snowy(
        &self,
        base: &[u8],
        (side, columns): (usize, usize),
        detail: usize,
        is_bare: bool,
        index: usize,
        x: usize,
        y: usize,
    ) -> Option<[u8; 4]> {
        if self.snow == 0 || !holds_snow(index) {
            return None;
        }
        let pixel = |y: usize| {
            let start = (y * side * columns + index * side + x) * 4;
            &base[start..start + 4]
        };
        let thick = f32::from(self.snow) / f32::from(MOST_SNOW);
        // Сколько точек над этой до пустоты: сверху снег лежит шапкой.
        let covered = (1..3 * detail + 1)
            .take_while(|up| y >= *up && pixel(y - up)[3] > 0)
            .count();
        let noise = noise::chance(0, 102, ivec2((index * side + x) as i32, y as i32 / 2));
        // На голых ветвях снег лежит только сверху и не везде: иначе они были бы белыми целиком.
        if is_bare {
            let is_top = covered == 0 && noise < thick * 0.85;
            return is_top.then(|| palette::rgba('w')).flatten();
        }
        // На мелочи снега тонкий край: иначе её не видно на белой земле.
        let is_leafy = index <= Plant::BushSecond.index();
        let most = if is_leafy { 2.2 } else { 0.7 };
        let cap = (covered as f32) < (thick * most + noise * 0.8 - 0.4) * detail as f32;
        // На освещённых листьях внутри кроны снег лежит пятнами.
        let now = pixel(y);
        let bright = (u32::from(now[0]) + u32::from(now[1]) * 2 + u32::from(now[2])) / 4;
        // Хвоя ели темнее листьев, и на концах её лап снега тоже много.
        let spruces = [Plant::Spruce, Plant::SpruceSecond, Plant::SmallSpruce];
        let lit = if is(index, &spruces) { 75 } else { 105 };
        let patch = is_leafy && bright > lit && noise < thick * 0.75;
        let symbol = match (cap, patch) {
            (true, _) if covered == 0 => 'w',
            (true, _) => 'a',
            (_, true) => 'a',
            _ => return None,
        };
        palette::rgba(symbol)
    }
}

fn is(index: usize, plants: &[Plant]) -> bool {
    plants.iter().any(|plant| plant.index() == index)
}

/// Камни, пни и тени ветер не качает.
fn bends(index: usize) -> bool {
    !is(
        index,
        &[
            Plant::Stone,
            Plant::BeachStone,
            Plant::Lantern,
            Plant::Toadstools,
            Plant::BrownMushrooms,
            Plant::WaterLily,
            Plant::LilyPads,
            Plant::MossyStump,
            Plant::MossyLog,
            Plant::Anthill,
            Plant::LichenStone,
            Plant::Chanterelles,
            Plant::Seaweed,
            Plant::SeaweedSecond,
            Plant::WideShadow,
            Plant::NarrowShadow,
        ],
    )
}

/// На пляже снега не бывает, у воды и на тени он не держится.
fn holds_snow(index: usize) -> bool {
    !is(
        index,
        &[
            Plant::Pine,
            Plant::PineSecond,
            Plant::LymeGrass,
            Plant::LymeGrassSecond,
            Plant::Seaweed,
            Plant::SeaweedSecond,
            Plant::BeachStone,
            Plant::Cattail,
            Plant::CattailSecond,
            Plant::WaterLily,
            Plant::LilyPads,
            Plant::WideShadow,
            Plant::NarrowShadow,
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::plants;

    fn opaque(sheet: &[u8], index: usize) -> usize {
        let width = PLANT_SIZE * PLANT_COLUMNS;
        let pixels = sheet.chunks_exact(4).enumerate();
        pixels
            .filter(|(place, pixel)| place % width / PLANT_SIZE == index && pixel[3] > 0)
            .count()
    }

    #[test]
    fn calm_summer_leaves_the_plants_as_they_are_drawn() {
        let base = plants::sheet().rgba;
        assert!(Dress::default().draw(&base, 1) == base);
        let painted = crate::art::painted::plants::sheet().rgba;
        assert!(Dress::default().draw(&painted, 2) == painted);
        assert_eq!(Dress::new(0.0, 0.0, 3.0), Dress::default());
    }

    #[test]
    fn grand_trees_get_snow_and_wind_but_their_shadow_does_not() {
        let base = grand::sheet().rgba;
        assert!(Dress::default().draw_grand(&base) == base);
        let sheet = Dress::new(1.0, 1.0, 0.0).draw_grand(&base);
        let changed = |column: usize| {
            let dots = base.chunks_exact(4).zip(sheet.chunks_exact(4)).enumerate();
            dots.filter(|(place, (old, new))| {
                place % (GRAND_SIZE * GRAND_COLUMNS) / GRAND_SIZE == column && old != new
            })
            .count()
        };
        assert!((0..grand::shadow_column()).all(|column| changed(column) > 100));
        assert_eq!(changed(grand::shadow_column()), 0);
    }

    #[test]
    fn shrubs_get_snow_and_wind_but_their_shadows_do_not() {
        let base = crate::art::shrubs::sheet().rgba;
        assert!(Dress::default().draw_shrubs(&base) == base);
        let sheet = Dress::new(1.0, 1.0, 0.0).draw_shrubs(&base);
        for index in 0..SHRUB_COLUMNS {
            let dots = base.chunks_exact(4).zip(sheet.chunks_exact(4)).enumerate();
            let changed = dots.filter(|(place, (old, new))| {
                place % (SHRUB_SIZE * SHRUB_COLUMNS) / SHRUB_SIZE == index && old != new
            });
            assert_eq!(changed.count() == 0, Shrub::is_shadow(index), "{index}");
        }
    }

    #[test]
    fn spruces_are_as_snowy_as_other_trees() {
        for (base, detail) in [
            (plants::sheet().rgba, 1),
            (crate::art::painted::plants::sheet().rgba, 2),
        ] {
            let sheet = Dress::new(1.0, 0.0, 0.0).draw(&base, detail);
            let side = PLANT_SIZE * detail;
            let share = |plant: Plant| {
                let dots = base.chunks_exact(4).zip(sheet.chunks_exact(4)).enumerate();
                let (mut all, mut white) = (0, 0);
                for (place, (bare, snowy)) in dots {
                    if place % (side * PLANT_COLUMNS) / side == plant.index() && bare[3] > 0 {
                        all += 1;
                        white += usize::from(bare != snowy);
                    }
                }
                white as f32 / all as f32
            };
            let (spruce, tree) = (share(Plant::Spruce), share(Plant::BigTree));
            println!("в снегу: ель {spruce:.2}, дерево {tree:.2}");
            assert!(spruce > tree * 0.7);
        }
    }

    #[test]
    fn strongest_wind_does_not_cut_any_leaf_off() {
        let base = plants::sheet().rgba;
        let mut dress = Dress::new(1.0, 1.0, 0.0);
        dress.leans = std::array::from_fn(|index| if bends(index) { 3 } else { 0 });
        let sheet = dress.draw(&base, 1);
        assert!(sheet != base);
        for index in 0..PLANT_COLUMNS {
            assert_eq!(opaque(&sheet, index), opaque(&base, index), "кадр {index}");
        }
    }

    #[test]
    fn snow_lies_on_the_grass_first_and_never_on_the_sand() {
        let share = |ground, material, lying| {
            let pixels = (0..SIDE * SIDE).map(|index| ivec2(index % SIDE, index / SIDE));
            let white = pixels.filter(|at| lies(ground, material, *at, lying));
            white.count() as f32 / (SIDE * SIDE) as f32
        };
        let grass = |lying| share(Ground::Grass, Material::Grass, lying);
        assert_eq!(grass(0.0), 0.0);
        assert!(grass(0.3) < grass(0.6) && grass(1.0) > 0.98);
        assert!(share(Ground::Path, Material::Path, 1.0) < 0.95);
        assert_eq!(share(Ground::Sand, Material::Sand, 1.0), 0.0);
    }
}
