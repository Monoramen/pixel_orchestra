//! Листва по временам года: сколько листьев пожелтело, облетело и распустилось. Без ECS.
//!
//! Сами деревья рисуют [`super::grand`] и [`super::shrubs`], здесь только решается судьба листа.

use bevy::math::{IVec2, Vec2};

use super::{
    grand,
    palette::TRANSPARENT,
    plants::{Frame, Plant, step},
    shrubs,
};
use crate::world::noise::chance;

/// Сколько разных картинок листвы приходится на одно время года.
const STEPS: f32 = 32.0;
/// Начало лета и почти вся зима выглядят одинаково: в это время листы перерисовывать незачем.
const TURNING: f32 = 0.7;
const BARE: f32 = 2.2;
const BUDDING: f32 = 2.9;
const YEAR: f32 = 4.0;

/// Какой сейчас день для листвы. Пока значение то же, листы перерисовывать не нужно.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Foliage(u16);

impl Foliage {
    /// `moment` — место в году от 0 до 4: лето, осень, зима, весна, по единице на каждое.
    pub fn at(moment: f32) -> Self {
        let moment = moment.rem_euclid(YEAR);
        let moment = match moment {
            moment if moment < TURNING => 0.0,
            moment if (BARE..BUDDING).contains(&moment) => BARE,
            _ => moment,
        };
        Self((moment * STEPS).round() as u16 % (YEAR * STEPS) as u16)
    }

    /// Какая доля цветов раскрыта: к осени они отцветают, к лету распускаются снова.
    pub fn flowers(self) -> f32 {
        1.0 - self.leaves(0.0).wilted
    }

    /// Листва растения, которое желтеет позже других на `late` долю времени года.
    pub fn leaves(self, late: f32) -> Leaves {
        let moment = f32::from(self.0) / STEPS;
        let part = |from: f32, to: f32| ((moment - from) / (to - from)).clamp(0.0, 1.0);
        if moment < BUDDING {
            let turned = part(0.95 + late, 1.5 + late);
            let fallen = part(1.3 + late, 1.95 + late);
            Leaves {
                turned,
                fallen,
                litter: fallen,
                fresh: 0.0,
                berries: turned,
                wilted: part(TURNING, 1.0),
                rotten: part(1.45, 1.95),
            }
        } else {
            Leaves {
                turned: 0.0,
                fallen: 1.0 - part(2.95 + late, 3.5 + late),
                litter: 1.0 - part(BUDDING, 3.5),
                fresh: 1.0 - part(3.5, YEAR),
                berries: 1.0 - part(BUDDING, 3.1),
                wilted: 1.0 - part(3.4, 3.95),
                rotten: 1.0 - part(3.6, 3.95),
            }
        }
    }
}

/// Что роняет растение осенью.
#[derive(Debug, Clone, Copy)]
pub struct Shed {
    /// Насколько позже берёзы оно желтеет, в долях времени года.
    pub late: f32,
    /// Цвета листвы от тени к свету.
    pub colors: &'static [char],
}

/// Листья этого растения или `None`, если оно их не роняет.
pub fn shed(plant: Plant) -> Option<Shed> {
    grand::shed(plant).or_else(|| shrubs::shed(plant))
}

/// Всё от 0 до 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Leaves {
    /// Какая доля листьев пожелтела.
    pub turned: f32,
    /// Какой доли листьев на ветвях нет.
    pub fallen: f32,
    /// Сколько листьев лежит на земле. За весну они исчезают.
    pub litter: f32,
    /// Весенняя светлая зелень.
    pub fresh: f32,
    /// Сколько ягод созрело. На голых ветвях они висят до весны.
    pub berries: f32,
    /// Какая доля цветов отцвела. Растения отцветают все вместе, что бы ни стало с листьями.
    pub wilted: f32,
    /// Какой доли грибов уже нет: последние пропадают перед морозами.
    pub rotten: f32,
}

impl Leaves {
    /// Держится ли лист. `luck` от 0 до 1 у каждого листа своя: кто раньше желтеет, раньше и падает.
    pub fn holds(self, luck: f32) -> bool {
        luck >= self.fallen
    }

    /// Идёт ли листопад.
    pub fn are_falling(self) -> bool {
        self.turned > 0.0 && self.fallen > 0.0 && self.fallen < 1.0
    }

    /// Раскрыт ли цветок.
    pub fn blooms(self, luck: f32) -> bool {
        luck >= self.wilted
    }
}

/// Листва одного растения: цвета летом и осенью и сколько её осталось.
#[derive(Clone, Copy)]
pub(super) struct Crown<'a> {
    pub summer: &'a [char],
    pub autumn: &'a [char],
    pub leaves: Leaves,
}

impl<'a> Crown<'a> {
    pub fn evergreen(needles: &'a [char]) -> Self {
        Self {
            summer: needles,
            autumn: needles,
            leaves: Leaves::default(),
        }
    }

    /// Цвета листа и прибавка света или `None`, если лист облетел.
    pub fn leaf(&self, luck: f32) -> Option<(&'a [char], f32)> {
        let is_turned = luck < self.leaves.turned;
        let ramp = if is_turned { self.autumn } else { self.summer };
        self.leaves
            .holds(luck)
            .then_some((ramp, self.leaves.fresh * 0.7))
    }

    /// Просвечивают ли ветви: летом их за листвой не рисуют.
    pub fn is_thin(&self) -> bool {
        self.leaves.fallen > 0.0
    }
}

/// Удача пятнышка 2×2 точки: по таким кусочкам редеет сплошная зелень.
pub fn speck(seed: u32, at: IVec2) -> f32 {
    chance(seed, 110, at.div_euclid(IVec2::splat(2)))
}

impl Frame {
    /// Тёмная глубина кроны под листьями. Она редеет раньше самих листьев.
    pub(super) fn depth(&mut self, seed: u32, center: Vec2, size: Vec2, crown: &Crown) {
        let mut dots = Vec::new();
        self.ellipse_dots(center, size, |at| {
            if let Some((ramp, _)) = crown.leaf(speck(seed, at) * 0.6) {
                dots.push((at, ramp[0]));
            }
        });
        for (at, symbol) in dots {
            self.put(at.x, at.y, symbol);
        }
    }

    fn ellipse_dots(&self, center: Vec2, size: Vec2, mut dot: impl FnMut(IVec2)) {
        let (from, to) = ((center - size).as_ivec2(), (center + size).as_ivec2());
        for y in from.y..=to.y {
            for x in from.x..=to.x {
                let at = IVec2::new(x, y);
                let part = (at.as_vec2() + 0.5 - center) / size;
                if part.length_squared() <= 1.0 {
                    dot(at);
                }
            }
        }
    }

    /// Тонкая ветка без контура: к концу темнеет и сходит на нет.
    pub(super) fn twig(&mut self, from: Vec2, to: Vec2, colors: [char; 2]) {
        let steps = (from.distance(to) * 1.5).ceil().max(1.0) as i32;
        for index in 0..=steps {
            let part = index as f32 / steps as f32;
            let at = from.lerp(to, part).floor().as_ivec2();
            self.put(at.x, at.y, step(&colors, part * 5.0));
        }
    }

    /// Ветка и `count` веточек по обе её стороны.
    pub(super) fn spray(
        &mut self,
        seed: u32,
        (from, to): (Vec2, Vec2),
        count: i32,
        colors: [char; 2],
    ) {
        self.twig(from, to, colors);
        let way = to - from;
        for index in 0..count {
            let random = |salt| chance(seed, salt, IVec2::new(index, 3));
            let part = 0.3 + 0.17 * index as f32;
            let side = if index % 2 == 0 { 1.0 } else { -1.0 };
            let turn = Vec2::from_angle(side * (0.5 + 0.4 * random(111)));
            let start = from + way * part;
            let long = 0.35 + 0.25 * random(112);
            self.twig(start, start + turn.rotate(way) * long, [colors[1]; 2]);
        }
    }

    /// Веер веток внутри шапки листвы: летом его закрывают листья.
    pub(super) fn fan(&mut self, seed: u32, root: Vec2, center: Vec2, size: Vec2, bark: [char; 2]) {
        let way = (center - root).normalize_or(Vec2::NEG_Y) + Vec2::new(0.0, -0.5);
        let way = way.normalize_or(Vec2::NEG_Y);
        for index in 0..5 {
            let luck = chance(seed, 113, IVec2::new(index, 0)) - 0.5;
            let turn = Vec2::from_angle((index - 2) as f32 * 0.55 + luck * 0.4);
            let to = center + turn.rotate(way) * size * 0.86;
            self.spray(seed * 7 + index as u32, (center - way * 2.0, to), 4, bark);
        }
    }

    /// Обводит дерево контуром. Вокруг редких листьев контура нет, иначе каждый стал бы кляксой.
    /// `twigs` — тонкие ветви, они видны там, где листьев уже нет.
    pub(super) fn finished(
        self,
        seed: u32,
        bare: Frame,
        twigs: &Frame,
        crown: &Crown,
    ) -> Vec<Vec<char>> {
        if !crown.is_thin() {
            return self.outlined('z');
        }
        let inside = self.0.clone();
        let (mut frame, bare) = (self.outlined('z'), bare.outlined('z'));
        for (y, row) in frame.iter_mut().enumerate() {
            for (x, symbol) in row.iter_mut().enumerate() {
                let is_edge = inside[y][x] == TRANSPARENT && *symbol != TRANSPARENT;
                let luck = speck(seed, IVec2::new(x as i32, y as i32));
                if is_edge && bare[y][x] == TRANSPARENT && luck < crown.leaves.fallen * 2.0 {
                    *symbol = TRANSPARENT;
                }
                if *symbol == TRANSPARENT {
                    *symbol = twigs.0[y][x];
                }
            }
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_turn_then_fall_and_come_back_in_spring() {
        assert_eq!(Foliage::at(0.5), Foliage::default());
        assert_eq!(Foliage::at(4.0), Foliage::default());
        assert_eq!(Foliage::default().leaves(0.0), Leaves::default());
        let share = |moment: f32| {
            let leaves = Foliage::at(moment).leaves(0.0);
            (0..100)
                .filter(|luck| leaves.holds(*luck as f32 / 100.0))
                .count()
        };
        assert_eq!(share(1.2), 100, "сначала листья желтеют");
        assert!(share(1.5) > share(1.8), "потом облетают");
        assert_eq!(share(2.5), 0, "зимой ветви голые");
        assert!(share(3.2) > 0 && share(3.7) == 100, "весной распускаются");
        assert_eq!(Foliage::at(2.3), Foliage::at(2.8), "зимой лист не меняется");
    }

    #[test]
    fn flowers_are_gone_by_autumn_and_mushrooms_by_winter() {
        let flowers = |moment| Foliage::at(moment).flowers();
        assert_eq!([0.5, 1.0, 2.5, 3.2].map(flowers), [1.0, 0.0, 0.0, 0.0]);
        assert!(flowers(0.85) < 1.0 && flowers(3.7) > 0.0);
        let rotten = |moment| Foliage::at(moment).leaves(0.0).rotten;
        assert_eq!([0.5, 1.3, 2.0, 2.5].map(rotten), [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn green_leaves_never_fall_in_autumn() {
        for step in 0..100 {
            let leaves = Foliage::at(0.9 + step as f32 * 0.013).leaves(0.1);
            assert!(leaves.turned >= leaves.fallen, "{leaves:?}");
        }
    }
}
