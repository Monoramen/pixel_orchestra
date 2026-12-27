//! Та же постройка, но взгляд отвесно сверху: крыши для карты. Без ECS.

use bevy::math::{IVec2, Vec2};

use super::{Face, Model, Ray, Shape, Side, Solid, Up, tent_ways};
use crate::art::palette::TRANSPARENT;

/// Верх постройки в одной точке плана.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Top {
    /// Над основанием постройки.
    pub high: f32,
    pub color: char,
    pub up: Up,
}

/// Вид сверху, точка картинки — точка плана.
pub struct Above {
    /// Юго-западный угол картинки от угла основания: карнизы выходят за стены.
    low: IVec2,
    size: IVec2,
    /// Ряды с юга на север.
    tops: Vec<Option<Top>>,
}

impl Above {
    /// Что сверху в точке, которая отсчитана от юго-западного угла основания.
    pub fn at(&self, place: Vec2) -> Option<Top> {
        let dot = place.floor().as_ivec2() - self.low;
        let is_here = dot.cmpge(IVec2::ZERO).all() && dot.cmplt(self.size).all();
        is_here.then(|| self.tops[(dot.y * self.size.x + dot.x) as usize])?
    }

    /// Углы картинки от угла основания.
    pub fn frame(&self) -> (Vec2, Vec2) {
        (self.low.as_vec2(), (self.low + self.size).as_vec2())
    }
}

impl Model {
    #[expect(
        clippy::wrong_self_convention,
        reason = "это вид сверху, а не преобразование"
    )]
    pub fn from_above(&self) -> Above {
        let solids = || self.0.iter().filter(|solid| solid.has_top());
        let corners = || solids().flat_map(|solid| solid.corners());
        let low = corners().reduce(Vec2::min);
        let low = low.unwrap_or_default().floor().as_ivec2();
        let high = corners().reduce(Vec2::max).unwrap_or_default();
        let size = high.ceil().as_ivec2() - low;
        let mut tops: Vec<Option<Top>> = vec![None; (size.x * size.y) as usize];
        for solid in solids() {
            let corners = solid.corners();
            let from = corners.into_iter().fold(Vec2::MAX, Vec2::min);
            let to = corners.into_iter().fold(Vec2::MIN, Vec2::max);
            let (from, to) = (from.floor().as_ivec2(), to.ceil().as_ivec2());
            for y in from.y..to.y {
                for x in from.x..to.x {
                    let place = Vec2::new(x as f32, y as f32) + 0.5;
                    let Some((high, face)) = solid.top(place) else {
                        continue;
                    };
                    let top = &mut tops[((y - low.y) * size.x + x - low.x) as usize];
                    // Как и в `draw_deep`: из лежащих вровень видно то, что добавлено позже.
                    if top.is_some_and(|top| high < top.high - 0.01) {
                        continue;
                    }
                    // Луч зрения, который приходит в это место крыши: по нему берётся цвет.
                    let ray = Ray::new(place + Vec2::new(-high, high));
                    let color = solid.color(ray, high, face);
                    if color != TRANSPARENT {
                        let up = solid.up(face);
                        *top = Some(Top { high, color, up });
                    }
                }
            }
        }
        Above { low, size, tops }
    }
}

impl Solid {
    /// Плоский рисунок стоит лицом к зрителю, сверху его нет.
    fn has_top(&self) -> bool {
        !matches!(self.shape, Shape::Picture(..))
    }

    /// Высота верха над точкой плана и грань.
    fn top(&self, at: Vec2) -> Option<(f32, Face)> {
        let (low, high) = (self.low, self.high);
        let at = self.turn.map_or(at, |turn| turn.local(at));
        let is_over = at.cmpge(low.truncate()).all() && at.cmplt(high.truncate()).all();
        if !is_over {
            return None;
        }
        let middle = (low + high) / 2.0;
        let half = (high - low) / 2.0;
        let from = at - middle.truncate();
        let far = from.length() / half.x;
        let flat = Some((high.z, Face::Top));
        match &self.shape {
            Shape::Block => flat,
            Shape::Drum => flat.filter(|_| far < 1.0),
            Shape::Octagon(cut) => {
                let edge = half.x + half.y - cut;
                flat.filter(|_| from.abs().element_sum() < edge)
            }
            Shape::Ball => (far < 1.0).then(|| {
                let up = (1.0 - far * far).sqrt();
                let out = (from / half.x).extend(up);
                (middle.z + up * half.z, Face::Round(out))
            }),
            Shape::Cone => (far < 1.0).then(|| {
                let out = from.normalize_or_zero().extend(0.0);
                (high.z - far * (high.z - low.z), Face::Round(out))
            }),
            Shape::Roof(sides, steep) => {
                let slopes = sides.iter().map(|side| {
                    let start = match side {
                        Side::South => at.y - low.y,
                        Side::North => high.y - at.y,
                        Side::West => at.x - low.x,
                        Side::East => high.x - at.x,
                    };
                    (low.z + start * steep, Face::Slope(*side, 0))
                });
                slopes
                    .chain(flat)
                    .min_by(|one, other| one.0.total_cmp(&other.0))
            }
            Shape::Tent(cut) => {
                let rise = high.z - low.z;
                let slopes = tent_ways(half.x, *cut).map(|(way, reach)| {
                    let part = 1.0 - way.as_vec2().dot(from) / reach;
                    (low.z + rise * part, Face::Tent(way, 0, 0))
                });
                let top = slopes.min_by(|one, other| one.0.total_cmp(&other.0));
                top.filter(|(top, _)| *top > low.z)
            }
            Shape::Field(heights) => {
                let up = heights((at - low.truncate()).floor().as_ivec2());
                (up > 0).then_some((low.z + up as f32, Face::Top))
            }
            Shape::Picture(..) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::iso::{GABLED, HIPPED};
    use bevy::math::IVec3;

    #[test]
    fn hipped_roof_has_four_slopes_and_covers_the_walls() {
        let mut model = Model::default();
        model.block(IVec3::ZERO, IVec3::new(40, 20, 30), |_, _| 'w');
        let (at, size) = (IVec3::new(-2, -2, 30), IVec3::new(44, 24, 12));
        model.roof(at, size, HIPPED, |face, _| match face {
            Face::Slope(Side::South, _) => 's',
            Face::Slope(Side::East, _) => 'y',
            Face::Slope(Side::North, _) => 'o',
            _ => 'r',
        });
        let above = model.from_above();
        assert_eq!(above.frame(), (Vec2::splat(-2.0), Vec2::new(42.0, 22.0)));
        for (x, y, color) in [(20, 0, 's'), (41, 10, 'y'), (20, 20, 'o'), (-2, 10, 'r')] {
            let top = above.at(IVec2::new(x, y).as_vec2() + 0.5).unwrap();
            assert_eq!(top.color, color, "{x}, {y}");
            assert!((30.0..42.0).contains(&top.high));
        }
        assert_eq!(above.at(Vec2::new(43.0, 10.0)), None);
    }

    #[test]
    fn higher_part_hides_the_lower_and_hole_opens_what_is_below() {
        let mut model = Model::default();
        model.drum(IVec3::ZERO, IVec3::new(20, 20, 50), |_, _| 'c');
        model.block(IVec3::ZERO, IVec3::new(20, 20, 10), |_, _| 'w');
        let ridge = IVec3::new(20, 20, 8);
        model.roof(IVec3::new(0, 0, 60), ridge, GABLED, |_, dot| {
            if dot.y < 10 { TRANSPARENT } else { 'r' }
        });
        let above = model.from_above();
        let color = |x, y| above.at(Vec2::new(x, y)).unwrap().color;
        assert_eq!(color(10.0, 15.0), 'r');
        assert_eq!(color(10.0, 5.0), 'c');
        assert_eq!(color(0.5, 0.5), 'w');
    }
}
