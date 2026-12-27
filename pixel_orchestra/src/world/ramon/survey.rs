//! Усадьба с высоты птичьего полёта — рисунок для карты: земля, кроны и настоящие крыши зданий.
//! Без ECS.
//!
//! Стороны у карты те же, что у экрана: куда на экране вверх, туда и на карте. Но экран сжимает
//! план по высоте вдвое, а карта — нет, поэтому углы и длины на ней верные.

use std::{f32::consts::FRAC_1_SQRT_2, sync::LazyLock};

use bevy::math::{IRect, IVec2, Vec2, Vec3};

use super::{
    BED_WAYS, BEDS, Building, Cover, MILL, PLAN, PLANTED, SITES, Site, bridge, from_middle,
    is_shaded, middle_of, mix, park,
    plan::OVAL,
    relief::{self, Seen, Surface},
    stairs, stone,
};
use crate::{
    art::{pixels::PixelSheet, plants::Plant},
    world::{
        iso::{Above, Up},
        noise::hash,
    },
};

/// Рисунок усадьбы бывает трёх размеров, каждый вдвое мельче прежнего.
pub const LEVELS: usize = 3;
/// Сторона самого подробного рисунка в точках.
pub const SIDE: i32 = 1840;
/// Точек плана в точке самого подробного рисунка.
const STEP: f32 = 3.0;

/// Склон освещён одинаково в квадрате с такой стороной, в точках рисунка.
const BLOCK: i32 = 4;

/// Под деревьями и у стен: насколько тень темнее земли.
const SHADE: f32 = 0.38;
/// Куда падает тень кроны и какая она, в точках плана.
const CROWN_SHADE: Vec2 = Vec2::new(9.0, 5.0);
/// Лес за краем усадьбы темнеет, и на таком расстоянии карта кончается.
const EDGE: f32 = 1.05;

/// Левый верхний угол рисунка в точках плана, повёрнутых под экран.
static CORNER: LazyLock<Vec2> =
    LazyLock::new(|| turned(OVAL) - Vec2::splat(SIDE as f32 * STEP / 2.0));

/// План, повёрнутый под экран. Ось Y вниз.
fn turned(plan: Vec2) -> Vec2 {
    Vec2::new(plan.x + plan.y, plan.x - plan.y) * FRAC_1_SQRT_2
}

fn turned_back(place: Vec2) -> Vec2 {
    Vec2::new(place.x + place.y, place.x - place.y) * FRAC_1_SQRT_2
}

/// Место точки мира на самом подробном рисунке.
pub fn place(world: Vec2) -> Vec2 {
    place_of(relief::seen(world).plan)
}

fn place_of(plan: Vec2) -> Vec2 {
    (turned(plan) - *CORNER) / STEP
}

/// Направление на экране — направление на карте. Обе оси Y вверх.
pub fn way(screen: Vec2) -> Vec2 {
    Vec2::new(screen.x, screen.y * 2.0).normalize_or_zero()
}

fn middle_of_building(building: Building) -> Vec2 {
    let site = SITES.iter().find(|site| site.building == building);
    site.expect("постройка стоит на карте").footing().middle
}

/// Приметы усадьбы: место на рисунке и подпись.
pub fn landmarks() -> [(Vec2, &'static str); 8] {
    let middle = middle_of_building;
    let (building, at, _) = stairs::BUILT[0];
    let grotto = at.as_vec2() + building.size().as_vec2() / 2.0;
    [
        (middle(Building::Palace), "ДВОРЕЦ"),
        (middle(Building::GateArch), "ВОРОТА"),
        (park::RING, "ПАРК"),
        (middle(Building::Workshop), "СЛУЖБЫ"),
        (middle(Building::WaterTower), "БАШНЯ"),
        (grotto, "ГРОТ"),
        (bridge::place().1.as_vec2(), "МОСТ"),
        (
            MILL.as_vec2() + Building::SugarMill.size().as_vec2() / 2.0,
            "ЗАВОД",
        ),
    ]
    .map(|(plan, name)| (place_of(plan), name))
}

/// Названия улиц: место на рисунке и подпись. Названия — с Яндекс Карт.
pub fn streets() -> [(Vec2, &'static str); 5] {
    [
        (Vec2::new(-665.0, -950.0), "УЛ. 9 ЯНВАРЯ"),
        (Vec2::new(-1575.0, 1150.0), "УЛ. 9 ЯНВАРЯ"),
        (Vec2::new(-100.0, -2370.0), "УЛ. МОСИНА"),
        (Vec2::new(950.0, -1900.0), "УЛ. ПОБЕДЫ"),
        (Vec2::new(1830.0, -120.0), "ШКОЛЬНАЯ УЛ."),
    ]
    .map(|(plan, name)| (place_of(plan), name))
}

/// Крона сверху: шар из листвы. Место и радиус — в точках рисунка.
#[derive(Debug, Clone, Copy)]
struct Crown {
    middle: Vec2,
    radius: f32,
    /// На сколько крона выше соседних того же размера: стык у деревьев всегда разный.
    lift: f32,
    /// От тени к свету.
    ramp: &'static [char; 5],
    tile: Option<IVec2>,
}

const LEAVES: [char; 5] = ['Q', 'T', 'V', 'W', 'X'];
const BIRCH: [char; 5] = ['T', 'V', 'W', 'X', 'j'];
const NEEDLES: [char; 5] = ['Q', 'f', 'T', 'G', 'V'];
const TRIMMED: [char; 5] = ['T', 'V', 'W', 'g', 'j'];

impl Crown {
    fn of(tile: IVec2, plant: Plant) -> Self {
        let (radius, ramp) = match plant {
            Plant::Birch | Plant::BirchSecond => (24.0, &BIRCH),
            Plant::Spruce => (22.0, &NEEDLES),
            Plant::Linden | Plant::LindenSecond => (28.0, &LEAVES),
            Plant::Bush | Plant::BushSecond | Plant::GuelderRose => (11.0, &TRIMMED),
            _ => (32.0, &LEAVES),
        };
        let luck = (hash(0, 151, tile) % 100) as f32 / 100.0;
        Self {
            middle: place(middle_of(tile)),
            radius: radius * (0.85 + 0.3 * luck) / STEP,
            lift: luck * 3.0,
            ramp,
            tile: Some(tile),
        }
    }

    /// Где лежат крона и её тень.
    fn area(&self) -> IRect {
        let reach = self.radius * 1.1 + CROWN_SHADE.max_element() / STEP;
        let (low, high) = (self.middle - reach, self.middle + reach);
        IRect::from_corners(low.floor().as_ivec2(), high.ceil().as_ivec2())
    }

    /// Высота и цвет кроны в точке рисунка.
    fn at(&self, place: Vec2) -> Option<(f32, char)> {
        let dot = place.floor().as_ivec2();
        // Край кроны неровный.
        let rough = (hash(0, 152, dot.div_euclid(IVec2::splat(2))) % 100) as f32 / 100.0;
        let from = (place - self.middle) / (self.radius * (0.86 + 0.2 * rough));
        let up = (1.0 - from.length_squared()).max(0.0).sqrt();
        if up <= 0.0 {
            return None;
        }
        // Солнце на западе, то есть на карте слева и сверху.
        let light = Vec3::new(from.x, from.y, up).dot(Vec3::new(-0.55, -0.55, 0.62));
        let tone = 1.5 + light * 2.6 + (rough - 0.5) * 1.3;
        let color = self.ramp[tone.clamp(0.0, 4.0) as usize];
        Some((self.radius * up + self.lift, color))
    }
}

/// Рисунок усадьбы. Срубленное на нём исчезает.
pub struct Survey {
    /// Земля и крыши без деревьев и то, что крыша кроной не закрыта.
    bare: Vec<([u8; 4], bool)>,
    crowns: Vec<Crown>,
    levels: [PixelSheet; LEVELS],
}

impl Survey {
    /// Считается несколько секунд, поэтому в фоне.
    pub fn new() -> Self {
        let climbs: Vec<_> = (0..(SIDE / BLOCK) * (SIDE / BLOCK))
            .map(|index| {
                let block = IVec2::new(index % (SIDE / BLOCK), index / (SIDE / BLOCK));
                relief::climb(plan_at((block.as_vec2() + 0.5) * BLOCK as f32))
            })
            .collect();
        let mut bare: Vec<_> = (0..SIDE * SIDE)
            .map(|index| {
                let dot = IVec2::new(index % SIDE, index / SIDE);
                let block = dot / BLOCK;
                let climb = climbs[(block.y * (SIDE / BLOCK) + block.x) as usize];
                (land(plan_at(dot.as_vec2() + 0.5), climb), false)
            })
            .collect();
        for roof in roofs() {
            roof.draw(&mut bare);
        }
        let planted = PLANTED.iter();
        let mut crowns: Vec<_> = planted
            .map(|(tile, (_, plant))| Crown::of(*tile, *plant))
            .collect();
        let linden = |site: &&Site| site.building == Building::ClippedLinden;
        crowns.extend(SITES.iter().filter(linden).map(|site| Crown {
            middle: place_of(site.footing().middle),
            radius: 15.0 / STEP,
            lift: 0.0,
            ramp: &TRIMMED,
            tile: None,
        }));
        let levels = std::array::from_fn(|level| {
            let side = (SIDE >> level) as usize;
            PixelSheet {
                width: side,
                height: side,
                rgba: vec![255; side * side * 4],
            }
        });
        let mut survey = Self {
            bare,
            crowns,
            levels,
        };
        survey.repaint(IRect::new(0, 0, SIDE, SIDE));
        survey
    }

    /// Рисунок размера `level`: ноль — самый подробный.
    pub fn level(&self, level: usize) -> &PixelSheet {
        &self.levels[level]
    }

    /// Дерева на этом тайле больше нет.
    pub fn fell(&mut self, tile: IVec2) {
        let mut crowns = self.crowns.iter();
        if let Some(index) = crowns.position(|crown| crown.tile == Some(tile)) {
            let crown = self.crowns.swap_remove(index);
            self.repaint(crown.area());
        }
    }

    /// Рисует заново часть усадьбы: землю, на ней тени крон, выше всего сами кроны.
    fn repaint(&mut self, area: IRect) {
        // Точка мелкого рисунка — четыре крупного, поэтому края делятся на всех размерах.
        const WHOLE: i32 = 1 << (LEVELS - 1);
        let low = area.min.div_euclid(IVec2::splat(WHOLE)) * WHOLE;
        let high = (area.max + WHOLE - 1).div_euclid(IVec2::splat(WHOLE)) * WHOLE;
        let area = IRect::from_corners(low, high).intersect(IRect::new(0, 0, SIDE, SIDE));
        if area.is_empty() {
            return;
        }
        let size = area.size();
        let night = stone('z');
        let mut leaves = vec![None; (size.x * size.y) as usize];
        let mut shades = vec![false; leaves.len()];
        for crown in &self.crowns {
            let near = crown.area().intersect(area);
            for y in near.min.y..near.max.y {
                for x in near.min.x..near.max.x {
                    let dot = IVec2::new(x, y);
                    let from = dot - area.min;
                    let index = (from.y * size.x + from.x) as usize;
                    let place = dot.as_vec2() + 0.5;
                    shades[index] |= crown.at(place - CROWN_SHADE / STEP).is_some();
                    if let Some((high, leaf)) = crown.at(place)
                        && leaves[index].is_none_or(|(top, _)| top < high)
                    {
                        leaves[index] = Some((high, leaf));
                    }
                }
            }
        }
        for (index, (leaf, is_shaded)) in leaves.into_iter().zip(shades).enumerate() {
            let index = index as i32;
            let dot = area.min + IVec2::new(index % size.x, index / size.x);
            let place = (dot.y * SIDE + dot.x) as usize;
            let (bare, is_roof) = self.bare[place];
            let color = match leaf {
                _ if is_roof => bare,
                Some((_, leaf)) => {
                    let away = beyond(plan_at(dot.as_vec2() + 0.5));
                    mix(stone(leaf), night, away)
                }
                None if is_shaded => mix(bare, night, SHADE),
                None => bare,
            };
            self.levels[0].rgba[place * 4..place * 4 + 4].copy_from_slice(&color);
        }
        for level in 1..LEVELS {
            let (fine, coarse) = self.levels.split_at_mut(level);
            shrink(&fine[level - 1], &mut coarse[0], area, level);
        }
    }
}

/// Складывает каждые четыре точки в одну. `area` — в точках самого подробного рисунка.
fn shrink(fine: &PixelSheet, coarse: &mut PixelSheet, area: IRect, level: usize) {
    let (low, high) = (area.min >> level as i32, area.max >> level as i32);
    for y in low.y as usize..high.y as usize {
        for x in low.x as usize..high.x as usize {
            let start = (y * coarse.width + x) * 4;
            let above = (y * 2 * fine.width + x * 2) * 4;
            let below = above + fine.width * 4;
            for part in 0..3 {
                let four = [above, above + 4, below, below + 4];
                let sum: u16 = four
                    .map(|dot| u16::from(fine.rgba[dot + part]))
                    .iter()
                    .sum();
                coarse.rgba[start + part] = ((sum + 2) / 4) as u8;
            }
        }
    }
}

/// Все постройки сверху: кто выше, тот позже.
fn roofs() -> Vec<Roof> {
    let sites = SITES.iter().copied();
    let sites = sites.filter(|site| site.building != Building::ClippedLinden);
    // По лестницам и мосту ходят, поэтому среди построек их нет.
    let walked = stairs::BUILT.into_iter().chain([bridge::place()]);
    let walked = walked.map(|(building, at, level)| Site {
        building,
        at,
        size: building.size(),
        turn: 0,
        level,
    });
    let mut roofs: Vec<_> = sites.chain(walked).map(Roof::of).collect();
    roofs.sort_by_key(|roof| roof.site.level);
    roofs
}

/// Точка плана под точкой рисунка.
fn plan_at(place: Vec2) -> Vec2 {
    turned_back(place * STEP + *CORNER)
}

/// Насколько темно за краем усадьбы: внутри ноль.
fn beyond(plan: Vec2) -> f32 {
    ((from_middle(plan) - 1.0) / (EDGE - 1.0)).clamp(0.0, 1.0)
}

/// За краем усадьбы, где на рисунке уже одна ночь.
pub fn is_beyond(place: Vec2) -> bool {
    beyond(plan_at(place)) >= 1.0
}

/// Земля сверху: чем покрыта, как освещён склон и куда легла тень зданий.
fn land(plan: Vec2, climb: Vec2) -> [u8; 4] {
    let night = stone('z');
    let away = beyond(plan);
    if away >= 1.0 {
        return night;
    }
    let tuft = hash(0, 153, plan.div_euclid(Vec2::splat(7.0)).as_ivec2()) % 8;
    let surface = relief::surface(plan);
    let color = match (surface, PLAN.cover(plan)) {
        (Surface::Tread, _) => stone('('),
        (Surface::Nose, _) => stone('ё'),
        (Surface::Built | Surface::Terrace, _) => stone('('),
        (Surface::Plinth, _) => stone('m'),
        (_, Cover::Road) => stone('m'),
        (_, Cover::Gravel) => stone('s'),
        (_, Cover::Brick) => stone('I'),
        (_, Cover::Lot) => stone('8'),
        (_, Cover::Lawn) if is_bed(plan) => stone(['p', 'w', 'y', '4'][tuft as usize % 4]),
        (_, Cover::Lawn) => mix(stone('g'), stone('j'), if tuft < 4 { 0.3 } else { 0.45 }),
        (_, Cover::Wild) => mix(stone('3'), stone('2'), if tuft < 3 { 0.55 } else { 0.2 }),
    };
    let climb = match surface {
        Surface::Slope => climb,
        _ => Vec2::ZERO,
    };
    // Склон на запад освещён.
    let light = climb.x + climb.y * 0.4;
    let color = match light > 0.0 {
        true => mix(color, stone('w'), (light * 0.7).min(0.3)),
        false => mix(color, night, (-light * 1.1).min(0.45)),
    };
    let seen = Seen {
        plan,
        height: relief::height(plan),
        wall: None,
    };
    let shade = if is_shaded(plan, seen) { SHADE } else { 0.0 };
    mix(mix(color, night, shade), night, away)
}

/// Цветы партера.
fn is_bed(plan: Vec2) -> bool {
    BEDS.into_iter().any(|bed| {
        let from = plan - bed;
        BED_WAYS
            .into_iter()
            .all(|way| from.dot(way.perp()).abs() < 94.0)
    })
}

/// Постройка сверху и её место.
struct Roof {
    site: Site,
    above: Above,
}

impl Roof {
    fn of(site: Site) -> Self {
        // Поворачивает уже готовый рисунок `Footing`, а не модель.
        let above = site.building.model(site.size).from_above();
        Self { site, above }
    }

    /// Рисует крышу, смешивая точки плана, которые попали в одну точку рисунка.
    fn draw(&self, bare: &mut [([u8; 4], bool)]) {
        let footing = self.site.footing();
        let (low, high) = self.above.frame();
        let corners = [
            low,
            high,
            Vec2::new(low.x, high.y),
            Vec2::new(high.x, low.y),
        ];
        let corners = corners.map(|corner| place_of(footing.outside(corner)));
        let from = corners.into_iter().fold(Vec2::MAX, Vec2::min).floor();
        let to = corners.into_iter().fold(Vec2::MIN, Vec2::max).ceil();
        let (from, to) = (from.as_ivec2(), to.as_ivec2().min(IVec2::splat(SIDE)));
        for y in from.y.max(0)..to.y {
            for x in from.x.max(0)..to.x {
                let mut sum = [0.0; 3];
                let mut count = 0.0;
                for part in 0..9 {
                    let part = Vec2::new((part % 3) as f32, (part / 3) as f32) / 3.0 + 1.0 / 6.0;
                    let place = Vec2::new(x as f32, y as f32) + part;
                    let plan = plan_at(place);
                    let Some(top) = self.above.at(footing.inside(plan)) else {
                        continue;
                    };
                    let light = match top.up {
                        Up::Lit => 1.08,
                        Up::Shaded => 0.8,
                        Up::Flat | Up::No => 1.0,
                    };
                    let color = stone(top.color);
                    for (sum, part) in sum.iter_mut().zip(color) {
                        *sum += (f32::from(part) * light).min(255.0);
                    }
                    count += 1.0;
                }
                if count == 0.0 {
                    continue;
                }
                let [red, green, blue] = sum.map(|part| (part / count) as u8);
                let away = beyond(plan_at(Vec2::new(x as f32, y as f32)));
                let color = mix([red, green, blue, 255], stone('z'), away);
                let (dot, is_roof) = &mut bare[(y * SIDE + x) as usize];
                *dot = mix(*dot, color, count / 9.0);
                *is_roof |= count > 4.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_keeps_the_sides_of_the_screen_and_true_angles() {
        let plan = Vec2::new(300.0, -200.0);
        assert!(turned_back(turned(plan)).distance(plan) < 0.01);
        // Куда на экране вверх, туда и на карте; оси плана остаются под прямым углом.
        let up = turned(crate::world::iso::to_plan(Vec2::Y));
        assert!(up.x.abs() < 1e-4 && up.y < 0.0);
        assert!(turned(Vec2::X).dot(turned(Vec2::Y)).abs() < 1e-4);
        for (_, name) in landmarks() {
            assert!(name.chars().all(crate::ui::font::is_known), "{name}");
        }
        for (place, name) in landmarks() {
            assert!(
                place.cmpgt(Vec2::ZERO).all() && place.cmplt(Vec2::splat(SIDE as f32)).all(),
                "{name}"
            );
        }
    }

    #[test]
    fn felled_tree_opens_the_ground_and_only_there() {
        let mut survey = Survey::new();
        let is_apart = |crown: &&Crown| {
            let others = survey.crowns.iter();
            let near = others.filter(|other| other.middle.distance(crown.middle) < 30.0);
            crown.radius > 7.0 && near.count() == 1 && crown.tile.is_some()
        };
        let crown = *survey.crowns.iter().find(is_apart).unwrap();
        let before = survey.levels[0].rgba.clone();
        survey.fell(crown.tile.unwrap());
        let mut changed = 0;
        for (index, (old, new)) in before
            .chunks(4)
            .zip(survey.levels[0].rgba.chunks(4))
            .enumerate()
        {
            if old != new {
                let index = index as i32;
                assert!(
                    crown
                        .area()
                        .contains(IVec2::new(index % SIDE, index / SIDE))
                );
                assert_eq!(new, survey.bare[index as usize].0);
                changed += 1;
            }
        }
        assert!(changed > 100, "{changed}");
        // Дворец на карте под крышей, а двор перед ним открыт.
        let roof = |plan: Vec2| {
            let dot = place_of(plan).as_ivec2();
            survey.bare[(dot.y * SIDE + dot.x) as usize].1
        };
        assert!(roof(middle_of_building(Building::Palace)) && !roof(Vec2::new(131.0, 240.0)));
    }

    /// Рисунок целиком, все размеры: `cargo test save_survey -- --ignored`.
    #[test]
    #[ignore = "пишет файлы"]
    fn save_survey() {
        let start = std::time::Instant::now();
        let survey = Survey::new();
        println!("готово за {:?}", start.elapsed());
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/map");
        std::fs::create_dir_all(&folder).unwrap();
        for level in 0..LEVELS {
            let sheet = survey.level(level);
            let mut file = format!("P6 {} {} 255\n", sheet.width, sheet.height).into_bytes();
            file.extend(sheet.rgba.chunks(4).flat_map(|dot| &dot[..3]));
            std::fs::write(folder.join(format!("survey{level}.ppm")), file).unwrap();
        }
    }
}
