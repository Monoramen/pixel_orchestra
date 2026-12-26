//! Усадьба в Рамони в изометрии. План чертится в клетках на восток и на север, а в мир
//! ложится повёрнутым: дорожки и стены идут по диагоналям 2:1, ось от ворот к дворцу —
//! вправо и вверх. Остальная игра видит обычные тайлы, поэтому ходьба, свет и погода прежние.
//!
//! Контуры © участники OpenStreetMap (ODbL), объекты 243614657, 272236758,
//! 272236761, 288180928. https://www.openstreetmap.org/copyright
//! Масштаб как во всём мире: герой ростом 32 точки, в дверь и в ворота он проходит, не пригибаясь.
mod buildings;
mod facade;

use std::sync::LazyLock;

use super::{
    CHUNK_SIZE, Cell, Chunk, Ground, Object, TILE_SIZE, depth,
    iso::{STRIP, to_plan, to_screen},
    noise::hash,
    tile_at,
    view::{FADED, fade},
};
use crate::{
    art::{palette, pixels::PixelSheet, plants::Plant},
    player::Player,
};
use bevy::prelude::*;
use buildings::{
    Building::{self, *},
    PALACE, PALACE_AXIS, Roofing,
};

/// Перед воротами, на оси усадьбы.
pub const START: IVec2 = IVec2::new(12, -3);

/// Ось усадьбы в точках плана: на ней ворота, цветник и вход во дворец.
const AXIS: i32 = 136;
/// Линия ограды.
const FENCE: i32 = 80;
const FOUNTAIN: IVec2 = IVec2::new(AXIS, 424);
/// Ширина проёма ворот и стороны их башен.
const GATE: i32 = 84;
const GATE_TOWER: i32 = 46;
/// Размеры корпуса и его дальний от ворот край.
const WING: IVec2 = IVec2::new(368, 112);
const WING_END: i32 = 568;
/// Углы ограды.
const WEST: i32 = -684;
const EAST: i32 = 2 * AXIS - WEST;
const NORTH: i32 = 1220;
const FENCE_THICK: i32 = 12;
/// Толщина изгороди.
const HEDGE: i32 = 14;
/// Партеры парадного парка: середины и половина стороны.
const BEDS: [IVec2; 2] = [IVec2::new(-248, -376), IVec2::new(520, -376)];
const BED_HALF: i32 = 144;

/// Ширина полосы, которую проходит косилка.
const MOWING: f32 = 40.0;

/// Мощение лежит на земле, но под цветами и следами.
const PAVING_Z: f32 = 0.3;

/// Постройка: место юго-западного угла и размеры основания в точках плана.
#[derive(Debug, Clone, Copy)]
struct Site {
    building: Building,
    at: IVec2,
    size: IVec2,
}

/// Постройка, готовая к показу. `corner` — левый нижний угол картинки в мире.
pub(super) struct Picture {
    site: Site,
    corner: IVec2,
    sheet: PixelSheet,
}

static SITES: LazyLock<Vec<Site>> = LazyLock::new(sites);
/// Здание шире чанка, и каждый чанк берёт отсюда свой кусок.
static PICTURES: LazyLock<Vec<Picture>> =
    LazyLock::new(|| SITES.iter().copied().map(Site::picture).collect());

fn sites() -> Vec<Site> {
    let site = |building, x, y, w, d| Site {
        building,
        at: IVec2::new(x, y),
        size: IVec2::new(w, d),
    };
    let half = GATE / 2;
    let inner = WING_END - WING.x;
    let palace = IVec2::new(AXIS - PALACE_AXIS, 752);
    let mut sites = vec![
        site(Palace, palace.x, palace.y, PALACE.x, PALACE.y),
        site(
            ClockTower,
            AXIS - half - GATE_TOWER,
            FENCE,
            GATE_TOWER,
            GATE_TOWER,
        ),
        site(GateTower, AXIS + half, FENCE, GATE_TOWER, GATE_TOWER),
        site(GateArch, AXIS - half, FENCE + 6, GATE, 34),
        // Два одинаковых корпуса стоят по сторонам ворот на равном расстоянии от оси.
        site(Wing, -WING_END, FENCE, WING.x, WING.y),
        site(Wing, 2 * AXIS + inner, FENCE, WING.x, WING.y),
        site(Fountain, FOUNTAIN.x - 52, FOUNTAIN.y - 52, 104, 104),
        // Домики сторожа и садовника у нижней дорожки парка.
        site(Cottage(Roofing::RedTiles), BEDS[0].x - 48, -684, 96, 98),
        site(Cottage(Roofing::BlueTiles), BEDS[1].x - 48, -684, 96, 98),
    ];
    let mut long = |building, x: i32, y: i32, w: i32, d: i32| {
        sites.push(site(building, x, y, w, d));
    };
    // Ограда идёт от корпуса к воротам и замыкается вокруг сада.
    let tower = half + GATE_TOWER;
    let row = FENCE + 12;
    for (from, to) in [
        (WEST, -WING_END),
        (-inner, AXIS - tower),
        (AXIS + tower, 2 * AXIS + inner),
        (2 * AXIS + WING_END, EAST),
    ] {
        long(Fence, from, row, to - from, FENCE_THICK);
    }
    let side = NORTH - row;
    long(Fence, WEST, row + FENCE_THICK, FENCE_THICK, side);
    long(
        Fence,
        EAST - FENCE_THICK,
        row + FENCE_THICK,
        FENCE_THICK,
        side,
    );
    long(
        Fence,
        WEST + FENCE_THICK,
        NORTH,
        EAST - WEST - 2 * FENCE_THICK,
        FENCE_THICK,
    );
    // У партера в каждой стороне есть вход посередине.
    for middle in BEDS {
        let (low, far) = (middle - BED_HALF, middle + BED_HALF - HEDGE);
        let side = BED_HALF - 32;
        for (from, along) in [(0, side), (BED_HALF + 32, side)] {
            long(Hedge, low.x + from, low.y, along, HEDGE);
            long(Hedge, low.x + from, far.y, along, HEDGE);
            // Боковые куски не заходят на углы.
            let (start, end) = (from.max(HEDGE), (from + along).min(2 * BED_HALF - HEDGE));
            long(Hedge, low.x, low.y + start, HEDGE, end - start);
            long(Hedge, far.x, low.y + start, HEDGE, end - start);
        }
    }
    sites
}

impl Site {
    fn picture(self) -> Picture {
        let (sheet, low) = self.building.model(self.size).draw();
        Picture {
            corner: to_screen(self.at.as_vec2()).as_ivec2() + low,
            site: self,
            sheet,
        }
    }

    /// Стоит ли постройка ближе `gap` точек от точки плана.
    fn is_near(self, plan: Vec2, gap: f32) -> bool {
        let from = plan - self.at.as_vec2();
        from.cmpgt(Vec2::splat(-gap)).all() && from.cmplt(self.size.as_vec2() + gap).all()
    }

    /// Высота на экране, по которой столбец `x` мира встаёт в глубину. Внутрь здания не войти,
    /// поэтому это середина основания: кто южнее, тот перед стеной, кто севернее — за ней.
    fn floor(self, x: f32) -> f32 {
        let corner = to_screen(self.at.as_vec2());
        let size = self.size.as_vec2();
        let along = (x - corner.x).clamp(0.0, size.x + size.y);
        let front = along.min(size.x);
        let back = (along - size.y).max(0.0);
        let east = match self.building {
            // Под сводом ходят: его лицо всегда впереди.
            GateArch => front,
            _ => (front + back) / 2.0,
        };
        corner.y + along / 2.0 - east
    }
}

impl Picture {
    fn rect(&self) -> Rect {
        let size = Vec2::new(self.sheet.width as f32, self.sheet.height as f32);
        Rect::from_corners(self.corner.as_vec2(), self.corner.as_vec2() + size)
    }

    /// Столбцы картинки: место в мире и высота, по которой он встаёт в глубину.
    pub fn strips(&self) -> impl Iterator<Item = (Rect, f32)> {
        let whole = self.rect();
        (0..self.sheet.width as u32 / STRIP).map(move |index| {
            let left = whole.min.x + (index * STRIP) as f32;
            let strip = Rect::new(left, whole.min.y, left + STRIP as f32, whole.max.y);
            (strip, self.site.floor(strip.center().x))
        })
    }

    #[cfg(test)]
    pub fn sheet(&self) -> &PixelSheet {
        &self.sheet
    }

    /// Закрывает ли здание большую часть героя.
    pub fn hides(&self, hero: Rect) -> bool {
        let seen = hero.intersect(self.rect());
        if seen.is_empty() || hero.min.y <= self.site.floor(hero.center().x) {
            return false;
        }
        let dots = seen.min.as_ivec2() - self.corner;
        let size = seen.size().as_ivec2();
        let solid = (0..size.x * size.y)
            .map(|index| dots + IVec2::new(index % size.x, index / size.x))
            .filter(|dot| {
                let row = self.sheet.height - 1 - dot.y as usize;
                self.sheet.rgba[(row * self.sheet.width + dot.x as usize) * 4 + 3] > 0
            })
            .count();
        solid as f32 > hero.size().element_product() * 0.4
    }
}

/// Все постройки усадьбы для кадра без окна.
#[cfg(test)]
pub(super) fn pictures() -> &'static [Picture] {
    &PICTURES
}

fn plan_of(tile: IVec2) -> Vec2 {
    to_plan((tile.as_vec2() + 0.5) * TILE_SIZE)
}

/// Дорожки усадьбы. Края у них ровные, а не по тайлам.
fn is_path(plan: Vec2) -> bool {
    let Vec2 { x: east, y } = plan / TILE_SIZE;
    let x = (east - 8.5).abs();
    let ring = (plan - FOUNTAIN.as_vec2()).length() / TILE_SIZE;
    // От дороги к дверям корпусов, от нижней дорожки к домикам.
    let is_step = (x - 32.5).abs() < 1.0 && (3.0..5.0).contains(&y)
        || (x - 24.0).abs() < 0.9 && (-44.0..-42.4).contains(&y);
    SITES[0].is_near(plan, 3.0 * TILE_SIZE)
        || x < 2.5 && (-46.0..47.0).contains(&y)
        || ring < 6.0
        || (12.0..14.5).contains(&ring)
        || (1.0..3.0).contains(&y) && x < 51.0
        || is_step
        || x < 47.0 && (-46.0..1.0).contains(&y) && (y < -44.0 || x > 45.0)
        || (23.0..25.0).contains(&x) && (17.0..69.0).contains(&y)
        || (67.0..69.0).contains(&y) && x < 25.0
        || (17.0..19.0).contains(&y) && (13.6..49.0).contains(&x)
}

/// Цвет мощения и тень от построек в точке мира.
fn ground_color(pixel: IVec2, sites: &[Site]) -> [u8; 4] {
    let plan = to_plan(pixel.as_vec2() + 0.5);
    let is_shaded = sites.iter().any(|site| {
        let from = plan - site.at.as_vec2();
        let size = site.size.as_vec2();
        // Солнце на западе: тень уходит вдоль фасада на восток.
        let away = from.x - size.x;
        let low = (away * 0.3).max(0.0);
        let under = site.building == GateArch && site.is_near(plan, 0.0);
        under
            || (0.0..site.building.shadow()).contains(&away)
                && (low..size.y + low).contains(&from.y)
    });
    let night = palette::rgba('z').expect("цвет тени есть в палитре");
    if !is_path(plan) {
        // Видеокарта смешивает иначе, чем графический редактор, поэтому не 0,42.
        if is_shaded {
            return [
                night[0],
                night[1],
                night[2],
                (super::SHADOW_OPACITY * 255.0) as u8,
            ];
        }
        // Газон за оградой подстрижен полосами.
        let is_mown = (WEST..EAST).contains(&(plan.x as i32))
            && (FENCE + 24..NORTH).contains(&(plan.y as i32))
            && (plan.x / MOWING).floor() as i32 % 2 == 0;
        let light = palette::rgba('X').expect("цвет газона есть в палитре");
        return [light[0], light[1], light[2], if is_mown { 30 } else { 0 }];
    }
    let edge = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
        .into_iter()
        .any(|way| !is_path(plan + way * 2.0));
    let dot = plan.floor().as_ivec2();
    // Ровный серый камешник без плиток, по краю светлый бордюр.
    let symbol = match hash(0, 76, dot.div_euclid(IVec2::splat(2))) % 24 {
        _ if edge && (dot.x + dot.y).rem_euclid(16) == 0 => 'x',
        _ if edge => 'l',
        0..=2 => 'i',
        3..=4 => 'x',
        _ => 'm',
    };
    let mut color = palette::rgba(symbol).expect("цвет мощения есть в палитре");
    if is_shaded {
        for (channel, dark) in color.iter_mut().zip(night).take(3) {
            *channel = (f32::from(*channel) * 0.58 + f32::from(dark) * 0.42) as u8;
        }
    }
    color
}

/// Мощение и тени чанка одной картинкой.
pub(super) fn ground(coord: IVec2) -> PixelSheet {
    let side = CHUNK_SIZE * TILE_SIZE as i32;
    let corner = coord * side;
    let middle = to_plan((corner + side / 2).as_vec2());
    // Чанк на плане — ромб, дальше его углов и самой длинной тени смотреть незачем.
    let reach = side as f32 * 0.75 + 60.0;
    let near: Vec<_> = SITES
        .iter()
        .copied()
        .filter(|site| site.is_near(middle, reach))
        .collect();
    let rgba = (0..side * side)
        .flat_map(|index| {
            let pixel = corner + IVec2::new(index % side, side - 1 - index / side);
            ground_color(pixel, &near)
        })
        .collect();
    PixelSheet {
        width: side as usize,
        height: side as usize,
        rgba,
    }
}

/// Занят ли тайл постройкой. Запас в полклетки держит ноги героя у самой стены, но не в ней.
fn occupied(tile: IVec2) -> bool {
    let plan = plan_of(tile);
    let mut sites = SITES.iter();
    sites.any(|site| site.building != GateArch && site.is_near(plan, TILE_SIZE * 0.5))
}

/// Дорожка, постройка или партер: деревьям здесь не место.
fn is_tended(tile: IVec2) -> bool {
    let plan = plan_of(tile);
    // Мощение без ровных краёв тайла: хватает его середины и углов ромба.
    let half = TILE_SIZE * 0.75;
    let near = [
        (0.0, 0.0),
        (half, half),
        (-half, -half),
        (half, -half),
        (-half, half),
    ];
    occupied(tile)
        || near
            .into_iter()
            .any(|(x, y)| is_path(plan + Vec2::new(x, y)))
        || BEDS.iter().any(|bed| {
            let from = (plan - bed.as_vec2()).abs().max_element();
            from < BED_HALF as f32 + TILE_SIZE
        })
}

fn cell(tile: IVec2) -> Cell {
    let plan = plan_of(tile);
    let IVec2 { x, y } = (plan / TILE_SIZE).floor().as_ivec2();
    let from_axis = (x - 8).abs();
    if occupied(tile) {
        return Cell {
            ground: Ground::Grass,
            object: Some(Object::Wall),
        };
    }
    if from_axis >= 52 || !(-53..=77).contains(&y) {
        return Cell::empty(Ground::Rock);
    }
    // Под мощением — гравий, но только там, где он не выглянет из-под ровного края.
    let half = TILE_SIZE * 1.0;
    let covered = [
        (half, 0.0),
        (-half, 0.0),
        (0.0, half),
        (0.0, -half),
        (0.0, 0.0),
    ];
    if covered
        .into_iter()
        .all(|(x, y)| is_path(plan + Vec2::new(x, y)))
    {
        return Cell::empty(Ground::Gravel);
    }
    let bed = BEDS.iter().map(|bed| (plan - bed.as_vec2()).abs());
    if let Some(from) = bed
        .into_iter()
        .find(|from| from.max_element() < BED_HALF as f32)
    {
        // Дорожки крест-накрест делят партер на четыре цветника.
        let is_walk = from.min_element() < TILE_SIZE * 1.5;
        return Cell::empty(if is_walk {
            Ground::Grass
        } else {
            Ground::Flowers
        });
    }
    if is_tended(tile) {
        return Cell::empty(Ground::Grass);
    }
    Cell {
        ground: Ground::Grass,
        object: spot(tile).map(|_| Object::Tree),
    }
}

/// Тайл под серединой клетки плана.
fn tile_of(cell: IVec2) -> IVec2 {
    tile_at(to_screen((cell.as_vec2() + 0.5) * TILE_SIZE))
}

/// Клетка плана, на которой растёт дерево этого тайла. Деревья стоят ровно и одинаково
/// по обе стороны от оси, а посередине остаётся открытый газон.
fn spot(tile: IVec2) -> Option<IVec2> {
    let is_spot = |cell: IVec2| {
        let (x, y) = ((cell.x - 8).abs(), cell.y);
        match y {
            // Аллеи парадного парка: вдоль оси и вдоль крайних дорожек.
            -42..=-3 => matches!(x, 8 | 41) && y.rem_euclid(7) == 4,
            // Сад у ограды рядами в шахматном порядке.
            22..=66 => match x {
                30 | 44 => y.rem_euclid(9) == 5,
                37 => y.rem_euclid(9) == 0,
                _ => false,
            },
            73 => x % 9 == 4,
            _ => false,
        }
    };
    // Клетка и тайл не совпадают один к одному, поэтому смотрим и соседние.
    let near = (plan_of(tile) / TILE_SIZE).floor().as_ivec2();
    (0..9)
        .map(|index| near + IVec2::new(index % 3, index / 3) - 1)
        .find(|cell| is_spot(*cell) && tile_of(*cell) == tile)
}

/// Аллеи липовые, а в саду деревья разные.
pub(super) fn tree(tile: IVec2) -> Plant {
    let garden = [
        Plant::BigTree,
        Plant::Birch,
        Plant::Spruce,
        Plant::BigTreeSecond,
        Plant::BigAutumnTree,
        Plant::BirchSecond,
        Plant::BigTreeThird,
        Plant::SpruceSecond,
    ];
    let look = hash(0, 77, tile) as usize;
    match spot(tile) {
        Some(cell) if cell.y > 5 => garden[look % garden.len()],
        _ => [Plant::Linden, Plant::LindenSecond][look % 2],
    }
}

pub(super) fn chunk(coord: IVec2) -> Chunk {
    Chunk::from_fn(|local| cell(coord * CHUNK_SIZE + local))
}

/// Вырезает из картинки, которая занимает в мире `whole`, часть внутри `part`.
fn cut(sheet: &PixelSheet, whole: Rect, part: Rect) -> PixelSheet {
    let size = part.size().as_usizevec2();
    let left = (part.min.x - whole.min.x) as usize;
    let top = (whole.max.y - part.max.y) as usize;
    let rgba = (top..top + size.y)
        .flat_map(|row| {
            let start = (row * sheet.width + left) * 4;
            &sheet.rgba[start..start + size.x * 4]
        })
        .copied()
        .collect();
    PixelSheet {
        width: size.x,
        height: size.y,
        rgba,
    }
}

/// Кусок постройки. Внутри — её номер: прозрачными все куски становятся вместе.
#[derive(Component)]
pub struct Part(usize);

/// Здание больше чанка, поэтому чанк показывает только то, что лежит над ним самим.
/// Иначе дворец появлялся бы на глазах, когда загрузится чанк с его серединой.
pub(super) fn spawn(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    root: Entity,
    coord: IVec2,
) {
    let side = CHUNK_SIZE as f32 * TILE_SIZE;
    let corner = coord.as_vec2() * side;
    let area = Rect::from_corners(corner, corner + side);
    commands.spawn((
        ChildOf(root),
        Sprite::from_image(images.add(ground(coord).into_image())),
        Transform::from_translation(area.center().extend(PAVING_Z)),
    ));
    for (index, picture) in PICTURES.iter().enumerate() {
        let whole = picture.rect();
        let shown = whole.intersect(area);
        if shown.is_empty() {
            continue;
        }
        let image = images.add(cut(&picture.sheet, whole, shown).into_image());
        for (strip, floor) in picture.strips() {
            let part = strip.intersect(area);
            if part.is_empty() {
                continue;
            }
            let left = part.min.x - shown.min.x;
            commands.spawn((
                ChildOf(root),
                Part(index),
                Sprite {
                    rect: Some(Rect::new(left, 0.0, left + part.width(), part.height())),
                    ..Sprite::from_image(image.clone())
                },
                Transform::from_translation(part.center().extend(depth(floor))),
            ));
        }
    }
}

/// Здание, за которым или под которым стоит герой, становится прозрачным целиком.
pub(super) fn fade_buildings(
    time: Res<Time>,
    player: Single<&Player>,
    mut parts: Query<(&Part, &mut Sprite)>,
) {
    let hero = player.sprite_rect();
    let hides: Vec<_> = PICTURES.iter().map(|picture| picture.hides(hero)).collect();
    for (Part(index), mut sprite) in &mut parts {
        let target = if hides[*index] { FADED } else { 1.0 };
        fade(&mut sprite, target, time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::hero::HERO_HEIGHT,
        world::{WorldMap, reachable},
    };
    use std::collections::HashSet;

    fn estate() -> WorldMap {
        let mut map = WorldMap::new(START);
        for x in -8..=11 {
            for y in -7..=5 {
                let coord = IVec2::new(x, y);
                map.insert(coord, chunk(coord));
            }
        }
        map
    }

    fn find(building: Building) -> &'static Picture {
        let mut pictures = PICTURES.iter();
        let found = pictures.find(|picture| picture.site.building == building);
        found.expect("постройка есть на карте")
    }

    #[test]
    fn walk_from_gate_to_palace_without_musical_items() {
        let map = estate();
        let reached = reachable(&map);
        assert!((plan_of(START).x - AXIS as f32).abs() < TILE_SIZE);
        // Вдоль оси: ворота, обход цветника, вход во дворец.
        for y in (0..46).filter(|y| !(22..=30).contains(y)) {
            assert!(reached.contains(&tile_of(IVec2::new(8, y))), "{y}");
        }
        // К дверям и вокруг дворца.
        for (x, y) in [
            (-24, 3),
            (41, 3),
            (-15, -44),
            (32, -44),
            (-9, 52),
            (22, 52),
            (8, 60),
        ] {
            assert!(reached.contains(&tile_of(IVec2::new(x, y))), "{x}, {y}");
        }
        for middle in BEDS {
            assert!(reached.contains(&tile_at(to_screen(middle.as_vec2()))));
        }
        for (_, chunk) in map.chunks() {
            assert!(chunk.sources().next().is_none() && chunk.hidden.is_empty());
        }
    }

    #[test]
    fn one_arrow_leads_through_the_gate_and_along_the_walls() {
        use crate::player::along_paths;
        let map = estate();
        let walk = |from: Vec2, way: Vec2| {
            let mut player = Player::new(from);
            for _ in 0..60 * 5 {
                player.walk(&map, along_paths(way), 1.0 / 60.0);
            }
            to_plan(player.pixel_position())
        };
        let gate = walk(map.start_position(), Vec2::Y);
        assert!(
            gate.y > 300.0 && (gate.x - AXIS as f32).abs() < 48.0,
            "{gate}"
        );
        // Прижимаясь к стене корпуса, герой скользит вдоль неё.
        let wall = Vec2::new(-520.0, FENCE as f32 - 14.0);
        let along = walk(to_screen(wall), Vec2::X);
        assert!(along.x > -300.0 && along.y < FENCE as f32, "{along}");
    }

    #[test]
    fn trees_and_wings_are_the_same_on_both_sides_of_the_axis() {
        let trees: HashSet<_> = estate()
            .chunks()
            .flat_map(|(coord, _)| (0..CHUNK_SIZE * CHUNK_SIZE).map(move |index| (coord, index)))
            .map(|(coord, i)| coord * CHUNK_SIZE + IVec2::new(i % CHUNK_SIZE, i / CHUNK_SIZE))
            .filter(|tile| cell(*tile).object == Some(Object::Tree))
            .filter_map(spot)
            .collect();
        assert!(trees.len() > 50, "деревьев всего {}", trees.len());
        let lonely: Vec<_> = trees
            .iter()
            .filter(|cell| !trees.contains(&IVec2::new(16 - cell.x, cell.y)))
            .collect();
        assert!(lonely.is_empty(), "{lonely:?}");
        let wings = SITES.iter().filter(|site| site.building == Wing);
        let ends: Vec<_> = wings
            .map(|wing| (wing.at.x, wing.at.x + wing.size.x))
            .collect();
        assert_eq!(ends.len(), 2);
        assert_eq!(ends[0].0 + ends[1].1, 2 * AXIS);
        assert_eq!(ends[0].1 + ends[1].0, 2 * AXIS);
    }

    #[test]
    fn nobody_walks_through_walls_or_out_of_the_estate() {
        let map = estate();
        let reached = reachable(&map);
        for tile in &reached {
            let plan = plan_of(*tile);
            assert!(plan.x.abs() < 1000.0 && plan.y.abs() < 1300.0, "{tile}");
            for site in SITES.iter().filter(|site| site.building != GateArch) {
                assert!(!site.is_near(plan, 0.0), "{site:?}, {tile}");
            }
        }
        // Ограда сплошная: без ворот из парка в сад не попасть.
        let is_gate = |tile: IVec2| {
            let plan = plan_of(tile);
            (plan.x - AXIS as f32).abs() < GATE as f32
                && (FENCE..FENCE + 40).contains(&(plan.y as i32))
        };
        let mut seen = HashSet::from([START]);
        let mut next = vec![START];
        while let Some(from) = next.pop() {
            for step in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
                let tile = from + step;
                if reached.contains(&tile) && !is_gate(tile) && seen.insert(tile) {
                    next.push(tile);
                }
            }
        }
        assert!(!seen.contains(&tile_of(IVec2::new(8, 20))));
    }

    #[test]
    fn whoever_stands_before_a_wall_is_drawn_over_it() {
        for picture in PICTURES.iter() {
            let Site { at, size, building } = picture.site;
            let (at, size) = (at.as_vec2(), size.as_vec2());
            let screen = |plan: Vec2| {
                let place = to_screen(plan);
                (place.y, picture.site.floor(place.x))
            };
            for part in 1..10 {
                let along = size * part as f32 / 10.0;
                for front in [Vec2::new(along.x, -4.0), Vec2::new(size.x + 4.0, along.y)] {
                    let (hero, wall) = screen(at + front);
                    assert!(hero < wall, "{building:?}, {front}");
                }
                for back in [Vec2::new(along.x, size.y + 4.0), Vec2::new(-4.0, along.y)] {
                    let (hero, wall) = screen(at + back);
                    assert!(hero > wall, "{building:?}, {back}");
                }
            }
        }
    }

    #[test]
    fn building_fades_only_when_the_hero_is_behind_it() {
        let palace = find(Palace);
        let middle = palace.site.at.as_vec2() + palace.site.size.as_vec2() / 2.0;
        let hero = |plan: Vec2| {
            let feet = to_screen(plan);
            Rect::new(feet.x - 8.0, feet.y, feet.x + 8.0, feet.y + HERO_HEIGHT)
        };
        let step = Vec2::Y * (palace.site.size.y as f32 / 2.0 + 12.0);
        assert!(palace.hides(hero(middle + step)));
        assert!(!palace.hides(hero(middle - step)));
        assert!(!palace.hides(hero(middle - step * 4.0)));
    }

    #[test]
    fn hero_of_usual_height_fits_under_the_gate() {
        assert!(buildings::GATE_VAULT as f32 > HERO_HEIGHT + 8.0);
        // Ворота, цветник и вход во дворец стоят на одной оси.
        let arch = find(GateArch).site;
        assert_eq!(arch.at.x + arch.size.x / 2, AXIS);
        assert_eq!(find(Palace).site.at.x + PALACE_AXIS, AXIS);
    }

    #[test]
    fn sprites_of_chunks_make_up_whole_buildings() {
        let mut world = World::new();
        let mut images = Assets::<Image>::default();
        for x in -8..=11 {
            for y in -7..=6 {
                let root = world.spawn_empty().id();
                spawn(&mut world.commands(), &mut images, root, IVec2::new(x, y));
            }
        }
        world.flush();
        let mut shown = 0.0;
        let mut sprites = world.query::<(&Part, &Sprite, &Transform)>();
        for (Part(index), sprite, transform) in sprites.iter(&world) {
            let size = sprite.rect.expect("кусок вырезан").size();
            let place = Rect::from_center_size(transform.translation.truncate(), size);
            assert_eq!(place.min, place.min.round());
            let whole = PICTURES[*index].rect();
            assert_eq!(place.intersect(whole), place);
            shown += size.element_product();
        }
        let all = PICTURES
            .iter()
            .map(|picture| picture.rect().size().element_product());
        assert_eq!(shown, all.sum::<f32>());
    }
}
