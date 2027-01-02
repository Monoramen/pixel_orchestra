//! Инструменты сочинителя: какой тембр у какой партии и что крутят их LFO. Без ECS.

use synth_engine::{Destination, LfoMode, LfoWave, ParamId};

use super::{super::*, Composer, Kind, Mood, Part, form::Genre, parts::Drop, patches};

impl Composer {
    /// Тембр партии на весь трек. У соседних треков каталога он всегда другой.
    fn patch(&self, part: Part) -> (TrackKit, f32) {
        let index = self.plan.rotate(100 + part as u32, patches::count(part));
        patches::patch(part, index)
    }

    /// Играет ли аккорды гитара, и хрипит ли она.
    pub(super) fn guitar(&self) -> Option<bool> {
        let (kit, _) = self.patch(Part::Chords);
        (kit.machine == MachineKind::Guitar).then(|| kit.params[Knob6.index()] > 0.0)
    }

    /// Звуки партий. Состав выбран на весь трек: смена машины оборвала бы ноты.
    /// Настроение и часть трека только поворачивают ручки.
    pub fn kits(&self, mood: &Mood) -> ([TrackKit; TRACKS], [(usize, TrackKit); 4]) {
        let genre = self.plan.genre;
        let moment = self.moment();
        let is_ambient = genre == Genre::Ambient;
        // В дождь и ночью всё глуше, на бегу ярче, и у каждого трека своя яркость.
        let dark = 1.0 - 0.35 * mood.rain - if mood.night { 0.25 } else { 0.0 };
        let light = dark * (0.8 + 0.6 * mood.energy) * moment.light();
        let tone = |salt: u32| light * 2.0_f32.powf(1.2 * self.chance(salt, 0, 0) - 0.5);
        // Дроп громче того, что было перед ним.
        let push = match moment.section.kind {
            Kind::Chorus => 1.5,
            Kind::Verse | Kind::Bridge => -1.5,
            Kind::Intro | Kind::Outro => -2.0,
            Kind::Build | Kind::Break => -2.5,
        };
        let waves = [
            LfoWave::Sine,
            LfoWave::Triangle,
            LfoWave::Wander,
            LfoWave::Stairs,
        ];
        let wave = |salt: u32| waves[self.pick(salt, 0, waves.len())];
        let bars = |salt: u32| [2.0, 3.0, 4.0, 7.0][self.pick(salt, 0, 4)];
        // Тембр чуть сдвинут от образца.
        let coloured = |kit: TrackKit, salt: u32| match kit.machine {
            MachineKind::Spectra | MachineKind::Wavetable => {
                shifted(kit, Knob2, 0.3 * self.chance(salt, 0, 0) - 0.1)
            }
            _ => kit,
        };

        let (chords, level) = self.patch(Part::Chords);
        let is_guitar = chords.machine == MachineKind::Guitar;
        let (attack, release) = match self.strum(&moment).is_short() {
            // Струну щиплют: медленной атаки у неё нет.
            _ if is_guitar => (0.0005, 0.25),
            _ if is_ambient => (1.4, 3.0),
            true => (0.004, 0.25),
            false => (0.02 + 0.4 * self.chance(110, 0, 0), 1.4),
        };
        let chords = brighter(coloured(chords, 111), tone(112))
            .with(AmpAttack, attack)
            .with(AmpRelease, release)
            // В бое звучит до шести струн, и бьют по ним часто.
            .with(Level, level + push - if is_guitar { 3.0 } else { 0.0 });
        let windy = 0.08 + 0.12 * self.chance(113, 0, 0) + 0.2 * mood.wind;
        let chords = lfo(chords, 1, Cutoff, bars(114), wave(115), windy);
        let chords = lfo(chords, 2, Knob2, 7.0, LfoWave::Triangle, 0.15);

        let (bass, level) = self.patch(Part::Bass);
        let bass = brighter(bass, tone(116).sqrt())
            .with(AmpAttack, if is_ambient { 0.08 } else { 0.006 })
            .with(AmpRelease, if is_ambient { 0.8 } else { 0.15 })
            .with(Level, level + push);
        let bass = if self.drop(&moment) == Some(Drop::Half) {
            // Качающийся фильтр: то четыре, то шесть раз за такт.
            let speed = if moment.place.is_multiple_of(2) {
                0.25
            } else {
                1.0 / 6.0
            };
            lfo(brighter(bass, 2.0), 1, Cutoff, speed, LfoWave::Sine, 0.22)
        } else {
            // Каждая нота начинается ярче и тускнеет.
            lfo(bass, 1, Cutoff, 0.5, LfoWave::Exponential, 0.1).with(Lfo1Mode, 3.0)
        };

        let (arp, level) = self.patch(Part::Arp);
        let arp = brighter(coloured(arp, 117), tone(118)).with(Level, level + 1.5 + push);
        // Ноты разлетаются между колонками, фильтр медленно открывается и закрывается.
        let arp = lfo(arp, 1, Pan, 1.0, LfoWave::Random, 0.3).with(Lfo1Mode, 2.0);
        // В IDM каждая нота окрашена по-своему.
        let arp = if genre == Genre::Idm {
            lfo(arp, 2, Knob2, 1.5, LfoWave::Random, 0.3)
        } else {
            lfo(arp, 2, Cutoff, 2.0 * bars(119), wave(120), 0.12)
        };
        // Длина нот блуждает сама: то капли, то звон.
        let arp = lfo(arp, 3, AmpDecay, 6.0, LfoWave::Wander, 0.15);

        let (melody, level) = self.patch(Part::Melody);
        let melody = brighter(melody, tone(121).sqrt()).with(Level, level - 3.0 + push);
        // Вибрато вступает не сразу, как у живого исполнителя.
        let melody = if melody.machine.is_held() {
            lfo(melody, 1, Pan, 0.065, LfoWave::Sine, 0.02)
                .with(Lfo1Dest, place_of(Destination::Pitch))
                .with(Lfo1Mode, 1.0)
                .with(Lfo1Fade, -0.35)
        } else {
            melody
        };

        let (texture, level) = self.patch(Part::Texture);
        // Зимой шорохи звонче.
        let texture = brighter(texture, if mood.winter { 1.6 } else { 1.0 }).with(Level, level);
        let texture = lfo(texture, 1, Pan, 1.0, LfoWave::Random, 0.8).with(Lfo1Mode, 2.0);
        let texture = lfo(texture, 2, Cutoff, 2.0, LfoWave::Stairs, 0.1);

        let (kick, kick_level) = self.patch(Part::Kick);
        let (snare, snare_level) = self.patch(Part::Snare);
        let (pulse, pulse_level) = self.patch(Part::Pulse);
        // Хэт то закрыт, то чуть приоткрыт.
        let pulse = lfo(pulse, 1, Knob2, 3.0, LfoWave::Random, 0.1);
        let side = 0.3 * self.chance(122, 0, 0) - 0.15;

        let base = Arrangement::ami(Vec::new());
        let kits = Track::ALL.map(|track| match track {
            Kick => kick.with(Level, kick_level + push),
            Snare => snare.with(Level, snare_level + push),
            Hat => pulse.with(Level, pulse_level + push).with(Pan, side),
            Bass => bass,
            Lead => arp,
            Pad => chords,
        });
        let extra = base.extra.map(|(channel, kit)| match channel {
            PIANO => (channel, melody),
            BELL => (channel, texture),
            TOM => (
                channel,
                kit.with(Knob1, 90.0 + 120.0 * self.chance(123, 0, 0)),
            ),
            _ => (channel, kit.with(Level, -18.0)),
        });
        (kits, extra)
    }
}

/// Поворачивает ручку на долю её хода.
fn shifted(mut kit: TrackKit, knob: ParamId, by: f32) -> TrackKit {
    let place = &mut kit.params[knob.index()];
    *place = (*place + by).clamp(0.0, 1.0);
    kit
}

/// Открывает фильтр в `times` раз.
fn brighter(kit: TrackKit, times: f32) -> TrackKit {
    let info = Cutoff.info(kit.machine);
    let cutoff = info.to_units(kit.params[Cutoff.index()]);
    kit.with(Cutoff, cutoff * times)
}

fn place_of(destination: Destination) -> f32 {
    let place = Destination::ALL.iter().position(|one| *one == destination);
    place.expect("LFO умеет крутить эту ручку") as f32
}

/// Ставит на ручку LFO с периодом `bars` тактов.
fn lfo(kit: TrackKit, number: u8, knob: ParamId, bars: f32, wave: LfoWave, depth: f32) -> TrackKit {
    let [speed, mult, dest, shape, mode, amount] = match number {
        1 => [Lfo1Speed, Lfo1Mult, Lfo1Dest, Lfo1Wave, Lfo1Mode, Lfo1Depth],
        2 => [Lfo2Speed, Lfo2Mult, Lfo2Dest, Lfo2Wave, Lfo2Mode, Lfo2Depth],
        _ => [Lfo3Speed, Lfo3Mult, Lfo3Dest, Lfo3Wave, Lfo3Mode, Lfo3Depth],
    };
    // `скорость × множитель = 128` — один период за такт.
    let (mut turns, mut doublings) = (128.0 / bars, 0.0);
    while turns > 64.0 {
        turns /= 2.0;
        doublings += 1.0;
    }
    let wave = LfoWave::ALL.iter().position(|one| *one == wave);
    let free = LfoMode::ALL.iter().position(|one| *one == LfoMode::Free);
    kit.with(speed, turns)
        .with(mult, doublings)
        .with(dest, place_of(Destination::Param(knob)))
        .with(shape, wave.unwrap_or(0) as f32)
        .with(mode, free.unwrap_or(0) as f32)
        .with(amount, depth)
}
