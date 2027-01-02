//! Партия электропиано. Аккорды строит `music_theory`, а здесь они ложатся под две руки:
//! бас слева, справа плавно связанные голоса и короткая мелодия из звуков аккорда. Без ECS.

use music_theory::{Pitch, build_progression};

use crate::phrases::PHRASE_STEPS;

/// Тоники: «до» и «ля» первой октавы и ниже, чтобы местность леса и сетка звучали в лад.
const C: u8 = 60;
const A: u8 = 57;

/// Обороты из `music_theory::PROGRESSION_DEFINITIONS` и их тоники, по порядку.
const PROGRAM: [(u8, &str); 13] = [
    (C, "ii-V-I (Extended)"),
    (C, "Royal Road (Extended)"),
    (C, "Circle of Fifths (7ths)"),
    (A, "Autumn Leaves"),
    (A, "Minor Line Cliche"),
    (C, "Turnaround (iii)"),
    (C, "Jazz Blues"),
    (C, "Backdoor Progression (IV)"),
    (C, "Lady Bird"),
    (C, "Turnaround (Tritone Substitution)"),
    (C, "Tadd Dameron Turnaround"),
    (C, "Chromatic Descent to I"),
    (C, "ii-V-I (Extended)"),
];

/// Самая низкая нота левой руки.
const BASS: u8 = 36;
/// Где правая рука ставит нижний голос и выше чего не поднимается.
const LOWEST_VOICE: std::ops::Range<u8> = 52..64;
const HIGHEST_VOICE: u8 = 77;
/// Больше голосов в правой руке звучит густо.
const VOICES: usize = 4;
/// Аккорд берётся не разом: столько секунд между соседними голосами.
const STRUM: f64 = 0.012;

/// Мелодия в такте с одним аккордом: шаг и голос правой руки, октавой выше. Рисунки сменяются по кругу.
const TUNES: [&[(usize, usize)]; 4] = [
    &[(8, 2), (10, 1), (12, 0)],
    &[(4, 0), (8, 1), (12, 2), (14, 1)],
    &[(6, 2), (12, 1)],
    &[(4, 1), (8, 0), (10, 1), (12, 2)],
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub bass: u8,
    /// Правая рука, снизу вверх.
    pub voices: Vec<u8>,
    /// С какого шага такта и сколько шагов.
    pub start: usize,
    pub steps: usize,
}

/// Нажатие клавиши.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strike {
    pub key: u8,
    pub velocity: f32,
    /// На сколько секунд позже начала шага.
    pub delay: f64,
}

/// Вся последовательность по тактам.
pub struct Score {
    bars: Vec<Vec<Chord>>,
}

impl Score {
    pub fn new() -> Self {
        let mut bars: Vec<Vec<Chord>> = Vec::new();
        let mut voices = vec![55, 60, 64];
        for (tonic, name) in PROGRAM {
            let chords = build_progression(Pitch::new(tonic), name);
            let chords = chords.unwrap_or_else(|| panic!("нет оборота {name}"));
            // Каждый оборот занимает целое число тактов, это проверяют тесты `music_theory`.
            let mut place = PHRASE_STEPS;
            for chord in chords {
                if place == PHRASE_STEPS {
                    bars.push(Vec::new());
                    place = 0;
                }
                let steps =
                    PHRASE_STEPS * chord.bars.numerator as usize / chord.bars.denominator as usize;
                let root = tonic + chord.chord.root_semitones;
                let keys: Vec<_> = chord.pitches.iter().map(|pitch| pitch.midi).collect();
                voices = lead(&voices, &right_hand(root, &keys));
                bars.last_mut().expect("такт уже начат").push(Chord {
                    bass: BASS + keys[0] % 12,
                    voices: voices.clone(),
                    start: place,
                    steps,
                });
                place += steps;
            }
        }
        Self { bars }
    }

    /// Сколько тактов до повтора.
    pub fn len(&self) -> usize {
        self.bars.len()
    }

    /// Аккорд, который звучит в этом шаге. Последовательность идёт по кругу.
    pub fn chord(&self, bar: usize, step: usize) -> &Chord {
        let chords = &self.bars[bar % self.bars.len()];
        let sounding = chords.iter().rfind(|chord| chord.start <= step);
        sounding.expect("такт начинается с аккорда")
    }

    /// Клавиши, которые нажимают в этом шаге, без повторов.
    pub fn strikes(&self, bar: usize, step: usize) -> Vec<Strike> {
        let chord = self.chord(bar, step);
        let place = step - chord.start;
        let is_long = chord.steps == PHRASE_STEPS;
        let mut strikes: Vec<Strike> = Vec::new();
        let mut strike = |key, velocity, delay| {
            if strikes.iter().all(|strike| strike.key != key) {
                strikes.push(Strike {
                    key,
                    velocity,
                    delay,
                });
            }
        };
        let strum = |index: usize| (index + 1) as f64 * STRUM;
        if place == 0 {
            strike(chord.bass, 0.78, 0.0);
            for (index, key) in chord.voices.iter().enumerate() {
                strike(*key, 0.66, strum(index));
            }
        }
        let tune: &[_] = if is_long {
            TUNES[bar % TUNES.len()]
        } else {
            &[(4, 2)]
        };
        for (at, voice) in tune {
            if *at == place {
                let key = chord.voices[voice % chord.voices.len()] + 12;
                strike(key, if at % 8 == 0 { 0.85 } else { 0.7 }, 0.0);
            }
        }
        // Тихий повтор аккорда мимо доли и бас перед концом такта.
        if is_long && place == if bar.is_multiple_of(2) { 6 } else { 10 } {
            for (index, key) in chord.voices.iter().enumerate() {
                strike(*key, 0.48, strum(index));
            }
        }
        if is_long && place == 11 {
            strike(chord.bass, 0.55, 0.0);
        }
        strikes
    }
}

/// Высоты правой руки без октавы. Бас и основной тон играет левая, но трезвучию без него пусто.
fn right_hand(root: u8, keys: &[u8]) -> Vec<u8> {
    let mut classes: Vec<_> = keys.iter().map(|key| key % 12).collect();
    if classes.len() > 3 {
        classes.remove(0);
    }
    let third = (root + 4) % 12;
    // Лишней становится сначала квинта, а потом кварта, которая спорит с большой терцией.
    for (interval, is_extra) in [(7, true), (5, classes.contains(&third))] {
        if classes.len() > VOICES && is_extra {
            classes.retain(|class| *class != (root + interval) % 12);
        }
    }
    classes.sort_unstable();
    classes.dedup();
    classes.truncate(VOICES);
    classes
}

/// Ставит аккорд так, чтобы голоса сдвинулись как можно меньше.
pub(crate) fn lead(before: &[u8], classes: &[u8]) -> Vec<u8> {
    let place = |first: usize| {
        let class = |index: usize| classes[(first + index) % classes.len()];
        let lowest = LOWEST_VOICE.start + (class(0) + 12 - LOWEST_VOICE.start % 12) % 12;
        let mut keys = vec![lowest];
        for index in 1..classes.len() {
            let below = keys[index - 1];
            keys.push(below + (class(index) + 12 - below % 12) % 12);
        }
        keys
    };
    let distance = |keys: &Vec<u8>| -> u32 {
        let nearest = |key: &u8| before.iter().map(|old| u32::from(old.abs_diff(*key))).min();
        // Середина тянет к себе, иначе аккорды понемногу уползли бы к краю.
        let middle = keys
            .iter()
            .map(|key| u32::from(key.abs_diff(64)))
            .sum::<u32>();
        keys.iter().filter_map(nearest).sum::<u32>() * 4 + middle
    };
    let places = (0..classes.len()).map(place);
    let fits = places.filter(|keys| keys.last().is_some_and(|top| *top <= HIGHEST_VOICE));
    fits.min_by_key(distance)
        .expect("в октаве есть место аккорду")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_is_long_and_every_bar_is_full() {
        let score = Score::new();
        println!("{} тактов", score.len());
        assert!(score.len() >= 64);
        for (number, bar) in score.bars.iter().enumerate() {
            let mut place = 0;
            for chord in bar {
                assert_eq!(chord.start, place, "такт {number}");
                place += chord.steps;
            }
            assert_eq!(place, PHRASE_STEPS, "такт {number}");
        }
    }

    #[test]
    fn hands_keep_their_places_and_voices_move_little() {
        let score = Score::new();
        let chords: Vec<_> = score.bars.iter().flatten().collect();
        for chord in &chords {
            assert!((BASS..BASS + 12).contains(&chord.bass));
            assert!((2..=VOICES).contains(&chord.voices.len()), "{chord:?}");
            assert!(chord.voices.is_sorted_by(|low, high| low < high));
            assert!(LOWEST_VOICE.contains(&chord.voices[0]));
            assert!(chord.voices.iter().all(|key| *key <= HIGHEST_VOICE));
        }
        for pair in chords.windows(2) {
            let top = |chord: &Chord| *chord.voices.last().unwrap();
            assert!(top(pair[0]).abs_diff(top(pair[1])) <= 7, "{pair:?}");
        }
    }

    #[test]
    fn known_chords_have_known_notes() {
        let score = Score::new();
        // Dm9, G13, Cmaj9: терция, септима и верхние ступени справа, основной тон слева.
        let classes = |bar: usize| {
            let chord = score.chord(bar, 0);
            let mut classes: Vec<_> = chord.voices.iter().map(|key| key % 12).collect();
            classes.sort_unstable();
            (chord.bass % 12, classes)
        };
        assert_eq!(classes(0), (2, vec![0, 4, 5, 9]));
        assert_eq!(classes(1), (7, vec![4, 5, 9, 11]));
        assert_eq!(classes(2), (0, vec![2, 4, 7, 11]));
    }

    /// Восемь голосов движка: больше нот под одной педалью отбирали бы голоса друг у друга.
    #[test]
    fn one_pedal_never_needs_more_than_eight_voices() {
        let score = Score::new();
        for bar in 0..score.len() {
            for chord in &score.bars[bar] {
                let steps = chord.start..chord.start + chord.steps;
                let strikes = steps.flat_map(|step| score.strikes(bar, step));
                let mut keys: Vec<_> = strikes.map(|strike| strike.key).collect();
                keys.sort_unstable();
                keys.dedup();
                assert!(keys.len() <= 8, "такт {bar}: {keys:?}");
            }
        }
    }
}
