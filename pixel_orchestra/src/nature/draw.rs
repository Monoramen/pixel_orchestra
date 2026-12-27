//! Рисует природу точками на картинке размером с холст.

use bevy::math::{IVec2, Vec2, Vec3, Vec3Swizzles};

use super::{
    DIGS, Nature, Place,
    branches::{Branch, FADE_SECONDS},
    brooks, center_of, chop,
    leaves::{Leaf, PILE_SIZE},
    marks::{PRINT_REACH, Print, RING_SECONDS, Tread},
    pixel, puddles, shape, waves,
};
use crate::{
    art::{band_area, in_bands, palette, pixels::dither},
    camera::VIEW_SIZE,
    world::{Edit, Material, TILE_SIZE, WorldMap, plant_bottom},
};

const PIT_RADIUS: f32 = 5.0;
const HEAP_RADIUS: f32 = 6.5;
/// Непрозрачность мокрого песка, пока волна только что ушла.
const WET_ALPHA: u8 = 110;
/// Блики на ручье: длина, промежуток и скорость.
const GLINT: f32 = 3.0;
const GLINT_GAP: f32 = 13.0;
const GLINT_SPEED: f32 = 17.0;

/// Полоса экрана: кусок мира во всю его ширину. Всё, что в неё не попало, обрезается.
pub(super) struct Canvas<'a> {
    rgba: &'a mut [u8],
    /// Левый нижний пиксель мира.
    pub corner: IVec2,
    pub size: IVec2,
}

impl<'a> Canvas<'a> {
    fn new(rgba: &'a mut [u8], center: IVec2, first_row: usize) -> Self {
        rgba.fill(0);
        let (corner, size) = band_area(center, first_row, rgba);
        Self { rgba, corner, size }
    }

    /// Задевает ли полосу круг. Проверять каждую его точку дорого.
    fn can_see(&self, center: Vec2, radius: f32) -> bool {
        let from = self.corner.as_vec2() - radius - 1.0;
        let to = (self.corner + self.size).as_vec2() + radius + 1.0;
        center.cmpge(from).all() && center.cmple(to).all()
    }

    pub fn put(&mut self, at: IVec2, color: [u8; 4]) {
        let local = at - self.corner;
        let size = self.size;
        if local.min_element() >= 0 && local.cmplt(size).all() {
            let start = ((size.y - 1 - local.y) * size.x + local.x) as usize * 4;
            self.rgba[start..start + 4].copy_from_slice(&color);
        }
    }

    fn dot(&mut self, at: IVec2, symbol: char) {
        self.put(at, palette::rgba(symbol).expect("цвет есть в палитре"));
    }

    fn shade(&mut self, at: IVec2, symbol: char, alpha: u8) {
        let [red, green, blue, _] = palette::rgba(symbol).expect("цвет есть в палитре");
        self.put(at, [red, green, blue, alpha]);
    }

    fn tiles(&self) -> impl Iterator<Item = IVec2> + use<> {
        let side = IVec2::splat(TILE_SIZE as i32);
        let first = self.corner.div_euclid(side);
        let last = (self.corner + self.size - 1).div_euclid(side);
        (first.y..=last.y).flat_map(move |y| (first.x..=last.x).map(move |x| IVec2::new(x, y)))
    }
}

fn pixels_of(tile: IVec2) -> impl Iterator<Item = IVec2> {
    let side = TILE_SIZE as i32;
    (0..side * side).map(move |index| tile * side + IVec2::new(index % side, index / side))
}

/// Всё, что лежит на земле или летит позади героя. `hero` — низ героя на экране.
pub fn paint_ground(nature: &Nature, place: Place, center: IVec2, hero: f32, rgba: &mut [u8]) {
    in_bands(rgba, VIEW_SIZE.x as usize, |first, band| {
        paint_ground_on(nature, place, hero, Canvas::new(band, center, first));
    });
}

fn paint_ground_on(nature: &Nature, place: Place, hero: f32, mut canvas: Canvas) {
    for tile in canvas.tiles() {
        paint_wave(nature, place, tile, &mut canvas);
        paint_pit(nature, tile, &mut canvas);
        paint_brook(nature, place, tile, &mut canvas);
    }
    puddles::paint(nature, place, &mut canvas);
    paint_litter(nature, place, &mut canvas);
    for print in &nature.marks.prints {
        if canvas.can_see(print.at.as_vec2(), PRINT_REACH as f32) {
            paint_print(print, &mut canvas);
        }
    }
    paint_rings(nature, place, &mut canvas);
    for tile in canvas.tiles() {
        if nature.edits.get(&tile) == Some(&Edit::Heap) {
            paint_heap(tile, &mut canvas);
        }
        paint_secret(nature, place.map, tile, &mut canvas);
        paint_stump(place, tile, &mut canvas);
    }
    for tile in &nature.piles {
        paint_pile(*tile, &mut canvas);
    }
    if let Some(tile) = nature.target {
        paint_target(tile, &mut canvas);
    }
    paint_flying(nature, &mut canvas, |bottom| bottom >= hero);
}

/// След ботинка. Старый заносит песком или снегом: точек всё меньше.
fn paint_print(print: &Print, canvas: &mut Canvas) {
    let left = print.left();
    let near = -PRINT_REACH..=PRINT_REACH;
    for step in near
        .clone()
        .flat_map(|y| near.clone().map(move |x| IVec2::new(x, y)))
    {
        let Some(tread) = print.tread(step) else {
            continue;
        };
        // На снегу тени синие, а выдавленный край светлый.
        let color = match (tread, print.on_snow) {
            (Tread::Shade, false) => 'A',
            (Tread::Bottom, false) => 'D',
            (Tread::Rim, false) => 'I',
            (Tread::Shade, true) => '!',
            (Tread::Bottom, true) => '~',
            (Tread::Rim, true) => 'w',
        };
        let at = print.at + step;
        if dither(at) < left * 2.0 {
            canvas.dot(at, color);
        }
    }
}

/// Есть ли листья и брызги перед героем.
pub fn has_front(nature: &Nature, hero: f32) -> bool {
    let is_front = |bottom: f32, height: f32| !is_low(height) && bottom < hero;
    let mut leaves = nature.leaves.iter();
    let mut branches = nature.branches.iter();
    let mut drops = nature.marks.drops.iter();
    leaves.any(|leaf| !leaf.is_high() && is_front(leaf.place.y, leaf.place.z))
        || branches.any(|branch| is_front(branch.middle().y, branch.top()))
        || drops.any(|drop| is_front(drop.place.y, drop.place.z))
}

/// Листья и брызги перед героем.
pub fn paint_front(nature: &Nature, center: IVec2, hero: f32, rgba: &mut [u8]) {
    in_bands(rgba, VIEW_SIZE.x as usize, |first, band| {
        let mut canvas = Canvas::new(band, center, first);
        paint_flying(nature, &mut canvas, |bottom| bottom < hero);
    });
}

/// Листья у самых крон. Они ложатся поверх того, что уже есть на картинке размером с холст.
pub fn paint_high(nature: &Nature, center: IVec2, rgba: &mut [u8]) {
    let (corner, size) = band_area(center, 0, rgba);
    let mut canvas = Canvas { rgba, corner, size };
    for leaf in nature.leaves.iter().filter(|leaf| leaf.is_high()) {
        paint_leaf(leaf, &mut canvas);
    }
}

/// Опавшая листва под деревьями.
fn paint_litter(nature: &Nature, place: Place, canvas: &mut Canvas) {
    for patch in place.lands.0.values().flat_map(|land| &land.litter) {
        if !canvas.can_see(patch.center, patch.reach) {
            continue;
        }
        for leaf in patch.lying(nature.foliage, nature.snow) {
            for (x, y) in leaf_shape(leaf.turn.into()) {
                canvas.put(leaf.at + IVec2::new(*x, *y), leaf.color);
            }
        }
    }
}

/// Лежащие листья всегда под ногами, их рисует только нижний слой.
fn is_low(height: f32) -> bool {
    height < 1.0
}

fn paint_flying(nature: &Nature, canvas: &mut Canvas, fits: impl Fn(f32) -> bool) {
    let fits = |bottom: f32, height: f32| {
        if is_low(height) {
            fits(f32::MAX)
        } else {
            fits(bottom)
        }
    };
    for leaf in nature.leaves.iter().filter(|leaf| !leaf.is_high()) {
        if fits(leaf.place.y, leaf.place.z) {
            paint_leaf(leaf, canvas);
        }
    }
    for branch in nature.branches.iter() {
        if fits(branch.middle().y, branch.top()) {
            paint_branch(branch, canvas);
        }
    }
    for drop in &nature.marks.drops {
        if fits(drop.place.y, drop.place.z) {
            let at = pixel(drop.place.xy() + Vec2::Y * drop.place.z);
            canvas.dot(at, drop.color);
        }
    }
}

/// Ветка: кора со светлым верхом, сучок и пучок листьев на тонком конце.
fn paint_branch(branch: &Branch, canvas: &mut Canvas) {
    let [thick, thin] = branch.places();
    let on_screen = |place: Vec3| place.xy() + Vec2::Y * place.z;
    let (from, to) = (on_screen(thick), on_screen(thin));
    let steps = (to - from).abs().max_element().ceil().max(1.0) as i32;
    let left = branch.life / FADE_SECONDS;
    let mut dot = |place: Vec2, color: char| {
        let at = pixel(place);
        if dither(at) < left {
            canvas.dot(at, color);
        }
    };
    for step in 0..=steps {
        let part = step as f32 / steps as f32;
        let place = from.lerp(to, part);
        if part < 0.75 {
            dot(place - Vec2::Y, 'B');
        }
        dot(place, if part < 0.5 { 't' } else { 'b' });
    }
    // Сучок и листья крутятся вместе с веткой.
    let way = (to - from).normalize_or(Vec2::X);
    let aside = way.perp();
    let knot = from.lerp(to, 0.55);
    dot(knot + aside, 'b');
    dot(knot + aside * 2.0 + way, branch.leaf);
    for (along, out) in [
        (0.0, 1.0),
        (0.0, -1.0),
        (1.0, 0.0),
        (-1.5, -1.0),
        (1.5, 1.0),
    ] {
        dot(to + way * along + aside * out, branch.leaf);
    }
    if branch.top() > 2.0 {
        for part in [0.2, 0.4, 0.6, 0.8] {
            canvas.shade(pixel(thick.lerp(thin, part).xy()), 'z', 70);
        }
    }
}

/// Лист из двух-трёх точек: по повороту он виден плашмя, наискось или ребром.
fn paint_leaf(leaf: &Leaf, canvas: &mut Canvas) {
    if leaf.place.z > 2.0 && !leaf.is_high() {
        canvas.shade(pixel(leaf.place.xy()), 'z', 70);
    }
    let at = pixel(leaf.place.xy() + Vec2::Y * leaf.place.z);
    for (x, y) in leaf_shape((leaf.turn * 2.0) as i32) {
        canvas.dot(at + IVec2::new(*x, *y), leaf.color);
    }
}

fn leaf_shape(turn: i32) -> &'static [(i32, i32)] {
    match turn % 4 {
        0 => &[(0, 0), (1, 0), (2, 0)],
        1 => &[(0, 0), (1, 0), (1, 1), (2, 1)],
        2 => &[(0, 0), (0, 1)],
        _ => &[(0, 1), (1, 1), (1, 0), (2, 0)],
    }
}

/// Мокрый песок и сама волна.
fn paint_wave(nature: &Nature, place: Place, tile: IVec2, canvas: &mut Canvas) {
    let corner = tile * TILE_SIZE as i32;
    let Some((land, local)) = place.lands.at(corner) else {
        return;
    };
    let time = nature.time;
    for at in pixels_of(tile) {
        let Some(distance) = land.terrain.to_sea(local + at - corner).map(f32::from) else {
            continue;
        };
        let deep = waves::reach(time, at) - distance;
        if deep > 0.0 {
            let foam = deep < 1.5 || (deep < 4.0 && dither(at) < 0.35);
            let shallow = deep < 9.0;
            canvas.dot(
                at,
                if foam {
                    'O'
                } else if shallow {
                    'N'
                } else {
                    'M'
                },
            );
        } else {
            let wet = waves::wetness(time, at, distance);
            if wet > 0.0 {
                canvas.shade(at, 'A', (wet * f32::from(WET_ALPHA)) as u8);
            }
        }
    }
}

fn paint_pit(nature: &Nature, tile: IVec2, canvas: &mut Canvas) {
    let is_pit = |tile| nature.edits.get(&tile) == Some(&Edit::Pit);
    if !is_pit(tile) {
        return;
    }
    let joined = |near| is_pit(near) || nature.brooks.is_wet(near);
    for at in pixels_of(tile) {
        let depth = shape::depth(at, PIT_RADIUS, joined);
        // Дальний край ямки в тени, ближний ловит свет.
        let above = at + IVec2::Y * 2;
        let in_tile = above.div_euclid(IVec2::splat(TILE_SIZE as i32)) == tile;
        let shaded = !in_tile || shape::depth(above, PIT_RADIUS, joined) <= 0.0;
        match depth {
            depth if depth > 0.0 => canvas.dot(at, if shaded { '6' } else { 'D' }),
            depth if depth > -1.3 => canvas.dot(at, 'I'),
            _ => {}
        }
    }
}

fn paint_brook(nature: &Nature, place: Place, tile: IVec2, canvas: &mut Canvas) {
    if !nature.brooks.is_wet(tile) {
        return;
    }
    let flow = nature.brooks.flow(tile);
    for at in pixels_of(tile) {
        let depth = nature.brooks.depth(at);
        if depth <= 0.0 {
            // Сырой берег: на песке тёмная кромка, в траве тень.
            if depth > -1.6 {
                let is_sand = place.lands.material(at) == Some(Material::Sand);
                canvas.dot(at, if is_sand { 'D' } else { '1' });
            }
            continue;
        }
        let along = at.as_vec2().dot(flow) - nature.time * GLINT_SPEED;
        let lane = at.as_vec2().dot(flow.perp()).floor() as i32;
        let start = (lane * 37).rem_euclid(GLINT_GAP as i32 * 3) as f32;
        let glint = flow != Vec2::ZERO
            && lane % 2 == 0
            && (along + start).rem_euclid(GLINT_GAP * 1.5) < GLINT;
        let color = match depth {
            _ if glint && depth > 1.0 => 'O',
            depth if depth < 1.6 => 'N',
            depth if depth > brooks::RADIUS * 0.75 => 'L',
            _ => 'M',
        };
        canvas.dot(at, color);
    }
}

fn paint_rings(nature: &Nature, place: Place, canvas: &mut Canvas) {
    for ring in &nature.marks.rings {
        let part = ring.age / RING_SECONDS;
        let radius = 1.0 + ring.size * part;
        if !canvas.can_see(ring.center, radius) {
            continue;
        }
        let steps = (radius * 7.0) as i32;
        for step in 0..steps {
            let angle = step as f32 / steps as f32 * std::f32::consts::TAU;
            // Вода лежит на земле, поэтому круг сжат по вертикали.
            let at = pixel(ring.center + Vec2::from_angle(angle) * radius * Vec2::new(1.0, 0.6));
            if dither(at) > part * 1.3 - 0.3 && nature.is_water(place, at) {
                canvas.dot(at, if part < 0.6 { 'O' } else { 'N' });
            }
        }
    }
}

/// Горка песка: свет сверху слева, тень справа снизу.
fn paint_heap(tile: IVec2, canvas: &mut Canvas) {
    let center = center_of(tile);
    for at in pixels_of(tile) {
        let from_center = at.as_vec2() + 0.5 - center;
        let depth = shape::depth(at, HEAP_RADIUS, |_| false);
        if depth <= 0.0 {
            continue;
        }
        let light = from_center.dot(Vec2::new(-0.6, 0.8)) + dither(at) * 2.0 - 1.0;
        let color = match light {
            light if light > 2.5 => 'I',
            light if light > -1.0 => 'F',
            light if light > -3.5 => 'E',
            _ => 'D',
        };
        canvas.dot(at, color);
    }
}

/// Место клада: взрыхлённый песок крестиком, над ним изредка искра.
fn paint_secret(nature: &Nature, map: &WorldMap, tile: IVec2, canvas: &mut Canvas) {
    let Some(chunk) = map.chunk(crate::world::chunk_of(tile)) else {
        return;
    };
    let buried = chunk.hidden.iter().any(|spot| spot.tile == tile) && !chunk.piles.contains(&tile);
    if !buried {
        return;
    }
    let center = pixel(center_of(tile));
    let digs = nature.digs.get(&tile).copied().unwrap_or(0).min(DIGS);
    if digs == 0 {
        for step in -3..=3 {
            canvas.dot(center + IVec2::new(step, step), 'A');
            canvas.dot(center + IVec2::new(step, -step), 'A');
            canvas.dot(center + IVec2::new(step + 1, step), 'I');
        }
    } else {
        let radius = 2.0 + f32::from(digs) * 1.4;
        for at in pixels_of(tile) {
            let depth = shape::depth(at, radius, |_| false);
            match depth {
                depth if depth > 1.5 => canvas.dot(at, '6'),
                depth if depth > 0.0 => canvas.dot(at, 'A'),
                depth if depth > -1.5 => canvas.dot(at, 'I'),
                _ => {}
            }
        }
    }
    let twinkle = (nature.time + tile.x as f32 * 0.7).rem_euclid(2.6);
    if digs < DIGS && twinkle < 0.35 {
        let at = center + IVec2::new(2, 2);
        for side in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
            canvas.dot(at + side, if side == IVec2::ZERO { 'w' } else { 's' });
        }
    }
}

/// Свежий спил с кольцами вровень с травой: по нему можно пройти. От куста остаются прутики.
fn paint_stump(place: Place, tile: IVec2, canvas: &mut Canvas) {
    let Some((plant, wood)) = place.felled(tile) else {
        return;
    };
    let foot = pixel(plant_bottom(tile, plant));
    let Some(size) = chop::stump(wood) else {
        for (x, height) in [(-4, 2), (-1, 3), (1, 2), (4, 3)] {
            for up in 0..height {
                let color = if up + 1 == height { 't' } else { 'B' };
                canvas.dot(foot + IVec2::new(x, 3 + up), color);
            }
        }
        return;
    };
    let size = size * place.tree_scale(tile, wood);
    let reach = size.ceil().as_ivec2();
    let top = foot + IVec2::Y * (4 + reach.y);
    // Кора под спилом рисуется первой, спил ложится поверх.
    for (down, is_top) in [(2, false), (1, false), (0, true)] {
        for y in -reach.y..=reach.y {
            for x in -reach.x..=reach.x {
                let away = (IVec2::new(x, y).as_vec2() / size).length();
                let color = match away {
                    away if away > 1.0 => continue,
                    _ if !is_top && x > 1 => 'B',
                    _ if !is_top => 'b',
                    away if away > 0.8 => 't',
                    away if (0.35..0.6).contains(&away) => 't',
                    _ => 'S',
                };
                canvas.dot(top + IVec2::new(x, y - down), color);
            }
        }
    }
}

/// Тёмная прелая листва в основании кучи: сквозь листья не видно травы.
fn paint_pile(tile: IVec2, canvas: &mut Canvas) {
    let center = center_of(tile) + Vec2::new(1.0, 0.5);
    for at in pixels_of(tile) {
        let part = ((at.as_vec2() + 0.5 - center) / PILE_SIZE).length_squared();
        if part + dither(at) * 0.5 < 1.0 {
            canvas.dot(at, if part < 0.5 { 'Z' } else { 'B' });
        }
    }
}

/// Уголки вокруг тайла, с которым что-то сделает кнопка.
fn paint_target(tile: IVec2, canvas: &mut Canvas) {
    let side = TILE_SIZE as i32 - 1;
    let corner = tile * TILE_SIZE as i32;
    for (x, y) in [(0, 0), (side, 0), (0, side), (side, side)] {
        let inward = |place: i32| if place == 0 { 1 } else { -1 };
        let at = corner + IVec2::new(x, y);
        for dot in [IVec2::ZERO, IVec2::X * inward(x), IVec2::Y * inward(y)] {
            canvas.shade(at + dot, 's', 190);
        }
    }
}
