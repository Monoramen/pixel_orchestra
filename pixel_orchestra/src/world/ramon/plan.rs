//! План усадьбы: дороги, участки, дома, высоты и густота деревьев. Без ECS.
//! Файл `assets/ramon/plan.txt` собирает `tools/ramon_plan.py` из открытых данных, а `town.txt`,
//! кварталы до улицы Ленина, 9, — `tools/ramon_town.py`. Центральная площадь описана вручную
//! в `square.txt`.

use std::{collections::HashMap, sync::LazyLock};

use bevy::math::{IVec2, Vec2};

use super::{street::Pavement, survey::is_street, walks};

/// Усадьба — овал: середина и полуоси в точках плана.
pub const OVAL: Vec2 = Vec2::new(24.0, 87.0);
const OVAL_HALF: Vec2 = Vec2::new(1764.0, 3276.0);
/// Кварталы вокруг улиц Мосина и 50 лет ВЛКСМ до дома 9 на улице Ленина: полоса такой
/// ширины в обе стороны от ломаной. Те же числа — в `tools/ramon_town.py`.
const TOWN: [Vec2; 4] = [
    Vec2::new(-459.0, -1536.0),
    Vec2::new(-4110.0, -2921.0),
    Vec2::new(-6873.0, -3973.0),
    Vec2::new(-12526.0, -6376.0),
];
const TOWN_REACH: f32 = 2100.0;

pub static PLAN: LazyLock<Plan> = LazyLock::new(|| {
    let mut plan = Plan::default();
    // Высоты и деревья усадьбы ложатся поверх городских.
    plan.read(include_str!("../../../assets/ramon/town.txt"));
    plan.read(include_str!("../../../assets/ramon/square.txt"));
    plan.read(include_str!("../../../assets/ramon/corner.txt"));
    plan.read(include_str!("../../../assets/ramon/plan.txt"));
    for walk in walks::lay(&plan.ways, &plan.blocks, &plan.houses) {
        plan.put_walk(&walk);
    }
    plan
});

/// Чем покрыта земля.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cover {
    /// Как растёт само.
    Wild,
    Lawn,
    /// Утоптанная земля.
    Lot,
    Road,
    /// Тротуар вдоль улицы и бордюр у асфальта.
    Sidewalk,
    /// Протоптанная дорожка вдоль грунтовой улицы.
    Footpath,
    Gravel,
    Brick,
    /// Песочная плитка Центральной площади.
    Plaza,
}

#[derive(Debug, Clone, Copy)]
pub struct Segment {
    pub cover: Cover,
    pub half: f32,
    pub from: Vec2,
    pub to: Vec2,
    /// Чем покрыта улица квартала. У дорожек и площадок — ничем.
    pub pavement: Option<Pavement>,
    /// Номер дороги, к которой относится кусок, и сколько пройдено по ней до его начала.
    pub way: usize,
    pub passed: f32,
    /// Начинается ли и кончается ли здесь вся дорога.
    pub ends: [bool; 2],
}

/// Улица квартала целиком.
#[derive(Debug, Clone)]
pub struct Way {
    pub pavement: Pavement,
    pub half: f32,
    pub points: Vec<Vec2>,
}

#[derive(Debug, Clone)]
struct Area {
    cover: Cover,
    points: Vec<Vec2>,
}

#[derive(Debug, Clone, Copy)]
pub struct House {
    pub roof: Roof,
    pub floors: i32,
    pub at: IVec2,
    pub size: IVec2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Roof {
    Grey,
    Red,
}

/// Дом с карты: на его место встаёт нарисованный.
#[derive(Debug, Clone, Copy)]
pub struct Block {
    pub height: i32,
    pub at: IVec2,
    pub size: IVec2,
    /// Поворот вокруг середины в градусах.
    pub turn: i32,
}

/// Ряд посадок. `is_tree` отличает деревья от кустов.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub is_tree: bool,
    pub step: f32,
    pub from: Vec2,
    pub to: Vec2,
}

/// Числа по клеткам: `low` — самая юго-западная.
struct Grid<T> {
    low: IVec2,
    size: IVec2,
    values: Vec<T>,
}

impl<T: Copy> Grid<T> {
    fn index(&self, cell: IVec2) -> Option<usize> {
        let from = cell - self.low;
        let is_known = from.min_element() >= 0 && from.cmplt(self.size).all();
        is_known.then(|| (from.y * self.size.x + from.x) as usize)
    }

    fn cell(&self, index: usize) -> IVec2 {
        let index = index as i32;
        self.low + IVec2::new(index % self.size.x, index / self.size.x)
    }

    /// Кладёт `other` поверх прежнего: оно должно быть не меньше.
    /// `is_known` отвечает, есть ли в этой клетке что класть.
    fn cover(base: &mut Option<Self>, other: Self, is_known: impl Fn(IVec2) -> bool) {
        let Some(base) = base else {
            *base = Some(other);
            return;
        };
        for (index, value) in other.values.iter().enumerate() {
            if !is_known(other.cell(index)) {
                continue;
            }
            let place = base.index(other.cell(index));
            base.values[place.expect("сетка усадьбы лежит внутри городской")] = *value;
        }
    }
}

#[derive(Default)]
pub struct Plan {
    step: f32,
    /// Высоты в узлах и густота деревьев между ними.
    heights: Option<Grid<f32>>,
    trees: Option<Grid<u8>>,
    segments: Near<Segment>,
    areas: Vec<Area>,
    pub houses: Vec<House>,
    pub blocks: Vec<Block>,
    pub rows: Vec<Row>,
    pub fences: Vec<Vec<Vec2>>,
    /// Улицы кварталов.
    pub ways: Vec<Way>,
    count: usize,
}

/// То, что лежит рядом с точкой: всё разложено по большим клеткам.
pub struct Near<T>(HashMap<IVec2, Vec<T>>);

impl<T> Default for Near<T> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<T: Copy> Near<T> {
    const SIDE: f32 = 128.0;

    /// Кладёт вещь во все клетки, которые задевает прямоугольник.
    pub fn insert(&mut self, low: Vec2, high: Vec2, thing: T) {
        let [low, high] = [low, high].map(|place| (place / Self::SIDE).floor().as_ivec2());
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                self.0.entry(IVec2::new(x, y)).or_default().push(thing);
            }
        }
    }

    pub fn at(&self, plan: Vec2) -> &[T] {
        let cell = (plan / Self::SIDE).floor().as_ivec2();
        self.0.get(&cell).map_or(&[], Vec::as_slice)
    }
}

impl Segment {
    fn away(&self, plan: Vec2) -> f32 {
        let way = self.to - self.from;
        let part = ((plan - self.from).dot(way) / way.length_squared()).clamp(0.0, 1.0);
        plan.distance(self.from + way * part)
    }
}

impl Area {
    fn covers(&self, plan: Vec2) -> bool {
        let mut is_inside = false;
        let mut last = *self.points.last().expect("у участка есть углы");
        for point in &self.points {
            if (point.y > plan.y) != (last.y > plan.y) {
                let cross = (last.x - point.x) * (plan.y - point.y) / (last.y - point.y);
                is_inside ^= plan.x < cross + point.x;
            }
            last = *point;
        }
        is_inside
    }
}

fn points(words: &[&str]) -> Vec<Vec2> {
    let number = |word: &str| word.parse::<f32>().expect("в плане стоит число");
    words
        .chunks_exact(2)
        .map(|pair| Vec2::new(number(pair[0]), number(pair[1])))
        .collect()
}

fn cover(word: &str) -> Cover {
    match word {
        "road" => Cover::Road,
        "path" | "gravel" => Cover::Gravel,
        "brick" => Cover::Brick,
        "plaza" => Cover::Plaza,
        "lawn" => Cover::Lawn,
        "lot" => Cover::Lot,
        _ => panic!("в плане незнакомое покрытие {word}"),
    }
}

impl Plan {
    fn read(&mut self, text: &str) {
        let plan = self;
        let mut low = IVec2::ZERO;
        let mut lines = text.lines().filter(|line| !line.starts_with('#'));
        while let Some(line) = lines.next() {
            let words: Vec<_> = line.split_whitespace().collect();
            let number = |index: usize| words[index].parse::<i32>().expect("в плане стоит число");
            match words[0] {
                "way" => {
                    let half = number(2) as f32 / 2.0;
                    let mut points = points(&words[3..]);
                    points.dedup();
                    let pavement = (words[1] == "road")
                        .then(|| Pavement::of(&points, half, is_street(&points)))
                        .flatten();
                    let reach = half + pavement.map_or(0.0, Pavement::curb);
                    let last = points.len().saturating_sub(2);
                    let mut passed = 0.0;
                    for (index, pair) in points.windows(2).enumerate() {
                        let [from, to] = [pair[0], pair[1]];
                        let segment = Segment {
                            cover: cover(words[1]),
                            half,
                            from,
                            to,
                            pavement,
                            way: plan.count,
                            passed,
                            ends: [index == 0, index == last],
                        };
                        passed += from.distance(to);
                        plan.segments
                            .insert(from.min(to) - reach, from.max(to) + reach, segment);
                    }
                    plan.count += 1;
                    if let Some(pavement) = pavement {
                        plan.ways.push(Way {
                            pavement,
                            half,
                            points,
                        });
                    }
                }
                "area" => plan.areas.push(Area {
                    cover: cover(words[1]),
                    points: points(&words[2..]),
                }),
                "fence" => plan.fences.push(points(&words[1..])),
                "row" => {
                    let ends = points(&words[3..]);
                    plan.rows.push(Row {
                        is_tree: words[1] == "tree",
                        step: number(2) as f32,
                        from: ends[0],
                        to: ends[1],
                    });
                }
                "house" => plan.houses.push(House {
                    roof: if words[1] == "red" {
                        Roof::Red
                    } else {
                        Roof::Grey
                    },
                    floors: number(2),
                    at: IVec2::new(number(3), number(4)),
                    size: IVec2::new(number(5), number(6)),
                }),
                "block" => plan.blocks.push(Block {
                    height: number(2),
                    at: IVec2::new(number(3), number(4)),
                    size: IVec2::new(number(5), number(6)),
                    turn: number(7),
                }),
                "heights" => {
                    plan.step = number(1) as f32;
                    // У усадьбы сетка квадратная, и середина у неё в нуле.
                    let size;
                    (low, size) = match words.len() {
                        3 => (IVec2::splat(-number(2)), IVec2::splat(number(2) * 2 + 1)),
                        _ => (
                            IVec2::new(number(2), number(3)),
                            IVec2::new(number(4), number(5)),
                        ),
                    };
                    let rows = lines.by_ref().take(size.y as usize);
                    let values = rows.flat_map(str::split_whitespace);
                    let values = values.map(|word| word.parse().expect("высота — число"));
                    let grid = Grid {
                        low,
                        size,
                        values: values.collect(),
                    };
                    Grid::cover(&mut plan.heights, grid, |_| true);
                }
                "trees" => {
                    let rows: Vec<_> = lines.by_ref().collect();
                    let grid = Grid {
                        low,
                        size: IVec2::new(rows[0].len() as i32, rows.len() as i32),
                        values: rows
                            .iter()
                            .flat_map(|row| row.bytes().map(|digit| digit - b'0'))
                            .collect(),
                    };
                    // Сетка усадьбы шире её самой: за овалом в ней лес наугад, а на деле там кварталы.
                    let step = plan.step;
                    Grid::cover(&mut plan.trees, grid, |cell| {
                        from_estate((cell.as_vec2() + 0.5) * step) < 1.0
                    });
                }
                word => panic!("в плане незнакомая строка {word}"),
            }
        }
    }

    fn put_walk(&mut self, walk: &walks::Walk) {
        let mut passed = 0.0;
        let last = walk.points.len() - 2;
        for (index, ends) in walk.points.windows(2).enumerate() {
            let [from, to] = [ends[0], ends[1]];
            let segment = Segment {
                cover: walk.cover,
                half: walks::HALF,
                from,
                to,
                pavement: None,
                way: self.count,
                passed,
                ends: [index == 0, index == last],
            };
            passed += from.distance(to);
            let reach = walks::HALF;
            self.segments
                .insert(from.min(to) - reach, from.max(to) + reach, segment);
        }
        self.count += 1;
    }

    /// Ближе ли `gap` до края тротуара.
    pub fn is_by_walk(&self, plan: Vec2, gap: f32) -> bool {
        let mut walks = self.walks(plan);
        walks.any(|walk| walk.away(plan) < walk.half + gap)
    }

    /// Куски тротуаров рядом с точкой.
    pub fn walks(&self, plan: Vec2) -> impl Iterator<Item = &Segment> {
        let near = self.segments.at(plan).iter();
        near.filter(|segment| matches!(segment.cover, Cover::Sidewalk | Cover::Footpath))
    }

    /// Высота по данным. Между узлами она сглажена, поэтому у склонов нет изломов.
    pub fn height(&self, plan: Vec2) -> f32 {
        let grid = self.heights.as_ref().expect("в плане есть высоты");
        let place = plan / self.step - grid.low.as_vec2();
        let middle = place.round();
        let from = place - middle;
        // Квадратичный сплайн: три узла по каждой оси.
        let weights = |t: f32| {
            [
                (0.5 - t) * (0.5 - t) / 2.0,
                0.75 - t * t,
                (0.5 + t) * (0.5 + t) / 2.0,
            ]
        };
        let (across, along) = (weights(from.x), weights(from.y));
        let middle = middle.as_ivec2();
        let mut sum = 0.0;
        for (y, part) in along.into_iter().enumerate() {
            let row = (middle.y + y as i32 - 1).clamp(0, grid.size.y - 1) * grid.size.x;
            for (x, weight) in across.into_iter().enumerate() {
                let column = (middle.x + x as i32 - 1).clamp(0, grid.size.x - 1);
                sum += grid.values[(row + column) as usize] * weight * part;
            }
        }
        sum
    }

    /// Куски улиц кварталов рядом с точкой. Асфальт и грунт лежат только за усадьбой.
    pub fn streets(&self, plan: Vec2) -> impl Iterator<Item = &Segment> {
        let near = if is_town(plan) {
            self.segments.at(plan)
        } else {
            &[]
        };
        near.iter().filter(|segment| segment.pavement.is_some())
    }

    /// Клетки, где решается, растёт ли дерево: середина и густота от 0 до 9.
    pub fn groves(&self) -> impl Iterator<Item = (IVec2, Vec2, u8)> {
        let grid = self.trees.as_ref().expect("в плане есть деревья");
        (0..grid.values.len()).map(move |index| {
            let cell = grid.cell(index);
            let middle = (cell.as_vec2() + 0.5) * self.step;
            (cell, middle, grid.values[index])
        })
    }

    pub fn grove(&self, plan: Vec2) -> u8 {
        let grid = self.trees.as_ref().expect("в плане есть деревья");
        let cell = (plan / self.step).floor().as_ivec2();
        grid.index(cell).map_or(9, |index| grid.values[index])
    }

    pub fn cover(&self, plan: Vec2) -> Cover {
        let mut found = Cover::Wild;
        for segment in self.segments.at(plan) {
            let away = segment.away(plan);
            if away >= segment.half {
                // Бордюр идёт и поперёк дорожек, которые выходят к улице.
                let curb = segment.pavement.map_or(0.0, Pavement::curb);
                if found != Cover::Road && away < segment.half + curb && is_town(plan) {
                    found = Cover::Sidewalk;
                }
                continue;
            }
            match segment.cover {
                // Проезжая часть не прерывается там, где к ней выходит дорожка.
                Cover::Road => found = Cover::Road,
                // И тротуар — тоже.
                walk @ (Cover::Sidewalk | Cover::Footpath) if found != Cover::Road => found = walk,
                other if found == Cover::Wild => found = other,
                _ => {}
            }
        }
        if !matches!(found, Cover::Wild | Cover::Gravel) {
            return found;
        }
        let mut areas = self.areas.iter().rev();
        let area = areas.find(|area| area.covers(plan));
        let under = area.map_or(Cover::Wild, |area| area.cover);
        match (found, under) {
            // В кварталах дорожка не режет плитку, по которой идёт.
            (Cover::Gravel, Cover::Brick | Cover::Plaza) if is_town(plan) => under,
            (Cover::Gravel, _) => found,
            _ => under,
        }
    }
}

/// Кварталы начинаются чуть дальше усадьбы: у неё самой покрытие прежнее.
pub fn is_town(plan: Vec2) -> bool {
    from_estate(plan) > 1.05
}

/// Сколько от середины усадьбы до точки: внутри овала меньше единицы.
pub fn from_estate(plan: Vec2) -> f32 {
    ((plan - OVAL) / OVAL_HALF).length()
}

/// То же для всей карты, усадьбы вместе с кварталами до улицы Ленина.
pub fn from_middle(plan: Vec2) -> f32 {
    let to_streets = TOWN.windows(2).map(|ends| {
        let way = ends[1] - ends[0];
        let part = ((plan - ends[0]).dot(way) / way.length_squared()).clamp(0.0, 1.0);
        plan.distance(ends[0] + way * part)
    });
    let to_street = to_streets.fold(f32::MAX, f32::min);
    from_estate(plan).min(to_street / TOWN_REACH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_agrees_with_the_map() {
        // Приметы, которые видно на снимке: улица, дорожка кольца, лужайки, двор, площадка.
        for (name, x, y, cover) in [
            ("улица у ворот", 400.0, -30.0, Cover::Road),
            ("кольцо парка", 446.0, -1382.0, Cover::Gravel),
            ("южный партер", 400.0, -500.0, Cover::Lawn),
            ("дорожка через лужайку", 294.0, -500.0, Cover::Gravel),
            ("газон круглого двора", 230.0, 412.0, Cover::Lawn),
            ("дорожка двора служб", -454.0, 480.0, Cover::Brick),
            ("газон двора служб", -390.0, 480.0, Cover::Lawn),
            ("площадь на северо-востоке", -1288.0, 741.0, Cover::Lot),
            ("дорога на склоне", 511.0, 1214.0, Cover::Road),
            ("лес", 1100.0, 1600.0, Cover::Wild),
        ] {
            assert_eq!(PLAN.cover(Vec2::new(x, y)), cover, "{name}");
        }
        assert!(PLAN.houses.len() > 15 && PLAN.rows.len() > 8);
    }

    #[test]
    fn land_falls_to_the_factory() {
        let height = |x, y| PLAN.height(Vec2::new(x, y));
        assert!(height(136.0, 100.0).abs() < 6.0);
        assert!((-180.0..-90.0).contains(&height(136.0, 1500.0)));
        assert!(height(136.0, 2800.0) < -280.0);
    }
}
