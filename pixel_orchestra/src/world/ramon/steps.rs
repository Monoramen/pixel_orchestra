//! Где можно ступить у грота, лестниц, моста, калиток и водонапорной башни. Без ECS.
//!
//! Марш, который уходит от зрителя, на экране уже клетки: по клеткам на нём не разойтись с перилами.
//! Поэтому здесь преграды считаются по точкам экрана и совпадают с тем, что нарисовано.
//! Калитка уже двух клеток, а заборы идут под углом: по клеткам в неё было бы не войти.
//! У башни грани косые: по клеткам герой не дошёл бы до её двери.

use std::{collections::HashMap, sync::LazyLock};

use bevy::math::{IVec2, Vec2};

use super::{
    Building, PLANTED, SITES_NEAR, TOWER, bridge, gates,
    relief::{self, Seen},
    stairs, survey,
};
use crate::world::{CHUNK_SIZE, TILE_SIZE, iso::to_screen, map::Dots};

const SIDE: i32 = TILE_SIZE as i32;
/// На сколько точек вокруг лестниц преграды ещё считаются по точкам.
const AROUND: f32 = 20.0;
/// Просвет до перил и стен. Остальное держит область ног героя.
const GAP: i32 = 1;
/// Порог выше непроходим.
const STEP: f32 = 6.0;

static DOTS: LazyLock<HashMap<IVec2, Dots>> = LazyLock::new(|| {
    let around = |low: Vec2, high: Vec2| (low - AROUND, high + AROUND);
    let stairs = stairs::areas().map(|area| {
        let corners = [
            area.low,
            area.high,
            Vec2::new(area.low.x, area.high.y),
            Vec2::new(area.high.x, area.low.y),
        ]
        .map(to_screen);
        let low = corners.into_iter().fold(Vec2::MAX, Vec2::min) + Vec2::Y * area.bottom;
        let high = corners.into_iter().fold(Vec2::MIN, Vec2::max) + Vec2::Y * area.top;
        around(low, high)
    });
    let bridge = bridge::on_screen();
    let tower = relief::on_screen(TOWER.as_vec2());
    let half = Vec2::new(1.0, 0.5) * Building::WaterTower.size().as_vec2();
    let tower = around(tower - half, tower + half);
    let gates = gates::closed().map(|gate| {
        let corners = gate.footing().corners().map(relief::on_screen);
        let low = corners.into_iter().fold(Vec2::MAX, Vec2::min);
        let high = corners.into_iter().fold(Vec2::MIN, Vec2::max);
        around(low, high)
    });
    let areas = stairs.chain([around(bridge.min, bridge.max), tower]);
    let mut tiles = Vec::new();
    for (low, high) in areas.chain(gates) {
        let low = (low / TILE_SIZE).floor().as_ivec2();
        let high = (high / TILE_SIZE).ceil().as_ivec2();
        let rows = (low.y..high.y).flat_map(|y| (low.x..high.x).map(move |x| IVec2::new(x, y)));
        tiles.extend(rows.filter(|tile| !PLANTED.contains_key(tile)));
    }
    tiles.sort_by_key(|tile| (tile.y, tile.x));
    tiles.dedup();
    let dots = survey::in_parts(tiles.len() as i32, |index| look(tiles[index as usize]));
    let all = tiles.into_iter().zip(dots);
    all.filter_map(|(tile, dots)| Some((tile, dots?))).collect()
});

fn is_by_gate(plan: Vec2) -> bool {
    let mut sites = SITES_NEAR.at(plan).iter();
    sites.any(|site| site.gateway().is_some() && site.is_near(plan, AROUND))
}

/// Рядом ли водонапорная башня.
fn is_by_tower(plan: Vec2) -> bool {
    let half = Building::WaterTower.size().x as f32 / 2.0;
    (plan - TOWER.as_vec2()).abs().max_element() < half + AROUND
}

/// Точки одного тайла, если лестница, мост или башня рядом.
fn look(tile: IVec2) -> Option<Dots> {
    // На точку больше справа и сверху: высота сверяется с соседями.
    const ROW: i32 = SIDE + 1;
    let seen: Vec<_> = (0..ROW * ROW)
        .map(|index| {
            let dot = tile * SIDE + IVec2::new(index % ROW, index / ROW);
            relief::seen(dot.as_vec2() + 0.5)
        })
        .collect();
    if !seen.iter().any(|seen| {
        stairs::is_near(seen.plan, AROUND)
            || bridge::is_near(seen.plan, AROUND)
            || is_by_tower(seen.plan)
            || is_by_gate(seen.plan)
    }) {
        return None;
    }
    let mut dots = Dots::default();
    for index in 0..SIDE * SIDE {
        let (x, y) = (index % SIDE, index / SIDE);
        let at = |x: i32, y: i32| &seen[(y * ROW + x) as usize];
        let here = at(x, y);
        // Между соседними точками экрана спрятана земля: здесь край обрыва.
        let is_edge = [at(x + 1, y), at(x, y + 1)]
            .into_iter()
            .any(|next| (next.height - here.height).abs() > STEP);
        if is_edge || is_blocked(here) {
            dots[y as usize] |= 1 << x;
        }
    }
    Some(dots)
}

fn is_blocked(seen: &Seen) -> bool {
    let plan = seen.plan;
    let mut sites = SITES_NEAR.at(plan).iter();
    seen.wall.is_some_and(|wall| wall.up + wall.down > STEP)
        || sites.any(|site| site.stops(plan, GAP as f32))
        || stairs::is_taken(plan, GAP)
        || bridge::is_taken(plan, GAP as f32)
}

pub fn dots(tile: IVec2) -> Option<&'static Dots> {
    DOTS.get(&tile)
}

/// То же для чанка, места тайлов — внутри него.
pub fn in_chunk(coord: IVec2) -> HashMap<IVec2, Dots> {
    let origin = coord * CHUNK_SIZE;
    (0..CHUNK_SIZE * CHUNK_SIZE)
        .map(|index| IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE))
        .filter_map(|local| Some((local, *dots(origin + local)?)))
        .collect()
}
