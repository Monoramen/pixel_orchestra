//! Что ребёнок уже видел: цвет каждого тайла на карте. Помнится и после выгрузки чанка. Без ECS.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::world::{CHUNK_SIZE, Ground, LOAD_RADIUS, Object, WorldMap};

/// Тайлы открываются на таком расстоянии от героя: столько же видно на экране.
/// Дальше чанк может быть ещё не загружен.
const SIGHT: i32 = LOAD_RADIUS * CHUNK_SIZE;

#[derive(Resource, Default)]
pub struct Atlas(HashMap<IVec2, char>);

impl Atlas {
    /// Запоминает землю вокруг героя такой, какая она сейчас: ручьи меняют русло.
    pub fn look_around(&mut self, map: &WorldMap, hero: IVec2, has_brook: impl Fn(IVec2) -> bool) {
        for y in -SIGHT..=SIGHT {
            for x in -SIGHT..=SIGHT {
                let away = IVec2::new(x, y);
                // Половинка сглаживает торчащие по сторонам точки.
                if away.length_squared() > SIGHT * (SIGHT + 1) {
                    continue;
                }
                let tile = hero + away;
                if let Some(color) = color(map, tile, &has_brook) {
                    self.0.insert(tile, color);
                }
            }
        }
    }

    /// Символ палитры или `None`, если здесь ещё не были.
    pub fn at(&self, tile: IVec2) -> Option<char> {
        self.0.get(&tile).copied()
    }

    /// Прямоугольник, в который помещается всё увиденное не дальше `reach` тайлов от героя.
    pub fn bounds(&self, hero: IVec2, reach: i32) -> IRect {
        let near = IRect::from_center_half_size(hero, IVec2::splat(reach));
        let tiles = self.0.keys().filter(|tile| near.contains(**tile));
        tiles.fold(IRect::from_corners(hero, hero + 1), |all, tile| {
            all.union(IRect::from_corners(*tile, tile + 1))
        })
    }
}

fn color(map: &WorldMap, tile: IVec2, has_brook: impl Fn(IVec2) -> bool) -> Option<char> {
    let cell = map.cell(tile)?;
    let north = map.cell(tile + IVec2::Y);
    let color = match (cell.object, cell.ground) {
        (Some(Object::Tree | Object::Pine), _) => {
            // Дальний край рощи освещён, остальное в тени: роща выглядит выше травы.
            let is_behind = |object: Object| object.is_tall();
            if north.and_then(|cell| cell.object).is_some_and(is_behind) {
                'T'
            } else {
                'V'
            }
        }
        (Some(Object::Wall), _) => '9',
        (None, Ground::Gravel) => 'i',
        (Some(Object::Stone), _) => 'i',
        _ if has_brook(tile) => 'N',
        (Some(Object::Bush), _) => 'V',
        (None, Ground::Grass) => '3',
        (None, Ground::TallGrass) => '2',
        (None, Ground::Flowers) => '4',
        (None, Ground::Path) => '9',
        (None, Ground::Sand) => 'F',
        (None, Ground::Shells) => 'I',
        (None, Ground::Ford) => 'O',
        (None, Ground::Rock) => {
            // Обрыв темнее дёрна наверху: скала выглядит высокой.
            let south = map.cell(tile - IVec2::Y);
            if south.is_some_and(|cell| cell.ground != Ground::Rock) {
                '5'
            } else {
                '7'
            }
        }
        (None, Ground::Water) => {
            // У северного берега вода светлее: виден край суши.
            if north.is_some_and(|cell| cell.ground != Ground::Water) {
                'N'
            } else {
                'M'
            }
        }
    };
    Some(color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::palette,
        world::{
            chunk_of,
            drawn_map::{meadow, parse},
        },
    };

    #[test]
    fn everything_in_sight_is_opened_and_remembered() {
        let mut map = meadow(LOAD_RADIUS + 1);
        let mut atlas = Atlas::default();
        // Герой в углу чанка: загружены только соседние.
        let hero = IVec2::ZERO;
        atlas.look_around(&map, hero, |_| false);
        for far in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
            assert!((chunk_of(hero + far * SIGHT)).abs().max_element() <= LOAD_RADIUS);
            assert!(atlas.at(hero + far * SIGHT).is_some());
            assert_eq!(atlas.at(hero + far * (SIGHT + 1)), None);
        }
        let seen = atlas.at(hero);
        map.remove(IVec2::ZERO);
        atlas.look_around(&map, hero, |_| false);
        assert_eq!(atlas.at(hero), seen);
        let known = atlas.0.values();
        assert!(
            known
                .into_iter()
                .all(|color| palette::rgba(*color).is_some())
        );
    }

    #[test]
    fn brook_appears_and_leaves_with_the_water() {
        let map = parse(&["@..T"]);
        let mut atlas = Atlas::default();
        let place = IVec2::X;
        atlas.look_around(&map, IVec2::ZERO, |_| false);
        let dry = atlas.at(place);
        atlas.look_around(&map, IVec2::ZERO, |tile| tile == place);
        assert_ne!(atlas.at(place), dry);
        atlas.look_around(&map, IVec2::ZERO, |_| false);
        assert_eq!(atlas.at(place), dry);
    }
}
