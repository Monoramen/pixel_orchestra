//! «Просёлок»: своя пьеса для двух гитар. Перебор, над ним мелодия, в припеве бой и ударные.

use super::{score::Strike, *};

pub(super) const BPM: u32 = 96;
/// Куплет или припев.
const PART: usize = 8;
const BARS: usize = 6 * PART;
/// На столько шагов рука опаздывает от струны к струне.
const BETWEEN_STRINGS: f64 = 0.09;

/// Бас и четыре струны над ним.
type Voicing = [u8; 5];
const E_MINOR: Voicing = [40, 52, 55, 59, 66];
const G_ON_B: Voicing = [47, 50, 55, 59, 67];
const C_MAJOR: Voicing = [48, 52, 55, 59, 64];
const D_MAJOR: Voicing = [50, 57, 62, 66, 69];
const A_MINOR: Voicing = [45, 52, 55, 60, 64];
const B_MINOR: Voicing = [47, 54, 59, 62, 66];

const VERSE: [Voicing; PART] = [
    E_MINOR, G_ON_B, C_MAJOR, D_MAJOR, E_MINOR, A_MINOR, C_MAJOR, B_MINOR,
];
const CHORUS: [Voicing; PART] = [
    C_MAJOR, D_MAJOR, G_ON_B, E_MINOR, A_MINOR, C_MAJOR, D_MAJOR, D_MAJOR,
];
/// Какую струну аккорда щиплет палец на каждой восьмой.
const PICKING: [usize; 8] = [0, 2, 3, 4, 1, 3, 2, 3];
/// Бой в припеве: шаг, вверх ли идёт рука, сила.
const STRUMS: [(usize, bool, f32); 6] = [
    (0, false, 0.8),
    (3, false, 0.55),
    (6, true, 0.6),
    (8, false, 0.7),
    (11, false, 0.5),
    (14, true, 0.6),
];

/// Такт, шаг, длина в шагах, клавиша.
type Tune = &'static [(usize, usize, usize, u8)];
#[rustfmt::skip]
const VERSE_TUNE: Tune = &[
    (0, 4, 2, 71), (0, 6, 2, 74), (0, 8, 8, 76),
    (1, 2, 2, 74), (1, 4, 6, 71), (1, 10, 6, 67),
    (2, 0, 6, 64), (2, 8, 2, 67), (2, 10, 6, 71),
    (3, 0, 8, 69), (3, 10, 2, 66), (3, 12, 4, 62),
    (4, 4, 2, 71), (4, 6, 2, 74), (4, 8, 4, 79), (4, 12, 4, 78),
    (5, 0, 6, 76), (5, 8, 4, 72), (5, 12, 4, 69),
    (6, 2, 2, 67), (6, 4, 4, 71), (6, 8, 8, 72),
    (7, 0, 6, 71), (7, 8, 8, 66),
];
#[rustfmt::skip]
const CHORUS_TUNE: Tune = &[
    (0, 0, 6, 79), (0, 6, 2, 76), (0, 8, 8, 72),
    (1, 0, 6, 78), (1, 6, 2, 74), (1, 8, 8, 69),
    (2, 0, 4, 74), (2, 4, 4, 71), (2, 8, 8, 67),
    (3, 0, 12, 71),
    (4, 0, 6, 76), (4, 6, 2, 72), (4, 8, 8, 69),
    (5, 0, 6, 79), (5, 6, 2, 76), (5, 8, 8, 71),
    (6, 0, 4, 74), (6, 4, 4, 78), (6, 8, 8, 81),
    (7, 0, 16, 78),
];

fn score() -> Vec<Vec<Strike>> {
    let mut steps: Vec<Vec<Strike>> = (0..BARS * LOOP_STEPS).map(|_| Vec::new()).collect();
    let mut push = |bar: usize, step: usize, track, key, velocity, offset, length| {
        steps[bar * LOOP_STEPS + step].push(Strike {
            track,
            key,
            velocity,
            offset,
            length,
        });
    };
    for bar in 0..BARS {
        let (part, place) = (bar / PART, bar % PART);
        let is_chorus = matches!(part, 2 | 4);
        let chord = if is_chorus { CHORUS } else { VERSE }[place];
        if is_chorus {
            for (step, up, velocity) in STRUMS {
                for late in 0..chord.len() {
                    let string = if up { chord.len() - 1 - late } else { late };
                    let offset = late as f64 * BETWEEN_STRINGS;
                    push(bar, step, PIANO, chord[string], velocity, offset, 2.8);
                }
            }
        } else {
            for (index, string) in PICKING.into_iter().enumerate() {
                // Восьмые собраны по три, три и две: на первой палец бьёт сильнее.
                let velocity = if index % 3 == 0 { 0.74 } else { 0.54 };
                let length = if string == 0 { 14.0 } else { 6.0 };
                push(bar, index * 2, PIANO, chord[string], velocity, 0.0, length);
            }
        }
        // Вступление и конец гитара играет одна.
        if (1..5).contains(&part) {
            for (step, length) in [(0, 5.5), (6, 3.5), (10, 5.5)] {
                push(bar, step, Bass.index(), chord[0], 0.85, 0.0, length);
            }
            let tune = if is_chorus { CHORUS_TUNE } else { VERSE_TUNE };
            for (_, step, length, key) in tune.iter().filter(|note| note.0 == place) {
                push(bar, *step, Lead.index(), *key, 0.72, 0.0, *length as f64);
            }
        }
        if part >= 3 && !is_chorus {
            for key in &chord[1..4] {
                push(bar, 0, Pad.index(), key + 12, 0.4, 0.0, 15.0);
            }
        }
        if is_chorus {
            for (step, velocity) in [(0, 1.0), (7, 0.6), (10, 0.85)] {
                push(bar, step, Kick.index(), BASE_KEY, velocity, 0.0, 1.0);
            }
            for step in [4, 12] {
                push(bar, step, Snare.index(), BASE_KEY, 0.75, 0.0, 1.0);
            }
        }
        if is_chorus || matches!(part, 1 | 3) {
            for step in (2..LOOP_STEPS).step_by(4) {
                push(bar, step, Hat.index(), BASE_KEY, 0.6, 0.0, 1.0);
            }
        }
        if is_chorus && place == 0 {
            push(bar, 0, CYMBAL, BASE_KEY, 0.8, 0.0, 4.0);
        }
    }
    steps
}

/// Чистая гитара. `pan` — где она стоит.
fn guitar(pan: f32, level: f32) -> TrackKit {
    TrackKit::new(MachineKind::Guitar)
        .with(Knob1, 7.0)
        .with(Knob2, 0.45)
        .with(Knob3, 0.2)
        .with(Knob4, 0.6)
        .with(Knob5, 4200.0)
        .with(AmpRelease, 0.3)
        .with(Pan, pan)
        .with(Level, level)
}

/// Две гитары вместо синтезатора и электропиано, остальное — как в Ami.
pub(super) fn with_guitars(steps: Vec<Vec<Strike>>) -> Arrangement {
    let mut score = Arrangement::ami(settle(steps));
    score.kits[Lead.index()] = guitar(0.25, -5.0);
    for (track, kit) in &mut score.extra {
        if *track == PIANO {
            *kit = guitar(-0.2, -4.0);
        }
    }
    score
}

pub(super) fn arrangement() -> Arrangement {
    with_guitars(score())
}

/// Клавиша отпускается раньше, чем её берут снова, и раньше, чем кончится круг.
pub(super) fn settle(mut steps: Vec<Vec<Strike>>) -> Vec<Vec<Strike>> {
    const GAP: f64 = 0.02;
    let end = steps.len() as f64;
    let mut next = std::collections::HashMap::new();
    for (index, strikes) in steps.iter_mut().enumerate().rev() {
        strikes.sort_by(|a, b| b.offset.total_cmp(&a.offset));
        strikes.retain_mut(|strike| {
            let start = index as f64 + strike.offset;
            let limit = next.get(&(strike.track, strike.key)).unwrap_or(&end) - start - GAP;
            // Две одинаковые ноты разом звучат как одна.
            if limit <= 0.0 {
                return false;
            }
            strike.length = strike.length.min(limit);
            next.insert((strike.track, strike.key), start);
            true
        });
    }
    steps
}
