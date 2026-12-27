//! Грот и лестницы за дворцом. Без ECS.
//!
//! По ним ходят, поэтому картинка каждой постройки делится надвое. То, что лежит вровень с полом
//! (`floor` в её файле), становится землёй. То, что над ним поднимается, — перила, тумбы, чаша —
//! режется на куски, и каждый встаёт в глубину по месту, над которым он стоит.

use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use bevy::math::{IVec2, Vec2};

use super::{
    buildings::Building::{self, *},
    relief,
};
use crate::{
    art::pixels::PixelSheet,
    world::iso::{Drawn, STRIP, Up, to_plan, to_screen},
};

/// Постройка: место юго-западного угла и высота основания.
const BUILT: [(Building, IVec2, i32); 2] = [
    (Grotto, IVec2::new(-18, 1166), -104),
    (LongStair, IVec2::new(98, 1344), -169),
];

/// Насколько ступень или кромка бывает выше пола: по ней ещё ходят.
const LEDGE: f32 = 5.0;
/// Запас у перил. Он меньше, чем у зданий: марши узкие.
const GAP: i32 = 5;
/// Высота кусков, на которые режутся перила: внутри куска глубина одна.
const BAND: f32 = 8.0;

/// Где искать пол и какой он бывает высоты.
#[derive(Debug, Clone, Copy)]
pub struct Area {
    pub low: Vec2,
    pub high: Vec2,
    pub top: f32,
}

/// Высоты пола по точкам плана.
struct Floor {
    area: Area,
    size: IVec2,
    heights: Vec<Option<f32>>,
}

static FLOORS: LazyLock<Vec<Floor>> = LazyLock::new(|| {
    let floors = BUILT.into_iter().map(|(building, at, level)| {
        let size = building.size();
        let heights: Vec<_> = (0..size.x * size.y)
            .map(|index| {
                let place = IVec2::new(index % size.x, index / size.x).as_vec2() + 0.5;
                building.floor(place).map(|floor| floor + level as f32)
            })
            .collect();
        let top = heights.iter().flatten().copied().fold(f32::MIN, f32::max);
        let area = Area {
            low: at.as_vec2(),
            high: (at + size).as_vec2(),
            top,
        };
        Floor {
            area,
            size,
            heights,
        }
    });
    floors.collect()
});

pub fn areas() -> impl Iterator<Item = Area> {
    FLOORS.iter().map(|floor| floor.area)
}

/// Высота пола, если здесь есть лестница или площадка.
pub fn floor(plan: Vec2) -> Option<f32> {
    let found = FLOORS.iter().filter_map(|floor| {
        let place = (plan - floor.area.low).floor().as_ivec2();
        let is_here = place.cmpge(IVec2::ZERO).all() && place.cmplt(floor.size).all();
        is_here.then(|| floor.heights[(place.y * floor.size.x + place.x) as usize])?
    });
    found.reduce(f32::max)
}

/// Кусок перил: левый нижний угол на экране и высота, по которой он встаёт в глубину.
pub struct Piece {
    pub building: Building,
    pub corner: IVec2,
    pub floor: f32,
    pub sheet: PixelSheet,
    /// Куда на этом куске ложится снег.
    pub ups: Vec<Up>,
}

struct Pictures {
    ground: HashMap<IVec2, [u8; 4]>,
    pieces: Vec<Piece>,
    /// Точки плана, занятые перилами, стенами и тумбами.
    taken: HashSet<IVec2>,
}

static PICTURES: LazyLock<Pictures> = LazyLock::new(|| {
    let mut ground = HashMap::new();
    let mut taken = HashSet::new();
    let mut pieces = Vec::new();
    for (building, at, level) in BUILT {
        let Drawn {
            sheet,
            highs,
            ups,
            low,
            ..
        } = building.model(building.size()).draw_deep();
        let corner = to_screen(at.as_vec2()).as_ivec2() + IVec2::Y * level + low;
        // Столбец экрана и полоса глубины → точки, сумма глубин.
        let mut parts: HashMap<(i32, i32), Vec<(IVec2, [u8; 4], f32, Up)>> = HashMap::new();
        let dots = sheet.rgba.chunks_exact(4).zip(highs).zip(ups);
        for (index, ((color, high), up)) in dots.enumerate() {
            if color[3] == 0 {
                continue;
            }
            let color = color.try_into().expect("в точке четыре байта");
            let index = index as i32;
            let (width, height) = (sheet.width as i32, sheet.height as i32);
            let pixel = corner + IVec2::new(index % width, height - 1 - index / width);
            let high = high + level as f32;
            let plan = to_plan(pixel.as_vec2() + 0.5) + Vec2::new(high, -high);
            // Чуть наружу: сама грань принадлежит стене, а нужна земля перед ней.
            let under = plan + Vec2::new(0.6, -0.6);
            let base = relief::height(plan).min(relief::height(under));
            if high < relief::bare(under) - 0.5 {
                // Закопано в склон или в террасу.
            } else if high <= base + LEDGE {
                ground.insert(pixel, color);
            } else {
                let depth = to_screen(plan).y + base;
                let key = (
                    pixel.x.div_euclid(STRIP as i32),
                    (depth / BAND).floor() as i32,
                );
                parts
                    .entry(key)
                    .or_default()
                    .push((pixel, color, depth, up));
                taken.insert(plan.floor().as_ivec2());
            }
        }
        let mut parts: Vec<_> = parts.into_iter().collect();
        parts.sort_by_key(|(key, _)| *key);
        pieces.extend(parts.into_iter().map(|((column, _), dots)| {
            let rows = || dots.iter().map(|(pixel, ..)| pixel.y);
            let (low, high) = (rows().min().unwrap(), rows().max().unwrap());
            let corner = IVec2::new(column * STRIP as i32, low);
            let mut sheet = PixelSheet {
                width: STRIP as usize,
                height: (high - low + 1) as usize,
                rgba: vec![0; (STRIP as i32 * (high - low + 1) * 4) as usize],
            };
            let mut ups = vec![Up::No; sheet.width * sheet.height];
            for (pixel, color, _, up) in &dots {
                let place = (high - pixel.y) * STRIP as i32 + pixel.x - corner.x;
                ups[place as usize] = *up;
                sheet.rgba[place as usize * 4..][..4].copy_from_slice(color);
            }
            let floor = dots.iter().map(|(_, _, depth, _)| depth).sum::<f32>() / dots.len() as f32;
            Piece {
                building,
                corner,
                floor,
                sheet,
                ups,
            }
        }));
    }
    Pictures {
        ground,
        pieces,
        taken,
    }
});

pub fn pieces() -> &'static [Piece] {
    &PICTURES.pieces
}

/// Цвет пола или стены в точке экрана.
pub fn ground(pixel: IVec2) -> Option<[u8; 4]> {
    PICTURES.ground.get(&pixel).copied()
}

/// Стоят ли здесь перила, тумба или чаша.
pub fn is_taken(plan: Vec2) -> bool {
    let is_near = areas().any(|area| {
        let gap = GAP as f32 * 2.0;
        plan.cmpgt(area.low - gap).all() && plan.cmplt(area.high + gap).all()
    });
    let place = plan.floor().as_ivec2();
    let side = 2 * GAP + 1;
    is_near
        && (0..side * side)
            .map(|index| place + IVec2::new(index % side, index / side) - GAP)
            .any(|dot| PICTURES.taken.contains(&dot))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_walks_on_what_is_drawn() {
        // Пол из `floor` и ступени из `body` описаны в файле отдельно: они не должны разойтись.
        for floor in FLOORS.iter() {
            let (mut drawn, mut all) = (0, 0);
            for index in (0..floor.size.x * floor.size.y).step_by(7) {
                let place = IVec2::new(index % floor.size.x, index / floor.size.x);
                let plan = floor.area.low + place.as_vec2() + 0.5;
                let is_open = floor.heights[index as usize]
                    .is_some_and(|height| height > relief::natural(plan) + 1.0);
                if !is_open || is_taken(plan) {
                    continue;
                }
                let place = relief::on_screen(plan);
                if relief::seen(place).plan.distance(plan) > 2.0 {
                    // Закрыто террасой.
                    continue;
                }
                let pixel = place.floor().as_ivec2();
                all += 1;
                drawn += i32::from(ground(pixel).is_some());
            }
            assert!(all > 100, "{:?}: {all}", floor.area);
            // Немного пола закрыто перилами спереди.
            assert!(drawn * 100 > all * 90, "{:?}: {drawn} из {all}", floor.area);
        }
    }
}
