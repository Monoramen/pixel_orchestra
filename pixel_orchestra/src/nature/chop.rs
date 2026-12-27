//! Рубка: сколько ударов держится растение, какие листья с него летят и какой остаётся пень.

use bevy::math::{IVec2, Vec2, Vec3};

use super::{Foley, LOUD, Nature, Place, branches::Snap, leaves::Shower};
use crate::{
    art::{
        foliage::{Foliage, shed},
        plants::{Plant, Wood},
    },
    world::{Chop, FALL_SECONDS, chunk_of, plant_bottom, tilt, tilt_speed},
};

const CHIPS: [char; 4] = ['t', 'b', 'S', 't'];
/// Высота зарубки: сюда приходит лезвие.
const NOTCH: f32 = 11.0;

/// Дерево, которое ещё не долетело до земли.
#[derive(Debug, Clone, Copy)]
pub struct Fall {
    age: f32,
    /// Доля листа, которая ещё не сорвалась: в кадр их выходит дробное число.
    unshed: f32,
    tile: IVec2,
    side: f32,
    plant: Plant,
    /// Во сколько раз дерево выше обычного.
    scale: f32,
}

/// Сколько ударов держится растение.
pub fn blows(wood: Wood) -> u8 {
    match wood {
        Wood::Bush => 2,
        Wood::Small => 3,
        Wood::Tall => 4,
    }
}

/// Высота листвы над землёй и сколько листьев слетает, когда растение срублено.
fn foliage(wood: Wood) -> (f32, usize) {
    match wood {
        Wood::Bush => (8.0, 10),
        Wood::Small => (14.0, 12),
        Wood::Tall => (28.0, 24),
    }
}

fn leaf_colors(plant: Plant) -> &'static [char] {
    match plant {
        Plant::BigAutumnTree | Plant::SmallAutumnTree => &['Z', '%', '&'],
        Plant::Spruce | Plant::SpruceSecond | Plant::SmallSpruce => &['T', 'f', 'n'],
        Plant::Pine | Plant::PineSecond => &['T', 'V', 'W'],
        Plant::Birch | Plant::BirchSecond => &['W', 'X', '4'],
        _ => &['V', 'W', 'X'],
    }
}

/// Какие листья сейчас на растении и какая их доля ещё держится.
fn leaves_now(plant: Plant, foliage: Foliage) -> (&'static [char], f32) {
    let Some(shed) = shed(plant) else {
        return (leaf_colors(plant), 1.0);
    };
    let leaves = foliage.leaves(shed.late);
    let colors = if leaves.turned > 0.5 {
        &shed.colors[1..]
    } else {
        leaf_colors(plant)
    };
    (colors, 1.0 - leaves.fallen)
}

/// Кончик обломанной ветки: на голой листьев нет, только кора.
fn tips(colors: &'static [char], held: f32) -> &'static [char] {
    if held > 0.3 { colors } else { &['b'] }
}

/// Половина ширины и высоты спила. От куста остаются только прутики.
pub fn stump(wood: Wood) -> Option<Vec2> {
    match wood {
        Wood::Bush => None,
        Wood::Small => Some(Vec2::new(2.5, 1.5)),
        Wood::Tall => Some(Vec2::new(4.5, 2.5)),
    }
}

impl Nature {
    /// Топор вошёл в дерево, если оно ещё стоит.
    pub(super) fn strike(&mut self, hero: Vec2, place: Place) {
        let target = self.aimed.filter(|(tile, _)| place.wood(*tile).is_some());
        if let Some((tile, plant)) = target {
            self.chop(tile, plant, hero, place);
        }
    }

    /// Один удар по растению. Дерево валится от героя, стоящего в точке `hero`.
    pub(super) fn chop(
        &mut self,
        tile: IVec2,
        (plant, wood): (Plant, Wood),
        hero: Vec2,
        place: Place,
    ) {
        let foot = plant_bottom(tile, plant);
        let scale = place.tree_scale(tile, wood);
        let (height, count) = foliage(wood);
        let (height, count) = (height * scale, (count as f32 * scale) as usize);
        let ((colors, held), home) = (leaves_now(plant, self.foliage), chunk_of(tile));
        let away = (foot - hero).normalize_or(Vec2::Y);
        let done = self.blows.entry(tile).or_default();
        *done += 1;
        let is_felled = *done >= blows(wood);
        if is_felled {
            self.blows.remove(&tile);
        }

        let is_bush = wood == Wood::Bush;
        let is_cleared = is_felled && is_bush;
        // Удар сотрясает крону: листья летят дальше по ходу топора.
        let shower = Shower {
            center: foot,
            spread: Vec2::new(height * 0.5 + 3.0, 4.0),
            height,
            push: (away * 35.0).extend(if is_cleared { 45.0 } else { 10.0 }),
            count: (if is_cleared { count } else { 4 } as f32 * held).round() as usize,
            colors,
            home,
        };
        self.leaves.shed(&shower, &mut self.dice);
        let snap = Snap {
            center: foot.extend(height),
            push: (away * 25.0).extend(if is_bush { 75.0 } else { 20.0 }),
            length: if wood == Wood::Tall { 7.0 } else { 5.0 },
            count: if is_cleared { 4 } else { 1 },
            leaves: tips(colors, held),
            home,
        };
        self.branches.snap(&snap, &mut self.dice);
        if is_bush {
            self.hear(Foley::Leaves, tile, LOUD);
        } else {
            // Щепки вылетают из зарубки обратно, к герою.
            let notch = (foot - away * 3.0).extend(NOTCH);
            self.marks
                .chip(notch, away * -55.0, 9, &CHIPS, &mut self.dice);
            self.hear(Foley::Wood, tile, LOUD);
        }

        let side = if foot.x < hero.x { -1.0 } else { 1.0 };
        self.chops.push(match (is_felled, wood) {
            (false, _) => Chop::Shake(tile),
            (true, Wood::Bush) => Chop::Clear(tile),
            (true, _) => {
                self.falls.push(Fall {
                    age: 0.0,
                    unshed: 0.0,
                    tile,
                    side,
                    plant,
                    scale,
                });
                Chop::Fell { tile, side }
            }
        });
    }

    /// С падающей кроны срываются листья, а при ударе о землю ломаются ветки.
    pub(super) fn drop_crowns(&mut self, seconds: f32) {
        let mut falls = std::mem::take(&mut self.falls);
        falls.retain_mut(|fall| {
            let Some(wood) = fall.plant.wood() else {
                return false;
            };
            fall.age += seconds;
            let (height, count) = foliage(wood);
            let (colors, held) = leaves_now(fall.plant, self.foliage);
            let (height, count) = (
                height * fall.scale,
                (count as f32 * fall.scale * held) as usize,
            );
            let tile = fall.tile;
            let home = chunk_of(tile);
            // Крона идёт по дуге вокруг пня, и всё, что от неё оторвалось, летит по касательной.
            let (across, up) = tilt(fall.age).sin_cos();
            let center = plant_bottom(tile, fall.plant) + Vec2::X * fall.side * across * height;
            let speed = height * tilt_speed(fall.age);
            let push = Vec3::new(fall.side * up * speed, 0.0, -across * speed);
            let has_landed = fall.age >= FALL_SECONDS;
            fall.unshed += count as f32 * seconds / FALL_SECONDS;
            let mut shower = Shower {
                center,
                spread: Vec2::new(height * 0.4, 5.0),
                height: up * height + 3.0,
                push: push * 0.6,
                count: fall.unshed as usize,
                colors,
                home,
            };
            fall.unshed = fall.unshed.fract();
            if !has_landed {
                self.leaves.shed(&shower, &mut self.dice);
                return true;
            }
            // Удар о землю подбрасывает листву и ветки: чем выше дерево, тем сильнее.
            let kick = speed * 0.55;
            shower.push = Vec3::new(fall.side * kick * 0.4, 0.0, kick);
            shower.count = count;
            self.leaves.shed(&shower, &mut self.dice);
            let is_tall = wood == Wood::Tall;
            for part in [0.6, 1.0, 1.3] {
                let place = plant_bottom(tile, fall.plant) + Vec2::X * fall.side * height * part;
                let snap = Snap {
                    center: place.extend(4.0),
                    push: Vec3::new(fall.side * kick * 0.5 * part, 0.0, kick * part + 25.0),
                    length: if is_tall { 9.0 } else { 6.0 },
                    count: if is_tall { 3 } else { 1 },
                    leaves: tips(colors, held),
                    home,
                };
                self.branches.snap(&snap, &mut self.dice);
            }
            self.hear(Foley::Leaves, tile, LOUD);
            false
        });
        self.falls = falls;
    }
}

impl Place<'_> {
    /// Что здесь можно срубить.
    pub(super) fn wood(&self, tile: IVec2) -> Option<(Plant, Wood)> {
        self.cell(tile)?.object?;
        self.grown(tile)
    }

    /// Что здесь срубили.
    pub(super) fn felled(&self, tile: IVec2) -> Option<(Plant, Wood)> {
        self.map.is_felled(tile).then(|| self.grown(tile))?
    }

    /// Во сколько раз это дерево выше обычного. Кусты везде одинаковые.
    pub(super) fn tree_scale(&self, tile: IVec2, wood: Wood) -> f32 {
        let land = self.lands.0.get(&chunk_of(tile));
        land.filter(|_| wood != Wood::Bush)
            .map_or(1.0, |land| land.tree_scale)
    }

    fn grown(&self, tile: IVec2) -> Option<(Plant, Wood)> {
        let plant = *self.lands.0.get(&chunk_of(tile))?.wood.get(&tile)?;
        Some((plant, plant.wood()?))
    }
}
