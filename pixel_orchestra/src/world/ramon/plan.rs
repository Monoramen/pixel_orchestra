//! План усадьбы: дороги, участки, дома, высоты и густота деревьев. Без ECS.
//! Файл `assets/ramon/plan.txt` собирает `tools/ramon_plan.py` из открытых данных.

use std::{collections::HashMap, sync::LazyLock};

use bevy::math::{IVec2, Vec2};

/// Обведённая область — овал: середина и полуоси в точках плана.
const OVAL: Vec2 = Vec2::new(24.0, 87.0);
const OVAL_HALF: Vec2 = Vec2::new(1764.0, 3276.0);

pub static PLAN: LazyLock<Plan> =
    LazyLock::new(|| Plan::parse(include_str!("../../../assets/ramon/plan.txt")));

/// Чем покрыта земля.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cover {
    /// Как растёт само.
    Wild,
    Lawn,
    /// Утоптанная земля.
    Lot,
    Road,
    Gravel,
    Brick,
    /// Лестница по склону: сколько точек пройдено от её верха и сколько до края.
    Steps(f32, f32),
}

#[derive(Debug, Clone, Copy)]
struct Segment {
    cover: Cover,
    half: f32,
    from: Vec2,
    to: Vec2,
    /// Длина дороги до начала отрезка.
    start: f32,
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

/// Ряд посадок. `is_tree` отличает деревья от кустов.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub is_tree: bool,
    pub step: f32,
    pub from: Vec2,
    pub to: Vec2,
}

/// Числа по клеткам: сторона квадрата в клетках и клетка в точках.
struct Grid<T> {
    side: i32,
    values: Vec<T>,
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
    pub rows: Vec<Row>,
    pub fences: Vec<Vec<Vec2>>,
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
    /// Место вдоль дороги и расстояние до её края, если точка на ней.
    fn covers(&self, plan: Vec2) -> Option<(f32, f32)> {
        let way = self.to - self.from;
        let part = ((plan - self.from).dot(way) / way.length_squared()).clamp(0.0, 1.0);
        let inside = self.half - plan.distance(self.from + way * part);
        (inside > 0.0).then(|| (self.start + part * way.length(), inside))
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
        "lawn" => Cover::Lawn,
        "lot" => Cover::Lot,
        "steps" => Cover::Steps(0.0, 0.0),
        _ => panic!("в плане незнакомое покрытие {word}"),
    }
}

impl Plan {
    fn parse(text: &str) -> Self {
        let mut plan = Self::default();
        let mut lines = text.lines().filter(|line| !line.starts_with('#'));
        while let Some(line) = lines.next() {
            let words: Vec<_> = line.split_whitespace().collect();
            let number = |index: usize| words[index].parse::<i32>().expect("в плане стоит число");
            match words[0] {
                "way" => {
                    let half = number(2) as f32 / 2.0;
                    let mut start = 0.0;
                    for pair in points(&words[3..]).windows(2) {
                        let [from, to] = [pair[0], pair[1]];
                        if from == to {
                            continue;
                        }
                        let segment = Segment {
                            cover: cover(words[1]),
                            half,
                            from,
                            to,
                            start,
                        };
                        start += from.distance(to);
                        plan.segments
                            .insert(from.min(to) - half, from.max(to) + half, segment);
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
                "heights" => {
                    plan.step = number(1) as f32;
                    let side = number(2) * 2 + 1;
                    let rows = lines.by_ref().take(side as usize);
                    let values = rows.flat_map(str::split_whitespace);
                    let values = values.map(|word| word.parse().expect("высота — число"));
                    plan.heights = Some(Grid {
                        side,
                        values: values.collect(),
                    });
                }
                "trees" => {
                    let rows: Vec<_> = lines.by_ref().collect();
                    plan.trees = Some(Grid {
                        side: rows.len() as i32,
                        values: rows
                            .iter()
                            .flat_map(|row| row.bytes().map(|digit| digit - b'0'))
                            .collect(),
                    });
                }
                word => panic!("в плане незнакомая строка {word}"),
            }
        }
        plan
    }

    /// Высота по данным. Между узлами она сглажена, поэтому у склонов нет изломов.
    pub fn height(&self, plan: Vec2) -> f32 {
        let grid = self.heights.as_ref().expect("в плане есть высоты");
        let place = plan / self.step + (grid.side / 2) as f32;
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
            let row = (middle.y + y as i32 - 1).clamp(0, grid.side - 1) * grid.side;
            for (x, weight) in across.into_iter().enumerate() {
                let column = (middle.x + x as i32 - 1).clamp(0, grid.side - 1);
                sum += grid.values[(row + column) as usize] * weight * part;
            }
        }
        sum
    }

    /// Клетки, где решается, растёт ли дерево: середина и густота от 0 до 9.
    pub fn groves(&self) -> impl Iterator<Item = (IVec2, Vec2, u8)> {
        let grid = self.trees.as_ref().expect("в плане есть деревья");
        (0..grid.values.len() as i32).map(move |index| {
            let cell = IVec2::new(index % grid.side, index / grid.side) - grid.side / 2;
            let middle = (cell.as_vec2() + 0.5) * self.step;
            (cell, middle, grid.values[index as usize])
        })
    }

    pub fn grove(&self, plan: Vec2) -> u8 {
        let grid = self.trees.as_ref().expect("в плане есть деревья");
        let cell = (plan / self.step).floor().as_ivec2() + grid.side / 2;
        let is_known = cell.min_element() >= 0 && cell.max_element() < grid.side;
        if is_known {
            grid.values[(cell.y * grid.side + cell.x) as usize]
        } else {
            9
        }
    }

    pub fn cover(&self, plan: Vec2) -> Cover {
        let mut found = Cover::Wild;
        for segment in self.segments.at(plan) {
            let Some((along, inside)) = segment.covers(plan) else {
                continue;
            };
            match segment.cover {
                Cover::Steps(..) => return Cover::Steps(along, inside),
                // Проезжая часть не прерывается там, где к ней выходит дорожка.
                Cover::Road => found = Cover::Road,
                other if found == Cover::Wild => found = other,
                _ => {}
            }
        }
        if found != Cover::Wild {
            return found;
        }
        let mut areas = self.areas.iter().rev();
        let area = areas.find(|area| area.covers(plan));
        area.map_or(Cover::Wild, |area| area.cover)
    }
}

/// Сколько от середины области до точки: внутри меньше единицы.
pub fn from_middle(plan: Vec2) -> f32 {
    ((plan - OVAL) / OVAL_HALF).length()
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
            ("южный партер", 300.0, -500.0, Cover::Lawn),
            ("газон круглого двора", 230.0, 412.0, Cover::Lawn),
            ("двор служб", -410.0, 480.0, Cover::Brick),
            ("площадь на северо-востоке", -1288.0, 741.0, Cover::Lot),
            ("дорога на склоне", 511.0, 1214.0, Cover::Road),
            ("лес", 1100.0, 1600.0, Cover::Wild),
        ] {
            assert_eq!(PLAN.cover(Vec2::new(x, y)), cover, "{name}");
        }
        assert!(matches!(
            PLAN.cover(Vec2::new(264.0, 1400.0)),
            Cover::Steps(..)
        ));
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
