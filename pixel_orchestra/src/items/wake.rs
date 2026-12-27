//! Как разбудить источник: шесть способов, по одному на дорожку. Без ECS.
//!
//! Проиграть нельзя: сделанное не пропадает, и только кольцо удержания медленно убывает.

use bevy::math::{IVec2, Vec2};

use crate::{
    phrases::{PHRASE_STEPS, Phrase, Step},
    synth::bank::Track,
    world::{Chunk, noise::hash},
};

const KNOCKS: u8 = 4;
const JUMPS: u8 = 3;
pub const LIGHTS: usize = 3;
/// Сколько секунд держать кнопку и во сколько раз медленнее кольцо убывает.
const HOLD_SECONDS: f32 = 1.5;
const HOLD_DECAY: f32 = 0.25;

/// Ближе этого герой спугнёт того, кого догоняют.
const SCARE_DISTANCE: f32 = 26.0;
/// На того, кто прячется, надо наступить.
const STEP_DISTANCE: f32 = 10.0;
/// С такого расстояния слышно шорох.
const RUSTLE_DISTANCE: f32 = 88.0;
/// Самый тихий шорох. Громкость растёт как квадрат силы.
const RUSTLE_QUIET: f32 = 0.2;

/// На сколько клеток отскакивает источник.
const JUMP_TILES: std::ops::RangeInclusive<i32> = 2..=4;
/// Во скольких шагах от источника стоят огоньки.
const LIGHT_STEPS: std::ops::RangeInclusive<i32> = 3..=6;
/// Огонёк не выше и не ниже этого: от последнего должно быть видно карточку над источником.
const LIGHT_ROWS: i32 = 3;
const LIGHT_SALT: u32 = 80;

/// Способ разбудить и то, что уже сделано.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Task {
    /// Стукнуть ещё столько раз.
    Knock(u8),
    /// Догнать: столько раз он ещё отскочит.
    Chase(u8),
    /// Прошуршать: найти в траве или ракушках и наступить.
    Rustle,
    /// Держать кнопку: сколько секунд уже набралось.
    Hold(f32),
    /// Собрать огоньки: какие уже собраны.
    Gather([bool; LIGHTS]),
    /// Зажечь одним нажатием.
    Light,
}

impl Task {
    /// Способ следует из дорожки. `at_start` — источник у старта, он просыпается с первого удара.
    fn of(track: Track, at_start: bool) -> Self {
        match track {
            Track::Kick => Self::Knock(if at_start { 1 } else { KNOCKS }),
            Track::Snare => Self::Chase(JUMPS),
            Track::Hat => Self::Rustle,
            Track::Bass => Self::Hold(0.0),
            Track::Lead => Self::Gather([false; LIGHTS]),
            Track::Pad => Self::Light,
        }
    }
}

/// Что герой делает рядом с источником в этом кадре.
#[derive(Debug, Clone, Copy, Default)]
pub struct Input {
    pub distance: f32,
    /// Касается именно этого источника.
    pub touched: bool,
    /// Кнопку действия нажали только что.
    pub pressed: bool,
    /// Кнопка действия нажата.
    pub held: bool,
}

/// Чем источник ответил.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Просто звучит.
    Sing,
    /// Пора отскочить: куда, решает [`landing`].
    JumpAway,
    Wake,
}

/// Источник одного места. Помнится и тогда, когда чанк выгружен.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wake {
    track: Track,
    task: Task,
    is_awake: bool,
    /// Где источник сейчас: он мог отскочить от своего места.
    pub tile: IVec2,
}

impl Wake {
    pub fn new(track: Track, tile: IVec2, at_start: bool) -> Self {
        Self {
            track,
            task: Task::of(track, at_start),
            is_awake: false,
            tile,
        }
    }

    pub fn awake(track: Track, tile: IVec2) -> Self {
        Self {
            is_awake: true,
            ..Self::new(track, tile, true)
        }
    }

    pub fn track(&self) -> Track {
        self.track
    }

    pub fn task(&self) -> Task {
        self.task
    }

    pub fn is_awake(&self) -> bool {
        self.is_awake
    }

    /// Звучит ли источник от одного касания. Спящий беглец и тот, кто прячется, подают голос сами.
    pub fn sings_when_touched(&self) -> bool {
        self.is_awake || !matches!(self.task, Task::Chase(_) | Task::Rustle)
    }

    /// Тянется ли сейчас кольцо удержания.
    pub fn is_held(&self, input: &Input) -> bool {
        !self.is_awake && matches!(self.task, Task::Hold(_)) && input.touched && input.held
    }

    pub fn advance(&mut self, input: &Input, seconds: f32) -> Option<Answer> {
        let pressed = input.touched && input.pressed;
        if self.is_awake {
            return pressed.then_some(Answer::Sing);
        }
        let is_held = self.is_held(input);
        let is_done = match &mut self.task {
            Task::Knock(left) => {
                if pressed {
                    *left = left.saturating_sub(1);
                }
                *left == 0
            }
            Task::Chase(0) => input.touched,
            Task::Chase(left) => {
                if input.distance < SCARE_DISTANCE {
                    *left -= 1;
                    return Some(Answer::JumpAway);
                }
                false
            }
            Task::Rustle => input.distance < STEP_DISTANCE,
            Task::Hold(passed) => {
                let change = if is_held { 1.0 } else { -HOLD_DECAY };
                *passed = (*passed + change * seconds).max(0.0);
                *passed >= HOLD_SECONDS
            }
            // Обычно будит последний огонёк, а касание — если огонькам не нашлось места.
            Task::Gather(lit) => input.touched && !lit.contains(&false),
            Task::Light => pressed,
        };
        if is_done {
            self.is_awake = true;
            return Some(Answer::Wake);
        }
        // Бас вместо этого тянет ноту, пока держат кнопку.
        let answers = pressed && !matches!(self.task, Task::Hold(_));
        answers.then_some(Answer::Sing)
    }

    /// Ждёт ли источник хоть один огонёк.
    pub fn is_waiting_for_any(&self) -> bool {
        (0..LIGHTS).any(|light| self.is_waiting_for(light))
    }

    /// Горит ли ещё этот огонёк.
    pub fn is_waiting_for(&self, light: usize) -> bool {
        matches!(self.task, Task::Gather(lit) if !self.is_awake && !lit[light])
    }

    /// Собирает огонёк. Возвращает `true`, если он был последним и источник проснулся.
    pub fn gather(&mut self, light: usize) -> bool {
        let Task::Gather(lit) = &mut self.task else {
            return false;
        };
        lit[light] = true;
        let wakes = !self.is_awake && !lit.contains(&false);
        self.is_awake |= wakes;
        wakes
    }

    /// Для этих огоньков места не нашлось: ждать их не нужно.
    pub fn expect_lights(&mut self, count: usize) {
        if let Task::Gather(lit) = &mut self.task {
            lit.iter_mut().skip(count).for_each(|lit| *lit = true);
        }
    }

    /// Какая часть кольца набралась, от 0 до 1.
    pub fn ring(&self) -> f32 {
        match self.task {
            Task::Hold(passed) => (passed / HOLD_SECONDS).min(1.0),
            _ => 0.0,
        }
    }

    /// С какой силой слышен шорох на этом расстоянии: чем ближе, тем громче.
    pub fn rustle(&self, distance: f32) -> Option<f32> {
        let is_hiding = !self.is_awake && self.task == Task::Rustle;
        let near = 1.0 - distance / RUSTLE_DISTANCE;
        (is_hiding && near > 0.0).then_some(RUSTLE_QUIET + (1.0 - RUSTLE_QUIET) * near)
    }
}

/// Дерево ниже на экране закрыло бы то, что стоит на этом тайле. Край чанка считается закрытым.
fn is_covered(chunk: &Chunk, local: IVec2) -> bool {
    (-1..=1).any(|x| {
        [-1, -2].into_iter().any(|y| {
            let cell = chunk.cell(local + IVec2::new(x, y));
            cell.is_none_or(|cell| cell.object.is_some_and(|object| object.is_tall()))
        })
    })
}

/// Оставляет открытые места, а если их меньше, чем нужно, — все.
fn prefer_open(chunk: &Chunk, tiles: Vec<IVec2>, needed: usize) -> Vec<IVec2> {
    let open = tiles.iter().copied();
    let open: Vec<_> = open.filter(|local| !is_covered(chunk, *local)).collect();
    if open.len() < needed { tiles } else { open }
}

/// Куда отскочить: подальше от героя, туда, куда он сможет дойти. Всё в тайлах внутри чанка.
/// `is_free` — не занят ли тайл другим источником.
pub fn landing(
    chunk: &Chunk,
    from: IVec2,
    hero: Vec2,
    is_free: impl Fn(IVec2) -> bool,
) -> Option<IVec2> {
    let reached = chunk.reachable_from(from).into_iter();
    let tiles = reached
        .filter(|local| JUMP_TILES.contains(&(*local - from).abs().max_element()))
        .filter(|local| is_free(*local))
        .collect();
    let away = |local: &IVec2| (local.as_vec2() + 0.5).distance_squared(hero);
    prefer_open(chunk, tiles, 1)
        .into_iter()
        .max_by(|a, b| away(a).total_cmp(&away(b)))
}

/// Где стоят огоньки источника: в нескольких шагах от него и подальше друг от друга.
/// Зависит только от чанка, поэтому после возвращения чанка они на тех же местах.
/// `home` — место источника внутри чанка, `tile` — оно же в мире.
pub fn lights(
    chunk: &Chunk,
    home: IVec2,
    tile: IVec2,
    is_free: impl Fn(IVec2) -> bool,
) -> Vec<IVec2> {
    let mut tiles: Vec<_> = chunk
        .steps_from(home)
        .into_iter()
        .filter(|(local, steps)| LIGHT_STEPS.contains(steps) && is_free(*local))
        .map(|(local, _)| local)
        .collect();
    // На узкой косе места рядом может не хватить, тогда годятся и дальние ряды.
    let is_near = |local: &IVec2| (local.y - home.y).abs() <= LIGHT_ROWS;
    if tiles.iter().filter(|local| is_near(local)).count() >= LIGHTS {
        tiles.retain(is_near);
    }
    let tiles = prefer_open(chunk, tiles, LIGHTS);
    if tiles.is_empty() {
        return tiles;
    }
    let mut chosen = vec![tiles[hash(0, LIGHT_SALT, tile) as usize % tiles.len()]];
    while chosen.len() < LIGHTS {
        let apart = |local: &IVec2| {
            let distances = chosen.iter().map(|other| (*local - other).length_squared());
            distances.min().unwrap_or(0)
        };
        let next = tiles.iter().copied().max_by_key(apart);
        let Some(next) = next.filter(|local| !chosen.contains(local)) else {
            break;
        };
        chosen.push(next);
    }
    chosen
}

/// Треть нот фразы: через сколько шагов от начала трети звучит каждая.
pub fn third(phrase: &Phrase, part: usize) -> Vec<(usize, Step)> {
    let filled: Vec<_> = (0..PHRASE_STEPS)
        .filter(|step| phrase.steps[*step].keys != 0)
        .collect();
    let edge = |part: usize| filled.len() * part / LIGHTS;
    let steps = &filled[edge(part)..edge(part + 1)];
    let first = steps.first().copied().unwrap_or(0);
    let notes = steps.iter().map(|step| (step - first, phrase.steps[*step]));
    notes.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        phrases::Phrases,
        synth::SOURCES,
        synth::Source,
        world::{CHUNK_SIZE, ItemSpot, TILE_SIZE, drawn_map::meadow, reachable},
    };
    use std::collections::HashSet;

    const FRAME: f32 = 0.02;
    const FAR: Input = Input {
        distance: 500.0,
        touched: false,
        pressed: false,
        held: false,
    };
    const NEAR: Input = Input {
        distance: 11.0,
        touched: true,
        ..FAR
    };
    const PRESS: Input = Input {
        pressed: true,
        held: true,
        ..NEAR
    };
    const HOLD: Input = Input {
        pressed: false,
        ..PRESS
    };

    fn asleep(track: Track) -> Wake {
        Wake::new(track, IVec2::ZERO, false)
    }

    /// Сколько кадров подряд надо так делать, чтобы источник проснулся.
    fn frames_until_awake(wake: &mut Wake, input: Input) -> Option<usize> {
        (1..1000).find(|_| wake.advance(&input, FRAME) == Some(Answer::Wake))
    }

    #[test]
    fn four_uneven_knocks_wake_the_stump() {
        let mut wake = asleep(Track::Kick);
        for pause in [0, 40, 3] {
            assert_eq!(wake.advance(&PRESS, FRAME), Some(Answer::Sing));
            // Держать кнопку и уходить — не удары, но и сделанное не пропадает.
            for _ in 0..pause {
                assert_eq!(wake.advance(&HOLD, FRAME), None);
                assert_eq!(wake.advance(&FAR, FRAME), None);
            }
        }
        assert_eq!(wake.task(), Task::Knock(1));
        assert_eq!(wake.advance(&PRESS, FRAME), Some(Answer::Wake));
        assert_eq!(wake.advance(&PRESS, FRAME), Some(Answer::Sing));
        let mut first = Wake::new(Track::Kick, IVec2::ZERO, true);
        assert_eq!(first.advance(&PRESS, FRAME), Some(Answer::Wake));
    }

    #[test]
    fn third_jump_is_the_last_and_then_it_waits() {
        let mut wake = asleep(Track::Snare);
        assert_eq!(wake.advance(&FAR, FRAME), None);
        let close = Input {
            distance: SCARE_DISTANCE - 1.0,
            ..FAR
        };
        for _ in 0..JUMPS {
            assert_eq!(wake.advance(&close, FRAME), Some(Answer::JumpAway));
            assert_eq!(wake.advance(&FAR, FRAME), None);
        }
        assert_eq!(wake.advance(&close, FRAME), None);
        assert_eq!(wake.advance(&NEAR, FRAME), Some(Answer::Wake));
    }

    #[test]
    fn rustle_grows_louder_until_the_hero_steps_on_it() {
        let mut wake = asleep(Track::Hat);
        assert_eq!(wake.rustle(RUSTLE_DISTANCE + 1.0), None);
        let loud: Vec<_> = [80.0, 50.0, 20.0]
            .map(|distance| wake.rustle(distance).unwrap())
            .into();
        assert!(loud.is_sorted() && loud[2] <= 1.0, "{loud:?}");
        assert_eq!(wake.advance(&NEAR, FRAME), None);
        let on_it = Input {
            distance: 4.0,
            ..NEAR
        };
        assert_eq!(wake.advance(&on_it, FRAME), Some(Answer::Wake));
        assert_eq!(wake.rustle(4.0), None);
    }

    #[test]
    fn interrupted_hold_fades_slowly_and_still_wakes() {
        let whole = frames_until_awake(&mut asleep(Track::Bass), HOLD).unwrap();
        assert!((whole as f32 * FRAME - HOLD_SECONDS).abs() < 2.0 * FRAME);

        let mut wake = asleep(Track::Bass);
        (0..50).for_each(|_| assert_eq!(wake.advance(&HOLD, FRAME), None));
        let ring = wake.ring();
        (0..25).for_each(|_| assert_eq!(wake.advance(&NEAR, FRAME), None));
        assert!(wake.ring() < ring && wake.ring() > ring * 0.7);
        assert!(frames_until_awake(&mut wake, HOLD).unwrap() < whole);

        // Короткие нажатия с такими же паузами тоже ведут к цели.
        let mut wake = asleep(Track::Bass);
        let awake = (0..1000).any(|frame| {
            let input = if frame / 10 % 2 == 0 { HOLD } else { NEAR };
            wake.advance(&input, FRAME) == Some(Answer::Wake)
        });
        assert!(awake);
        let mut left = asleep(Track::Bass);
        (0..5000).for_each(|_| assert_eq!(left.advance(&FAR, FRAME), None));
        assert_eq!(left.ring(), 0.0);
    }

    #[test]
    fn lights_are_gathered_in_any_order_and_stay_gathered() {
        for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0]] {
            let mut wake = asleep(Track::Lead);
            assert!(!wake.gather(order[0]));
            assert!(!wake.gather(order[0]), "один огонёк дважды не считается");
            assert_eq!(wake.advance(&FAR, 60.0), None);
            assert!(!wake.is_waiting_for(order[0]) && wake.is_waiting_for(order[1]));
            assert!(!wake.gather(order[1]));
            assert_eq!(wake.advance(&PRESS, FRAME), Some(Answer::Sing));
            assert!(wake.gather(order[2]) && wake.is_awake());
            assert!(!wake.gather(order[2]));
        }
        let mut crowded = asleep(Track::Lead);
        crowded.expect_lights(0);
        assert_eq!(crowded.advance(&NEAR, FRAME), Some(Answer::Wake));
    }

    #[test]
    fn lantern_is_lit_with_one_press() {
        let mut wake = asleep(Track::Pad);
        assert_eq!(wake.advance(&HOLD, FRAME), None);
        assert_eq!(wake.advance(&PRESS, FRAME), Some(Answer::Wake));
    }

    #[test]
    fn three_thirds_make_the_whole_phrase() {
        for phrase in Phrases::built_in().of(Track::Lead) {
            let filled = phrase.steps.iter().filter(|step| step.keys != 0);
            let thirds: Vec<_> = (0..LIGHTS).map(|part| third(phrase, part)).collect();
            assert!(thirds.iter().all(|notes| notes[0].0 == 0));
            let notes = thirds.iter().flatten().map(|(_, step)| step);
            assert!(notes.eq(filled));
        }
        assert!(third(&Phrase::default(), 1).is_empty());
    }

    /// Все прыжки и огоньки с каждого свободного тайла луга: герой гонится с каждой из четырёх сторон.
    #[test]
    fn jumps_and_lights_never_leave_the_reachable_ground() {
        let map = meadow(2);
        let reached: HashSet<IVec2> = reachable(&map);
        let sources = ["snare", "synth"].map(|id| Source::find(id).unwrap());
        let near = map
            .chunks()
            .filter(|(coord, _)| coord.abs().max_element() <= 1);
        for (coord, chunk) in near {
            let origin = coord * CHUNK_SIZE;
            let is_free = |local: IVec2| !chunk.is_taken(origin + local);
            let open = chunk
                .cells()
                .map(|(local, _)| origin + local)
                .filter(|tile| reached.contains(tile));
            for tile in open {
                for source in sources {
                    let spot = ItemSpot {
                        tile,
                        source,
                        phrase: 0,
                    };
                    let home = spot.tile - origin;
                    let place = format!("{spot:?}");
                    match SOURCES[spot.source].track() {
                        Track::Snare => {
                            for side in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
                                let mut from = home;
                                for _ in 0..JUMPS {
                                    let hero =
                                        from.as_vec2() + 0.5 + side * SCARE_DISTANCE / TILE_SIZE;
                                    let to = landing(chunk, from, hero, is_free);
                                    let to = to.unwrap_or_else(|| panic!("{place}: некуда"));
                                    assert!(reached.contains(&(origin + to)), "{place}");
                                    let far = (to - from).abs().max_element();
                                    assert!(JUMP_TILES.contains(&far), "{place}");
                                    from = to;
                                }
                            }
                        }
                        Track::Lead => {
                            let lights = lights(chunk, home, spot.tile, is_free);
                            assert_eq!(lights.len(), LIGHTS, "{place}");
                            let steps = chunk.steps_from(home);
                            for (index, light) in lights.iter().enumerate() {
                                assert!(!lights[..index].contains(light), "{place}");
                                assert!(reached.contains(&(origin + *light)), "{place}");
                                let far = steps.iter().find(|(local, _)| local == light);
                                assert!(LIGHT_STEPS.contains(&far.unwrap().1), "{place}");
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}
