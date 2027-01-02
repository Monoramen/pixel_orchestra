//! Как постройки меняются с погодой и временем года: снег на всём, что смотрит вверх,
//! стриженые липы и изгородь желтеют и облетают, а круглая клумба отцветает. Без ECS, кроме системы в конце.

use std::sync::LazyLock;

use bevy::prelude::*;

use super::{Building, PICTURES, Picture, area_of, cut};
use crate::{
    art::{
        foliage::{Foliage, speck},
        grand::{self, GOLD, LINDEN_LATE},
        palette::{self, TRANSPARENT},
        pixels::PixelSheet,
    },
    weather::{self, Sky},
    world::{
        ChunkRoot, Shown,
        iso::{Drawn, Up},
        noise::chance,
    },
};

/// Столько картинок перерисовывается за кадр: все сразу дали бы рывок.
const AT_ONCE: usize = 6;
/// Столько разных толщин у снега.
const SNOW_STEPS: f32 = 10.0;
/// На изгороди часть сухих листьев держится всю зиму.
const HEDGE_KEEPS: f32 = 0.92;
/// Зелень построек от тени к свету: её кладут `leaves` и `clipped`.
const GREENS: [&str; 6] = ["Tz", "дб", "жV", "зв", "иWг", "йXчy"];

/// Что сейчас нарисовано на картинке постройки.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    foliage: Foliage,
    snow: u8,
}

impl Look {
    pub fn new(foliage: Foliage, lying: f32) -> Self {
        Self {
            foliage,
            snow: (lying * SNOW_STEPS).round() as u8,
        }
    }

    /// Постройке без листвы всё равно, какое время года.
    pub fn of(self, index: usize) -> Self {
        let is_green = PICTURES[index].leaves.is_some();
        Self {
            foliage: if is_green {
                self.foliage
            } else {
                Foliage::default()
            },
            ..self
        }
    }
}

/// Точка листвы: ступень света, а у контура — `None`.
type Leaf = Option<Option<u8>>;

/// Листва постройки, точка в точку с её картинкой.
#[derive(Clone)]
pub(super) struct Leaves {
    dots: Vec<Leaf>,
    /// Что видно там, где листьев нет.
    under: Vec<[u8; 4]>,
    kind: Kind,
    /// Куда ложится снег, когда листьев нет. Есть только у клумбы.
    ups: Vec<Up>,
    /// Плодовое дерево без плодов и в цвету. Есть только у него.
    other: [Vec<[u8; 4]>; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Linden,
    /// Остаётся плотной и голой.
    Hedge,
    /// Сначала теряет цветы, потом листья, и видна земля. Ступень света у цветка — `BLOOM`.
    Bed,
    /// Весной в цвету, летом с плодами, зимой голое.
    Orchard,
}

const BLOOM: u8 = 9;

impl Leaves {
    /// Листва есть только у стриженых лип, у изгороди, у клумбы и у плодовых деревьев.
    pub fn new(building: Building, drawn: &Drawn) -> Option<Self> {
        let is_hedge = match building {
            Building::Hedge => true,
            Building::ClippedLinden => false,
            Building::Orchard(_) => return Self::orchard(building, drawn),
            _ => return Self::bed(building, drawn),
        };
        let color = |symbol| palette::rgba(symbol).expect("цвет есть в палитре");
        let sheet = drawn.sheet.rgba.chunks_exact(4);
        let dots: Vec<Leaf> = drawn
            .colors
            .iter()
            .zip(sheet)
            .map(|(symbol, shown)| {
                let tone = GREENS.iter().position(|tones| tones.contains(*symbol))?;
                Some((shown == color(*symbol)).then_some(tone as u8))
            })
            .collect();
        let width = drawn.sheet.width;
        let under = if is_hedge {
            let twig = |(index, dot): (usize, &Leaf)| {
                let at = IVec2::new((index % width) as i32, (index / width) as i32);
                // Прутья стоят почти прямо и переплетаются.
                let stem = chance(5, 130, IVec2::new(at.x + at.y / 5, at.y / 7));
                let symbol = match dot {
                    Some(Some(_)) if stem < 0.3 => 'b',
                    Some(Some(_)) if stem < 0.72 => 'B',
                    _ => 'z',
                };
                color(symbol)
            };
            dots.iter().enumerate().map(twig).collect()
        } else {
            // Ветви расходятся от верха ствола: он стоит посередине основания.
            let root = IVec2::new(10, 32) - drawn.low;
            let (twigs, anchor) = grand::clipped_branches();
            let twig = |index: usize| {
                let at = IVec2::new((index % width) as i32, (index / width) as i32);
                let from_root = at - IVec2::new(root.x, drawn.sheet.height as i32 - 1 - root.y);
                let place = anchor + from_root;
                let row = usize::try_from(place.y).ok().and_then(|y| twigs.get(y));
                let dot = usize::try_from(place.x).ok().and_then(|x| row?.get(x));
                color(dot.copied().unwrap_or(TRANSPARENT))
            };
            (0..dots.len()).map(twig).collect()
        };
        Some(Self {
            dots,
            under,
            kind: if is_hedge { Kind::Hedge } else { Kind::Linden },
            ups: Vec::new(),
            other: Default::default(),
        })
    }

    /// Листья, плоды и цветы — это всё, чем дерево отличается от голого.
    fn orchard(building: Building, drawn: &Drawn) -> Option<Self> {
        let [summer, bloom, under] = building.orchard()?.map(|model| {
            let other = model.draw_deep();
            let size = |sheet: &PixelSheet| IVec2::new(sheet.width as i32, sheet.height as i32);
            let (own, wide) = (size(&drawn.sheet), size(&other.sheet));
            let shift = drawn.low - other.low;
            let dots = (0..own.x * own.y).map(|index| {
                let at = IVec2::new(index % own.x, own.y - 1 - index / own.x) + shift;
                if at.min_element() < 0 || at.cmpge(wide).any() {
                    return [0; 4];
                }
                let start = ((wide.y - 1 - at.y) * wide.x + at.x) as usize * 4;
                std::array::from_fn(|part| other.sheet.rgba[start + part])
            });
            dots.collect::<Vec<_>>()
        });
        let light = |dot: &[u8; 4]| dot.iter().take(3).map(|part| u32::from(*part)).sum::<u32>();
        let leaves = summer.iter().zip(&under).map(|(leaf, under)| {
            // Самый тёмный лист и самый светлый по сумме каналов.
            let tone = light(leaf).saturating_sub(150) / 42;
            (leaf != under).then_some(Some(tone.min(5) as u8))
        });
        Some(Self {
            dots: leaves.collect(),
            under,
            kind: Kind::Orchard,
            ups: Vec::new(),
            other: [summer, bloom],
        })
    }

    /// Цвет точки плодового дерева. Плоды снимают, когда желтеет первый лист.
    fn orchard_color(&self, index: usize, at: IVec2, foliage: Foliage, old: [u8; 4]) -> [u8; 4] {
        let now = foliage.leaves(0.0);
        let luck = speck(3, at);
        let [summer, bloom] = &self.other;
        if !now.holds(luck) {
            return self.under[index];
        }
        match self.dots[index] {
            _ if luck < now.fresh => bloom[index],
            Some(Some(tone)) if luck < now.turned => {
                palette::rgba(GOLD[usize::from(tone)]).unwrap_or(old)
            }
            _ if now.turned > 0.0 || now.fresh > 0.0 => summer[index],
            _ => old,
        }
    }

    /// Цветы и их листья — это всё, чем клумба отличается от пустой чаши.
    fn bed(building: Building, drawn: &Drawn) -> Option<Self> {
        let empty = building.without_flowers()?.draw_deep();
        let (width, height) = (drawn.sheet.width as i32, drawn.sheet.height as i32);
        let (wide, high) = (empty.sheet.width as i32, empty.sheet.height as i32);
        let shift = drawn.low - empty.low;
        let below = |index: usize| {
            let index = index as i32;
            let up = height - 1 - index / width;
            let at = IVec2::new(index % width, up) + shift;
            let is_inside = at.cmpge(IVec2::ZERO).all() && at.x < wide && at.y < high;
            is_inside.then(|| ((high - 1 - at.y) * wide + at.x) as usize)
        };
        let count = drawn.colors.len();
        let under: Vec<[u8; 4]> = (0..count)
            .map(|index| {
                below(index).map_or([0; 4], |place| {
                    let dot = &empty.sheet.rgba[place * 4..place * 4 + 4];
                    [dot[0], dot[1], dot[2], dot[3]]
                })
            })
            .collect();
        let sheet = drawn.sheet.rgba.chunks_exact(4);
        let dots = sheet
            .zip(&under)
            .zip(&drawn.colors)
            .map(|((shown, under), symbol)| {
                let is_leaf = "fgGz".contains(*symbol);
                (shown != under).then_some(Some(if is_leaf { 0 } else { BLOOM }))
            })
            .collect();
        Some(Self {
            dots,
            under,
            kind: Kind::Bed,
            ups: (0..count)
                .map(|index| below(index).map_or(Up::No, |place| empty.ups[place]))
                .collect(),
            other: Default::default(),
        })
    }

    /// Бутоны и листья клумбы на картинке из Blender лежат иначе, чем по файлу RON.
    pub fn follow_look(&mut self, drawn: &Drawn) {
        if self.kind != Kind::Bed {
            return;
        }
        let greens = ['f', 'g', 'G', 'z', 'B'].map(palette::rgba);
        // Бутон бывает и там, где по RON голая земля: под ним она и останется.
        let blooms = ['r', 'R', 'o', 'p', 'y'].map(palette::rgba);
        for (dot, shown) in self.dots.iter_mut().zip(drawn.sheet.rgba.chunks_exact(4)) {
            let is_one_of =
                |colors: &[Option<[u8; 4]>]| colors.iter().flatten().any(|c| c == shown);
            if dot.is_some() {
                *dot = Some(Some(if is_one_of(&greens) { 0 } else { BLOOM }));
            } else if is_one_of(&blooms) {
                *dot = Some(Some(BLOOM));
            }
        }
    }

    /// Цвет точки клумбы: отцветшие головки зеленеют, потом всё желтеет и пропадает.
    fn bed_color(&self, index: usize, at: IVec2, foliage: Foliage, old: [u8; 4]) -> [u8; 4] {
        let now = foliage.leaves(0.0);
        let luck = speck(4, at);
        let is_bloom = self.dots[index] == Some(Some(BLOOM));
        let symbol = match () {
            () if !now.holds(luck) => return self.under[index],
            () if luck < now.turned && is_bloom => '}',
            () if luck < now.turned => ']',
            () if is_bloom && !now.blooms(luck) => 'g',
            () => return old,
        };
        palette::rgba(symbol).unwrap_or(old)
    }

    /// Цвет точки листвы в этот день.
    fn color(&self, index: usize, at: IVec2, foliage: Foliage, old: [u8; 4]) -> [u8; 4] {
        static RAMPS: LazyLock<[[[u8; 4]; 6]; 2]> = LazyLock::new(|| {
            let color = |symbol| palette::rgba(symbol).expect("цвет есть в палитре");
            [['T', 'д', 'ж', 'з', 'и', 'й'].map(color), GOLD.map(color)]
        });
        if self.kind == Kind::Orchard {
            return self.orchard_color(index, at, foliage, old);
        }
        let Some(leaf) = self.dots[index] else {
            return old;
        };
        if self.kind == Kind::Bed {
            return self.bed_color(index, at, foliage, old);
        }
        let is_hedge = self.kind == Kind::Hedge;
        let now = foliage.leaves(LINDEN_LATE);
        let luck = speck(3, at);
        let fallen = if is_hedge {
            now.fallen * HEDGE_KEEPS
        } else {
            now.fallen
        };
        if luck < fallen {
            return self.under[index];
        }
        let is_turned = luck < now.turned;
        match leaf {
            Some(tone) if is_turned => RAMPS[1][usize::from(tone)],
            Some(tone) if now.fresh > 0.4 => RAMPS[0][usize::from(tone + 1).min(5)],
            // Вокруг редких листьев контура нет.
            None if !is_hedge && luck < fallen * 2.0 => self.under[index],
            _ => old,
        }
    }
}

/// Снег одной точки: сколько его должно выпасть и какой он. `None` — сюда он не ложится.
fn snow(up: Up, at: IVec2) -> Option<(f32, [u8; 4])> {
    let (share, light) = match up {
        Up::No => return None,
        Up::Flat => (1.0, [1.0; 3]),
        Up::Lit => (0.9, [0.97, 0.98, 1.0]),
        // Скат в тени синее: по нему видна форма крыши.
        Up::Shaded => (0.9, [0.72, 0.77, 0.88]),
    };
    let (depth, mut color) = weather::drift(at);
    for (part, light) in color.iter_mut().zip(light) {
        *part = (f32::from(*part) * light) as u8;
    }
    Some((depth / share, color))
}

impl Picture {
    /// Часть картинки внутри `part`, какой она выглядит сейчас.
    pub fn dressed(&self, part: Rect, look: Look) -> PixelSheet {
        let whole = self.rect();
        let mut sheet = cut(&self.sheet, whole, part);
        if look == Look::default() {
            return sheet;
        }
        let lying = f32::from(look.snow) / SNOW_STEPS;
        let (left, top) = (
            (part.min.x - whole.min.x) as usize,
            (whole.max.y - part.max.y) as usize,
        );
        let color_of = |x: usize, y: usize| {
            let index = y * self.sheet.width + x;
            let old = &self.sheet.rgba[index * 4..index * 4 + 4];
            let old = [old[0], old[1], old[2], old[3]];
            let at = self.corner + IVec2::new(x as i32, (self.sheet.height - 1 - y) as i32);
            match &self.leaves {
                Some(leaves) => leaves.color(index, at, look.foliage, old),
                None => old,
            }
        };
        let is_bare = |x: usize, y: usize| {
            let index = y * self.sheet.width + x;
            let leaves = self
                .leaves
                .as_ref()
                .filter(|leaves| matches!(leaves.kind, Kind::Linden | Kind::Orchard));
            leaves.is_some_and(|leaves| leaves.dots[index].is_some() || leaves.under[index][3] > 0)
                && look.foliage.leaves(LINDEN_LATE).fallen > 0.5
        };
        for (index, dot) in sheet.rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = (left + index % sheet.width, top + index / sheet.width);
            let mut color = color_of(x, y);
            let at = self.corner + IVec2::new(x as i32, (self.sheet.height - 1 - y) as i32);
            if lying > 0.0 && color[3] > 0 {
                let covered = if is_bare(x, y) {
                    // На голых ветвях снег лежит сверху и не везде.
                    let is_top = y == 0 || color_of(x, y - 1)[3] == 0;
                    let lucky = chance(0, 131, at) < lying * 0.8;
                    (is_top && lucky).then(|| weather::drift(at).1)
                } else {
                    self.snow_at(x, y, at, look)
                };
                color = covered.unwrap_or(color);
            }
            dot.copy_from_slice(&color);
        }
        sheet
    }

    fn snow_at(&self, x: usize, y: usize, at: IVec2, look: Look) -> Option<[u8; 4]> {
        let lying = f32::from(look.snow) / SNOW_STEPS;
        let bed = self
            .leaves
            .as_ref()
            .filter(|leaves| leaves.kind == Kind::Bed && look.foliage.leaves(0.0).fallen > 0.5);
        let ups = bed.map_or(&self.ups, |bed| &bed.ups);
        let up = |x: usize, y: usize| ups[y * self.sheet.width + x];
        let (deep, color) = snow(up(x, y), at)?;
        if deep >= lying {
            return None;
        }
        let is_solid = |x: usize, y: usize| self.sheet.rgba[(y * self.sheet.width + x) * 4 + 3] > 0;
        // Широкой крыше нужен край, иначе она слилась бы с белой землёй. Тонкая планка вся белая.
        let is_edge = y == 0
            || !is_solid(x, y - 1)
            || x == 0
            || !is_solid(x - 1, y)
            || x + 1 == self.sheet.width
            || !is_solid(x + 1, y);
        let is_wide = (1..4).all(|down| y + down < self.sheet.height && up(x, y + down) != Up::No);
        if is_edge && is_wide {
            return palette::rgba('x');
        }
        Some(color)
    }
}

/// Перерисовывает постройки, у которых сменился снег или листва.
pub(in crate::world) fn dress_buildings(
    sky: Option<Res<Sky>>,
    mut shown: Query<(&ChunkRoot, &mut Shown)>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(sky) = sky else {
        return;
    };
    let now = Look::new(sky.foliage(), sky.lying());
    let mut left = AT_ONCE;
    for (ChunkRoot(coord), mut shown) in &mut shown {
        // Смотрим, не помечая изменённым.
        let pictures = &mut shown.bypass_change_detection().pictures;
        for ((index, image), look) in pictures.buildings.iter().zip(&mut pictures.looks) {
            let wanted = now.of(*index);
            if *look == wanted {
                continue;
            }
            let picture = &PICTURES[*index];
            let part = picture.rect().intersect(area_of(*coord));
            if let Some(mut image) = images.get_mut(image) {
                image.data = Some(picture.dressed(part, wanted).rgba);
            }
            *look = wanted;
            left -= 1;
            if left == 0 {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::buildings::Fruit;
    use super::*;

    fn whole(building: Building, moment: f32, lying: f32) -> PixelSheet {
        let find = |picture: &&Picture| picture.site.building == building;
        let picture = PICTURES.iter().find(find).unwrap();
        picture.dressed(picture.rect(), Look::new(Foliage::at(moment), lying))
    }

    fn solid(sheet: &PixelSheet) -> usize {
        sheet.rgba.chunks(4).filter(|dot| dot[3] > 0).count()
    }

    #[test]
    fn clipped_lindens_lose_their_leaves_and_hedges_stay_thick() {
        let count = |building, moment| solid(&whole(building, moment, 0.0));
        let linden = Building::ClippedLinden;
        assert!(count(linden, 2.5) < count(linden, 0.5) * 3 / 4);
        assert_eq!(count(Building::Hedge, 2.5), count(Building::Hedge, 0.5));
        let hedge = |moment| whole(Building::Hedge, moment, 0.0).rgba;
        assert!(hedge(2.5) != hedge(0.5));
    }

    #[test]
    fn orchards_bloom_bear_fruit_and_stand_bare() {
        let apple = Building::Orchard(Fruit::Apple);
        let red = |moment| {
            let fruit = ['r', 'R'].map(|color| palette::rgba(color).unwrap());
            let sheet = whole(apple, moment, 0.0);
            let dots = sheet.rgba.chunks(4);
            dots.filter(|dot| fruit.iter().any(|color| color == dot))
                .count()
        };
        assert!(red(0.5) > 20, "{}", red(0.5));
        assert_eq!((red(1.9), red(2.5)), (0, 0));
        assert!(whole(apple, 3.5, 0.0).rgba != whole(apple, 0.5, 0.0).rgba);
        let (summer, winter) = (whole(apple, 0.5, 0.0), whole(apple, 2.5, 0.0));
        assert!(solid(&winter) > 50 && solid(&winter) < solid(&summer) / 2);
    }

    #[test]
    fn round_bed_fades_by_autumn_and_is_bare_in_winter() {
        let bright = |moment| {
            let sheet = whole(Building::Fountain, moment, 0.0);
            let red = palette::rgba('r').unwrap();
            sheet.rgba.chunks(4).filter(|dot| **dot == red).count()
        };
        assert!(bright(0.5) > 0);
        assert_eq!((bright(1.05), bright(2.5)), (0, 0));
        assert_eq!(bright(3.98), bright(0.5));
    }

    #[test]
    fn snow_lies_on_roofs_and_leaves_the_shape_alone() {
        for building in [Building::Palace, Building::ClockTower, Building::Bin] {
            let (bare, white) = (whole(building, 0.5, 0.0), whole(building, 0.5, 1.0));
            assert_eq!(solid(&bare), solid(&white));
            assert!(bare.rgba != white.rgba, "{building:?}");
        }
    }
}
