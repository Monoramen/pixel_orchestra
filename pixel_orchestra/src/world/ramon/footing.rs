//! Основание постройки: прямоугольник на плане, повёрнутый на любой угол. Без ECS.

use bevy::math::{IVec2, Vec2};

#[derive(Debug, Clone, Copy)]
pub struct Footing {
    pub middle: Vec2,
    half: Vec2,
    /// Куда на плане смотрит ось X постройки.
    way: Vec2,
}

impl Footing {
    /// `at` — юго-западный угол до поворота, поворот на `turn` градусов — вокруг середины.
    pub fn new(at: IVec2, size: IVec2, turn: i32) -> Self {
        Self::around(at.as_vec2() + size.as_vec2() / 2.0, size.as_vec2(), turn)
    }

    /// То же вокруг любой точки плана: едущая машина не стоит по целым точкам.
    pub fn around(middle: Vec2, size: Vec2, turn: i32) -> Self {
        Self {
            middle,
            half: size / 2.0,
            way: Vec2::from_angle((turn as f32).to_radians()),
        }
    }

    /// Точка плана в осях постройки, от её юго-западного угла.
    pub fn inside(&self, plan: Vec2) -> Vec2 {
        self.turned_back(plan - self.middle) + self.half
    }

    /// Обратно: точка постройки на плане.
    pub fn outside(&self, dot: Vec2) -> Vec2 {
        self.middle + self.way.rotate(dot - self.half)
    }

    fn turned_back(&self, way: Vec2) -> Vec2 {
        Vec2::new(self.way.dot(way), self.way.perp_dot(way))
    }

    /// Ближе ли точка плана к основанию, чем `gap`.
    pub fn is_near(&self, plan: Vec2, gap: f32) -> bool {
        let from = (self.inside(plan) - self.half).abs();
        from.cmplt(self.half + gap).all()
    }

    /// Оно же с запасом `gap` со всех сторон.
    pub fn wider(self, gap: f32) -> Self {
        Self {
            half: self.half + gap,
            ..self
        }
    }

    /// Сколько точек плана до основания. Внутри ноль.
    pub fn away(&self, plan: Vec2) -> f32 {
        let from = (self.inside(plan) - self.half).abs();
        (from - self.half).max(Vec2::ZERO).length()
    }

    pub fn corners(&self) -> [Vec2; 4] {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, y)| self.outside(self.half + self.half * Vec2::new(x, y)))
    }

    /// Стоят ли основания ближе `gap` друг к другу: ищем ось, вдоль которой между ними просвет.
    pub fn meets(&self, other: &Self, gap: f32) -> bool {
        [self.way, self.way.perp(), other.way, other.way.perp()]
            .into_iter()
            .all(|axis| {
                let ends = |footing: &Self| {
                    let places = footing.corners().map(|corner| corner.dot(axis));
                    let low = places.into_iter().fold(f32::MAX, f32::min);
                    (low, places.into_iter().fold(f32::MIN, f32::max))
                };
                let ((low, high), (other_low, other_high)) = (ends(self), ends(other));
                low - gap < other_high && high + gap > other_low
            })
    }

    /// Высота на экране середины основания под столбцом `x`. Мимо основания — у ближнего угла.
    pub fn floor(&self, x: f32) -> f32 {
        let places = self.corners().map(|corner| corner.x + corner.y);
        let low = places.into_iter().fold(f32::MAX, f32::min);
        let high = places.into_iter().fold(f32::MIN, f32::max);
        let x = x.clamp(low + 0.01, high - 0.01);
        // Точки столбца: (x + t, -t). К зрителю `t` растёт.
        let start = self.turned_back(Vec2::new(x, 0.0) - self.middle);
        let step = self.turned_back(Vec2::new(1.0, -1.0));
        let (mut from, mut to) = (f32::MIN, f32::MAX);
        for (start, step, half) in [
            (start.x, step.x, self.half.x),
            (start.y, step.y, self.half.y),
        ] {
            if step.abs() > 1e-4 {
                let ends = [(-half - start) / step, (half - start) / step];
                from = from.max(ends[0].min(ends[1]));
                to = to.min(ends[0].max(ends[1]));
            }
        }
        -x / 2.0 - (from + to) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turned_footing_covers_other_places() {
        let straight = Footing::new(IVec2::new(-24, -9), IVec2::new(48, 18), 0);
        let turned = Footing::new(IVec2::new(-24, -9), IVec2::new(48, 18), 45);
        let (east, north_east) = (Vec2::new(22.0, 0.0), Vec2::new(16.0, 16.0));
        assert!(straight.is_near(east, 0.0) && !straight.is_near(north_east, 0.0));
        assert!(turned.is_near(north_east, 0.0) && !turned.is_near(east, 0.0));
        assert!(turned.outside(turned.inside(east)).distance(east) < 1e-3);
    }

    #[test]
    fn footings_meet_only_when_there_is_no_gap() {
        let bench = Footing::new(IVec2::new(-24, -9), IVec2::new(48, 18), 45);
        // Описанный прямоугольник сюда достаёт, а сама скамья — нет.
        let bin = Footing::new(IVec2::new(8, -22), IVec2::splat(14), 0);
        assert!(!bench.meets(&bin, 2.0));
        assert!(bench.meets(&bin, 20.0));
        assert!(bench.meets(&Footing::new(IVec2::splat(4), IVec2::splat(14), 0), 0.0));
    }

    #[test]
    fn floor_is_the_middle_of_the_footing() {
        for turn in [0, 20, -45] {
            let footing = Footing::new(IVec2::new(100, 40), IVec2::new(48, 18), turn);
            let Vec2 { x, y } = footing.middle;
            assert!((footing.floor(x + y) - (y - x) / 2.0).abs() < 0.1, "{turn}");
        }
    }
}
