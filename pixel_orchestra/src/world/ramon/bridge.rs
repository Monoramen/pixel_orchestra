//! Мост влюблённых над дорогой, которая ведёт вдоль склона. Без ECS.
//!
//! Место экрана под настилом бывает у двоих: у того, кто идёт по мосту, и у того, кто идёт
//! под ним. Карта у мира одна, поэтому у героя есть ярус (`Level`): на мост он попадает
//! с насыпи, а пока он там, преграды берутся из `Deck` и глубина у него своя.
//!
//! Место — по картам: на Яндексе это «Мост вздохов», на Google — «Мост влюбленных».

use std::{collections::HashMap, sync::LazyLock};

use bevy::math::{IVec2, Rect, Vec2};

use super::{
    buildings::Building,
    relief::{self, Kind, Solid},
};
use crate::{
    art::pixels::PixelSheet,
    world::{
        CHUNK_SIZE, TILE_SIZE,
        iso::{Drawn, Up, to_plan, to_screen},
        map::Deck,
    },
};

/// Юго-западный угол и размер: столбы стоят по углам.
const AT: IVec2 = IVec2::new(1243, 900);
pub const SIZE: Vec2 = Vec2::new(114.0, 56.0);
/// Высота насыпей: на ней кончается настил.
const BANK: f32 = 28.0;
/// Насыпи уже моста, места по другой оси.
const BANK_SIDES: (f32, f32) = (6.0, 50.0);
/// Площадка перед мостом с запада, спуск за ней и спуск с востока, прямо к соседней дороге.
/// Западный уходит от зрителя: круче он слился бы в черту.
const LANDING: f32 = 24.0;
const WEST_STAIR: f32 = 84.0;
const EAST_STAIR: f32 = 46.0;
/// По настилу ходят между перилами.
const WALK: (f32, f32) = (13.0, 43.0);
/// Столбы: место по обеим осям и сторона.
const PILLARS: [Vec2; 4] = [
    Vec2::new(0.0, 0.0),
    Vec2::new(102.0, 0.0),
    Vec2::new(0.0, 44.0),
    Vec2::new(102.0, 44.0),
];
const PILLAR: f32 = 12.0;

/// Глубина слоёв от южного края моста. Герой под мостом дальше всех, герой на мосту — между
/// дальними и ближними перилами. Промежутки больше, чем набегает за ширину героя.
const BACK: f32 = -4.0;
const HERO: f32 = -16.0;
const FRONT: f32 = -28.0;

/// Высота дороги под мостом.
static ROAD: LazyLock<f32> = LazyLock::new(|| relief::natural(AT.as_vec2() + SIZE / 2.0).round());

/// Насыпи с обеих сторон.
pub fn banks() -> [Solid; 3] {
    let low = AT.as_vec2() + Vec2::Y * BANK_SIDES.0;
    let high = AT.as_vec2() + Vec2::Y * BANK_SIDES.1;
    let bank = |kind, from: f32, to: f32, level: f32, fall: f32| Solid {
        kind,
        low: low + Vec2::X * from,
        high: high + Vec2::X * to,
        level: *ROAD + level,
        fall: Vec2::X * fall,
        cut: 0.0,
    };
    let foot = -LANDING - WEST_STAIR;
    [
        bank(Kind::Terrace, -LANDING, 0.0, BANK, 0.0),
        bank(Kind::Stair, foot, -LANDING, 0.0, -BANK / WEST_STAIR),
        bank(
            Kind::Stair,
            SIZE.x,
            SIZE.x + EAST_STAIR,
            BANK,
            BANK / EAST_STAIR,
        ),
    ]
}

/// Мост, его юго-западный угол и высота дороги под ним.
pub fn place() -> (Building, IVec2, i32) {
    (Building::LoversBridge, AT, *ROAD as i32)
}

/// Всё, что занимает мост вместе с насыпями.
fn area() -> Rect {
    let low = AT.as_vec2() - Vec2::X * (LANDING + WEST_STAIR);
    let high = AT.as_vec2() + SIZE + Vec2::X * EAST_STAIR;
    Rect::from_corners(low, high)
}

/// Места по углам на экране: где искать точки моста.
pub fn on_screen() -> Rect {
    let Rect { min, max } = area();
    let corners = [min, max, Vec2::new(min.x, max.y), Vec2::new(max.x, min.y)].map(to_screen);
    let low = corners.into_iter().fold(Vec2::MAX, Vec2::min) + Vec2::Y * *ROAD;
    let high = corners.into_iter().fold(Vec2::MIN, Vec2::max) + Vec2::Y * *ROAD;
    Rect::from_corners(low, high + Vec2::Y * 2.0 * BANK)
}

/// Ближе ли `gap` точек от точки плана мост или его насыпи.
pub fn is_near(plan: Vec2, gap: f32) -> bool {
    area().inflate(gap).contains(plan)
}

/// Закрыла бы крона мост или дорогу под ним.
pub fn is_hidden_by(plan: Vec2) -> bool {
    const TREE: f32 = 84.0;
    let Rect { min, max } = area();
    plan.cmpgt(min - Vec2::new(20.0, TREE)).all() && plan.cmplt(max + Vec2::new(TREE, 24.0)).all()
}

/// Стоит ли ближе `gap` точек столб моста.
pub fn is_taken(plan: Vec2, gap: f32) -> bool {
    let from = plan - AT.as_vec2();
    PILLARS
        .into_iter()
        .any(|pillar| from.cmpgt(pillar - gap).all() && from.cmplt(pillar + PILLAR + gap).all())
}

/// В тени ли моста точка земли на высоте `height`.
pub fn shades(plan: Vec2, height: f32) -> bool {
    let from = plan - AT.as_vec2() - Vec2::new(12.0, 4.0);
    height < *ROAD + BANK / 3.0 && (0.0..SIZE.x).contains(&from.x) && (8.0..48.0).contains(&from.y)
}

/// Высота настила. За краями он продолжен ровно.
fn deck_height(along: f32) -> f32 {
    let place = Vec2::new(along.clamp(0.0, SIZE.x - 0.1), SIZE.y / 2.0);
    let floor = Building::LoversBridge.floor(place);
    *ROAD + floor.expect("под серединой моста есть настил")
}

/// Какое место настила видно в точке экрана, от угла моста.
fn on_deck(screen: Vec2) -> Vec2 {
    let ground = to_plan(screen) - AT.as_vec2();
    let mut high = *ROAD + BANK;
    for _ in 0..12 {
        high = deck_height(ground.x + high);
    }
    ground + Vec2::new(high, -high)
}

/// Куда на экране идти по настилу, чтобы шаг на плане остался прежним.
pub fn along_deck(place: Vec2, wanted: Vec2) -> Option<Vec2> {
    let way = to_plan(wanted).try_normalize()?;
    let here = on_deck(place);
    if !(0.0..SIZE.x).contains(&here.x) {
        return None;
    }
    let climb = deck_height(here.x + way.x) - deck_height(here.x - way.x);
    let way = to_screen(way) + Vec2::Y * climb / 2.0;
    Some(way.normalize_or_zero() * wanted.length())
}

/// Южный край моста на экране в столбце `x`, сдвинутый на север на `north`.
fn line(x: f32, north: f32) -> f32 {
    AT.y as f32 + north - x / 2.0 + *ROAD
}

/// По какой высоте встаёт в глубину герой на мосту.
pub fn hero_floor(x: f32) -> f32 {
    line(x, HERO)
}

fn deck(tile: IVec2) -> Option<Deck> {
    const SIDE: i32 = TILE_SIZE as i32;
    /// Настил начинается чуть раньше: край насыпи для тех, кто внизу, — обрыв.
    const LAP: f32 = 6.0;
    let mut deck = Deck::default();
    for index in 0..SIDE * SIDE {
        let (x, y) = (index % SIDE, index / SIDE);
        let dot = (tile * SIDE + IVec2::new(x, y)).as_vec2() + 0.5;
        let bit = 1 << x;
        let place = on_deck(dot);
        if (-LAP..SIZE.x + LAP).contains(&place.x) && (-12.0..SIZE.y + 12.0).contains(&place.y) {
            deck.over[y as usize] |= bit;
            if (WALK.0..WALK.1).contains(&place.y) {
                deck.open[y as usize] |= bit;
            }
        }
        let seen = relief::seen(dot);
        let from = seen.plan - AT.as_vec2();
        let is_bank = from.y > BANK_SIDES.0
            && from.y < BANK_SIDES.1
            && seen.wall.is_none()
            && ((-LANDING - 19.0..0.0).contains(&from.x)
                || (SIZE.x..SIZE.x + EAST_STAIR).contains(&from.x));
        if is_bank {
            deck.enter[y as usize] |= bit;
        }
    }
    let is_empty = |dots: &[u16]| dots.iter().all(|row| *row == 0);
    (!is_empty(&deck.over) || !is_empty(&deck.enter)).then_some(deck)
}

static DECKS: LazyLock<HashMap<IVec2, Deck>> = LazyLock::new(|| {
    let area = on_screen();
    let low = (area.min / TILE_SIZE).floor().as_ivec2() - 1;
    let high = (area.max / TILE_SIZE).ceil().as_ivec2() + 1;
    (low.y..high.y)
        .flat_map(|y| (low.x..high.x).map(move |x| IVec2::new(x, y)))
        .filter_map(|tile| Some((tile, deck(tile)?)))
        .collect()
});

/// Настил в чанке, места тайлов — внутри него.
pub fn in_chunk(coord: IVec2) -> HashMap<IVec2, Deck> {
    let origin = coord * CHUNK_SIZE;
    (0..CHUNK_SIZE * CHUNK_SIZE)
        .map(|index| IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE))
        .filter_map(|local| Some((local, *DECKS.get(&(origin + local))?)))
        .collect()
}

/// Слой картинки моста и линия, по которой он встаёт в глубину.
pub struct Layer {
    pub corner: IVec2,
    pub sheet: PixelSheet,
    pub ups: Vec<Up>,
    line: f32,
}

impl Layer {
    /// Высота, по которой слой встаёт в глубину в столбце `x`.
    pub fn floor(line_north: f32, x: f32) -> f32 {
        line(x, line_north)
    }

    pub fn line(&self) -> f32 {
        self.line
    }
}

/// Картинка моста по слоям: дальние и ближние столбы ниже насыпи, настил с дальними перилами
/// и ближние перила.
pub fn layers() -> Vec<Layer> {
    let size = SIZE.as_ivec2();
    let mut drawn = Building::LoversBridge.drawn(size, 0, 1);
    Building::LoversBridge.paint(size, 0, &mut drawn);
    let Drawn {
        sheet,
        highs,
        ups,
        low,
        ..
    } = drawn;
    let corner = to_screen(AT.as_vec2()).as_ivec2() + IVec2::Y * *ROAD as i32 + low;
    let layer_of = |index: usize| {
        let (x, y) = (index % sheet.width, sheet.height - 1 - index / sheet.width);
        let dot = low.as_vec2() + Vec2::new(x as f32, y as f32) + 0.5;
        let north = to_plan(dot).y - highs[index];
        match (highs[index] < BANK, north) {
            // То, что ниже настила, стоит на земле: там своя глубина.
            (true, ..28.0) => PILLAR / 2.0,
            (true, _) => 44.0 + PILLAR / 2.0,
            (_, ..12.0) => FRONT,
            _ => BACK,
        }
    };
    let lines: Vec<f32> = (0..highs.len()).map(layer_of).collect();
    [44.0 + PILLAR / 2.0, PILLAR / 2.0, BACK, FRONT]
        .into_iter()
        .map(|line| {
            let mut sheet = PixelSheet {
                width: sheet.width,
                height: sheet.height,
                rgba: sheet.rgba.clone(),
            };
            let mut ups = ups.clone();
            for (index, own) in lines.iter().enumerate() {
                if *own != line {
                    sheet.rgba[index * 4..index * 4 + 4].fill(0);
                    ups[index] = Up::No;
                }
            }
            Layer {
                corner,
                sheet,
                ups,
                line,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        player::Player,
        world::{WorldMap, chunk_of, tile_at},
    };

    fn map() -> WorldMap {
        let middle = chunk_of(tile_at(on_screen().center()));
        let mut map = WorldMap::new(middle);
        for index in 0..49 {
            let coord = middle + IVec2::new(index % 7, index / 7) - 3;
            map.insert(coord, super::super::chunk(coord));
        }
        map
    }

    /// Герой идёт одной стрелкой, пока не пройдёт время.
    fn walked(player: &mut Player, map: &WorldMap, way: Vec2, seconds: f32) {
        for _ in 0..(seconds * 60.0) as i32 {
            player.walk(map, player.along(way), 1.0 / 60.0);
        }
    }

    fn standing(from: Vec2) -> Player {
        // Место героя выше его ступней.
        Player::new(relief::on_screen(AT.as_vec2() + from) + Vec2::Y * 6.0)
    }

    #[test]
    fn hero_crosses_the_bridge_both_ways() {
        let map = map();
        let (west, east) = (-LANDING - WEST_STAIR - 10.0, SIZE.x + EAST_STAIR + 8.0);
        for (from, to, way) in [(west, east, Vec2::X), (east, west, Vec2::NEG_X)] {
            let mut player = standing(Vec2::new(from, 28.0));
            let mut was_up = false;
            for _ in 0..60 * 8 {
                walked(&mut player, &map, way, 1.0 / 30.0);
                was_up |= player.is_on_bridge();
                let along = relief::seen(player.ground()).plan.x - AT.x as f32;
                if !player.is_on_bridge() && was_up && (along - to) * way.x > 0.0 {
                    break;
                }
            }
            let end = relief::seen(player.ground()).plan - AT.as_vec2();
            assert!(was_up, "на мост не взошёл");
            assert!((end.x - to) * way.x > 0.0, "{way}: дошёл до {end}");
            assert!((end.y - 28.0).abs() < 12.0, "{way}: снесло к {end}");
            assert!(!player.is_on_bridge());
        }
    }

    #[test]
    fn hero_walks_the_road_under_the_bridge() {
        let map = map();
        for (from, way) in [
            (Vec2::new(78.0, -40.0), Vec2::Y),
            (Vec2::new(34.0, 80.0), Vec2::NEG_Y),
        ] {
            let mut player = standing(from);
            for _ in 0..60 * 3 {
                walked(&mut player, &map, way, 1.0 / 60.0);
                assert!(!player.is_on_bridge(), "с дороги на мост не попасть");
            }
            let end = relief::seen(player.ground()).plan - AT.as_vec2();
            assert!((end - from).dot(way) > 110.0, "{way}: дошёл до {end}");
        }
    }

    #[test]
    fn railings_hold_the_hero_on_the_deck() {
        let map = map();
        for side in [Vec2::Y, Vec2::NEG_Y] {
            let mut player = standing(Vec2::new(-14.0, 28.0));
            walked(&mut player, &map, Vec2::X, 1.0);
            assert!(player.is_on_bridge());
            // Вдоль перил герой скользит и может сойти с моста, но только через его край.
            for _ in 0..60 * 3 {
                walked(&mut player, &map, side, 1.0 / 60.0);
                let place = on_deck(player.ground());
                if player.is_on_bridge() && (0.0..SIZE.x).contains(&place.x) {
                    assert!((WALK.0..WALK.1).contains(&place.y), "{side}: {place}");
                }
            }
            let end = relief::seen(player.ground()).plan - AT.as_vec2();
            let is_off = !(0.0..SIZE.x).contains(&end.x);
            assert!(
                player.is_on_bridge() || is_off,
                "{side}: упал на дорогу, {end}"
            );
        }
    }

    #[test]
    fn deck_is_between_the_far_and_the_near_railing() {
        // Под мостом герой за всем настилом, на мосту — перед дальними перилами.
        let x = to_screen(AT.as_vec2() + SIZE / 2.0).x;
        assert!(line(x, FRONT) < hero_floor(x) && hero_floor(x) < line(x, BACK));
        let count = |line: f32| {
            let layers = layers();
            let layer = layers.iter().find(|layer| layer.line == line).unwrap();
            layer.sheet.rgba.chunks(4).filter(|dot| dot[3] > 0).count()
        };
        assert!(count(BACK) > 1500 && count(FRONT) > 800);
        // Посередине под фермами проходит герой.
        let low = deck_height(SIZE.x / 2.0) - *ROAD - 9.0;
        assert!(low >= crate::art::hero::HERO_HEIGHT, "просвет {low}");
    }
}
