//! Кто где живёт. У каждого места свои условия: влажность, тень, плодородие, близость воды и тропы.
//! У каждого вида — границы, в которых ему хорошо. Чем лучше место подходит, тем вид чаще.
//!
//! Проходимость не меняется: твёрдое вырастает только на месте камня, куста или одинокого дерева,
//! а в остальных местах растёт то, сквозь что можно пройти. Камень остаётся камнем: он звенит в `nature`.

use std::{
    collections::{HashMap, HashSet},
    ops::RangeInclusive,
};

use bevy::math::IVec2;

use super::{
    Area, CHUNK_SIZE, Ground, Object,
    noise::{chance, hash, smooth},
};
use crate::art::{animals::AnimalKind, plants::Plant};

/// Дальше стольких клеток вода и тропа уже не влияют.
const FAR: i32 = 6;
/// Насколько можно выйти за границы вида, прежде чем он исчезнет совсем.
const TOLERANCE: f32 = 0.15;
/// То же для расстояний в клетках.
const TILE_TOLERANCE: f32 = 1.0;
/// Животному подходит место не хуже этого.
const GOOD_HOME: f32 = 0.6;

/// Назначения случайных чисел. Числа до 70 заняты генератором, показом и ручьями.
mod salt {
    pub const MOISTURE: u32 = 70;
    pub const WARMTH: u32 = 71;
    pub const FERTILITY: u32 = 72;
    pub const DENSITY: u32 = 73;
    pub const PLANT: u32 = 74;
    pub const LOOK: u32 = 75;
    /// Занимает по три числа на вид животного.
    pub const ANIMAL: u32 = 80;
}

/// Условия одной клетки. Все доли от 0 до 1, расстояния в клетках.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Habitat {
    ground: Ground,
    moisture: f32,
    warmth: f32,
    /// Какую часть неба закрывают деревья вокруг.
    canopy: f32,
    fertility: f32,
    /// Где заросли густые, а где пусто.
    density: f32,
    to_water: f32,
    /// Для клетки воды — расстояние до берега.
    to_shore: f32,
    to_path: f32,
}

impl Habitat {
    fn at(seed: u32, tile: IVec2, area: &Area) -> Self {
        let ground = area.ground(tile);
        let canopy = canopy(tile, area);
        let to_water = nearest(tile, area, |ground| ground == Ground::Water);
        let spots = |salt, scale| smooth(seed, salt, tile, scale);
        let damp = 1.0 - to_water / FAR as f32;
        Self {
            ground,
            moisture: (0.85 * spots(salt::MOISTURE, 14.0) + 0.3 * damp + 0.15 * canopy).min(1.0),
            warmth: spots(salt::WARMTH, 40.0),
            canopy,
            fertility: spots(salt::FERTILITY, 10.0),
            density: spots(salt::DENSITY, 5.0),
            to_water,
            to_shore: nearest(tile, area, |ground| {
                !matches!(ground, Ground::Water | Ground::Ford)
            }),
            to_path: nearest(tile, area, |ground| {
                matches!(ground, Ground::Path | Ground::Gravel | Ground::Ford)
            }),
        }
    }
}

/// Доля деревьев вокруг, ближние весят больше. В самой густой роще около единицы.
/// Деревья усадьбы втрое выше и стоят реже: их кроны закрывают небо и над дальними клетками.
fn canopy(tile: IVec2, area: &Area) -> f32 {
    let (reach, dense) = if area.is_ramon {
        (4_i32, 0.2)
    } else {
        (2, 0.6_f32)
    };
    let (mut trees, mut all) = (0.0, 0.0);
    for y in -reach..=reach {
        for x in -reach..=reach {
            let weight = 1.0 / (1 + x.abs().max(y.abs())) as f32;
            all += weight;
            if area.cell(tile + IVec2::new(x, y)).object == Some(Object::Tree) {
                trees += weight;
            }
        }
    }
    (trees / all / dense).min(1.0)
}

/// Сколько клеток до ближайшей подходящей, не больше `FAR`.
fn nearest(tile: IVec2, area: &Area, suits: impl Fn(Ground) -> bool) -> f32 {
    let ring = |radius: i32| {
        (-radius..=radius).any(|along| {
            [
                IVec2::new(along, radius),
                IVec2::new(along, -radius),
                IVec2::new(radius, along),
                IVec2::new(-radius, along),
            ]
            .into_iter()
            .any(|step| suits(area.ground(tile + step)))
        })
    };
    (0..FAR).find(|radius| ring(*radius)).unwrap_or(FAR) as f32
}

/// Условия, в которых виду хорошо. Неважное условие остаётся без границ.
struct Niche {
    soil: &'static [Ground],
    moisture: RangeInclusive<f32>,
    warmth: RangeInclusive<f32>,
    canopy: RangeInclusive<f32>,
    fertility: RangeInclusive<f32>,
    to_water: RangeInclusive<f32>,
    to_shore: RangeInclusive<f32>,
    to_path: RangeInclusive<f32>,
}

const TURF: &[Ground] = &[Ground::Grass, Ground::TallGrass, Ground::Flowers];
/// Ракушек здесь нет: в них прячутся маракасы.
const SAND: &[Ground] = &[Ground::Sand];
/// Вся суша, кроме ракушек, скал и бродов.
const EVERYWHERE: &[Ground] = &[
    Ground::Grass,
    Ground::TallGrass,
    Ground::Flowers,
    Ground::Path,
    Ground::Gravel,
    Ground::Sand,
];
const ANYTHING: RangeInclusive<f32> = 0.0..=1.0;
const ANYWHERE: RangeInclusive<f32> = 0.0..=FAR as f32;

const ANY: Niche = Niche {
    soil: TURF,
    moisture: ANYTHING,
    warmth: ANYTHING,
    canopy: ANYTHING,
    fertility: ANYTHING,
    to_water: ANYWHERE,
    to_shore: ANYWHERE,
    to_path: ANYWHERE,
};

impl Niche {
    /// Насколько место подходит виду, от 0 до 1.
    fn suits(&self, place: &Habitat) -> f32 {
        if !self.soil.contains(&place.ground) {
            return 0.0;
        }
        let fit = |range: &RangeInclusive<f32>, value: f32, tolerance: f32| {
            let outside = (range.start() - value).max(value - range.end()).max(0.0);
            (1.0 - outside / tolerance).max(0.0)
        };
        fit(&self.moisture, place.moisture, TOLERANCE)
            * fit(&self.warmth, place.warmth, TOLERANCE)
            * fit(&self.canopy, place.canopy, TOLERANCE)
            * fit(&self.fertility, place.fertility, TOLERANCE)
            * fit(&self.to_water, place.to_water, TILE_TOLERANCE)
            * fit(&self.to_shore, place.to_shore, TILE_TOLERANCE)
            * fit(&self.to_path, place.to_path, TILE_TOLERANCE)
    }
}

struct PlantSpecies {
    looks: &'static [Plant],
    /// Вместо чего вырастает: `None` — на пустом месте.
    replaces: Option<Object>,
    /// Какую часть лучших мест занимает.
    share: f32,
    niche: Niche,
}

const PLANTS: [PlantSpecies; 16] = [
    PlantSpecies {
        looks: &[Plant::Fern, Plant::FernSecond],
        replaces: None,
        share: 0.35,
        niche: Niche {
            moisture: 0.5..=1.0,
            canopy: 0.25..=1.0,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::Toadstools],
        replaces: None,
        share: 0.12,
        niche: Niche {
            moisture: 0.45..=0.85,
            canopy: 0.2..=0.8,
            to_path: 1.0..=FAR as f32,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::BrownMushrooms],
        replaces: None,
        share: 0.12,
        niche: Niche {
            warmth: 0.0..=0.6,
            canopy: 0.15..=0.9,
            fertility: 0.45..=1.0,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::Cattail, Plant::CattailSecond],
        replaces: None,
        share: 0.4,
        niche: Niche {
            soil: &[Ground::Water],
            moisture: 0.6..=1.0,
            to_shore: 1.0..=1.0,
            to_path: 2.0..=FAR as f32,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::WaterLily, Plant::LilyPads, Plant::LilyPads],
        replaces: None,
        share: 0.4,
        niche: Niche {
            soil: &[Ground::Water],
            moisture: 0.6..=1.0,
            to_shore: 2.0..=4.0,
            to_path: 2.0..=FAR as f32,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::GuelderRose],
        replaces: Some(Object::Bush),
        share: 0.8,
        niche: Niche {
            moisture: 0.4..=1.0,
            to_water: 1.0..=5.0,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::RoseHip],
        replaces: Some(Object::Bush),
        share: 0.8,
        niche: Niche {
            canopy: 0.0..=0.35,
            fertility: 0.4..=1.0,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::LichenStone],
        replaces: Some(Object::Stone),
        share: 0.5,
        niche: Niche {
            moisture: 0.35..=1.0,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::Anthill],
        replaces: Some(Object::Bush),
        share: 0.6,
        niche: Niche {
            moisture: 0.0..=0.6,
            canopy: 0.15..=1.0,
            to_path: 1.0..=FAR as f32,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::MossyStump],
        replaces: Some(Object::Tree),
        share: 0.12,
        niche: Niche {
            canopy: 0.0..=0.45,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::MossyLog],
        replaces: Some(Object::Tree),
        share: 0.15,
        niche: Niche {
            moisture: 0.4..=1.0,
            canopy: 0.0..=0.6,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::LilyOfTheValley],
        replaces: None,
        share: 0.2,
        niche: Niche {
            moisture: 0.4..=0.9,
            canopy: 0.35..=1.0,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::Anemones],
        replaces: None,
        share: 0.12,
        niche: Niche {
            canopy: 0.1..=0.7,
            fertility: 0.55..=1.0,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::Chanterelles],
        replaces: None,
        share: 0.12,
        niche: Niche {
            moisture: 0.5..=1.0,
            canopy: 0.2..=0.9,
            to_path: 2.0..=FAR as f32,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::Seaweed, Plant::SeaweedSecond],
        replaces: None,
        share: 0.5,
        niche: Niche {
            soil: SAND,
            to_water: 1.0..=1.0,
            to_path: 1.0..=FAR as f32,
            ..ANY
        },
    },
    PlantSpecies {
        looks: &[Plant::LymeGrass, Plant::LymeGrassSecond],
        replaces: None,
        share: 0.25,
        niche: Niche {
            soil: SAND,
            to_water: 3.0..=FAR as f32,
            to_path: 1.0..=FAR as f32,
            ..ANY
        },
    },
];

/// Где селится животное.
struct AnimalSpecies {
    kind: AnimalKind,
    /// В какой части чанков с хорошим местом оно есть.
    share: f32,
    /// Сколько их живёт вместе, самое большее.
    group: u32,
    niche: Niche,
}

const ANIMALS: [AnimalSpecies; 20] = [
    AnimalSpecies {
        kind: AnimalKind::Squirrel,
        share: 0.6,
        group: 1,
        niche: Niche {
            canopy: 0.3..=1.0,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Hedgehog,
        share: 0.08,
        group: 1,
        niche: Niche {
            canopy: 0.4..=1.0,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Hare,
        share: 0.45,
        group: 1,
        niche: Niche {
            canopy: 0.0..=0.15,
            to_path: 2.0..=FAR as f32,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Dragonfly,
        share: 0.45,
        group: 2,
        niche: Niche {
            soil: &[
                Ground::Water,
                Ground::Grass,
                Ground::TallGrass,
                Ground::Flowers,
            ],
            moisture: 0.55..=1.0,
            canopy: 0.0..=0.3,
            to_shore: 0.0..=2.0,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Firefly,
        share: 0.6,
        group: 3,
        niche: Niche {
            moisture: 0.45..=1.0,
            canopy: 0.3..=1.0,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Snail,
        share: 0.45,
        group: 1,
        niche: Niche {
            moisture: 0.6..=1.0,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Butterfly,
        share: 0.25,
        group: 2,
        niche: Niche {
            soil: EVERYWHERE,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Duck,
        share: 0.7,
        group: 2,
        niche: Niche {
            soil: &[Ground::Water],
            to_shore: 2.0..=FAR as f32,
            to_path: 2.0..=FAR as f32,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Woodpecker,
        share: 0.4,
        group: 1,
        niche: ANY,
    },
    AnimalSpecies {
        kind: AnimalKind::Fox,
        share: 0.05,
        group: 1,
        niche: Niche {
            canopy: 0.4..=1.0,
            to_path: 2.0..=FAR as f32,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Owl,
        share: 0.35,
        group: 1,
        niche: Niche {
            canopy: 0.3..=1.0,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Robin,
        share: 0.55,
        group: 1,
        niche: Niche {
            canopy: 0.05..=0.5,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Ladybird,
        share: 0.6,
        group: 2,
        niche: Niche {
            soil: &[Ground::Flowers, Ground::TallGrass],
            canopy: 0.0..=0.4,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Plover,
        share: 0.9,
        group: 3,
        niche: Niche {
            soil: SAND,
            to_water: 1.0..=2.0,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Gull,
        share: 0.75,
        group: 2,
        niche: Niche {
            soil: SAND,
            to_water: 1.0..=4.0,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Bee,
        share: 0.5,
        group: 3,
        niche: Niche {
            soil: EVERYWHERE,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Fly,
        share: 0.25,
        group: 3,
        niche: Niche {
            soil: EVERYWHERE,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Pigeon,
        share: 0.25,
        group: 4,
        niche: Niche {
            soil: EVERYWHERE,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Crow,
        share: 0.2,
        group: 2,
        niche: Niche {
            soil: EVERYWHERE,
            ..ANY
        },
    },
    AnimalSpecies {
        kind: AnimalKind::Magpie,
        share: 0.2,
        group: 2,
        niche: Niche {
            soil: EVERYWHERE,
            ..ANY
        },
    },
];

/// Кто и на каком тайле живёт.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dweller {
    pub kind: AnimalKind,
    pub tile: IVec2,
    /// Дерево, на верхушке которого он сидит.
    pub tree: Option<Plant>,
}

/// Особые места чанка: их находит показ, потому что знает, как всё выглядит.
#[derive(Default)]
pub struct Spots {
    /// Открытые стволы, на которых удержатся дятел и сова.
    pub trunks: Vec<IVec2>,
    /// Высокие деревья, на верхушках которых сидят вороны и сороки.
    pub tops: Vec<(IVec2, Plant)>,
    /// Цветы, к которым летят пчёлы.
    pub blooms: HashSet<IVec2>,
}

/// Условия всех клеток чанка.
pub struct Ecology {
    seed: u32,
    coord: IVec2,
    places: Vec<(IVec2, Habitat)>,
}

impl Ecology {
    pub fn new(seed: u32, coord: IVec2, area: &Area) -> Self {
        let places = (0..CHUNK_SIZE * CHUNK_SIZE)
            .map(|index| IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE))
            .map(|local| coord * CHUNK_SIZE + local)
            .map(|tile| (tile, Habitat::at(seed, tile, area)))
            .collect();
        Self {
            seed,
            coord,
            places,
        }
    }

    /// Что выросло в чанке: и на пустых местах, и вместо обычных камней, кустов и деревьев.
    pub fn plants(&self, area: &Area) -> HashMap<IVec2, Plant> {
        let grow = |(tile, place): &(IVec2, Habitat)| {
            // Над источником и под ним пусто: растение его не заслоняет.
            if area.has_item(*tile) || area.has_item(*tile + IVec2::Y) {
                return None;
            }
            let object = area.cell(*tile).object;
            let crowd = if object.is_none() {
                0.2 + 1.2 * place.density
            } else {
                1.0
            };
            // Одно случайное число на клетку: виды делят её между собой.
            let mut luck = chance(self.seed, salt::PLANT, *tile);
            let species = PLANTS
                .iter()
                .filter(|species| species.replaces == object)
                .find(|species| {
                    luck -= species.share * crowd * species.niche.suits(place);
                    luck < 0.0
                })?;
            let look = hash(self.seed, salt::LOOK, *tile) as usize % species.looks.len();
            Some((*tile, species.looks[look]))
        };
        self.places.iter().filter_map(grow).collect()
    }

    /// Кто живёт в чанке.
    pub fn animals(&self, area: &Area, spots: &Spots) -> Vec<Dweller> {
        let tree_at = |tile: IVec2| {
            let mut tops = spots.tops.iter();
            tops.find_map(|(top, plant)| (*top == tile).then_some(*plant))
        };
        let mut animals: Vec<Dweller> = Vec::new();
        for species in &ANIMALS {
            let salt = salt::ANIMAL + 3 * species.kind as u32;
            if chance(self.seed, salt, self.coord) >= species.share {
                continue;
            }
            // На одном дереве — один житель.
            let is_empty = |tile: IVec2| animals.iter().all(|other| other.tile != tile);
            let homes: Vec<_> = self
                .places
                .iter()
                .filter(|(tile, place)| {
                    let is_open = area.cell(*tile).object.is_none() && !area.has_item(*tile);
                    let has_room = match species.kind {
                        AnimalKind::Woodpecker | AnimalKind::Owl => {
                            spots.trunks.contains(tile) && is_empty(*tile)
                        }
                        AnimalKind::Crow | AnimalKind::Magpie => {
                            tree_at(*tile).is_some() && is_empty(*tile)
                        }
                        AnimalKind::Bee => {
                            is_open
                                && (place.ground == Ground::Flowers || spots.blooms.contains(tile))
                        }
                        _ => is_open,
                    };
                    has_room && species.niche.suits(place) >= GOOD_HOME
                })
                .map(|(tile, _)| *tile)
                .collect();
            if homes.is_empty() {
                continue;
            }
            let count = 1 + hash(self.seed, salt + 1, self.coord) % species.group;
            let first = homes[hash(self.seed, salt + 2, self.coord) as usize % homes.len()];
            // Остальные селятся рядом с первым.
            let mut near = homes;
            near.sort_by_key(|tile| (*tile - first).length_squared());
            let taken = near.into_iter().step_by(2).take(count as usize);
            let kind = species.kind;
            let sits_on_top = matches!(kind, AnimalKind::Crow | AnimalKind::Magpie);
            animals.extend(taken.map(|tile| Dweller {
                kind,
                tile,
                tree: tree_at(tile).filter(|_| sits_on_top),
            }));
        }
        animals
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{WorldMap, generator::Generator, view};

    /// Обходит квадрат чанков вокруг старта.
    fn walk(seed: u32, radius: i32, mut visit: impl FnMut(&Ecology, &Area)) {
        let generator = Generator::new(seed);
        let mut map = WorldMap::new(generator.start());
        let coords = |radius: i32| {
            (-radius..=radius).flat_map(move |y| (-radius..=radius).map(move |x| IVec2::new(x, y)))
        };
        for coord in coords(radius + 1) {
            map.insert(coord, generator.chunk(coord));
        }
        for coord in coords(radius) {
            let area = Area::around(coord, &map, &generator);
            visit(&Ecology::new(generator.seed(), coord, &area), &area);
        }
    }

    #[test]
    fn plants_never_change_where_the_hero_can_walk() {
        let passable = [
            Plant::Fern,
            Plant::FernSecond,
            Plant::Toadstools,
            Plant::BrownMushrooms,
            Plant::LilyOfTheValley,
            Plant::Anemones,
            Plant::Chanterelles,
        ];
        let on_sand = [
            Plant::LymeGrass,
            Plant::LymeGrassSecond,
            Plant::Seaweed,
            Plant::SeaweedSecond,
        ];
        let floating = [
            Plant::Cattail,
            Plant::CattailSecond,
            Plant::WaterLily,
            Plant::LilyPads,
        ];
        for seed in 0..20 {
            walk(seed, 2, |ecology, area| {
                for (tile, plant) in ecology.plants(area) {
                    let cell = area.cell(tile);
                    let fits = match cell.object {
                        Some(_) => ![&passable[..], &floating, &on_sand]
                            .concat()
                            .contains(&plant),
                        None if cell.ground == Ground::Water => floating.contains(&plant),
                        None if cell.ground == Ground::Sand => on_sand.contains(&plant),
                        None => passable.contains(&plant),
                    };
                    if cell.object == Some(Object::Stone) {
                        assert_eq!(plant, Plant::LichenStone);
                    }
                    assert!(fits, "seed {seed}, {tile}: {plant:?} на {cell:?}");
                    assert!(!matches!(
                        cell.ground,
                        Ground::Path | Ground::Gravel | Ground::Ford
                    ));
                    assert!(!area.has_item(tile), "seed {seed}, {tile}");
                }
            });
        }
    }

    #[test]
    fn every_species_is_met_not_far_from_the_start() {
        let worlds = 30;
        let mut rare: HashMap<String, u32> = HashMap::new();
        let mut total = [0; 2];
        for seed in 0..worlds {
            let mut met = HashSet::new();
            walk(seed, 3, |ecology, area| {
                let plants = ecology.plants(area);
                let grown = view::plants(ecology.coord, area, &plants);
                let animals = ecology.animals(area, &view::spots(ecology.coord, area, &grown));
                total[0] += plants.len();
                total[1] += animals.len();
                met.extend(plants.values().map(|plant| format!("{plant:?}")));
                met.extend(animals.iter().map(|life| format!("{:?}", life.kind)));
            });
            for name in met {
                *rare.entry(name).or_default() += 1;
            }
        }
        let mut rare: Vec<_> = rare.into_iter().collect();
        rare.sort_by_key(|(_, count)| *count);
        let chunks = worlds as usize * 49;
        println!("в скольких мирах из {worlds} встретился вид: {rare:?}");
        println!(
            "на чанк: растений {}, животных {:.1}",
            total[0] / chunks,
            total[1] as f32 / chunks as f32
        );
        assert_eq!(rare.len(), 21 + ANIMALS.len());
        // Лису и ежа встретить — удача.
        let is_met = |(name, count): &(String, u32)| match name.as_str() {
            "Fox" | "Hedgehog" => *count >= worlds / 5,
            _ => *count >= worlds * 2 / 3,
        };
        assert!(rare.iter().all(is_met), "{rare:?}");
    }

    #[test]
    fn same_place_always_gets_the_same_life() {
        let life = || {
            let mut all = Vec::new();
            walk(7, 1, |ecology, area| {
                let plants = ecology.plants(area);
                all.push((ecology.animals(area, &Spots::default()), plants));
            });
            all
        };
        assert_eq!(life(), life());
    }

    #[test]
    fn ferns_and_foxes_like_shade_and_butterflies_live_everywhere() {
        let glade = Habitat {
            ground: Ground::Flowers,
            moisture: 0.3,
            warmth: 0.6,
            canopy: 0.0,
            fertility: 0.5,
            density: 0.5,
            to_water: 6.0,
            to_shore: 0.0,
            to_path: 3.0,
        };
        let grove = Habitat {
            ground: Ground::Grass,
            moisture: 0.8,
            canopy: 0.8,
            ..glade
        };
        let fern = &PLANTS[0].niche;
        assert_eq!((fern.suits(&glade), fern.suits(&grove)), (0.0, 1.0));
        let suits = |kind: AnimalKind| {
            let species = ANIMALS.iter().find(|species| species.kind == kind);
            let niche = &species.unwrap().niche;
            [&glade, &grove].map(|place| niche.suits(place))
        };
        assert_eq!(suits(AnimalKind::Butterfly), [1.0, 1.0]);
        assert_eq!(suits(AnimalKind::Fox), [0.0, 1.0]);
        assert_eq!(suits(AnimalKind::Hedgehog), [0.0, 1.0]);
    }

    /// В усадьбе есть все, кому там место, лис и ежей мало, и живут они только среди деревьев.
    #[test]
    fn estate_has_few_foxes_and_birds_on_the_tree_tops() {
        let generator = Generator::ramon(1);
        let map = WorldMap::new(generator.start());
        let middle = crate::world::chunk_of(generator.start());
        const RADIUS: i32 = 14;
        let rows: Vec<_> = (-RADIUS..=RADIUS).collect();
        let chunks = rows.len().pow(2);
        let settle_row = &|y: i32| {
            let mut kinds = Vec::new();
            for x in -RADIUS..=RADIUS {
                let coord = middle + IVec2::new(x, y);
                let area = Area::around(coord, &map, &generator);
                for life in view::ChunkLife::new(coord, &area, &generator).animals {
                    kinds.push(life.kind);
                    let is_bird = matches!(life.kind, AnimalKind::Crow | AnimalKind::Magpie);
                    assert_eq!(life.tree.is_some(), is_bird, "{life:?}");
                    if matches!(life.kind, AnimalKind::Fox | AnimalKind::Hedgehog) {
                        assert!(canopy(life.tile, &area) > 0.3, "{life:?}");
                    }
                }
            }
            kinds
        };
        let mut met: HashMap<AnimalKind, usize> = HashMap::new();
        // Ряды друг от друга не зависят, а счёта много.
        std::thread::scope(|scope| {
            let parts = rows.chunks(rows.len().div_ceil(6));
            let parts: Vec<_> = parts
                .map(|part| {
                    scope
                        .spawn(move || part.iter().flat_map(|y| settle_row(*y)).collect::<Vec<_>>())
                })
                .collect();
            for kind in parts.into_iter().flat_map(|part| part.join().unwrap()) {
                *met.entry(kind).or_default() += 1;
            }
        });
        println!("в {chunks} чанках усадьбы: {met:?}");
        let count = |kind| met.get(&kind).copied().unwrap_or(0);
        for kind in [
            AnimalKind::Fox,
            AnimalKind::Hedgehog,
            AnimalKind::Butterfly,
            AnimalKind::Bee,
            AnimalKind::Fly,
            AnimalKind::Dragonfly,
            AnimalKind::Pigeon,
            AnimalKind::Crow,
            AnimalKind::Magpie,
        ] {
            assert!(count(kind) > 0, "{kind:?}");
        }
        assert!(count(AnimalKind::Fox) * 20 < chunks);
    }
}
