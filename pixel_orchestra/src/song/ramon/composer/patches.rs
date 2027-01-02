//! Тембры сочинителя: у каждой партии свой список, трек берёт из него один. Без ECS.
//!
//! Громкости выровнены: `cargo test measure_patches -- --ignored --nocapture` печатает готовые строки `LEVELS`.

use synth_engine::{
    FilterType as Filter,
    MachineKind::{
        self, Chip, Clap, Cowbell, Cymbal, DualVco, Guitar, KickDeep, KickHard, Modal, Rim,
        Spectra, Tom, Wavetable,
    },
};

use super::{super::*, Part};

// Волны машины `Spectra`.
const SAW: f32 = 0.0;
const SYNC: f32 = 1.0;
const FM: f32 = 2.0;
const BELL_WAVE: f32 = 3.0;
const FOLD: f32 = 4.0;
const ORGAN: f32 = 5.0;

// Ряды машины `Wavetable`.
const DAWN: f32 = 0.0;
const PULSE: f32 = 2.0;
const VOWELS: f32 = 3.0;
const PIPES: f32 = 4.0;
const CHIME: f32 = 5.0;
const COMB: f32 = 6.0;
const REED: f32 = 7.0;
const GLASS: f32 = 8.0;
const GROWL: f32 = 9.0;
const SHARDS: f32 = 10.0;
const CHOIR: f32 = 11.0;

// Материалы машины `Modal`.
const WOOD: f32 = 0.0;
const MARIMBA: f32 = 1.0;
const METAL: f32 = 2.0;
const SKIN: f32 = 3.0;

/// Частота «до», от которой считают высоту машины с ручкой строя.
const MIDDLE_C: f32 = 261.625_58;

fn spectra(shape: f32, warp: f32, copies: u8, detune: f32) -> TrackKit {
    TrackKit::new(Spectra)
        .with(Knob1, shape)
        .with(Knob2, warp)
        .with(Knob3, f32::from(copies - 1))
        .with(Knob4, detune)
}

fn wavetable(table: f32, position: f32, copies: u8, detune: f32) -> TrackKit {
    TrackKit::new(Wavetable)
        .with(Knob1, table)
        .with(Knob2, position)
        .with(Knob3, f32::from(copies - 1))
        .with(Knob4, detune)
}

fn chip(wave: f32, decay: f32) -> TrackKit {
    TrackKit::new(Chip)
        .with(Knob1, MIDDLE_C)
        .with(Knob2, decay)
        .with(Knob5, wave)
}

fn struck(material: f32, decay: f32, hardness: f32) -> TrackKit {
    TrackKit::new(Modal)
        .with(Knob2, decay)
        .with(Knob3, material)
        .with(Knob4, hardness)
}

fn filter(kit: TrackKit, kind: Filter, cutoff: f32, resonance: f32) -> TrackKit {
    kit.with(FilterType, kind as usize as f32)
        .with(Cutoff, cutoff)
        .with(Resonance, resonance)
}

fn low(kit: TrackKit, cutoff: f32) -> TrackKit {
    filter(kit, Filter::Low24, cutoff, 0.1)
}

/// Короткая нота: удар, спад и хвост.
fn pluck(kit: TrackKit, decay: f32, sustain: f32) -> TrackKit {
    kit.with(AmpAttack, 0.003)
        .with(AmpDecay, decay)
        .with(AmpSustain, sustain)
        .with(AmpRelease, 0.3)
}

/// Фильтр открывается на каждой ноте и закрывается за `decay` секунд.
fn bite(kit: TrackKit, octaves: f32, decay: f32) -> TrackKit {
    kit.with(FilterDepth, octaves).with(FilterDecay, decay)
}

/// Чистая гитара, как в «Просёлке».
fn clean_guitar() -> TrackKit {
    TrackKit::new(Guitar)
        .with(Knob1, 7.0)
        .with(Knob2, 0.45)
        .with(Knob3, 0.2)
        .with(Knob4, 0.6)
        .with(Knob5, 4_200.0)
        .with(AmpRelease, 0.3)
}

/// Гитара с перегрузом.
fn crunchy_guitar() -> TrackKit {
    TrackKit::new(Guitar)
        .with(Knob2, 0.7)
        .with(Knob4, 0.8)
        .with(Knob6, 0.55)
        .with(AmpRelease, 0.15)
}

/// Мягкая: датчик у грифа, щипок подушечкой пальца.
fn warm_guitar() -> TrackKit {
    TrackKit::new(Guitar)
        .with(Knob1, 9.0)
        .with(Knob2, 0.2)
        .with(Knob3, 0.35)
        .with(Knob4, 0.05)
        .with(Knob5, 1_900.0)
        .with(AmpRelease, 0.5)
}

fn chords() -> Vec<TrackKit> {
    vec![
        low(spectra(SAW, 0.25, 5, 14.0), 900.0),
        low(spectra(ORGAN, 0.35, 3, 7.0), 1_900.0),
        low(spectra(FOLD, 0.2, 5, 11.0), 1_300.0),
        // Четырнадцать копий одной таблицы: широкая тёплая стена.
        low(wavetable(DAWN, 0.45, 14, 17.0), 1_200.0),
        low(wavetable(CHOIR, 0.5, 9, 12.0), 2_200.0),
        low(wavetable(REED, 0.4, 5, 9.0), 1_500.0),
        Preset::Strings.track(),
        crate::concert::piano().with(Cutoff, 3_000.0),
        Preset::Shimmer.track(),
        clean_guitar(),
        filter(spectra(SYNC, 0.3, 7, 15.0), Filter::Low24, 1_600.0, 0.25),
        low(wavetable(COMB, 0.35, 8, 13.0), 1_800.0).with(Drive, 0.3),
        // Яркая клубная стена.
        low(spectra(SAW, 0.0, 14, 28.0), 3_600.0),
        crunchy_guitar(),
        warm_guitar(),
    ]
}

fn basses() -> Vec<TrackKit> {
    vec![
        bite(low(spectra(FOLD, 0.12, 1, 0.0), 260.0), 1.6, 0.25),
        bite(low(spectra(SAW, 0.0, 2, 6.0), 260.0), 1.6, 0.25),
        bite(low(spectra(FM, 0.1, 1, 0.0), 300.0), 1.6, 0.25),
        bite(low(wavetable(GROWL, 0.1, 1, 0.0), 260.0), 1.6, 0.25),
        // Кислотный: фильтр свистит и клюёт каждую ноту.
        bite(
            filter(spectra(SAW, 0.0, 1, 0.0), Filter::Low24, 240.0, 0.7),
            3.2,
            0.18,
        )
        .with(Drive, 0.35),
        // Почти чистый низ.
        low(
            TrackKit::new(DualVco).with(Knob1, 3.0).with(Knob2, 2.0),
            420.0,
        ),
        // Расстроенные пилы бьются друг о друга.
        low(spectra(SAW, 0.1, 6, 24.0), 480.0).with(Drive, 0.3),
        chip(3.0, 0.9).with(Knob8, 0.2),
        bite(low(wavetable(PIPES, 0.3, 2, 4.0), 420.0), 1.0, 0.4),
        bite(
            filter(wavetable(SHARDS, 0.25, 2, 7.0), Filter::Low24, 320.0, 0.45),
            2.2,
            0.12,
        ),
        crate::concert::piano().with(Cutoff, 1_100.0),
    ]
}

fn arps() -> Vec<TrackKit> {
    vec![
        pluck(low(spectra(BELL_WAVE, 0.2, 2, 5.0), 2_400.0), 0.3, 0.15),
        pluck(low(spectra(SYNC, 0.3, 2, 8.0), 2_400.0), 0.3, 0.15),
        pluck(low(chip(2.0, 0.35), 3_200.0), 0.4, 0.3),
        pluck(low(wavetable(GLASS, 0.3, 2, 6.0), 2_600.0), 0.3, 0.15),
        struck(MARIMBA, 0.5, 0.5),
        struck(WOOD, 0.25, 0.8),
        crate::concert::piano().with(Cutoff, 3_600.0),
        // Приглушённая ладонью струна.
        TrackKit::new(Guitar).with(Knob7, 0.55),
        pluck(low(spectra(FM, 0.45, 1, 0.0), 3_000.0), 0.18, 0.0),
        bite(
            pluck(
                filter(wavetable(PULSE, 0.5, 3, 9.0), Filter::Low24, 700.0, 0.5),
                0.35,
                0.1,
            ),
            2.6,
            0.16,
        ),
        pluck(low(wavetable(COMB, 0.6, 2, 5.0), 2_800.0), 0.14, 0.05),
        pluck(
            filter(wavetable(SHARDS, 0.5, 1, 0.0), Filter::High, 300.0, 0.3),
            0.22,
            0.1,
        ),
        clean_guitar(),
    ]
}

fn melodies() -> Vec<TrackKit> {
    let sung = |kit: TrackKit| kit.with(AmpAttack, 0.04).with(AmpRelease, 0.5);
    vec![
        crate::concert::piano().with(Cutoff, 3_200.0),
        // Флейта: чуть шума и скольжения.
        sung(low(spectra(FM, 0.08, 1, 0.0), 2_600.0))
            .with(Knob7, 0.06)
            .with(Knob8, 0.05),
        struck(MARIMBA, 0.9, 0.7),
        // Голосовой фильтр: срез не темнит, а меняет гласную.
        sung(filter(
            wavetable(CHOIR, 0.4, 7, 9.0),
            Filter::Vowel,
            500.0,
            0.3,
        )),
        sung(low(spectra(SAW, 0.0, 3, 9.0), 2_400.0)).with(Knob8, 0.08),
        bite(
            sung(filter(
                spectra(SYNC, 0.5, 2, 6.0),
                Filter::Low24,
                1_400.0,
                0.35,
            )),
            1.5,
            0.3,
        ),
        pluck(low(chip(1.0, 0.8), 4_500.0), 0.8, 0.4),
        // Гитара с перегрузом.
        crunchy_guitar(),
        sung(low(wavetable(REED, 0.6, 2, 5.0), 2_800.0)),
        sung(low(wavetable(VOWELS, 0.5, 3, 8.0), 3_000.0)),
        // Окарина.
        sung(low(
            TrackKit::new(DualVco).with(Knob1, 2.0).with(Knob2, 3.0),
            2_200.0,
        ))
        .with(Knob8, 0.04),
        pluck(low(spectra(BELL_WAVE, 0.35, 3, 6.0), 4_000.0), 1.2, 0.1),
        pluck(low(wavetable(CHIME, 0.4, 2, 4.0), 3_800.0), 1.5, 0.2),
        Preset::Shimmer.track(),
        warm_guitar(),
    ]
}

fn textures() -> Vec<TrackKit> {
    vec![
        Preset::Drop.track(),
        Preset::Bell.track(),
        pluck(low(wavetable(GLASS, 0.7, 3, 11.0), 5_000.0), 0.6, 0.0),
        pluck(chip(0.0, 0.06), 0.1, 0.0),
        struck(WOOD, 0.1, 1.0),
        // Капли в железной трубе.
        filter(Preset::Drop.track(), Filter::Comb, 440.0, 0.75),
        pluck(low(spectra(FM, 0.7, 2, 9.0), 6_000.0), 0.9, 0.0),
        struck(METAL, 0.35, 0.9),
        pluck(
            filter(wavetable(SHARDS, 0.8, 2, 14.0), Filter::High, 900.0, 0.3),
            0.12,
            0.0,
        ),
    ]
}

fn kicks() -> Vec<TrackKit> {
    let deep = |tune: f32, decay: f32| TrackKit::new(KickDeep).with(Knob1, tune).with(Knob2, decay);
    let hard = TrackKit::new(KickHard);
    vec![
        deep(52.0, 0.3),
        hard,
        deep(45.0, 1.1).with(Knob5, 0.1),
        hard.with(Knob2, 0.6).with(Knob7, 0.65).with(Knob5, 0.35),
        // Картонная коробка.
        TrackKit::new(Tom)
            .with(Knob1, 62.0)
            .with(Knob2, 0.2)
            .with(Knob3, 14.0)
            .with(Knob4, 0.03),
        chip(3.0, 0.35)
            .with(Knob1, 62.0)
            .with(Knob3, 30.0)
            .with(Knob4, 0.025)
            .with(Knob8, 0.4),
        hard.with(Knob1, 64.0).with(Knob2, 0.2).with(Knob5, 0.0),
        deep(60.0, 0.18).with(Knob5, 0.7).with(Knob7, 0.6),
    ]
}

fn snares() -> Vec<TrackKit> {
    let snare = TrackKit::new(MachineKind::Snare);
    let clap = TrackKit::new(Clap);
    vec![
        snare.with(Knob2, 0.12),
        clap,
        TrackKit::new(Rim),
        snare
            .with(Knob1, 290.0)
            .with(Knob2, 0.07)
            .with(Knob3, 0.1)
            .with(Knob4, 3_500.0),
        clap.with(Knob2, 0.9).with(Knob5, 0.9),
        snare
            .with(Knob1, 135.0)
            .with(Knob3, 0.5)
            .with(Knob4, 900.0)
            .with(Knob8, 0.6),
        chip(2.0, 0.14)
            .with(Knob1, 330.0)
            .with(Knob3, 12.0)
            .with(Knob4, 0.03)
            .with(Knob6, 0.85),
        struck(SKIN, 0.2, 1.0).with(Knob8, 0.7),
        clap.with(Knob1, 2_300.0)
            .with(Knob2, 0.07)
            .with(Knob4, 1.0)
            .with(Knob5, 0.1),
    ]
}

fn hats() -> Vec<TrackKit> {
    let hat = TrackKit::new(MachineKind::Hat);
    vec![
        hat.with(Knob2, 0.05),
        hat.with(Knob1, 420.0)
            .with(Knob2, 0.03)
            .with(Knob3, 11_000.0),
        hat.with(Knob2, 0.16),
        // Шейкер: один шум.
        hat.with(Knob2, 0.07)
            .with(Knob4, 0.0)
            .with(Knob5, 1.0)
            .with(Knob7, 0.0),
        filter(chip(0.0, 0.05), Filter::High, 5_000.0, 0.0)
            .with(Knob1, 2_000.0)
            .with(Knob6, 1.0),
        TrackKit::new(Cymbal).with(Knob2, 0.15),
        TrackKit::new(Rim).with(Knob1, 1_400.0).with(Knob2, 0.015),
        TrackKit::new(Cowbell)
            .with(Knob1, 1_500.0)
            .with(Knob2, 0.05),
        hat.with(Knob1, 110.0).with(Knob2, 0.06).with(Knob4, 1.0),
        struck(WOOD, 0.05, 1.0).with(Knob1, 1_500.0),
    ]
}

const CHORD_LEVELS: [f32; 15] = [
    -11.5, -14.0, -13.5, -13.0, -10.5, -13.0, -9.0, -12.0, -14.0, -8.5, -14.0, -17.5, -12.0, -13.5,
    -8.0,
];
const BASS_LEVELS: [f32; 11] = [
    -7.0, -8.0, -7.0, -6.0, -14.5, -8.0, -16.5, -4.5, -10.0, -6.5, -11.5,
];
const ARP_LEVELS: [f32; 13] = [
    -3.5, -4.5, -8.5, -3.0, -9.5, -8.0, -13.5, 0.5, 0.5, 0.0, 0.0, -4.5, -9.0,
];
const MELODY_LEVELS: [f32; 15] = [
    -9.0, -7.5, -7.0, -8.0, -7.0, -7.5, -5.5, -9.5, -8.0, -6.0, -7.0, -3.0, -1.5, -9.5, -2.0,
];
const TEXTURE_LEVELS: [f32; 9] = [-16.0, -2.5, -6.5, -3.0, -5.5, -19.5, -7.0, -11.0, -6.0];
const KICK_LEVELS: [f32; 8] = [-2.0, -5.5, -5.0, -11.0, 1.0, 2.0, -3.0, -3.0];
const SNARE_LEVELS: [f32; 9] = [-9.0, -6.5, -8.5, -5.0, -12.5, -19.5, -7.5, -5.5, -2.0];
const HAT_LEVELS: [f32; 10] = [
    -11.0, -10.0, -14.5, -19.5, -12.5, -7.5, -11.5, -18.5, -11.5, -9.0,
];

/// Громкости тембров партии, в децибелах: все тембры одной партии звучат одинаково громко.
fn levels(part: Part) -> &'static [f32] {
    match part {
        Part::Chords => &CHORD_LEVELS,
        Part::Bass => &BASS_LEVELS,
        Part::Arp => &ARP_LEVELS,
        Part::Melody => &MELODY_LEVELS,
        Part::Texture => &TEXTURE_LEVELS,
        Part::Kick => &KICK_LEVELS,
        Part::Snare => &SNARE_LEVELS,
        Part::Pulse => &HAT_LEVELS,
    }
}

pub(super) fn count(part: Part) -> usize {
    levels(part).len()
}

/// Тембр партии и его громкость в децибелах.
pub(super) fn patch(part: Part, index: usize) -> (TrackKit, f32) {
    let kits = match part {
        Part::Chords => chords(),
        Part::Bass => basses(),
        Part::Arp => arps(),
        Part::Melody => melodies(),
        Part::Texture => textures(),
        Part::Kick => kicks(),
        Part::Snare => snares(),
        Part::Pulse => hats(),
    };
    (kits[index], levels(part)[index])
}

#[cfg(test)]
mod tests {
    use synth_engine::Event;

    use super::{super::super::tests::loudness_of, *};

    /// Громкость каждого тембра партии на одних и тех же нотах.
    fn measure(part: Part) -> Vec<f32> {
        let (keys, gap, length): (&[u8], f64, f64) = match part {
            Part::Chords => (&[57, 60, 64, 67], 2.0, 1.8),
            Part::Bass => (&[38], 0.5, 0.4),
            Part::Arp => (&[72], 0.25, 0.2),
            Part::Melody => (&[69], 1.0, 0.9),
            Part::Texture => (&[86], 0.5, 0.3),
            Part::Kick | Part::Snare => (&[60], 0.5, 0.1),
            Part::Pulse => (&[60], 0.25, 0.1),
        };
        let one = |index: usize| {
            let (kit, level) = patch(part, index);
            let mut events = Vec::new();
            let (track, count) = (part.channel() as u8, (4.0 / gap) as usize);
            let kit = kit.with(Level, level);
            for number in 0..count {
                let start = 0.05 + gap * number as f64;
                for key in keys {
                    let (key, velocity) = (*key, 0.7);
                    events.push((
                        start,
                        Event::NoteOn {
                            track,
                            key,
                            velocity,
                        },
                    ));
                    events.push((start + length, Event::NoteOff { track, key }));
                }
            }
            events.sort_by(|a, b| a.0.total_cmp(&b.0));
            loudness_of(track, kit, &events, 4.2)
        };
        std::thread::scope(|threads| {
            let jobs: Vec<_> = (0..count(part))
                .map(|index| threads.spawn(move || one(index)))
                .collect();
            jobs.into_iter().map(|job| job.join().unwrap()).collect()
        })
    }

    const TARGETS: [(Part, f32); 8] = [
        (Part::Chords, -26.0),
        (Part::Bass, -29.0),
        (Part::Arp, -31.0),
        (Part::Melody, -28.0),
        (Part::Texture, -35.0),
        (Part::Kick, -25.0),
        (Part::Snare, -32.0),
        (Part::Pulse, -38.0),
    ];

    #[test]
    fn every_part_has_as_many_levels_as_patches() {
        let lists = [
            (Part::Chords, chords()),
            (Part::Bass, basses()),
            (Part::Arp, arps()),
            (Part::Melody, melodies()),
            (Part::Texture, textures()),
            (Part::Kick, kicks()),
            (Part::Snare, snares()),
            (Part::Pulse, hats()),
        ];
        for (part, kits) in lists {
            assert_eq!(kits.len(), count(part), "{part:?}");
            for (index, kit) in kits.iter().enumerate() {
                assert!(!kits[..index].contains(kit), "{part:?} {index}");
            }
        }
    }

    #[test]
    fn patches_of_one_part_are_equally_loud() {
        for (part, target) in TARGETS {
            for (index, loud) in measure(part).into_iter().enumerate() {
                let error = loud - target;
                assert!(error.abs() < 1.5, "{part:?} {index}: {error:+.1} дБ");
            }
        }
    }

    /// Печатает громкости, с которыми все тембры встанут вровень.
    #[test]
    #[ignore = "для настройки громкостей"]
    fn measure_patches() {
        for (part, target) in TARGETS {
            let loud = measure(part);
            let list = levels(part).iter().zip(&loud);
            let list = list.map(|(level, loud)| {
                let level = (level + target - loud) * 2.0;
                format!("{:.1}", level.round() / 2.0)
            });
            println!(
                "{part:?} [{}]  // {loud:.1?}",
                list.collect::<Vec<_>>().join(", ")
            );
        }
    }
}
