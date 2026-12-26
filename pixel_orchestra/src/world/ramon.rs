//! Усадьба в Рамони в изометрии. План чертится в клетках на восток и на север, а в мир
//! ложится повёрнутым: стены идут по диагоналям 2:1, ось от ворот к дворцу — вправо и вверх.
//! Остальная игра видит обычные тайлы, поэтому ходьба, свет и погода прежние.
//!
//! Дороги, дома, склон и густота деревьев взяты с карты (`plan`), здесь они показаны и
//! заселены. Контуры © участники OpenStreetMap (ODbL). <https://www.openstreetmap.org/copyright>
//! Масштаб 10,5 точки на метр: герой ростом 32 точки, в дверь и в ворота он проходит.
mod buildings;
mod facade;
mod plan;
mod relief;

use std::{collections::HashMap, sync::LazyLock};

use super::{
    CHUNK_SIZE, Cell, Chunk, Ground, Object, TILE_SIZE, depth,
    iso::{STRIP, shaded, to_screen},
    noise::{chance, hash},
    tile_at,
    view::{FADED, fade},
};
use crate::{
    art::{palette, pixels::PixelSheet, plants::Plant, shrubs::Shrub},
    player::Player,
};
use bevy::prelude::*;
use buildings::{
    Building::{self, *},
    PALACE, PALACE_AXIS, Roofing,
};
use plan::{Cover, Near, PLAN, Roof, from_middle};
pub(crate) use relief::along_ground;
#[cfg(test)]
pub(super) use relief::on_screen;
use relief::{EAST_STAIR, Kind, LOWER, NORTH_STAIR, Surface, UPPER};

/// Перед воротами, на оси усадьбы.
pub const START: IVec2 = IVec2::new(12, -3);

/// Ось усадьбы в точках плана: на ней ворота, цветник и вход во дворец.
const AXIS: i32 = 136;
/// Передняя стена ворот.
const GATES: i32 = 80;
/// Ширина проёма ворот и стороны их башен.
const GATE: i32 = 84;
const GATE_TOWER: i32 = 46;
/// Размеры корпуса.
const WING: IVec2 = IVec2::new(368, 112);
/// Фасад дворца: дом на карте глубже нарисованного, середины у них общие.
const PALACE_FRONT: i32 = 680;
const FENCE_THICK: i32 = 12;
/// Толщина перил.
const RAIL: i32 = 10;
/// Два партера на лужайке и круглая клумба парка.
const BEDS: [Vec2; 2] = [Vec2::new(-190.0, -430.0), Vec2::new(440.0, -430.0)];
const PARK_BED: Vec2 = Vec2::new(110.0, -1381.0);

/// Мощение лежит на земле, но под цветами и следами.
const PAVING_Z: f32 = 0.3;

/// Постройка: место юго-западного угла и размеры основания в точках плана.
#[derive(Debug, Clone, Copy)]
struct Site {
    building: Building,
    at: IVec2,
    size: IVec2,
    /// Высота земли под постройкой, а у перил — под верхним концом.
    level: i32,
}

/// Постройка, готовая к показу. `corner` — левый нижний угол картинки в мире.
pub(super) struct Picture {
    site: Site,
    corner: IVec2,
    sheet: PixelSheet,
}

static SITES: LazyLock<Vec<Site>> = LazyLock::new(sites);
/// Самая длинная тень и запас на край плана.
const SITE_REACH: f32 = 72.0;
static SITES_NEAR: LazyLock<Near<Site>> = LazyLock::new(|| {
    let mut near = Near::default();
    for site in SITES.iter() {
        let (low, size) = (site.at.as_vec2(), site.size.as_vec2());
        near.insert(low - SITE_REACH, low + size + SITE_REACH, *site);
    }
    near
});
/// Здание шире чанка, и каждый чанк берёт отсюда свой кусок.
static PICTURES: LazyLock<Vec<Picture>> =
    LazyLock::new(|| SITES.iter().copied().map(Site::picture).collect());

/// Здания с местом и размером основания. Высота земли под ними ещё не известна:
/// по ним `relief` кладёт цоколи.
fn houses() -> Vec<(Building, IVec2, IVec2)> {
    let half = GATE / 2;
    let tower = IVec2::splat(GATE_TOWER);
    let mut houses = vec![
        (Palace, IVec2::new(AXIS - PALACE_AXIS, PALACE_FRONT), PALACE),
        (
            ClockTower,
            IVec2::new(AXIS - half - GATE_TOWER, GATES),
            tower,
        ),
        (GateTower, IVec2::new(AXIS + half, GATES), tower),
        (
            GateArch,
            IVec2::new(AXIS - half, GATES + 6),
            IVec2::new(GATE, 34),
        ),
        (Wing, IVec2::new(-450, 96), WING),
        (Wing, IVec2::new(360, 24), WING),
        (Fountain, IVec2::new(131 - 52, 412 - 52), IVec2::splat(104)),
        (
            WaterTower,
            IVec2::new(-1408 - 56, -1075 - 56),
            IVec2::splat(112),
        ),
    ];
    houses.extend(PLAN.houses.iter().map(|house| {
        let roof = match house.roof {
            Roof::Grey => Roofing::Metal,
            Roof::Red => Roofing::RedTiles,
        };
        (Service(house.floors, roof), house.at, house.size)
    }));
    houses
}

/// Основания зданий, которым нужен цоколь: под аркой и фонтаном земля ровная.
fn footprints() -> Vec<(Vec2, Vec2)> {
    let is_solid = |building| !matches!(building, GateArch | Fountain);
    let houses = houses().into_iter();
    houses
        .filter(|(building, ..)| is_solid(*building))
        .map(|(_, at, size)| (at.as_vec2(), (at + size).as_vec2()))
        .collect()
}

fn sites() -> Vec<Site> {
    let site = |(building, at, size): (Building, IVec2, IVec2)| {
        let middle = at.as_vec2() + size.as_vec2() / 2.0;
        Site {
            building,
            at,
            size,
            level: relief::height(middle).round() as i32,
        }
    };
    let mut sites: Vec<_> = houses().into_iter().map(site).collect();
    let mut stone = |x: f32, y: f32, w: f32, d: f32| {
        let (at, size) = (Vec2::new(x, y).as_ivec2(), Vec2::new(w, d).as_ivec2());
        sites.push(site((Balustrade, at, size)));
    };
    let thick = FENCE_THICK as f32;
    let rail = RAIL as f32;
    // Верхняя терраса: сзади открыта широкой лестницей, с боков закрыта перилами.
    let behind = (PALACE_FRONT + PALACE.y) as f32 + 4.0;
    for x in [UPPER.0.x, UPPER.1.x - thick] {
        stone(x, behind, thick, UPPER.1.y - behind);
    }
    let (low, high) = LOWER;
    let back = high.y - thick;
    stone(low.x, low.y, thick, back - low.y);
    stone(low.x, back, NORTH_STAIR.0 - rail - low.x, thick);
    stone(
        NORTH_STAIR.1 + rail,
        back,
        high.x - NORTH_STAIR.1 - rail,
        thick,
    );
    let east = high.x - thick;
    stone(east, low.y, thick, EAST_STAIR.0 - rail - low.y);
    stone(east, EAST_STAIR.1 + rail, thick, back - EAST_STAIR.1 - rail);
    for stair in relief::railed_stairs() {
        let size = stair.high - stair.low;
        let is_east = stair.fall.x > 0.0;
        let (sides, size) = if is_east {
            (
                [stair.low - Vec2::Y * rail, stair.low + Vec2::Y * size.y],
                Vec2::new(size.x, rail),
            )
        } else {
            (
                [stair.low - Vec2::X * rail, stair.low + Vec2::X * size.x],
                Vec2::new(rail, size.y),
            )
        };
        sites.extend(sides.map(|at| Site {
            building: Rail,
            at: at.as_ivec2(),
            size: size.as_ivec2(),
            level: relief::LOWER_LEVEL as i32,
        }));
    }
    for line in &PLAN.fences {
        for ends in line.windows(2) {
            fence(&mut sites, ends[0], ends[1]);
        }
    }
    sites
}

/// Ограда вдоль линии карты. Модель идёт только вдоль осей, поэтому косая линия ложится
/// короткими кусками, а на склоне они спускаются уступами. У дорог остаются проходы.
fn fence(sites: &mut Vec<Site>, from: Vec2, to: Vec2) {
    const PIECE: f32 = 72.0;
    let way = to - from;
    let is_wide = way.x.abs() > way.y.abs();
    let (from, to) = match if is_wide { way.x } else { way.y } < 0.0 {
        true => (to, from),
        false => (from, to),
    };
    let long = way.abs().max_element();
    let count = (long / PIECE).round().max(1.0);
    for index in 0..count as i32 {
        let ends = [index, index + 1].map(|index| from.lerp(to, index as f32 / count).round());
        let middle = (ends[0] + ends[1]) / 2.0;
        let long = ((ends[1] - ends[0]).max_element() as i32 - FENCE_THICK).max(FENCE_THICK + 4);
        let across = FENCE_THICK / 2;
        let (post, piece, size) = if is_wide {
            let at = IVec2::new(ends[0].x as i32, middle.y as i32 - across);
            (
                at,
                at + IVec2::X * FENCE_THICK,
                IVec2::new(long, FENCE_THICK),
            )
        } else {
            let at = IVec2::new(middle.x as i32 - across, ends[0].y as i32);
            (
                at,
                at + IVec2::Y * FENCE_THICK,
                IVec2::new(FENCE_THICK, long),
            )
        };
        for (at, size) in [(post, IVec2::splat(FENCE_THICK)), (piece, size)] {
            let (low, size_f) = (at.as_vec2(), size.as_vec2());
            let is_free = (0..=8).all(|step| {
                let place = low + size_f * step as f32 / 8.0;
                let is_open = |shift: Vec2| {
                    matches!(
                        PLAN.cover(place + shift),
                        Cover::Wild | Cover::Lawn | Cover::Lot
                    )
                };
                [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                    .into_iter()
                    .all(|way| is_open(way * 10.0))
                    && !sites
                        .iter()
                        .any(|site| site.building != Fence && site.is_near(place, 1.0))
            });
            if is_free {
                sites.push(Site {
                    building: Fence,
                    at,
                    size,
                    level: relief::height(low + size_f / 2.0).round() as i32,
                });
            }
        }
    }
}

impl Site {
    /// Место угла на экране вместе с высотой.
    fn corner(self) -> Vec2 {
        to_screen(self.at.as_vec2()) + Vec2::Y * self.level as f32
    }

    fn picture(self) -> Picture {
        let (sheet, low) = self.building.model(self.size).draw();
        Picture {
            corner: self.corner().as_ivec2() + low,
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
        let corner = self.corner();
        let size = self.size.as_vec2();
        let along = (x - corner.x).clamp(0.0, size.x + size.y);
        let front = along.min(size.x);
        let back = (along - size.y).max(0.0);
        let east = match self.building {
            // Под сводом ходят: его лицо всегда впереди.
            GateArch => front,
            _ => (front + back) / 2.0,
        };
        // Перила спускаются вместе с лестницей.
        let down = match self.building {
            Rail => along.min(size.max_element()) / 2.0,
            _ => 0.0,
        };
        corner.y + along / 2.0 - east - down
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

fn middle_of(tile: IVec2) -> Vec2 {
    (tile.as_vec2() + 0.5) * TILE_SIZE
}

#[cfg(test)]
fn plan_of(tile: IVec2) -> Vec2 {
    relief::seen(middle_of(tile)).plan
}

/// Чем земля покрыта на самом деле: каменные террасы лежат поверх плана.
fn cover_at(plan: Vec2) -> Cover {
    match relief::surface(plan) {
        Surface::Slope => PLAN.cover(plan),
        _ => Cover::Brick,
    }
}

fn is_paved(cover: Cover) -> bool {
    !matches!(cover, Cover::Wild | Cover::Lawn | Cover::Lot)
}

/// Солнце на западе: склон к нему светлее, склон на восток и от зрителя темнее. Тонов
/// немного, между ними переход в шахматном порядке. Ноль — ровная земля.
fn slope_light(climb: Vec2, dot: IVec2) -> i32 {
    const ORDER: [f32; 4] = [0.125, 0.625, 0.875, 0.375];
    let facing = climb.x + climb.y * 0.8;
    let turn = (dot.x.rem_euclid(2) + dot.y.rem_euclid(2) * 2) as usize;
    ((facing * 13.0 + ORDER[turn]).floor() as i32).clamp(-4, 3)
}

fn mix(color: [u8; 4], other: [u8; 4], part: f32) -> [u8; 4] {
    let mut mixed = color;
    for (channel, other) in mixed.iter_mut().zip(other).take(3) {
        *channel = (f32::from(*channel) * (1.0 - part) + f32::from(other) * part) as u8;
    }
    mixed
}

fn stone(symbol: char) -> [u8; 4] {
    palette::rgba(symbol).expect("цвет камня есть в палитре")
}

fn is_shaded(plan: Vec2, seen: relief::Seen) -> bool {
    let under_wall = relief::solids_near(plan).iter().any(|solid| {
        let away = plan.x - solid.high.x;
        let drop = solid.level - seen.height;
        solid.kind != Kind::Stair
            && drop > 4.0
            && (0.0..drop.min(36.0)).contains(&away)
            && (solid.low.y..solid.high.y).contains(&plan.y)
    });
    under_wall
        || SITES_NEAR.at(plan).iter().any(|site| {
            // Тень не перепрыгивает на другую террасу.
            if (site.level as f32 - seen.height).abs() > 60.0 {
                return false;
            }
            let from = plan - site.at.as_vec2();
            let size = site.size.as_vec2();
            // Солнце на западе: тень уходит вдоль фасада на восток. От круглых стен она начинается
            // у середины, а не у края квадрата, в который они вписаны.
            let (start, size) = match site.building {
                WaterTower => (size.x * 0.6, size * 0.8),
                _ => (size.x, size),
            };
            let away = from.x - start;
            let low = (away * 0.3).max(0.0);
            let under = site.building == GateArch && site.is_near(plan, 0.0);
            under
                || (0.0..site.building.shadow()).contains(&away)
                    && (low..size.y + low).contains(&from.y)
        })
}

/// Цвет покрытия без света.
fn paving(cover: Cover, plan: Vec2) -> [u8; 4] {
    let dot = plan.floor().as_ivec2();
    let is_edge = || {
        let ways = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter();
        ways.map(|way| cover_at(plan + way * 2.0))
            .any(|near| !is_paved(near))
    };
    let look = hash(0, 76, dot.div_euclid(IVec2::splat(2))) % 24;
    stone(match cover {
        Cover::Road => match look {
            _ if is_edge() => 'm',
            0..=2 => 'd',
            3 => 'm',
            _ => 'x',
        },
        // Плиты вперевязку.
        Cover::Brick => {
            let row = dot.y.div_euclid(12);
            let along = dot.x + row.rem_euclid(2) * 12;
            match hash(0, 83, IVec2::new(along.div_euclid(24), row)) % 5 {
                _ if is_edge() => 'l',
                _ if dot.y.rem_euclid(12) == 0 || along.rem_euclid(24) == 0 => 'm',
                0 => 'l',
                1 => 'i',
                _ => 'a',
            }
        }
        // Ровный серый камешник без плиток, по краю светлый бордюр.
        _ => match look {
            _ if is_edge() && (dot.x + dot.y).rem_euclid(16) == 0 => 'x',
            _ if is_edge() => 'l',
            0..=2 => 'i',
            3..=4 => 'x',
            _ => 'm',
        },
    })
}

/// Ступени лестницы по склону: пролёты по девять ступеней, между ними площадки, сбоку бортик.
fn hill_step(along: f32, inside: f32) -> char {
    const FLIGHT: f32 = 96.0;
    const LANDING: f32 = 24.0;
    let step = along % FLIGHT;
    match inside {
        ..4.0 => 'I',
        ..5.5 => 'x',
        _ if step < LANDING => 'a',
        _ => match step % relief::TREAD {
            6.5.. => 'w',
            ..1.0 => 'x',
            _ => 'a',
        },
    }
}

/// Цвет мощения, склона и тени от построек в точке мира.
fn ground_color(pixel: IVec2) -> [u8; 4] {
    let seen = relief::seen(pixel.as_vec2() + 0.5);
    if let Some(wall) = seen.wall {
        return wall_color(seen.plan, wall);
    }
    let plan = seen.plan;
    let surface = relief::surface(plan);
    let is_shaded = is_shaded(plan, seen);
    let night = stone('z');
    let shade = |color| match is_shaded {
        true => mix(color, night, 0.42),
        false => color,
    };
    match surface {
        Surface::Tread => {
            let look = hash(0, 81, plan.floor().as_ivec2().div_euclid(IVec2::splat(3))) % 9;
            return shade(stone(if look == 0 { 'l' } else { 'a' }));
        }
        Surface::Nose => return shade(stone('w')),
        Surface::Riser => return shade(stone('x')),
        Surface::Terrace => return shade(paving(Cover::Brick, plan)),
        Surface::Plinth => return shade(stone('m')),
        Surface::Slope => {}
    }
    let climb = relief::climb(plan);
    let light = slope_light(climb, pixel);
    let sun = stone('4');
    let cover = PLAN.cover(plan);
    if is_paved(cover) {
        let color = match cover {
            Cover::Steps(along, inside) => stone(hill_step(along, inside)),
            _ => paving(cover, plan),
        };
        let color = match light {
            ..0 => mix(color, night, 0.09 * -light as f32),
            _ => mix(color, stone('w'), 0.09 * light as f32),
        };
        return shade(color);
    }
    // Видеокарта смешивает иначе, чем графический редактор, поэтому не 0,42.
    let over = |color: [u8; 4], part: f32| [color[0], color[1], color[2], (part * 255.0) as u8];
    if is_shaded {
        return over(night, super::SHADOW_OPACITY);
    }
    // Борозды идут по одной высоте: по их изгибу и частоте видно, куда и как круто падает земля.
    const LEDGE: f32 = 14.0;
    let steep = climb.length();
    if steep > 0.1 && cover != Cover::Lot {
        let from = seen.height.rem_euclid(LEDGE) / steep;
        let tuft = hash(0, 82, plan.as_ivec2().div_euclid(IVec2::splat(14))) % 8;
        if tuft < 6 && from < 6.0 {
            // Под бровкой тень, на самой бровке свет.
            return match from < 3.0 {
                true => over(stone('1'), 0.8),
                false => over(sun, 0.36),
            };
        }
    }
    match light {
        ..0 => over(night, 0.16 * -light as f32),
        0 => [0; 4],
        _ => over(sun, 0.15 * light as f32),
    }
}

/// Стена террасы: белая кромка, кирпич и каменный низ. У дома на склоне цоколь весь каменный.
/// Грань на восток темнее.
fn wall_color(plan: Vec2, wall: relief::Wall) -> [u8; 4] {
    let along = if wall.is_south { plan.x } else { plan.y }.floor() as i32;
    let (up, down) = (wall.up as i32, wall.down as i32);
    let block = if (along + down / 6 * 8).rem_euclid(16) == 0 || down % 6 == 5 {
        'd'
    } else {
        'm'
    };
    let color = match (wall.kind, up) {
        (Kind::Terrace, 0..=3) => 'I',
        (Kind::Terrace, 4) => 'B',
        (Kind::Plinth, 0..=1) => 'l',
        (Kind::Terrace, _) if down > 8 => facade::brick(along, down),
        _ => block,
    };
    stone(if wall.is_south { color } else { shaded(color) })
}

/// Мощение и тени чанка одной картинкой. Считается в фоне, поэтому на одном ядре:
/// остальные в это время рисуют кадр.
pub(super) fn ground(coord: IVec2) -> PixelSheet {
    let side = CHUNK_SIZE * TILE_SIZE as i32;
    let corner = coord * side;
    let mut rgba = vec![0; (side * side * 4) as usize];
    for (index, dot) in rgba.chunks_exact_mut(4).enumerate() {
        let index = index as i32;
        let pixel = corner + IVec2::new(index % side, side - 1 - index / side);
        dot.copy_from_slice(&ground_color(pixel));
    }
    PixelSheet {
        width: side as usize,
        height: side as usize,
        rgba,
    }
}

/// Занято ли место постройкой. Запас в полклетки держит ноги героя у самой стены, но не в ней.
fn occupied(plan: Vec2) -> bool {
    let mut sites = SITES_NEAR.at(plan).iter();
    sites.any(|site| site.building != GateArch && site.is_near(plan, TILE_SIZE * 0.5))
}

/// Дорога, лестница, обрыв или постройка: здесь ничего не растёт.
fn is_busy(plan: Vec2) -> bool {
    let half = TILE_SIZE * 0.75;
    let near = [
        (0.0, 0.0),
        (half, half),
        (-half, -half),
        (half, -half),
        (-half, half),
    ];
    occupied(plan)
        || near
            .into_iter()
            .any(|(x, y)| is_paved(cover_at(plan + Vec2::new(x, y))))
}

fn cell(tile: IVec2) -> Cell {
    let middle = middle_of(tile);
    let plan = relief::seen(middle).plan;
    let solid = |object| Cell {
        ground: Ground::Grass,
        object: Some(object),
    };
    if let Some((object, _)) = PLANTED.get(&tile) {
        return solid(*object);
    }
    // За обведённой областью сплошной лес: дальше карты нет.
    if occupied(plan) || relief::is_edge(middle) || from_middle(plan) > 1.0 {
        return solid(Object::Wall);
    }
    // Под мощением — гравий, но только там, где он не выглянет из-под ровного края.
    let half = TILE_SIZE;
    let covers = [
        (0.0, 0.0),
        (half, 0.0),
        (-half, 0.0),
        (0.0, half),
        (0.0, -half),
    ]
    .map(|(x, y)| cover_at(plan + Vec2::new(x, y)));
    Cell::empty(match covers[0] {
        _ if covers.into_iter().all(is_paved) => Ground::Gravel,
        Cover::Lot => Ground::Path,
        // На лужайке и в парке траву стригут, в лесу она высокая.
        Cover::Wild if plan.y > 900.0 && PLAN.grove(plan) >= 5 => Ground::TallGrass,
        _ => Ground::Grass,
    })
}

/// Посадки по тайлам: что загораживает путь и какое растение видно.
static PLANTED: LazyLock<HashMap<IVec2, (Object, Plant)>> = LazyLock::new(planted);

fn planted() -> HashMap<IVec2, (Object, Plant)> {
    let mut planted = HashMap::new();
    let mut put = |plan: Vec2, object: Object, plant: Plant| {
        let place = relief::on_screen(plan);
        // За стеной террасы дерево не видно: на этом месте экрана уже другая земля.
        let is_seen = relief::seen(place).plan.distance(plan) < 4.0;
        if is_seen {
            planted.entry(tile_at(place)).or_insert((object, plant));
        }
    };
    for row in &PLAN.rows {
        let count = (row.from.distance(row.to) / row.step).round() as i32;
        for index in 0..=count {
            let plan = row.from.lerp(row.to, index as f32 / count as f32);
            if is_busy(plan) || from_middle(plan) > 1.0 {
                continue;
            }
            let second = index % 2 == 1;
            match (row.is_tree, second) {
                (true, false) => put(plan, Object::Tree, Plant::Linden),
                (true, true) => put(plan, Object::Tree, Plant::LindenSecond),
                (false, false) => put(plan, Object::Bush, Plant::Bush),
                (false, true) => put(plan, Object::Bush, Plant::BushSecond),
            }
        }
    }
    for (cell, middle, thick) in PLAN.groves() {
        let part = |salt| (hash(0, salt, cell) % 1000) as f32 / 1000.0;
        let plan = middle + (Vec2::new(part(84), part(85)) - 0.5) * 36.0;
        let from = from_middle(plan);
        let thick = if from > 1.0 { 9 } else { thick };
        // Лес за краем растёт и поперёк дорог, иначе казалось бы, что по ним можно уйти.
        let is_taken = from <= 1.0 && is_busy(plan) || occupied(plan);
        let is_lawn = PLAN.cover(plan) == Cover::Lawn;
        if from > 1.3 || is_taken || is_lawn || part(86) * 9.0 >= f32::from(thick) {
            continue;
        }
        // Редкая зелень — это кусты и молодые деревья, густая — лес.
        if thick < 4 && part(87) < 0.5 {
            let bushes = [Plant::Bush, Plant::BushSecond, Plant::GuelderRose];
            put(plan, Object::Bush, bushes[hash(0, 88, cell) as usize % 3]);
            continue;
        }
        let forest = [
            Plant::BigTree,
            Plant::Linden,
            Plant::BigTreeSecond,
            Plant::Birch,
            Plant::BigTreeThird,
            Plant::LindenSecond,
            Plant::BirchSecond,
            Plant::Spruce,
        ];
        if hides_stairs(plan) {
            continue;
        }
        put(
            plan,
            Object::Tree,
            forest[hash(0, 89, cell) as usize % forest.len()],
        );
    }
    planted
}

/// Закрыла бы крона лестницу или террасу: на экране они выше дерева, то есть западнее и севернее.
fn hides_stairs(plan: Vec2) -> bool {
    (0..=7).any(|step| {
        let behind = plan + Vec2::new(-1.0, 1.0) * step as f32 * 18.0;
        let sides = [Vec2::ZERO, Vec2::splat(20.0), Vec2::splat(-20.0)];
        sides.into_iter().any(|side| {
            let place = behind + side;
            matches!(
                relief::surface(place),
                Surface::Terrace | Surface::Tread | Surface::Nose | Surface::Riser
            ) || matches!(PLAN.cover(place), Cover::Steps(..))
        })
    })
}

/// Что посажено на этом тайле.
pub(super) fn plant(tile: IVec2) -> Option<Plant> {
    PLANTED.get(&tile).map(|(_, plant)| *plant)
}

/// Кустики цветов чанка: место нижнего края картинки в мире и вид. На партерах они стоят
/// решёткой, на круглой клумбе — кольцами, на траве изредка растут ромашки.
pub(super) fn flowers(coord: IVec2) -> Vec<(Vec2, Shrub)> {
    /// Клеток решётки в стороне, их размер и шаг кустиков вдоль линий.
    const SQUARES: i32 = 3;
    const SQUARE: i32 = 72;
    const GAP: i32 = 18;
    let origin = coord * CHUNK_SIZE;
    let is_here = |place: &Vec2| tile_at(*place).div_euclid(IVec2::splat(CHUNK_SIZE)) == coord;
    let steps = SQUARES * SQUARE / GAP + 1;
    let every = SQUARE / GAP;
    let in_beds = BEDS.into_iter().flat_map(move |bed| {
        (0..steps * steps).filter_map(move |index| {
            let step = IVec2::new(index % steps, index / steps);
            let on_line = [step.x, step.y].map(|step| step % every == 0);
            let shrub = match on_line {
                [true, true] => Shrub::PinkFlowers,
                [true, _] | [_, true] => Shrub::WhiteFlowers,
                _ if step % every == IVec2::splat(every / 2) => Shrub::GoldFlowers,
                _ => return None,
            };
            let corner = bed - (SQUARES * SQUARE / 2) as f32;
            Some((corner + (step * GAP).as_vec2(), shrub))
        })
    });
    let rings = [
        (20.0, 6, Shrub::GoldFlowers),
        (44.0, 14, Shrub::PinkFlowers),
        (68.0, 22, Shrub::WhiteFlowers),
    ];
    let in_park = rings.into_iter().flat_map(|(radius, count, shrub)| {
        (0..count).map(move |index| {
            let turn = index as f32 / count as f32 * std::f32::consts::TAU;
            (PARK_BED + Vec2::from_angle(turn) * radius, shrub)
        })
    });
    let planted = in_beds.chain(in_park);
    // Основание картинки — овал, а не точка, поэтому она чуть ниже своего места.
    let planted =
        planted.map(|(plan, shrub)| (relief::on_screen(plan).round() - Vec2::Y * 6.0, shrub));
    let on_grass = (0..CHUNK_SIZE * CHUNK_SIZE)
        .map(|index| origin + IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE))
        .filter(|tile| chance(0, 79, *tile) < 0.03)
        .filter(|tile| cell(*tile) == Cell::empty(Ground::Grass))
        .filter(|tile| {
            let corner = (tile.as_vec2() + Vec2::X * 0.5) * TILE_SIZE;
            let plan = relief::seen(corner + Vec2::Y * 6.0).plan;
            !is_busy(plan) && PLAN.cover(plan) == Cover::Wild
        })
        .map(|tile| {
            let corner = (tile.as_vec2() + Vec2::X * 0.5) * TILE_SIZE;
            (corner, Shrub::Daisies)
        });
    planted
        .filter(|(place, _)| is_here(place))
        .chain(on_grass)
        .collect()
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

/// Место чанка в мире.
pub(super) fn area_of(coord: IVec2) -> Rect {
    let side = CHUNK_SIZE as f32 * TILE_SIZE;
    let corner = coord.as_vec2() * side;
    Rect::from_corners(corner, corner + side)
}

pub(super) fn spawn_paving(
    commands: &mut Commands,
    root: Entity,
    coord: IVec2,
    paving: &Handle<Image>,
) {
    commands.spawn((
        ChildOf(root),
        Sprite::from_image(paving.clone()),
        Transform::from_translation(area_of(coord).center().extend(PAVING_Z)),
    ));
}

/// Здание больше чанка, поэтому чанк показывает только то, что лежит над ним самим.
/// Иначе дворец появлялся бы на глазах, когда загрузится чанк с его серединой.
/// Возвращает номера построек и вырезанные куски.
pub(super) fn pieces(area: Rect) -> Vec<(usize, PixelSheet)> {
    let pictures = PICTURES.iter().enumerate();
    pictures
        .filter_map(|(index, picture)| {
            let whole = picture.rect();
            let shown = whole.intersect(area);
            (!shown.is_empty()).then(|| (index, cut(&picture.sheet, whole, shown)))
        })
        .collect()
}

pub(super) fn spawn_buildings(
    commands: &mut Commands,
    root: Entity,
    coord: IVec2,
    pieces: &[(usize, Handle<Image>)],
) {
    let area = area_of(coord);
    for (index, image) in pieces {
        let picture = &PICTURES[*index];
        let shown = picture.rect().intersect(area);
        for (strip, floor) in picture.strips() {
            let part = strip.intersect(area);
            if part.is_empty() {
                continue;
            }
            let left = part.min.x - shown.min.x;
            commands.spawn((
                ChildOf(root),
                Part(*index),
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

    /// Вся область и лес вокруг неё.
    fn all_chunks() -> impl Iterator<Item = IVec2> {
        let side = CHUNK_SIZE as f32 * TILE_SIZE;
        (-24..=24)
            .flat_map(|x| (-16..=16).map(move |y| IVec2::new(x, y)))
            .filter(move |coord| {
                let middle = (coord.as_vec2() + 0.5) * side;
                from_middle(relief::seen(middle).plan) < 1.45
            })
    }

    static ESTATE: LazyLock<(WorldMap, HashSet<IVec2>)> = LazyLock::new(|| {
        let mut map = WorldMap::new(START);
        for coord in all_chunks() {
            map.insert(coord, chunk(coord));
        }
        let reached = reachable(&map).into_iter().collect();
        (map, reached)
    });

    fn find(building: Building) -> &'static Picture {
        let mut pictures = PICTURES.iter();
        let found = pictures.find(|picture| picture.site.building == building);
        found.expect("постройка есть на карте")
    }

    #[test]
    fn every_landmark_can_be_reached_on_foot() {
        let (map, reached) = &*ESTATE;
        for (name, x, y) in [
            ("двор перед дворцом", 131.0, 220.0),
            ("двор служб", -410.0, 480.0),
            ("верхняя терраса", 200.0, 950.0),
            ("нижняя терраса", 200.0, 1140.0),
            ("длинная лестница", 264.0, 1400.0),
            ("дорога на склоне", 511.0, 1214.0),
            ("дорога к заводу", 57.0, 2700.0),
            ("дом на поляне", -140.0, 1750.0),
            ("лужайка с партерами", 136.0, -400.0),
            ("клумба парка", 188.0, -1290.0),
            ("улица за парком", 0.0, -2400.0),
            ("водонапорная башня", -1300.0, -1000.0),
            ("площадь", -1000.0, 700.0),
            ("Школьная улица", 1200.0, -300.0),
        ] {
            let tile = tile_at(relief::on_screen(Vec2::new(x, y)));
            let is_near = (-1..=1)
                .flat_map(|x| (-1..=1).map(move |y| IVec2::new(x, y)))
                .any(|step| reached.contains(&(tile + step)));
            assert!(is_near, "{name}: {:?}", map.cell(tile));
        }
        for (_, chunk) in map.chunks() {
            assert!(chunk.sources().next().is_none() && chunk.hidden.is_empty());
        }
    }

    #[test]
    fn nobody_leaves_the_estate_or_walks_through_walls() {
        let (map, reached) = &*ESTATE;
        assert!(reached.len() > 10_000, "{}", reached.len());
        for tile in reached {
            let plan = plan_of(*tile);
            assert!(from_middle(plan) <= 1.0, "{tile}");
            assert!(map.cell(*tile).is_some());
            let mut sites = SITES_NEAR.at(plan).iter();
            let wall = sites.find(|site| site.building != GateArch && site.is_near(plan, 0.0));
            assert!(wall.is_none(), "{wall:?}, {tile}");
        }
    }

    #[test]
    fn roads_are_not_blocked_by_houses() {
        // Дома на карте повёрнуты, а в игре стоят вдоль осей: дорогу они задеть не должны.
        for site in SITES.iter() {
            let is_house = matches!(site.building, Service(..) | Wing | WaterTower);
            if !is_house {
                continue;
            }
            let mut covered = 0;
            for index in 0..400 {
                let part = Vec2::new((index % 20) as f32, (index / 20) as f32) / 19.0;
                let plan = site.at.as_vec2() + site.size.as_vec2() * part;
                covered += i32::from(PLAN.cover(plan) == Cover::Road);
            }
            assert!(covered < 40, "{site:?}: {covered}");
        }
    }

    #[test]
    fn arrows_carry_the_hero_down_the_stairs() {
        use crate::player::along_paths;
        let (map, _) = &*ESTATE;
        for (from, way, far) in [
            (Vec2::new(200.0, 960.0), Vec2::Y, 120.0),
            (Vec2::new(264.0, 1110.0), Vec2::Y, 380.0),
            (Vec2::new(300.0, 1136.0), Vec2::X, 60.0),
        ] {
            let mut player = Player::new(relief::on_screen(from));
            for _ in 0..60 * 7 {
                let wanted = along_ground(player.ground(), along_paths(way));
                player.walk(map, wanted, 1.0 / 60.0);
            }
            let after = relief::seen(player.ground()).plan - from;
            assert!(after.dot(way) > far, "{from}: прошёл {after}");
        }
    }

    #[test]
    fn one_arrow_leads_through_the_gate() {
        use crate::player::along_paths;
        let (map, _) = &*ESTATE;
        let mut player = Player::new(map.start_position());
        for _ in 0..60 * 5 {
            let wanted = along_ground(player.ground(), along_paths(Vec2::Y));
            player.walk(map, wanted, 1.0 / 60.0);
        }
        let place = relief::seen(player.ground()).plan;
        let from_axis = (place.x - AXIS as f32).abs();
        assert!(place.y > 260.0 && from_axis < 60.0, "{place}");
    }

    #[test]
    fn trees_stand_where_the_photo_shows_them() {
        let count = |low: Vec2, high: Vec2| {
            let trees = PLANTED
                .iter()
                .filter(|(_, (object, _))| *object == Object::Tree);
            trees
                .map(|(tile, _)| plan_of(*tile))
                .filter(|plan| plan.cmpgt(low).all() && plan.cmplt(high).all())
                .count()
        };
        // Парк, лес на склоне и пустая лужайка между ними.
        assert!(count(Vec2::new(-590.0, -2200.0), Vec2::new(640.0, -980.0)) > 60);
        assert!(count(Vec2::new(600.0, 1200.0), Vec2::new(1200.0, 1700.0)) > 25);
        assert_eq!(
            count(Vec2::new(-360.0, -700.0), Vec2::new(560.0, -180.0)),
            0
        );
    }

    #[test]
    fn flowers_never_grow_on_paths_or_in_walls() {
        let mut beds = 0;
        for coord in all_chunks() {
            for (place, shrub) in flowers(coord) {
                let plan = relief::seen(place + Vec2::Y * 6.0).plan;
                assert!(!is_paved(cover_at(plan)), "{shrub:?}, {plan}");
                let mut sites = SITES_NEAR.at(plan).iter();
                assert!(!sites.any(|site| site.is_near(plan, 2.0)), "{plan}");
                beds += i32::from(shrub != Shrub::Daisies);
            }
        }
        // Каждый кустик показан ровно одним чанком.
        assert_eq!(beds, 2 * (4 * 13 * 2 - 16 + 9) + 42);
    }

    /// План сверху, север плана вверху: `cargo test save_ramon_plan -- --ignored`.
    /// Его удобно сравнивать со снимком.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_ramon_plan() {
        const DOT: i32 = 8;
        let (width, height) = (460, 860);
        let mut rgb = Vec::new();
        for index in 0..width * height {
            let place = IVec2::new(index % width - width / 2, height / 2 - index / width);
            let plan = (place * DOT).as_vec2();
            let color = match PLAN.cover(plan) {
                _ if SITES_NEAR
                    .at(plan)
                    .iter()
                    .any(|site| site.is_near(plan, 0.0)) =>
                {
                    [200, 90, 70]
                }
                Cover::Wild => [70, 100, 70],
                Cover::Lawn => [90, 140, 80],
                Cover::Lot => [170, 140, 110],
                Cover::Road => [150, 150, 155],
                Cover::Gravel | Cover::Brick => [200, 195, 185],
                Cover::Steps(..) => [250, 250, 240],
            };
            let light = 1.0 + relief::climb(plan).dot(Vec2::new(0.8, 0.8));
            let dark = if from_middle(plan) > 1.0 { 0.5 } else { 1.0 };
            rgb.extend(color.map(|part| (part as f32 * light * dark).clamp(0.0, 255.0) as u8));
        }
        for (tile, (object, _)) in PLANTED.iter() {
            let place = (plan_of(*tile) / DOT as f32).round().as_ivec2();
            let reach = if *object == Object::Tree { 4 } else { 2 };
            for index in 0..(2 * reach + 1) * (2 * reach + 1) {
                let step = IVec2::new(index % (2 * reach + 1), index / (2 * reach + 1)) - reach;
                let dot = place + step + IVec2::new(width / 2, 0);
                let row = height / 2 - dot.y;
                let is_here = (0..width).contains(&dot.x) && (0..height).contains(&row);
                if is_here && step.length_squared() <= reach * reach {
                    let at = ((row * width + dot.x) * 3) as usize;
                    rgb[at..at + 3].copy_from_slice(&[35, 65, 45]);
                }
            }
        }
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon");
        std::fs::create_dir_all(&folder).unwrap();
        let mut file = format!("P6 {width} {height} 255\n").into_bytes();
        file.extend(rgb);
        std::fs::write(folder.join("plan.ppm"), file).unwrap();
        // Заодно: сколько готовится земля чанка.
        let measure = |name, make: &dyn Fn(IVec2)| {
            let time = |coord| {
                let start = std::time::Instant::now();
                make(coord);
                start.elapsed()
            };
            let mut times: Vec<_> = all_chunks().step_by(23).map(time).collect();
            times.sort();
            println!(
                "{name}: {:?}, дольше всего {:?}",
                times[times.len() / 2],
                times.last()
            );
        };
        measure("картинка", &|coord| {
            drop(std::hint::black_box(ground(coord)))
        });
        measure("клетки", &|coord| {
            drop(std::hint::black_box(chunk(coord)))
        });
    }

    #[test]
    fn whoever_stands_before_a_wall_is_drawn_over_it() {
        for picture in PICTURES.iter() {
            let Site {
                at, size, building, ..
            } = picture.site;
            let (at, size) = (at.as_vec2(), size.as_vec2());
            let screen = |plan: Vec2| {
                // У перил земля уходит вниз вместе с ними.
                let from = (plan - at).clamp(Vec2::ZERO, size);
                let down = match building {
                    Rail => from.max_element() / 2.0,
                    _ => 0.0,
                };
                let level = picture.site.level as f32 - down;
                let place = to_screen(plan) + Vec2::Y * level;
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
        for coord in all_chunks() {
            let root = world.spawn_empty().id();
            let pieces = pieces(area_of(coord)).into_iter();
            let pieces: Vec<_> = pieces
                .map(|(index, sheet)| (index, images.add(sheet.into_image())))
                .collect();
            spawn_buildings(&mut world.commands(), root, coord, &pieces);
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
