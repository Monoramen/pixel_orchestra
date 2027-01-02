//! Задания прогулки: какие клетки видны на панели, где они лежат и что меняет нажатие.
//! Ноты правятся прямо в `Song`. Без рендера и звука.

use bevy::math::{IRect, IVec2};
use synth_engine::ParamId;

use super::story::{Concert, Place, Variant, Walk, wood};
use crate::{
    phrases::{Step, chord},
    song::{Heard, Song, TRACKS, rung_key},
    state::GameState,
    synth::bank::Track,
    ui::{contains, nearest, rect},
};

/// Панель у нижнего края окна.
pub const PANEL: IRect = rect(10, 92, 300, 86);
/// Середина строки с подсказкой.
pub const HINT: IVec2 = IVec2::new(160, 169);
pub const TITLE: IVec2 = IVec2::new(17, 98);
/// Подпись перед пропущенными местами.
pub const MISSED: IVec2 = IVec2::new(17, 159);

const LEAD: usize = Track::Lead as usize;
const PAD: usize = Track::Pad as usize;
const BASS: usize = Track::Bass as usize;
/// Струна и длина в шагах: толстая и тонкая, короткая и длинная.
pub const STRINGS: [(u8, u8); 4] = [(36, 2), (36, 4), (43, 2), (43, 4)];
/// Скобы резонатора: начала первой и третьей долей.
pub const CLAMPS: [usize; 2] = [0, 8];
/// Цветы: до, ми, соль.
pub const FLOWERS: [u8; 3] = [60, 64, 67];
const FLOWER_LENGTH: u8 = 8;
/// Яркость бутона в герцах. Средняя — исходная.
const BRIGHTNESS: [f32; 3] = [400.0, 800.0, 2_400.0];
/// Высоты мелодии: до, ре, ми, соль, ля.
pub const HEIGHTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Удар в этом шаге, а у дятла — огонь этой доли.
    Step(usize),
    /// Что натянуто от скобы: `None` — ничего, иначе место в `STRINGS`.
    String(usize, Option<usize>),
    /// Клетка мелодии.
    Note {
        rung: usize,
        step: usize,
    },
    Flower(usize),
    /// Послушать цветы по одному или вместе.
    Compare(bool),
    Bright(usize),
    /// Стекло или дерево.
    Timbre(bool),
    Variant(Variant),
    /// Спрятать группу окон и вернуть.
    Mute(usize),
    Concert,
    /// Послушать открытку.
    Replay,
    /// Только партия этого места.
    Solo,
    /// Сетка или прибор на этой дорожке.
    Tools,
    /// Пропущенное место.
    Try(Place),
    Close,
}

/// Что надо сделать после нажатия.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reply {
    pub heard: Option<Heard>,
    /// Клавиши звука цветника и на сколько секунд позже каждая.
    pub tune: Vec<(u8, f64)>,
    /// Музыка должна играть.
    pub play: bool,
    pub go: Option<GameState>,
    /// Начать концерт с начала круга.
    pub concert: bool,
    pub replay: bool,
}

pub fn note(keys: &[u8], length: u8, loud: bool) -> Step {
    Step {
        keys: chord(keys),
        length,
        loud,
    }
}

/// Шаги, которые можно поставить на этом месте.
pub fn steps(place: Place) -> &'static [usize] {
    match place {
        Place::Gate | Place::Arch => &[0, 4, 8, 12],
        Place::Ring => &[0, 2, 4, 6, 8, 10, 12, 14],
        Place::Palace => &[12, 13, 14, 15],
        Place::Alley | Place::Garden => &[],
    }
}

fn is_solo_useful(place: Place, song: &Song) -> bool {
    let others = (0..TRACKS).filter(|track| *track != place.track().index());
    matches!(place, Place::Ring | Place::Alley)
        && others.into_iter().any(|track| !song.is_track_empty(track))
}

/// Всё, что можно нажать на открытой панели.
pub fn targets(place: Place, walk: &Walk, song: &Song) -> Vec<Target> {
    let mut targets = vec![Target::Close];
    match place {
        Place::Arch if walk.is_done(place) => {
            targets.extend([false, true].map(Target::Timbre));
            targets.push(Target::Tools);
            let rungs = 0..HEIGHTS;
            targets.extend(
                rungs.flat_map(|rung| (0..16).map(move |step| Target::Note { rung, step })),
            );
        }
        Place::Alley => {
            for clamp in 0..CLAMPS.len() {
                let options = [None].into_iter().chain((0..STRINGS.len()).map(Some));
                targets.extend(options.map(|string| Target::String(clamp, string)));
            }
        }
        Place::Garden => {
            targets.extend((0..FLOWERS.len()).map(Target::Flower));
            targets.extend([false, true].map(Target::Compare));
            targets.extend((0..BRIGHTNESS.len()).map(Target::Bright));
            targets.push(Target::Tools);
        }
        _ => targets.extend(steps(place).iter().copied().map(Target::Step)),
    }
    if place == Place::Palace {
        targets.extend([Variant::A, Variant::B].map(Target::Variant));
        targets.extend((0..TRACKS).map(Target::Mute));
        targets.push(Target::Concert);
        if walk.has_card {
            targets.extend([Target::Replay, Target::Tools]);
        }
    }
    if is_solo_useful(place, song) {
        targets.push(Target::Solo);
    }
    targets.extend(walk.missed(place).map(Target::Try));
    targets
}

impl Target {
    pub fn rect(self, place: Place, walk: &Walk) -> IRect {
        match self {
            Self::Close => rect(294, 96, 12, 11),
            Self::Solo => rect(226, 96, 64, 11),
            Self::Tools if place == Place::Arch => rect(14, 142, 40, 13),
            Self::Tools if place == Place::Palace => rect(236, 141, 68, 12),
            Self::Tools => rect(236, 141, 66, 13),
            Self::Step(step) => match place {
                Place::Gate | Place::Arch => rect(72 + step as i32 * 11, 118, 40, 34),
                Place::Ring => rect(41 + step as i32 * 15, 134, 26, 20),
                _ => rect(146 + (step as i32 - 12) * 20, 113, 18, 20),
            },
            Self::String(clamp, string) => {
                let column = string.map_or(0, |string| string as i32 + 1);
                rect(54 + column * 49, 114 + clamp as i32 * 21, 46, 18)
            }
            Self::Note { rung, step } => {
                let x = 60 + step as i32 * 15 + step as i32 / 4 * 2;
                rect(x, 111 + (HEIGHTS - 1 - rung) as i32 * 9, 14, 8)
            }
            Self::Flower(flower) => rect(18 + flower as i32 * 42, 113, 38, 41),
            Self::Compare(together) => rect(152, 121 + i32::from(together) * 17, 74, 14),
            Self::Bright(level) => rect(236 + level as i32 * 23, 121, 20, 16),
            Self::Timbre(is_wood) => rect(14, 112 + i32::from(is_wood) * 15, 40, 13),
            Self::Variant(variant) => rect(15 + variant as i32 * 63, 111, 60, 43),
            Self::Mute(track) => rect(146 + track as i32 * 13, 141, 12, 12),
            Self::Concert => rect(236, 111, 68, 14),
            Self::Replay => rect(236, 127, 68, 12),
            Self::Try(missed) => {
                let index = walk.missed(place).position(|one| one == missed);
                rect(92 + index.unwrap_or(0) as i32 * 42, 156, 40, 10)
            }
        }
    }
}

pub fn target_at(point: IVec2, place: Place, walk: &Walk, song: &Song) -> Option<Target> {
    let mut targets = targets(place, walk, song).into_iter();
    targets.find(|target| contains(target.rect(place, walk), point))
}

/// Соседняя клетка в сторону `way`, ось Y вниз.
pub fn neighbor(from: Target, way: IVec2, place: Place, walk: &Walk, song: &Song) -> Target {
    let targets = targets(place, walk, song).into_iter();
    let places = targets.map(|target| (target, target.rect(place, walk)));
    nearest(from.rect(place, walk), way, places).unwrap_or(from)
}

/// С какой клетки начать.
pub fn first(place: Place, walk: &Walk) -> Target {
    match place {
        Place::Gate => Target::Step(0),
        Place::Ring => Target::Step(2),
        Place::Alley => Target::String(0, Some(0)),
        Place::Arch if walk.is_done(place) => Target::Note { rung: 0, step: 4 },
        // Первая доля занята дятлом, но подсказывать это рано.
        Place::Arch => Target::Step(0),
        Place::Garden => Target::Flower(0),
        Place::Palace => Target::Concert,
    }
}

/// Какая струна натянута от скобы. `Err` — там нота, которую скоба показать не умеет.
pub fn string_of(song: &Song, clamp: usize) -> Result<Option<usize>, ()> {
    let step = song.step(BASS, CLAMPS[clamp]);
    if step.keys == 0 {
        return Ok(None);
    }
    let mut strings = STRINGS.iter();
    let found = strings.position(|(key, length)| *step == note(&[*key], *length, true));
    found.map(Some).ok_or(())
}

pub fn has_flower(song: &Song, flower: usize) -> bool {
    song.step(PAD, 0).keys >> FLOWERS[flower] & 1 == 1
}

/// Ближайшее из трёх положений бутона.
pub fn brightness(song: &Song) -> usize {
    let kit = song.kit(PAD);
    let now = kit.params[ParamId::Cutoff.index()];
    let far = |level: &usize| (cutoff(song, *level) - now).abs();
    let mut levels: Vec<_> = (0..BRIGHTNESS.len()).collect();
    levels.sort_by(|a, b| far(a).total_cmp(&far(b)));
    levels[0]
}

fn cutoff(song: &Song, level: usize) -> f32 {
    let info = ParamId::Cutoff.info(song.kit(PAD).machine);
    info.to_position(BRIGHTNESS[level])
}

/// Что звучит, когда рамка встала на клетку: струну и цветок можно послушать до выбора.
pub fn listen(target: Target) -> Option<Heard> {
    let (track, key) = match target {
        Target::String(_, Some(string)) => (BASS, STRINGS[string].0),
        Target::Flower(flower) => (PAD, FLOWERS[flower]),
        _ => return None,
    };
    Some(Heard {
        track,
        keys: chord(&[key]),
        loud: false,
    })
}

/// Ставит удар или убирает его. Возвращает новый удар.
pub fn toggle_hit(place: Place, step: usize, song: &mut Song) -> Option<Heard> {
    let track = place.track().index();
    song.open(place.sound());
    song.remember();
    let is_new = !song.has(track, step);
    let loud = place != Place::Ring;
    let value = if is_new {
        note(place.track().home_keys(), 1, loud)
    } else {
        Step::default()
    };
    song.set_step(track, step, value);
    is_new.then(|| Heard {
        loud,
        ..Heard::track(track)
    })
}

/// Открывает задание: звук места сразу можно послушать.
pub fn open(place: Place, walk: &mut Walk, song: &mut Song) -> Reply {
    song.open(place.sound());
    walk.panel = Some(place);
    walk.solo = false;
    walk.muted = [false; TRACKS];
    walk.focus = first(place, walk);
    walk.touch();
    Reply {
        // Дятлу нужны часы, даже если своей музыки ещё нет.
        play: place == Place::Arch || !song.is_empty(),
        ..Reply::default()
    }
}

pub fn close(walk: &mut Walk) {
    walk.panel = None;
    walk.solo = false;
    walk.muted = [false; TRACKS];
    walk.touch();
}

pub fn press(target: Target, walk: &mut Walk, song: &mut Song) -> Reply {
    let Some(place) = walk.panel else {
        return Reply::default();
    };
    walk.touch();
    let mut reply = Reply::default();
    match target {
        Target::Step(step) if place == Place::Arch => {
            walk.switch_lamp(step / 4);
            reply.play = true;
        }
        Target::Step(step) => {
            reply.heard = toggle_hit(place, step, song);
            reply.play = true;
            if place == Place::Palace {
                walk.variant = Variant::B;
            }
        }
        Target::String(clamp, string) => match string_of(song, clamp) {
            // Такую ноту сделали в сетке: там её и менять.
            Err(()) => {
                reply.go = Some(GameState::Sequencer);
            }
            Ok(now) if now != string => {
                song.remember();
                let value = string.map_or(Step::default(), |string| {
                    let (key, length) = STRINGS[string];
                    note(&[key], length, true)
                });
                song.set_step(BASS, CLAMPS[clamp], value);
                reply.play = true;
            }
            Ok(_) => {}
        },
        Target::Note { rung, step } => {
            let has = song.visible_note(LEAD, rung, step).is_some();
            if has {
                song.remove_note(LEAD, rung, step);
            } else {
                song.add_note(LEAD, rung, step);
                reply.heard = Some(Heard {
                    track: LEAD,
                    keys: chord(&[rung_key(LEAD, rung)]),
                    loud: true,
                });
            }
            reply.play = true;
        }
        Target::Flower(flower) => {
            song.remember();
            let mut step = *song.step(PAD, 0);
            if step.keys == 0 {
                step = note(&[], FLOWER_LENGTH, false);
            }
            step.keys ^= 1 << FLOWERS[flower];
            song.set_step(
                PAD,
                0,
                if step.keys == 0 {
                    Step::default()
                } else {
                    step
                },
            );
            reply.play = true;
        }
        Target::Compare(together) => {
            let mut open: Vec<_> = (0..FLOWERS.len())
                .filter(|flower| has_flower(song, *flower))
                .collect();
            if open.is_empty() {
                open = vec![0, 1, 2];
            }
            let late = |index: usize| if together { 0.0 } else { index as f64 * 0.5 };
            let tune = open.into_iter().enumerate();
            reply.tune = tune
                .map(|(index, flower)| (FLOWERS[flower], late(index)))
                .collect();
        }
        Target::Bright(level) => {
            song.turn(PAD, ParamId::Cutoff, cutoff(song, level));
            song.finish_turn();
            reply.heard = Some(Heard::track(PAD));
        }
        Target::Timbre(is_wood) => {
            song.put_sound(if is_wood { wood() } else { place.sound() });
            reply.heard = Some(Heard::track(LEAD));
        }
        Target::Variant(variant) => {
            walk.variant = variant;
            reply.play = true;
        }
        Target::Mute(track) => walk.muted[track] = !walk.muted[track],
        Target::Solo => walk.solo = !walk.solo,
        Target::Concert if Concert::new(song, false).is_some() => reply.concert = true,
        // Играть нечего: первый удар ставит сам игрок.
        Target::Concert => return open(Place::Gate, walk, song),
        Target::Replay => reply.replay = true,
        Target::Tools => {
            reply.go = Some(match place {
                Place::Garden => GameState::Groovebox,
                _ => GameState::Sequencer,
            });
        }
        Target::Try(missed) => return open(missed, walk, song),
        Target::Close => {
            close(walk);
            reply.play = !song.is_empty();
        }
    }
    reply
}

/// Что показать примером, когда не получается. Нажать его должен сам игрок.
pub fn example(place: Place) -> Option<Target> {
    Some(match place {
        Place::Gate => Target::Step(0),
        Place::Ring => Target::Step(2),
        Place::Alley => Target::String(0, Some(1)),
        Place::Arch => Target::Step(4),
        Place::Garden => Target::Flower(1),
        Place::Palace => Target::Concert,
    })
}
