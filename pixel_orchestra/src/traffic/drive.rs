//! Кто как едет: разгон и торможение, очередь на перекрёстке, объезд стоящих, остановка перед
//! героем. Машины есть только вокруг героя, за краем экрана они появляются и исчезают. Без ECS.

use std::collections::VecDeque;

use bevy::math::Vec2;

use super::{
    lamps::Blink,
    roads::{Roads, Zone},
};
use crate::{
    camera::VIEW_SIZE,
    nature::Dice,
    world::{
        ramon::garage::{HEADINGS, Make, Pose, heading, way_of},
        to_screen,
    },
};

/// Сколько машин вокруг героя.
const CARS: usize = 6;
/// На сколько точек вокруг экрана машину ещё может быть видно.
const MARGIN: f32 = 90.0;
/// Дальше этого от героя машин нет, в точках экрана.
const FAR: Vec2 = Vec2::new(1250.0, 900.0);
/// Как часто проверяем, хватает ли машин.
const CHECK_SECONDS: f32 = 0.5;

/// Обычная скорость у каждого своя, точек плана в секунду: герой бегает чуть медленнее.
const SLOW: f32 = 74.0;
const FAST: f32 = 104.0;
const PUSH: f32 = 62.0;
/// Плавное торможение, на которое водитель рассчитывает, и самое резкое.
const BRAKE: f32 = 150.0;
const HARD_BRAKE: f32 = 900.0;
/// С какого торможения загораются стоп-сигналы и сколько они горят не меньше.
const SOFT_BRAKE: f32 = 45.0;
const BRAKE_SECONDS: f32 = 0.35;
/// За сколько до поворота включают поворотник и сколько длится один миг с темнотой после него.
const WARNING: f32 = 130.0;
const BLINK_SECONDS: f32 = 0.7;
/// Просвет до машины впереди, до черты и до героя.
const GAP: f32 = 16.0;
const LINE: f32 = 6.0;
const HERO_GAP: f32 = 16.0;
/// Кто прождал дольше, того пропускают.
const PATIENCE: f32 = 4.0;
/// Половина ширины героя вместе с запасом.
const HERO_HALF: f32 = 11.0;
/// Путь известен не меньше чем на столько вперёд.
const LOOK: f32 = 260.0;
/// Оси колёс, в долях длины от переднего бампера.
const FRONT_AXLE: f32 = 0.2;
const REAR_AXLE: f32 = 0.8;
/// За сколько до края карты машина начинает скрываться за деревьями и за сколько секунд.
const LEAVING: f32 = 40.0;
const FADE_SECONDS: f32 = 0.7;

#[derive(Debug, Clone)]
pub struct Car {
    pub id: u32,
    pub make: Make,
    /// Куски пути: в первом задний бампер, дальше то, что впереди.
    route: VecDeque<usize>,
    /// Передний бампер от начала первого куска.
    at: f32,
    pub speed: f32,
    cruise: f32,
    heading: u8,
    /// Нажат ли газ: тогда дыма больше.
    pub is_pushing: bool,
    /// От единицы до нуля: у края карты машина пропадает.
    pub shown: f32,
    /// Сколько секунд простояла с прошлого участка и какие занятые ждёт.
    waited: f32,
    wanted: Vec<usize>,
    /// Сколько секунд ещё гореть стоп-сигналам.
    braking: f32,
    /// Включённый поворотник и сколько секунд он мигает.
    blink: Option<Blink>,
    blinking: f32,
}

/// Где машина на своём пути: кусок и место на нём.
type Spot = (usize, f32);

impl Car {
    fn long(&self) -> f32 {
        self.make.size().y
    }

    /// Куски пути и где начинается каждый.
    fn legs<'a>(&'a self, roads: &'a Roads) -> impl Iterator<Item = (usize, f32)> + 'a {
        self.route.iter().scan(0.0, |start, track| {
            let from = *start;
            *start += roads.tracks[*track].long;
            Some((*track, from))
        })
    }

    fn spot(&self, roads: &Roads, along: f32) -> Spot {
        let mut legs = self.legs(roads).peekable();
        while let Some((track, from)) = legs.next() {
            if along < from + roads.tracks[track].long || legs.peek().is_none() {
                return (track, along - from);
            }
        }
        unreachable!("у машины есть путь")
    }

    fn point(&self, roads: &Roads, along: f32) -> Vec2 {
        let (track, along) = self.spot(roads, along);
        roads.tracks[track].point(along)
    }

    fn known(&self, roads: &Roads) -> f32 {
        self.route
            .iter()
            .map(|track| roads.tracks[*track].long)
            .sum()
    }

    /// Машина и направление, в котором стоит её кузов.
    fn stand(&self, roads: &Roads) -> (Vec2, Vec2) {
        let long = self.long();
        let front = self.point(roads, self.at - long * FRONT_AXLE);
        let rear = self.point(roads, self.at - long * REAR_AXLE);
        let way = (front - rear).normalize_or(Vec2::X);
        (rear + way * long * (REAR_AXLE - 0.5), way)
    }

    /// Рисунок меняется, только когда направление ушло от него заметно: иначе он дрожал бы.
    fn turn(&mut self, way: Vec2) {
        let from = way_of(self.heading).angle_to(way).abs();
        if from > std::f32::consts::TAU / f32::from(HEADINGS) * 0.65 {
            self.heading = heading(way);
        }
    }

    pub fn is_braking(&self) -> bool {
        self.braking > 0.0
    }

    /// Поворотник, если сейчас он горит, а не погас до следующего мига.
    pub fn blinker(&self) -> Option<Blink> {
        let is_lit = (self.blinking / BLINK_SECONDS).fract() < 0.5;
        self.blink.filter(|_| is_lit)
    }

    /// Поворот, о котором пора предупредить или который ещё не закончен.
    fn turn_ahead(&self, roads: &Roads) -> Option<Blink> {
        let middle = self.at - self.long() / 2.0;
        self.legs(roads).find_map(|(track, start)| {
            let track = &roads.tracks[track];
            let is_near = start - self.at < WARNING && start + track.long > middle;
            track.blink.filter(|_| is_near)
        })
    }

    /// Где машина на своём пути, словами: для сообщений тестов.
    #[cfg(test)]
    pub fn told(&self, roads: &Roads) -> String {
        let legs = self.legs(roads).map(|(track, start)| {
            let track = &roads.tracks[track];
            let (from, to) = (track.point(0.0), track.point(track.long));
            let kind = if track.is_turn {
                "поворот"
            } else {
                "полоса"
            };
            format!("{start:.0}: {kind} {from:.0} → {to:.0} {:?}", track.zones)
        });
        let legs: Vec<_> = legs.collect();
        format!(
            "бампер {:.0}, скорость {:.0}, {legs:?}",
            self.at, self.speed
        )
    }

    pub fn pose(&self, roads: &Roads) -> Pose {
        Pose::new(self.make, self.stand(roads).0, self.heading)
    }
}

#[derive(Default)]
pub struct Traffic {
    pub cars: Vec<Car>,
    /// Чья машина сейчас на участке или уже едет к нему.
    owners: Vec<Option<u32>>,
    dice: Dice,
    last_id: u32,
    until_check: f32,
    /// Первые машины могут появиться прямо на экране: мир только открылся.
    is_settled: bool,
}

/// Видно ли на экране вокруг героя место с таким отступом от него.
pub fn is_seen(away: Vec2) -> bool {
    away.abs().cmplt(VIEW_SIZE.as_vec2() / 2.0 + MARGIN).all()
}

impl Traffic {
    /// `hero` — место героя на плане, `in_way` — мешает ли он на дороге: на мосту он не мешает.
    pub fn advance(&mut self, roads: &Roads, seconds: f32, hero: Vec2, in_way: bool) {
        self.owners.resize(roads.zones, None);
        self.until_check -= seconds;
        if self.until_check <= 0.0 {
            self.until_check = CHECK_SECONDS;
            self.leave_far(roads, hero);
            self.arrive(roads, hero);
        }
        let hero = in_way.then_some(hero);
        for index in 0..self.cars.len() {
            self.drive(roads, index, seconds, hero);
        }
        let gone = self.cars.iter().filter(|car| car.shown <= 0.0);
        let gone: Vec<_> = gone.map(|car| car.id).collect();
        self.forget(&gone);
    }

    fn forget(&mut self, gone: &[u32]) {
        self.cars.retain(|car| !gone.contains(&car.id));
        for owner in &mut self.owners {
            if owner.is_some_and(|id| gone.contains(&id)) {
                *owner = None;
            }
        }
    }

    fn leave_far(&mut self, roads: &Roads, hero: Vec2) {
        let is_far = |car: &&Car| {
            let away = to_screen(car.stand(roads).0 - hero);
            away.abs().cmpgt(FAR).any()
        };
        let far = self.cars.iter().filter(is_far);
        let far: Vec<_> = far.map(|car| car.id).collect();
        self.forget(&far);
    }

    fn arrive(&mut self, roads: &Roads, hero: Vec2) {
        /// Шаг мест, где машина может появиться, и как далеко она от других.
        const STEP: f32 = 60.0;
        const APART: f32 = 170.0;
        let mut spots = Vec::new();
        for (index, track) in roads.tracks.iter().enumerate() {
            if track.is_turn {
                continue;
            }
            for step in 1..(track.long / STEP) as i32 {
                let at = step as f32 * STEP;
                let place = track.point(at);
                let away = to_screen(place - hero);
                let is_near = match self.is_settled {
                    true => is_seen(away),
                    false => away.length() < 150.0,
                };
                // Весь кузов и место перед ним — на свободном участке.
                let is_open = at > 80.0
                    && track.long - at > LINE
                    && track
                        .zones
                        .iter()
                        .all(|zone| zone.to < at - 80.0 || zone.from > at + LINE);
                if is_open && !is_near && away.abs().cmplt(FAR * 0.95).all() {
                    spots.push((index, at, place));
                }
            }
        }
        self.is_settled = true;
        while self.cars.len() < CARS && !spots.is_empty() {
            // Из трёх мест берём то, откуда скорее приедут к герою.
            let picked = [(); 3].map(|()| self.dice.pick(&spots));
            let toward = |(track, at, place): &(usize, f32, Vec2)| {
                let way = roads.tracks[*track].point(at + 8.0) - *place;
                way.normalize_or_zero()
                    .dot((hero - *place).normalize_or_zero())
            };
            let best = picked.iter();
            let best = best.max_by(|one, other| toward(one).total_cmp(&toward(other)));
            let (track, at, place) = *best.expect("мест три");
            spots.retain(|spot| spot.2.distance(place) > APART);
            let is_taken = |car: &Car| car.stand(roads).0.distance(place) < APART;
            if !self.cars.iter().any(is_taken) {
                self.put(roads, track, at);
            }
        }
    }

    /// Ставит машину на ходу: передний бампер в точке `at` полосы.
    fn put(&mut self, roads: &Roads, track: usize, at: f32) {
        // Легковых больше, чем автобусов и грузовиков.
        let luck = (self.dice.roll() * 14.0) as usize;
        let make = Make::ALL[if luck < 8 { luck } else { luck - 8 }];
        let cruise = SLOW + (FAST - SLOW) * self.dice.roll();
        self.last_id += 1;
        let mut car = Car {
            id: self.last_id,
            make,
            route: VecDeque::from([track]),
            at,
            speed: cruise * 0.7,
            cruise,
            heading: 0,
            is_pushing: false,
            shown: 1.0,
            waited: 0.0,
            wanted: Vec::new(),
            braking: 0.0,
            blink: None,
            blinking: 0.0,
        };
        car.heading = heading(car.stand(roads).1);
        self.cars.push(car);
    }

    /// Дописывает путь, пока он не дойдёт до `until`. У края карты он кончается раньше.
    fn plan(&mut self, roads: &Roads, index: usize, until: f32) {
        loop {
            let car = &self.cars[index];
            let last = *car.route.back().expect("у машины есть путь");
            let next = &roads.tracks[last].next;
            if car.known(roads) >= until || next.is_empty() {
                return;
            }
            let next = self.dice.pick(next);
            self.cars[index].route.push_back(next);
        }
    }

    /// Участки на пути, которые ещё не позади.
    fn zones_ahead(&self, roads: &Roads, index: usize) -> Vec<Zone> {
        let car = &self.cars[index];
        let tail = car.at - car.long();
        let zones = car.legs(roads).flat_map(|(track, start)| {
            let zones = roads.tracks[track].zones.iter();
            zones.map(move |zone| Zone {
                id: zone.id,
                from: zone.from + start,
                to: zone.to + start,
            })
        });
        zones.filter(|zone| zone.to > tail).collect()
    }

    /// Задний бампер ближайшей машины впереди, считая по пути.
    fn car_ahead(&self, roads: &Roads, index: usize) -> f32 {
        let car = &self.cars[index];
        let mut nearest = f32::MAX;
        for other in self.cars.iter().filter(|other| other.id != car.id) {
            let front = other.spot(roads, other.at);
            let tail = other.spot(roads, (other.at - other.long()).max(0.0));
            for (spot, back) in [(front, other.long()), (tail, 0.0)] {
                let legs = car.legs(roads).filter(|(track, _)| *track == spot.0);
                for (_, start) in legs {
                    let place = start + spot.1;
                    if place > car.at {
                        nearest = nearest.min(place - back);
                    }
                }
            }
        }
        nearest
    }

    /// Занимает участки впереди, если они свободны и за ними есть место. Иначе отвечает,
    /// где ждать. Соседние участки занимают сразу все: между ними машина не поместится,
    /// и две встречные не должны запереть друг друга.
    fn claim(&mut self, roads: &Roads, index: usize) -> f32 {
        let (id, long, at) = {
            let car = &self.cars[index];
            (car.id, car.long(), car.at)
        };
        let is_mine = |owners: &[Option<u32>], zone: &Zone| owners[zone.id] == Some(id);
        let zones = self.zones_ahead(roads, index);
        let first = zones.iter().find(|zone| !is_mine(&self.owners, zone));
        let Some(from) = first.map(|zone| zone.from) else {
            return f32::MAX;
        };
        let speed = self.cars[index].speed;
        // Рано занимать незачем: участок может понадобиться другому.
        if from - at > speed * speed / (2.0 * BRAKE) + 40.0 {
            return from - LINE;
        }
        let mut end = from;
        let chain = loop {
            self.plan(roads, index, end + long + GAP * 2.0);
            let chain: Vec<_> = self
                .zones_ahead(roads, index)
                .into_iter()
                .filter(|zone| zone.from >= from)
                .scan(from, |end, zone| {
                    let is_next = zone.from <= *end + long + GAP * 2.0;
                    *end = end.max(zone.to);
                    Some(is_next.then_some(zone))
                })
                .map_while(|zone| zone)
                .collect();
            let last = chain.iter().map(|zone| zone.to).fold(from, f32::max);
            if last <= end {
                break chain;
            }
            end = last;
        };
        // Кто ждёт дольше, проезжает раньше: иначе поток по одной улице не пустил бы другую.
        let waited = self.cars[index].waited;
        let is_first = !self.cars.iter().any(|other| {
            other.id != id
                && other.waited > waited.max(PATIENCE)
                && chain.iter().any(|zone| other.wanted.contains(&zone.id))
        });
        if self.car_ahead(roads, index) < end + long + GAP {
            self.cars[index].wanted.clear();
            return from - LINE;
        }
        let owners = &self.owners;
        let is_free = chain
            .iter()
            .all(|zone| owners[zone.id].is_none() || is_mine(owners, zone));
        if !is_free || !is_first {
            self.cars[index].wanted = chain.iter().map(|zone| zone.id).collect();
            return from - LINE;
        }
        self.cars[index].wanted.clear();
        self.cars[index].waited = 0.0;
        for zone in chain {
            self.owners[zone.id] = Some(id);
        }
        f32::MAX
    }

    fn drive(&mut self, roads: &Roads, index: usize, seconds: f32, hero: Option<Vec2>) {
        let until = self.cars[index].at + LOOK;
        self.plan(roads, index, until);
        let line = self.claim(roads, index);
        let other = self.car_ahead(roads, index) - GAP;
        let car = &self.cars[index];
        let speed = car.speed;
        // Тормозной путь с запасом: дальше него ничего ещё не мешает.
        let sight = speed * speed / (2.0 * BRAKE) + 60.0;
        let mut free = line.min(other) - car.at;
        let mut is_by_hero = false;
        if let Some(hero) = hero {
            let wide = car.make.size().x / 2.0 + HERO_HALF;
            let steps = (0..=(sight / 5.0) as i32).map(|step| step as f32 * 5.0);
            let mut near = steps.filter(|far| {
                let place = car.point(roads, car.at + far);
                place.distance(hero) < wide
            });
            if let Some(far) = near.next() {
                free = free.min(far - HERO_GAP);
                is_by_hero = true;
            }
        }
        // Перед поворотом скорость сбрасывают заранее, а в нём держат, пока не выедет весь кузов.
        let long = car.long();
        let mut allowed = car.cruise;
        for step in 0..=((sight + long) / 8.0) as i32 {
            let far = step as f32 * 8.0 - long * REAR_AXLE;
            let (track, along) = car.spot(roads, (car.at + far).max(0.0));
            let limit = roads.tracks[track].limit(along);
            allowed = allowed.min((limit * limit + 2.0 * BRAKE * far.max(0.0)).sqrt());
        }
        let free = free.max(0.0);
        allowed = allowed.min((2.0 * BRAKE * free).sqrt());
        let is_leaving = {
            let last = *car.route.back().expect("у машины есть путь");
            roads.tracks[last].next.is_empty() && car.known(roads) - car.at < LEAVING
        };

        let car = &mut self.cars[index];
        if speed < 5.0 {
            car.waited += seconds;
        }
        if is_by_hero {
            // Пока эту машину держит герой, остальные её не ждут.
            car.wanted.clear();
        }
        car.is_pushing = allowed > speed + 1.0;
        car.braking = match allowed < speed - SOFT_BRAKE * seconds || allowed < 3.0 {
            true => BRAKE_SECONDS,
            false => (car.braking - seconds).max(0.0),
        };
        let blink = car.turn_ahead(roads);
        car.blinking = match blink == car.blink {
            true => car.blinking + seconds,
            false => 0.0,
        };
        car.blink = blink;
        car.speed = match allowed < speed {
            true => allowed.max(speed - HARD_BRAKE * seconds),
            false => allowed.min(speed + PUSH * seconds),
        };
        car.at += (car.speed * seconds).min(free);
        if is_leaving {
            car.shown -= seconds / FADE_SECONDS;
        }
        let way = car.stand(roads).1;
        car.turn(way);
        // Сзади оставляем только тот кусок, где ещё задний бампер.
        while car.route.len() > 1 {
            let passed = roads.tracks[car.route[0]].long;
            if car.at - long <= passed {
                break;
            }
            car.at -= passed;
            car.route.pop_front();
        }
        let id = car.id;
        let ahead = self.zones_ahead(roads, index);
        for (zone, owner) in self.owners.iter_mut().enumerate() {
            if *owner == Some(id) && !ahead.iter().any(|near| near.id == zone) {
                *owner = None;
            }
        }
    }
}
