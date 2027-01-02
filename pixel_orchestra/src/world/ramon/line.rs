//! Ломаная вдоль улицы: по ней ставятся заборы и дома. Без ECS.

use bevy::math::Vec2;

use super::{plan::Way, walks};

/// Изломы мельче этого на улице не видны.
const SMOOTH: f32 = 3.0;
/// Косинус угла, до которого два куска карты — одна и та же улица.
const STRAIGHT: f32 = 0.85;

#[derive(Debug, Clone)]
pub struct Line {
    pub points: Vec<Vec2>,
    /// Сколько пройдено до каждой точки.
    passed: Vec<f32>,
}

impl Line {
    pub fn new(points: Vec<Vec2>) -> Self {
        let mut passed = vec![0.0];
        for ends in points.windows(2) {
            passed.push(passed[passed.len() - 1] + ends[0].distance(ends[1]));
        }
        Self { points, passed }
    }

    #[cfg(test)]
    pub fn long(&self) -> f32 {
        self.passed[self.passed.len() - 1]
    }

    /// Номер отрезка, на котором лежит место.
    fn part(&self, along: f32) -> usize {
        let inner = &self.passed[1..self.passed.len() - 1];
        inner.iter().take_while(|end| **end <= along).count()
    }

    /// Куда линия идёт в этом месте.
    pub fn way(&self, along: f32) -> Vec2 {
        let part = self.part(along);
        (self.points[part + 1] - self.points[part]).normalize()
    }

    /// Точка на линии. За концами она продолжается прямо.
    pub fn at(&self, along: f32) -> Vec2 {
        let part = self.part(along);
        self.points[part] + self.way(along) * (along - self.passed[part])
    }

    /// Ближайшее к точке плана место.
    pub fn nearest(&self, plan: Vec2) -> f32 {
        let feet = self
            .points
            .windows(2)
            .zip(&self.passed)
            .map(|(ends, from)| {
                let way = ends[1] - ends[0];
                let along = (plan - ends[0]).dot(way) / way.length();
                let along = along.clamp(0.0, way.length());
                let away = (ends[0] + way.normalize() * along).distance(plan);
                (away, from + along)
            });
        let near = feet.min_by(|one, other| one.0.total_cmp(&other.0));
        near.map_or(0.0, |(_, along)| along)
    }

    /// Место и изломы между ним и другим: соседние соединяет прямая.
    pub fn nodes(&self, from: f32, to: f32) -> Vec<f32> {
        // Излом у самого конца оставил бы кусок короче звена.
        const NEAR: f32 = 40.0;
        let bends = self.passed.iter().copied();
        let bends = bends.filter(|bend| (from + NEAR..to - NEAR).contains(bend));
        [from].into_iter().chain(bends).chain([to]).collect()
    }

    /// Линия сбоку: `side` 1 — слева по ходу, −1 — справа.
    pub fn beside(&self, side: f32, away: f32) -> Self {
        let outs: Vec<_> = self
            .points
            .windows(2)
            .map(|ends| (ends[1] - ends[0]).normalize().perp() * side)
            .collect();
        let last = outs.len() - 1;
        let points = self.points.iter().enumerate().map(|(index, point)| {
            let (before, after) = (outs[index.saturating_sub(1)], outs[index.min(last)]);
            let out = (before + after).normalize();
            *point + out * away / out.dot(after).max(0.5)
        });
        Self::new(points.collect())
    }
}

/// Убирает изломы, которых не видно.
fn smoothed(points: &[Vec2]) -> Vec<Vec2> {
    let [first, .., last] = points else {
        return points.to_vec();
    };
    let far = points.iter().enumerate().map(|(index, point)| {
        let foot = walks::nearest(&[*first, *last], *point);
        (index, foot.distance(*point))
    });
    match far.max_by(|one, other| one.1.total_cmp(&other.1)) {
        Some((index, away)) if away > SMOOTH => {
            let mut whole = smoothed(&points[..=index]);
            whole.extend(&smoothed(&points[index..])[1..]);
            whole
        }
        _ => vec![*first, *last],
    }
}

/// Улицы целиком: карта режет их на перекрёстках, а здесь куски, которые продолжают друг друга,
/// снова вместе.
pub fn streets(ways: &[Way]) -> Vec<Line> {
    let ways = ways.iter().filter(|way| walks::has_walks(way));
    let mut streets: Vec<Vec<Vec2>> = ways.map(|way| way.points.clone()).collect();
    while let Some((one, other)) = best_joint(&streets) {
        // Первый кусок кончается там, где начинается второй.
        let mut head = streets[one.0].clone();
        let mut tail = streets[other.0].clone();
        if one.1 {
            head.reverse();
        }
        if !other.1 {
            tail.reverse();
        }
        head.extend(&tail[1..]);
        streets[one.0] = head;
        streets.remove(other.0);
    }
    streets
        .iter()
        .map(|points| Line::new(smoothed(points)))
        .collect()
}

/// Кусок и то, первым ли концом он здесь стоит.
type End = (usize, bool);

/// Два конца, которые сходятся прямее всех.
fn best_joint(streets: &[Vec<Vec2>]) -> Option<(End, End)> {
    // Точка конца и куда улица из неё выходит.
    let ends: Vec<_> = streets
        .iter()
        .enumerate()
        .flat_map(|(index, points)| {
            let count = points.len();
            [
                ((index, true), points[0], points[0] - points[1]),
                (
                    (index, false),
                    points[count - 1],
                    points[count - 1] - points[count - 2],
                ),
            ]
        })
        .collect();
    let mut best = (STRAIGHT, None);
    for (index, (one, place, out)) in ends.iter().enumerate() {
        for (other, near, other_out) in &ends[index + 1..] {
            let straight = -out.normalize().dot(other_out.normalize());
            if one.0 != other.0 && place.distance(*near) < 1.0 && straight > best.0 {
                best = (straight, Some((*one, *other)));
            }
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_beside_a_street_keeps_its_distance_on_a_bend() {
        let street = Line::new(
            [(0.0, 0.0), (100.0, 0.0), (200.0, 40.0)]
                .map(Vec2::from)
                .into(),
        );
        for side in [1.0, -1.0] {
            let line = street.beside(side, 30.0);
            for step in 0..20 {
                let place = line.at(line.long() * step as f32 / 19.0);
                let away = street.at(street.nearest(place)).distance(place);
                assert!((29.9..33.0).contains(&away), "{place}: {away}");
            }
        }
        assert_eq!(street.nodes(50.0, 190.0), [50.0, 100.0, 190.0]);
        assert!(street.at(-10.0).distance(Vec2::new(-10.0, 0.0)) < 1e-4);
    }

    #[test]
    fn streets_run_on_through_the_crossings() {
        let streets = streets(&super::super::PLAN.ways);
        // Улица 50 лет ВЛКСМ — одна линия от рынка до цеха за улицей Ленина.
        let ends = [Vec2::new(-6444.0, -4895.0), Vec2::new(-12400.0, -5956.0)];
        let has_both = |street: &Line| {
            ends.iter()
                .all(|end| street.at(street.nearest(*end)).distance(*end) < 30.0)
        };
        assert_eq!(streets.iter().filter(|street| has_both(street)).count(), 1);
    }
}
