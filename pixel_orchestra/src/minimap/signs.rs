//! Таблички улиц на большой карте: имя на плашке и стрелка от неё к самой улице. Без ECS.
//!
//! Видны они сразу, даже если герой на улице ещё не был. Плашка ищет место рядом с улицей так,
//! чтобы не закрыть другие имена и чужие стрелки.

use bevy::math::{IRect, IVec2, Vec2};

use crate::ui::{Canvas, font, rect};

/// Высота плашки в точках интерфейса.
const HIGH: i32 = 11;
/// Поля слева и справа от имени.
const ASIDE: i32 = 4;
/// Улица, видимая меньше чем на столько от края, подписи не получает.
const EDGE: i32 = 4;
/// Сколько направлений и расстояний от улицы пробует плашка.
const WAYS: i32 = 24;
const NEAREST: f32 = 17.0;
const STEP: f32 = 6.0;
const STEPS: i32 = 12;
/// Чужое имя или стрелка под плашкой: хуже любого расстояния.
const CLASH: f32 = 1000.0;

/// Улица в точках интерфейса.
pub struct Street {
    pub name: &'static str,
    pub line: Vec<Vec2>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sign {
    pub name: &'static str,
    pub plate: IRect,
    /// Место на улице, куда показывает стрелка.
    pub tip: Vec2,
}

impl Sign {
    /// Откуда выходит стрелка: ближайшее к улице место на краю плашки.
    fn root(&self) -> Vec2 {
        root(self.plate, self.tip)
    }

    fn draw(&self, canvas: &mut Canvas) {
        let hair = canvas.hair_width();
        let (root, tip) = (self.root(), self.tip);
        let way = (tip - root).normalize_or(Vec2::Y);
        let wings = [0.6, -0.6].map(|turn| tip - Vec2::from_angle(turn).rotate(way) * 4.0);
        // Тёмный край: стрелка читается и на крышах, и на траве.
        for (width, symbol) in [(hair + 1.2, 'k'), (hair * 1.5, 'σ')] {
            canvas.stroke(root, tip, width, symbol);
            for wing in wings {
                canvas.stroke(wing, tip, width, symbol);
            }
        }
        canvas.drop_shadow(self.plate, 2.0);
        canvas.surface(self.plate, 2.0, Some('δ'), ('β', 'π'));
        let middle = self.plate.center();
        let top = self.plate.min.y + (HIGH - font::HEIGHT) / 2;
        canvas.text_centered(middle.x, top, self.name, '▇');
    }
}

fn root(plate: IRect, tip: Vec2) -> Vec2 {
    tip.clamp(plate.min.as_vec2() + 1.0, plate.max.as_vec2() - 1.0)
}

/// Расставляет таблички внутри `inside`. `taken` — имена примет и герой: их не закрывают.
pub fn place(streets: &[Street], inside: IRect, taken: &[IRect]) -> Vec<Sign> {
    let tips = streets.iter().filter_map(|street| {
        let tip = tip(&street.line, inside.inflate(-EDGE))?;
        Some((street.name, tip))
    });
    let tips: Vec<_> = tips.collect();
    let mut signs: Vec<Sign> = Vec::new();
    for (name, tip) in &tips {
        let size = IVec2::new(font::width(name) + 2 * ASIDE, HIGH);
        let spots = (0..WAYS * STEPS).map(|index| {
            let turn = (index % WAYS) as f32 / WAYS as f32 * std::f32::consts::TAU;
            let far = NEAREST + STEP * (index / WAYS) as f32;
            // Плашка широкая, поэтому вбок она отходит дальше.
            let reach = Vec2::new(far + size.x as f32 / 2.0, far);
            let middle = *tip + Vec2::from_angle(turn) * reach;
            let low = middle.round().as_ivec2() - size / 2;
            let low = low.clamp(inside.min + 2, inside.max - size - 2);
            rect(low.x, low.y, size.x, size.y)
        });
        let cost = |plate: &IRect| {
            let wide = plate.inflate(2);
            let root = root(*plate, *tip);
            let hits = |area: IRect| !wide.intersect(area).is_empty();
            let mut clashes = taken.iter().filter(|area| hits(**area)).count();
            clashes += tips
                .iter()
                .filter(|(_, other)| covers(wide, *other))
                .count()
                * 2;
            for sign in &signs {
                clashes += usize::from(hits(sign.plate)) * 3;
                clashes += usize::from(crosses(wide, sign.root(), sign.tip));
                clashes += usize::from(crosses(sign.plate.inflate(1), root, *tip));
                clashes += usize::from(meet([root, *tip], [sign.root(), sign.tip]));
            }
            root.distance(*tip) + clashes as f32 * CLASH
        };
        let best = spots
            .map(|plate| (cost(&plate), plate))
            .min_by(|one, other| one.0.total_cmp(&other.0));
        if let Some((_, plate)) = best {
            let (name, tip) = (*name, *tip);
            signs.push(Sign { name, plate, tip });
        }
    }
    signs
}

/// Стрелки ложатся под плашки.
pub fn draw(canvas: &mut Canvas, signs: &[Sign]) {
    for sign in signs {
        sign.draw(canvas);
    }
}

/// Куда показать: в середину улицы, а если её не видно — в видимую часть ближе к середине.
fn tip(line: &[Vec2], seen: IRect) -> Option<Vec2> {
    let long: f32 = line.windows(2).map(|ends| ends[0].distance(ends[1])).sum();
    let at = |mut along: f32| {
        for ends in line.windows(2) {
            let part = ends[0].distance(ends[1]);
            if along <= part {
                return ends[0].lerp(ends[1], along / part.max(0.001));
            }
            along -= part;
        }
        line[line.len() - 1]
    };
    // От середины в обе стороны мелкими шагами.
    const PARTS: i32 = 60;
    let aside = (0..=PARTS).flat_map(|step| [step, -step]);
    let mut places = aside.map(|step| at(long * (0.5 + step as f32 / (2 * PARTS) as f32)));
    places.find(|place| covers(seen, *place))
}

fn covers(area: IRect, place: Vec2) -> bool {
    area.as_rect().contains(place)
}

/// Проходит ли стрелка через прямоугольник.
fn crosses(area: IRect, from: Vec2, to: Vec2) -> bool {
    (0..=24).any(|step| covers(area, from.lerp(to, step as f32 / 24.0)))
}

/// Пересекаются ли две стрелки.
fn meet([a, b]: [Vec2; 2], [c, d]: [Vec2; 2]) -> bool {
    let side = |from: Vec2, to: Vec2, place: Vec2| (to - from).perp_dot(place - from) > 0.0;
    side(a, b, c) != side(a, b, d) && side(c, d, a) != side(c, d, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INSIDE: IRect = IRect {
        min: IVec2::ZERO,
        max: IVec2::new(300, 200),
    };

    fn street(name: &'static str, from: (f32, f32), to: (f32, f32)) -> Street {
        let line = vec![Vec2::from(from), Vec2::from(to)];
        Street { name, line }
    }

    #[test]
    fn arrow_points_at_the_part_of_the_street_that_is_seen() {
        let seen = place(
            &[street("ул. Мира", (50.0, 50.0), (150.0, 50.0))],
            INSIDE,
            &[],
        );
        assert_eq!(seen[0].tip, Vec2::new(100.0, 50.0));
        // Середина за окном, но край улицы виден.
        let part = place(
            &[street("ул. Мира", (-500.0, 50.0), (60.0, 50.0))],
            INSIDE,
            &[],
        );
        assert!(covers(INSIDE, part[0].tip));
        let away = place(
            &[street("ул. Мира", (-500.0, 50.0), (-60.0, 50.0))],
            INSIDE,
            &[],
        );
        assert!(away.is_empty());
    }

    #[test]
    fn plates_keep_clear_of_each_other_and_of_other_names() {
        let streets = [
            street("ул. Мира", (50.0, 90.0), (150.0, 90.0)),
            street("ул. Ленина", (50.0, 100.0), (150.0, 100.0)),
            street("Советская ул.", (100.0, 50.0), (100.0, 150.0)),
        ];
        let name = rect(80, 70, 40, 9);
        let signs = place(&streets, INSIDE, &[name]);
        assert_eq!(signs.len(), 3);
        for (index, sign) in signs.iter().enumerate() {
            assert!(sign.plate.intersect(name).is_empty());
            for other in &signs[index + 1..] {
                assert!(sign.plate.intersect(other.plate).is_empty());
            }
        }
    }
}
