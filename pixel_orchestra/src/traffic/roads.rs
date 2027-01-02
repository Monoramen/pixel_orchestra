//! Полосы для машин: улицы с карты разрезаны на перекрёстках, у каждой по полосе в обе стороны,
//! на перекрёстках между ними плавные повороты. Без ECS.
//!
//! Место, где двум машинам не разъехаться, — участок (`Zone`). Это перекрёсток и кусок улицы
//! у машины на обочине: её объезжают по встречной.

use bevy::math::Vec2;

use super::lamps::Blink;
use crate::world::ramon::garage::Reach;

/// Шаг точек пути.
const STEP: f32 = 4.0;
/// Шаг, с которым ищутся перекрёстки и край карты.
const LOOK: f32 = 12.0;
/// Конец улицы ближе этого к другой улице — перекрёсток.
const TOUCH: f32 = 45.0;
/// Перекрёстки ближе друг к другу — это один.
const SAME: f32 = 70.0;
/// Сколько от середины перекрёстка до конца полосы и от него до черты, где ждут.
/// У длинной машины в повороте заносит углы, поэтому ждут не у самого перекрёстка.
const TRIM: f32 = 52.0;
const LINE: f32 = 18.0;
/// Где улица поворачивает круче, двое не разъедутся: косинус угла.
const BEND: f32 = 0.85;
/// От края улицы до середины полосы. На полосе помещается и грузовик.
const EDGE: f32 = 11.0;
const WIDEST_LANE: f32 = 14.0;
/// Просвет до машины на обочине и половина ширины того, кто её объезжает.
const ASIDE: f32 = 3.0;
const HALF_CAR: f32 = 10.0;
/// За сколько до машины на обочине объезд уже закончен и сколько длится.
const BESIDE: f32 = 26.0;
const SWERVE: f32 = 60.0;
/// Круче этого не поворачивают, если есть куда ещё: косинус угла.
const SHARP: f32 = -0.55;
/// Боковое ускорение в повороте.
const SIDEWAYS: f32 = 170.0;
const SLOWEST: f32 = 34.0;
const FASTEST: f32 = 400.0;

pub struct Street {
    pub half: f32,
    pub points: Vec<Vec2>,
}

/// То, что стоит на дороге, чаще всего машина у обочины: углы на плане.
pub type Obstacle = [Vec2; 4];

/// Оно же в осях улицы: где начинается и кончается, с какой стороны стоит (справа — единица,
/// слева — минус один) и сколько до него от середины. Если заходит за неё, число меньше нуля.
struct Beside {
    zone: usize,
    from: f32,
    to: f32,
    side: f32,
    clear: f32,
}

/// Участок, на котором бывает только одна машина.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    pub id: usize,
    /// Место на пути, от его начала.
    pub from: f32,
    pub to: f32,
}

/// Кусок пути в одну сторону: полоса между перекрёстками или поворот.
#[derive(Debug, Clone)]
pub struct Track {
    points: Vec<Vec2>,
    /// С какой скоростью можно проехать каждую точку.
    limits: Vec<f32>,
    step: f32,
    pub long: f32,
    pub zones: Vec<Zone>,
    pub next: Vec<usize>,
    pub is_turn: bool,
    /// Какой поворотник включают перед этим поворотом.
    pub blink: Option<Blink>,
}

pub struct Roads {
    pub tracks: Vec<Track>,
    pub zones: usize,
}

impl Track {
    fn new(line: &[Vec2], is_turn: bool) -> Self {
        let (points, step) = resampled(line, STEP);
        let way = |index: usize| {
            let low = index.saturating_sub(3);
            let high = (index + 3).min(points.len() - 1);
            (points[low], points[index], points[high])
        };
        let limits = (0..points.len()).map(|index| {
            let (before, here, after) = way(index);
            let bend = (here - before).angle_to(after - here).abs();
            let long = before.distance(after) / 2.0;
            let radius = long / bend.max(1e-3);
            (SIDEWAYS * radius).sqrt().clamp(SLOWEST, FASTEST)
        });
        Self {
            limits: limits.collect(),
            long: step * (points.len() - 1) as f32,
            points,
            step,
            zones: Vec::new(),
            next: Vec::new(),
            is_turn,
            blink: None,
        }
    }

    pub fn point(&self, along: f32) -> Vec2 {
        let place = (along / self.step).clamp(0.0, (self.points.len() - 1) as f32);
        let index = (place as usize).min(self.points.len() - 2);
        self.points[index].lerp(self.points[index + 1], place - index as f32)
    }

    pub fn limit(&self, along: f32) -> f32 {
        let index = (along / self.step).round().max(0.0) as usize;
        self.limits[index.min(self.limits.len() - 1)]
    }
}

fn length(line: &[Vec2]) -> f32 {
    line.windows(2).map(|ends| ends[0].distance(ends[1])).sum()
}

/// Та же линия точками через равные промежутки, и сам промежуток.
fn resampled(line: &[Vec2], step: f32) -> (Vec<Vec2>, f32) {
    let long = length(line);
    let count = (long / step).round().max(1.0);
    let step = long / count;
    let mut points = vec![line[0]];
    let mut passed = 0.0;
    for ends in line.windows(2) {
        let part = ends[0].distance(ends[1]);
        while points.len() < count as usize && points.len() as f32 * step <= passed + part {
            let along = points.len() as f32 * step - passed;
            points.push(ends[0].lerp(ends[1], along / part));
        }
        passed += part;
    }
    points.push(line[line.len() - 1]);
    (points, step)
}

/// Кусок улицы внутри карты. Точки идут через `step`.
struct Run {
    half: f32,
    points: Vec<Vec2>,
    step: f32,
    /// Уходит ли конец за край карты.
    exits: [bool; 2],
}

impl Run {
    fn long(&self) -> f32 {
        self.step * (self.points.len() - 1) as f32
    }

    fn point(&self, along: f32) -> Vec2 {
        let place = (along / self.step).clamp(0.0, (self.points.len() - 1) as f32);
        let index = (place as usize).min(self.points.len() - 2);
        self.points[index].lerp(self.points[index + 1], place - index as f32)
    }

    fn way(&self, along: f32) -> Vec2 {
        let ends = [along - LOOK * 1.5, along + LOOK * 1.5];
        (self.point(ends[1]) - self.point(ends[0])).normalize_or_zero()
    }

    fn frame(&self) -> (Vec2, Vec2) {
        let points = self.points.iter();
        points.fold((Vec2::MAX, Vec2::MIN), |(low, high), point| {
            (low.min(*point), high.max(*point))
        })
    }

    /// Ближайшая к точке и расстояние до неё.
    fn nearest(&self, place: Vec2) -> (f32, f32) {
        let mut best = (0.0, f32::MAX);
        for (index, ends) in self.points.windows(2).enumerate() {
            let (part, away) = project(place, ends);
            if away < best.1 {
                best = ((index as f32 + part) * self.step, away);
            }
        }
        best
    }

    /// Все места, где улица проходит не дальше `reach` от точки: у петли их два.
    fn passes(&self, place: Vec2, reach: f32) -> Vec<f32> {
        let mut found: Vec<(f32, f32)> = Vec::new();
        let mut is_near = false;
        for (index, ends) in self.points.windows(2).enumerate() {
            let (part, away) = project(place, ends);
            if away >= reach {
                is_near = false;
                continue;
            }
            let along = (index as f32 + part) * self.step;
            match found.last_mut() {
                Some(last) if is_near => {
                    if away < last.1 {
                        *last = (along, away);
                    }
                }
                _ => found.push((along, away)),
            }
            is_near = true;
        }
        found.into_iter().map(|(along, _)| along).collect()
    }
}

/// Место на отрезке от 0 до 1 и расстояние до него.
fn project(place: Vec2, ends: &[Vec2]) -> (f32, f32) {
    let way = ends[1] - ends[0];
    let part = ((place - ends[0]).dot(way) / way.length_squared()).clamp(0.0, 1.0);
    (part, place.distance(ends[0] + way * part))
}

/// Улицы внутри карты.
fn runs(streets: &[Street], reach: impl Fn(Vec2) -> Reach) -> Vec<Run> {
    let mut runs = Vec::new();
    for street in streets {
        let (points, step) = resampled(&street.points, LOOK);
        let mut add = |points: Vec<Vec2>, exits: [bool; 2]| {
            if points.len() > 2 {
                let half = street.half;
                runs.push(Run {
                    half,
                    points,
                    step,
                    exits,
                });
            }
        };
        let mut part = Vec::new();
        let mut from_exit = false;
        for point in points {
            let reach = reach(point);
            if reach == Reach::Inside {
                part.push(point);
                continue;
            }
            let is_exit = reach == Reach::Exit;
            add(std::mem::take(&mut part), [from_exit, is_exit]);
            from_exit = is_exit;
        }
        add(part, [from_exit, false]);
    }
    runs
}

fn crossing(one: &[Vec2], other: &[Vec2]) -> Option<Vec2> {
    let (way, across) = (one[1] - one[0], other[1] - other[0]);
    let area = way.perp_dot(across);
    if area.abs() < 1e-3 {
        return None;
    }
    let from = other[0] - one[0];
    let (part, second) = (from.perp_dot(across) / area, from.perp_dot(way) / area);
    let is_inside = |part: f32| (0.0..=1.0).contains(&part);
    (is_inside(part) && is_inside(second)).then(|| one[0] + way * part)
}

/// Середины перекрёстков.
fn junctions(runs: &[Run]) -> Vec<Vec2> {
    let frames: Vec<_> = runs.iter().map(Run::frame).collect();
    let mut found = Vec::new();
    for (index, one) in runs.iter().enumerate() {
        for (second, other) in runs.iter().enumerate() {
            let (a, b) = (frames[index], frames[second]);
            let is_far = a.0.cmpgt(b.1 + TOUCH).any() || b.0.cmpgt(a.1 + TOUCH).any();
            if index == second || is_far {
                continue;
            }
            for end in [one.points[0], one.points[one.points.len() - 1]] {
                let (along, away) = other.nearest(end);
                if away < TOUCH {
                    found.push(other.point(along));
                }
            }
            if index < second {
                for ends in one.points.windows(2) {
                    let others = other.points.windows(2);
                    found.extend(others.filter_map(|others| crossing(ends, others)));
                }
            }
        }
    }
    // Сначала близкие точки собираются вместе, потом берётся их середина.
    let mut groups: Vec<(Vec2, f32)> = Vec::new();
    for place in found {
        let near = groups
            .iter_mut()
            .find(|(sum, count)| (*sum / *count).distance(place) < SAME);
        match near {
            Some((sum, count)) => {
                *sum += place;
                *count += 1.0;
            }
            None => groups.push((place, 1.0)),
        }
    }
    groups.into_iter().map(|(sum, count)| sum / count).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Node(usize),
    Exit,
    Dead,
}

/// Кусок улицы между перекрёстками.
#[derive(Debug, Clone, Copy)]
struct Edge {
    run: usize,
    from: f32,
    to: f32,
    ends: [End; 2],
}

fn edges(runs: &[Run], nodes: &[Vec2]) -> Vec<Edge> {
    let mut edges = Vec::new();
    for (index, run) in runs.iter().enumerate() {
        let mut stops: Vec<(f32, End)> = nodes
            .iter()
            .enumerate()
            .flat_map(|(node, place)| {
                let passes = run.passes(*place, TOUCH).into_iter();
                passes.map(move |along| (along, End::Node(node)))
            })
            .collect();
        stops.sort_by(|one, other| one.0.total_cmp(&other.0));
        let long = run.long();
        let end = |is_exit: bool| if is_exit { End::Exit } else { End::Dead };
        if stops.first().is_none_or(|stop| stop.0 > TRIM) {
            stops.insert(0, (0.0, end(run.exits[0])));
        }
        if stops.last().is_none_or(|stop| stop.0 < long - TRIM) {
            stops.push((long, end(run.exits[1])));
        }
        for pair in stops.windows(2) {
            if pair[1].0 - pair[0].0 > SAME {
                edges.push(Edge {
                    run: index,
                    from: pair[0].0,
                    to: pair[1].0,
                    ends: [pair[0].1, pair[1].1],
                });
            }
        }
    }
    // Тупики ни к чему: развернуться на улице машина не может. Без них тупиком может стать соседний.
    loop {
        let count = edges.len();
        // Куда улица уходит от своего конца.
        let way = |edge: &Edge, is_end: bool| {
            let far = TRIM.min((edge.to - edge.from) / 2.0);
            let run = &runs[edge.run];
            let (from, to) = match is_end {
                true => (run.point(edge.to), run.point(edge.to - far)),
                false => (run.point(edge.from), run.point(edge.from + far)),
            };
            (to - from).normalize_or_zero()
        };
        let old = edges.clone();
        // Есть ли куда ехать дальше, не разворачиваясь.
        let goes_on = |end: End, from: Vec2| {
            old.iter().any(|edge| {
                [false, true].into_iter().any(|is_end| {
                    edge.ends[usize::from(is_end)] == end && way(edge, is_end).dot(from) < -SHARP
                })
            })
        };
        edges.retain(|edge| {
            [false, true]
                .into_iter()
                .all(|is_end| match edge.ends[usize::from(is_end)] {
                    End::Exit => true,
                    End::Dead => false,
                    end @ End::Node(_) => goes_on(end, way(edge, is_end)),
                })
        });
        if edges.len() == count {
            return edges;
        }
    }
}

/// Сколько полосы не доходят до перекрёстка на конце улицы. Улицы под острым углом долго идут
/// рядом, поэтому там отступ больше: до места, где полосы уже не задевают друг друга.
fn cut(runs: &[Run], edges: &[Edge], index: usize, is_end: bool) -> f32 {
    /// Между серединами улиц помещаются их полосы и широкая машина на каждой.
    const APART: f32 = 54.0;
    const MOST: f32 = 200.0;
    let edge = &edges[index];
    let End::Node(_) = edge.ends[usize::from(is_end)] else {
        return 0.0;
    };
    // Место улицы на таком расстоянии от перекрёстка.
    let place = |edge: &Edge, is_end: bool, far: f32| {
        let along = if is_end {
            edge.to - far
        } else {
            edge.from + far
        };
        runs[edge.run].point(along.clamp(edge.from, edge.to))
    };
    let node = edge.ends[usize::from(is_end)];
    let others = edges.iter().enumerate().flat_map(|(other, edge)| {
        let ends = [false, true].into_iter();
        let ends = ends.filter(move |end| edge.ends[usize::from(*end)] == node);
        ends.map(move |end| (other, edge, end))
    });
    let others: Vec<_> = others
        .filter(|(other, _, end)| (*other, *end) != (index, is_end))
        .collect();
    let most = ((edge.to - edge.from) * 0.4).min(MOST);
    let mut far = TRIM.min(most);
    while far < most {
        let here = place(edge, is_end, far);
        let is_near = others.iter().any(|(_, other, end)| {
            let steps = (0..(MOST / LOOK) as i32).map(|step| step as f32 * LOOK);
            let mut places = steps.map(|far| place(other, *end, far));
            // Улица, которая продолжает эту, в счёт не идёт: она уходит в другую сторону.
            places.any(|place| place.distance(here) < APART.min(far))
        });
        if !is_near {
            break;
        }
        far += 6.0;
    }
    far.min(most)
}

fn smooth(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Полоса и то, откуда и куда она ведёт.
struct Lane {
    track: usize,
    ends: [End; 2],
    edge: usize,
    /// Направление в начале и в конце.
    ways: [Vec2; 2],
}

impl Roads {
    pub fn new(streets: &[Street], obstacles: &[Obstacle], reach: impl Fn(Vec2) -> Reach) -> Self {
        let runs = runs(streets, reach);
        let nodes = junctions(&runs);
        let edges = edges(&runs, &nodes);
        let mut degrees = vec![0; nodes.len()];
        for end in edges.iter().flat_map(|edge| edge.ends) {
            if let End::Node(node) = end {
                degrees[node] += 1;
            }
        }
        let mut tracks = Vec::new();
        let mut lanes = Vec::new();
        // Первые номера участков — у перекрёстков, дальше машины на обочинах.
        let mut zones = nodes.len();
        for (index, edge) in edges.iter().enumerate() {
            let run = &runs[edge.run];
            let cuts = [
                cut(&runs, &edges, index, false),
                cut(&runs, &edges, index, true),
            ];
            let (from, to) = (edge.from + cuts[0], edge.to - cuts[1]);
            let mut beside = Vec::new();
            for corners in obstacles {
                let middle = corners.iter().sum::<Vec2>() / 4.0;
                let (along, away) = run.nearest(middle);
                // Дальше заведомо дома и стоянки в стороне от улицы.
                if away > 160.0 || along <= from || along >= to {
                    continue;
                }
                let way = run.way(along);
                let places = corners.map(|corner| corner - run.point(along));
                let ends = places.map(|place| along + place.dot(way));
                let side = (middle - run.point(along)).perp_dot(way).signum();
                let clear = places.map(|place| place.perp_dot(way) * side);
                let clear = clear.into_iter().fold(f32::MAX, f32::min);
                if clear < run.half - 1.0 {
                    beside.push(Beside {
                        zone: zones,
                        from: ends.into_iter().fold(f32::MAX, f32::min),
                        to: ends.into_iter().fold(f32::MIN, f32::max),
                        side,
                        clear,
                    });
                    zones += 1;
                }
            }
            for is_back in [false, true] {
                let side = if is_back { -1.0 } else { 1.0 };
                let keep = (run.half - EDGE).min(WIDEST_LANE);
                let aside = |along: f32| {
                    let wanted = beside.iter().filter(|thing| thing.side == side);
                    let wanted = wanted.map(|thing| {
                        let clear = thing.clear - ASIDE - HALF_CAR;
                        let clear = clear.clamp(HALF_CAR + 1.0 - run.half, keep);
                        let away = (thing.from - along).max(along - thing.to) - BESIDE;
                        keep + (clear - keep) * (1.0 - smooth(away / SWERVE))
                    });
                    wanted.fold(keep, f32::min)
                };
                let count = ((to - from) / STEP).ceil().max(2.0) as i32;
                let mut line: Vec<_> = (0..=count)
                    .map(|step| {
                        let along = from + (to - from) * step as f32 / count as f32;
                        let way = run.way(along) * side;
                        run.point(along) - way.perp() * aside(along)
                    })
                    .collect();
                if is_back {
                    line.reverse();
                }
                let mut track = Track::new(&line, false);
                // Полоса на изгибе чуть длиннее или короче середины улицы.
                let scale = track.long / (to - from);
                for thing in &beside {
                    let ends = match is_back {
                        true => [to - thing.to, to - thing.from],
                        false => [thing.from - from, thing.to - from],
                    };
                    let reach = BESIDE + SWERVE;
                    track.zones.push(Zone {
                        id: thing.zone,
                        from: ((ends[0] - reach) * scale).max(0.0),
                        to: ((ends[1] + reach) * scale).min(track.long),
                    });
                }
                track.zones.sort_by(|a, b| a.from.total_cmp(&b.from));
                let mut ends = edge.ends;
                let mut ways = [run.way(from), run.way(to)].map(|way| way * side);
                if is_back {
                    ends.reverse();
                    ways.reverse();
                }
                lanes.push(Lane {
                    track: tracks.len(),
                    ends,
                    edge: index,
                    ways,
                });
                tracks.push(track);
            }
        }
        for from in &lanes {
            let End::Node(node) = from.ends[1] else {
                continue;
            };
            let to = lanes
                .iter()
                .filter(|to| to.ends[0] == from.ends[1] && to.edge != from.edge);
            let to: Vec<_> = to.collect();
            let is_gentle = |to: &&&Lane| from.ways[1].dot(to.ways[0]) > SHARP;
            let has_gentle = to.iter().any(|to| is_gentle(&to));
            let mut is_tight = false;
            for to in to.iter().filter(|to| !has_gentle || is_gentle(to)) {
                let start = tracks[from.track].point(f32::MAX);
                let end = tracks[to.track].point(0.0);
                let pull = start.distance(end) * 0.39;
                let (one, two) = (start + from.ways[1] * pull, end - to.ways[0] * pull);
                let line: Vec<_> = (0..=24)
                    .map(|step| {
                        let t = step as f32 / 24.0;
                        let (a, b, c) = (start.lerp(one, t), one.lerp(two, t), two.lerp(end, t));
                        a.lerp(b, t).lerp(b.lerp(c, t), t)
                    })
                    .collect();
                let mut turn = Track::new(&line, true);
                if degrees[node] > 2 {
                    turn.blink = Blink::between(from.ways[1], to.ways[0]);
                }
                if degrees[node] > 2 || from.ways[1].dot(to.ways[0]) < BEND {
                    turn.zones.push(Zone {
                        id: node,
                        from: 0.0,
                        to: turn.long,
                    });
                    is_tight = true;
                }
                turn.next.push(to.track);
                let index = tracks.len();
                tracks[from.track].next.push(index);
                tracks.push(turn);
            }
            if is_tight {
                let lane = &mut tracks[from.track];
                let from = (lane.long - LINE).max(0.0);
                lane.zones.push(Zone {
                    id: node,
                    from,
                    to: lane.long,
                });
                lane.zones.sort_by(|a, b| a.from.total_cmp(&b.from));
            }
        }
        Self { tracks, zones }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{traffic::ROADS, world::ramon::garage};

    /// Улица с запада на восток и улица на север от её середины. Все концы уходят за край.
    fn fork(obstacles: &[Obstacle]) -> Roads {
        let street = |from: (f32, f32), to: (f32, f32)| Street {
            half: 27.0,
            points: vec![from.into(), to.into()],
        };
        let streets = [
            street((-1000.0, 0.0), (1000.0, 0.0)),
            street((0.0, 0.0), (0.0, 1000.0)),
        ];
        Roads::new(&streets, obstacles, |plan| {
            if plan.abs().max_element() > 900.0 {
                Reach::Exit
            } else {
                Reach::Inside
            }
        })
    }

    #[test]
    fn fork_has_six_lanes_and_six_turns_on_the_right_side() {
        let roads = fork(&[]);
        let (turns, lanes): (Vec<_>, Vec<_>) = roads.tracks.iter().partition(|track| track.is_turn);
        assert_eq!((lanes.len(), turns.len()), (6, 6));
        // Кто едет на восток, держится южной стороны.
        let east = lanes
            .iter()
            .filter(|lane| lane.point(f32::MAX).x - lane.point(0.0).x > 100.0);
        assert!(east.clone().count() == 2);
        for lane in east {
            assert!((lane.point(lane.long / 2.0).y + WIDEST_LANE).abs() < 1.0);
        }
        // Выехать можно только в три стороны.
        let exits = lanes.iter().filter(|lane| lane.next.is_empty());
        assert_eq!(exits.count(), 3);
        for lane in lanes {
            for next in &lane.next {
                let turn = &roads.tracks[*next];
                assert!(turn.point(0.0).distance(lane.point(f32::MAX)) < 0.1);
                let after = &roads.tracks[turn.next[0]];
                assert!(turn.point(f32::MAX).distance(after.point(0.0)) < 0.1);
            }
        }
    }

    #[test]
    fn parked_car_is_passed_over_the_other_half_of_the_street() {
        let (low, high) = (Vec2::new(-473.0, -22.0), Vec2::new(-427.0, -4.0));
        let car = [
            low,
            Vec2::new(high.x, low.y),
            high,
            Vec2::new(low.x, high.y),
        ];
        let roads = fork(&[car]);
        let lanes = roads.tracks.iter().filter(|track| !track.is_turn);
        // Номера после единственного перекрёстка — у машин на обочине.
        let has_car = |lane: &&Track| lane.zones.iter().any(|zone| zone.id == 1);
        let beside: Vec<_> = lanes.filter(has_car).collect();
        // Участок общий для обеих полос, а объезжает только та, на которой стоит машина.
        assert_eq!(beside.len(), 2);
        for lane in beside {
            let zone = lane.zones.iter().find(|zone| zone.id == 1).unwrap();
            let middle = (zone.from + zone.to) / 2.0;
            let place = lane.point(middle);
            assert!((place.x + 450.0).abs() < 3.0, "{place}");
            let gap = place.y - high.y - HALF_CAR;
            assert!(gap > 2.0 && place.y < 27.0 - HALF_CAR, "{place}");
        }
    }

    #[test]
    fn nobody_drives_between_the_gates_of_the_park_and_the_palace() {
        for track in &ROADS.tracks {
            for step in 0..=(track.long / 8.0) as i32 {
                let place = track.point(step as f32 * 8.0);
                let is_walk = (-600.0..900.0).contains(&place.x) && place.y.abs() < 120.0;
                assert!(!is_walk, "{place}");
            }
        }
    }

    /// Настоящие улицы: все куски связаны, и нигде машина не заденет то, что стоит рядом.
    #[test]
    fn streets_of_the_map_are_clear_for_cars() {
        let roads = &*ROADS;
        let long: f32 = roads.tracks.iter().map(|track| track.long).sum();
        let lanes = roads.tracks.iter().filter(|track| !track.is_turn).count();
        println!("полос {lanes}, всего {long:.0} точек");
        assert!(lanes > 40 && long > 50_000.0);
        let mut touched = Vec::new();
        for (index, track) in roads.tracks.iter().enumerate() {
            let mut before = f32::MIN;
            for zone in &track.zones {
                assert!(zone.from >= before && zone.to > zone.from, "{index}");
                before = zone.from;
            }
            for step in 0..=(track.long / 8.0) as i32 {
                let place = track.point(step as f32 * 8.0);
                if let Some(what) = garage::taken_by(place, 18.0) {
                    touched.push((place.round(), what));
                }
            }
        }
        assert!(touched.is_empty(), "{} мест: {touched:?}", touched.len());
        // Вдоль парка и по улицам до Ленина машины ездят.
        for (x, y) in [
            (-640, -1100),
            (-2600, -2300),
            (-8000, -5180),
            (-12720, -5960),
        ] {
            let place = Vec2::new(x as f32, y as f32);
            let near = roads.tracks.iter().any(|track| {
                let steps = 0..(track.long / 8.0) as i32;
                let mut places = steps.map(|step| track.point(step as f32 * 8.0));
                places.any(|point| point.distance(place) < 120.0)
            });
            assert!(near, "{place}");
        }
    }
}
