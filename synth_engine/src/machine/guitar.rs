//! Электрогитара: медиатор щиплет струну, два датчика слушают её в разных местах,
//! дальше ламповый усилитель и общий для струн кабинет на дорожке.
//! Ручка `Crunch` добавляет хрип, особенно при сильном ударе.
//!
//! Струна — волна, которая бегает по линии задержки длиной в период и на каждом круге
//! теряет немного верха. Она качается в двух плоскостях, у каждой свой спад, поэтому нота сначала
//! гаснет быстро, а потом долго и чуть плывёт. Струны разные: толстые жёстче и глуше.

mod strings;

pub(crate) use strings::string_of;

use std::f32::consts::TAU;

use super::{Model, shifted};
use crate::BASE_KEY;
use crate::dsp::drive::saturate;
use crate::dsp::env::HitEnv;
use crate::dsp::filter::FixedSvf;
use crate::dsp::noise::Noise;
use crate::dsp::one_pole::OnePoleLp;
use crate::dsp::oversample::Oversampler;
use crate::dsp::smooth::Smooth;
use crate::dsp::{SILENCE, decay_per_sample, flush};
use crate::params::{ParamInfo, Unit};
use strings::gauge;

/// Частота клавиши `BASE_KEY`, до первой октавы.
const MIDDLE_C: f32 = 261.625_58;
/// Голосов бывает восемь, поэтому каждый в отдельности негромкий.
const LEVEL: f32 = 0.5;

/// Сэмплов в линии задержки. Хватает на нижнюю «ми» гитары при 96 кГц, а память машины
/// лежит прямо в голосе. Струна длиннее звучит октавой выше.
const LINE: usize = 1_280;
/// Самый короткий период: дальше не помещаются точки, по которым волна читается между сэмплами.
const SHORTEST: f32 = 6.0;

/// Где стоят датчики, в долях струны от нижнего порожка.
const BRIDGE: f32 = 0.07;
const NECK: f32 = 0.24;
/// Во сколько раз поднят датчик у порожка: струна там качается слабее.
const BRIDGE_GAIN: f32 = 1.5;

/// Потери верха: на частоте `f` звук гаснет быстрее на `LOSS × f²` неперов в секунду.
const LOSS: f32 = 9e-7;
/// Насколько сильный щипок натягивает струну и как быстро это проходит: нота начинается чуть выше.
const STRETCH: f32 = 0.0025;
const STRETCH_TIME: f32 = 0.18;

/// Струна качается поперёк деки и вдоль неё. Вдоль она гаснет дольше и строит чуть иначе.
const PLANES: usize = 2;
const PLANE_DECAY: [f32; PLANES] = [0.8, 1.9];
/// Полцента между плоскостями: биение не съедает середину длинной ноты.
const PLANE_PITCH: [f32; PLANES] = [0.999_85, 1.000_15];
/// Сколько щипка достаётся каждой плоскости. Датчик лучше слышит первую.
const PLANE_PUSH: [f32; PLANES] = [0.8, 0.2];

/// Сдвиг рабочей точки лампы: отсюда чётные гармоники и мягкий хрип.
const BIAS: f32 = 0.25;

pub struct Guitar {
    sample_rate: f32,
    string: [Wire; PLANES],
    pick: Pick,
    /// Место датчиков в сэмплах и доля датчика у грифа.
    bridge: Smooth,
    neck: Smooth,
    blend: Smooth,
    /// Катушка датчика с кабелем: горб и спад выше него.
    coil: FixedSvf,
    amp: Amp,
    stretch: HitEnv,
    strength: f32,
    /// Размах звука, который не прыгает вместе с волной.
    loudness: f32,
    fall: f32,
}

impl Model for Guitar {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Decay", Unit::Seconds, 0.3, 12.0, 9.0),
        // 0 — подушечка пальца, 1 — твёрдый медиатор.
        ParamInfo::amount("Pick", 0.6),
        // В долях струны от нижнего порожка.
        ParamInfo::linear("Position", Unit::Amount, 0.04, 0.5, 0.15),
        // 0 — датчик у порожка, 1 — у грифа, посередине оба сразу.
        ParamInfo::amount("Pickup", 0.4),
        ParamInfo::exponential("Tone", Unit::Hertz, 900.0, 7_000.0, 4_800.0),
        ParamInfo::amount("Crunch", 0.0),
        // Ладонь на струнах.
        ParamInfo::amount("Mute", 0.0),
        ParamInfo::amount("Presence", 0.6),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        let mut stretch = HitEnv::new(0.0004, sample_rate);
        stretch.set_decay(STRETCH_TIME, sample_rate);
        Self {
            sample_rate,
            string: std::array::from_fn(|_| Wire::new(sample_rate)),
            pick: Pick::new(sample_rate, seed),
            bridge: Smooth::new(sample_rate),
            neck: Smooth::new(sample_rate),
            blend: Smooth::new(sample_rate),
            coil: FixedSvf::new(sample_rate),
            amp: Amp::new(sample_rate),
            stretch,
            strength: 0.0,
            loudness: 0.0,
            fall: decay_per_sample(0.2, sample_rate),
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.pick.trigger();
        self.stretch.trigger();
        // Звук ещё не дошёл до выхода, а голос уже не должен считаться затихшим.
        self.loudness = 1.0;
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [decay, hardness, place, pickup, tone, crunch, mute, presence] = *knobs;
        let rate = self.sample_rate;
        let sharp = 1.0 + STRETCH * self.strength * self.stretch.level;
        let mut hz = shifted(MIDDLE_C, semitones) * sharp;
        hz = hz.clamp(1.0, rate / SHORTEST);
        while rate / hz > (LINE - 4) as f32 {
            hz *= 2.0;
        }
        let period = rate / hz;

        // Короткая струна верхних нот гаснет быстрее.
        let height = hz / MIDDLE_C;
        let open = 1.0 - mute;
        let decay = (decay * height.powf(-0.25) * (0.02 + 0.98 * open.powi(3))).clamp(0.03, 20.0);
        let gauge = gauge(f32::from(BASE_KEY) + semitones);
        let loss = LOSS * gauge.dullness * (1.0 + 25.0 * mute);
        for (plane, wire) in self.string.iter_mut().enumerate() {
            let decay = decay * PLANE_DECAY[plane];
            wire.set(hz * PLANE_PITCH[plane], decay, loss, gauge.stiffness);
        }

        self.bridge.set((BRIDGE * period).max(1.0));
        self.neck.set((NECK * period).max(1.0));
        self.blend.set(pickup);
        self.coil.set(tone, 0.6);

        // Слабый щипок не только тише, но и глуше: медиатор соскальзывает мягче.
        let force = self.strength.powf(0.7);
        self.pick.set(place * period, hardness, force);
        self.amp.set(crunch, presence);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.stretch.next();
        let (push, hold) = self.pick.next();
        // Датчик слышит волну и её отражение от порожка: разность гасит часть гармоник.
        let (at_bridge, at_neck) = (self.bridge.next(), self.neck.next());
        let (mut bridge, mut neck) = (0.0, 0.0);
        for (wire, share) in self.string.iter_mut().zip(PLANE_PUSH) {
            wire.push(push * share, hold);
            let here = wire.now();
            bridge += here - wire.read(at_bridge);
            neck += here - wire.read(at_neck);
        }
        let blend = self.blend.next();
        let current = bridge * BRIDGE_GAIN * (1.0 - blend) + neck * blend;
        let sound = self.amp.process(self.coil.process(current).low) * LEVEL;

        self.loudness = (self.loudness * self.fall).max(sound.abs());
        sound
    }

    fn is_silent(&self) -> bool {
        self.pick.is_done() && self.loudness < SILENCE
    }

    fn reset(&mut self) {
        self.string.iter_mut().for_each(Wire::reset);
        self.pick.reset();
        self.coil.reset();
        self.amp.reset();
        self.stretch.reset();
        self.loudness = 0.0;
        for smooth in [&mut self.bridge, &mut self.neck, &mut self.blend] {
            smooth.reset();
        }
    }
}

/// Струна. `line` — круг, в котором лежит последний период волны.
struct Wire {
    sample_rate: f32,
    line: [f32; LINE],
    place: usize,
    /// Длина круга без задержки, которую вносит фильтр потерь.
    delay: Smooth,
    keep: f32,
    /// Доля прошлого сэмпла в фильтре потерь: чем больше, тем быстрее гаснет верх.
    dull: f32,
    memory: f32,
    /// Фазовращатель: низ в нём задерживается дольше верха, поэтому верхние гармоники убегают вперёд.
    bend: f32,
    bent: f32,
}

impl Wire {
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            line: [0.0; LINE],
            place: 0,
            delay: Smooth::new(sample_rate),
            keep: 0.0,
            dull: 0.0,
            memory: 0.0,
            bend: 0.0,
            bent: 0.0,
        }
    }

    fn set(&mut self, hz: f32, decay: f32, loss: f32, stiffness: f32) {
        let rate = self.sample_rate;
        // Фильтр за круг теряет `p / (1 − p)² × ω² / 2`. Отсюда `p`, при котором потери
        // в секунду не зависят ни от ноты, ни от частоты дискретизации.
        let per_turn = 2.0 * loss * (rate / TAU).powi(2) / hz;
        let half = 1.0 + 0.5 / per_turn;
        self.dull = half - (half * half - 1.0).sqrt();
        self.keep = decay_per_sample(decay, hz);

        let turn = TAU * hz / rate;
        let (sin, cos) = turn.sin_cos();
        let lag = (self.dull * sin).atan2(1.0 - self.dull * cos) / turn;

        // Задержка фазовращателя внизу — `slow` сэмплов, к верху она падает как `slow³ × ω² / 12`.
        // Приравняли это к укорочению периода у жёсткой струны, `B × n² / 2`.
        let slow = rate / hz * (0.152 * stiffness).cbrt();
        self.bend = (1.0 - slow) / (1.0 + slow);
        let bent = 2.0 * (slow * (0.5 * turn).tan()).atan() / turn;
        self.delay.set((rate / hz - lag - bent).max(2.0));
        self.memory = flush(self.memory);
        self.bent = flush(self.bent);
    }

    /// Следующий сэмпл волны. `hold` — насколько струну сейчас придерживают, от 0 до 1.
    #[inline]
    fn push(&mut self, push: f32, hold: f32) {
        // Точка, которая сейчас пишется, ещё не готова, поэтому отсчёт идёт от прошлой.
        let delay = self.delay.next() - 1.0;
        let back = self.read(delay);
        self.memory = back + self.dull * (self.memory - back);
        self.place = if self.place + 1 == LINE {
            0
        } else {
            self.place + 1
        };
        // `bent` хранит `x − bend × y` прошлого сэмпла.
        let bent = self.bend * self.memory + self.bent;
        self.bent = self.memory - self.bend * bent;
        let wave = bent * self.keep * (1.0 - hold) + push;
        // Затихшая струна иначе годами хранила бы исчезающе малые числа.
        self.line[self.place] = flush(wave);
    }

    #[inline]
    fn now(&self) -> f32 {
        self.line[self.place]
    }

    /// Волна `delay` сэмплов назад, не меньше одного: кубическая кривая через четыре точки.
    #[inline]
    fn read(&self, delay: f32) -> f32 {
        let whole = delay as usize;
        let part = delay - whole as f32;
        let at = |back: usize| {
            let place = self.place + LINE - back;
            self.line[if place >= LINE { place - LINE } else { place }]
        };
        let (a, b, c, d) = (at(whole - 1), at(whole), at(whole + 1), at(whole + 2));
        let (before, after, last) = (part + 1.0, part - 1.0, part - 2.0);
        -a * part * after * last / 6.0 + b * before * after * last * 0.5
            - c * before * part * last * 0.5
            + d * before * part * after / 6.0
    }

    fn reset(&mut self) {
        self.line.fill(0.0);
        self.memory = 0.0;
        self.bent = 0.0;
        self.delay.reset();
    }
}

/// Медиатор. Оттянутая и отпущенная струна посылает волну скорости в форме ступеньки,
/// длина которой — расстояние от порожка до медиатора.
struct Pick {
    sample_rate: f32,
    noise: Noise,
    scrape: OnePoleLp,
    /// Сэмплов с начала щипка.
    age: f32,
    length: f32,
    edge: f32,
    force: f32,
    scratch: f32,
    /// Удары чередуются вниз и вверх.
    side: f32,
}

impl Pick {
    fn new(sample_rate: f32, seed: u32) -> Self {
        let mut scrape = OnePoleLp::new();
        scrape.set_cutoff(3_500.0, sample_rate);
        Self {
            sample_rate,
            noise: Noise::new(seed),
            scrape,
            age: f32::INFINITY,
            length: 1.0,
            edge: 1.0,
            force: 0.0,
            scratch: 0.0,
            side: -1.0,
        }
    }

    fn trigger(&mut self) {
        self.age = 0.0;
        self.side = -self.side;
    }

    fn set(&mut self, length: f32, hardness: f32, force: f32) {
        let softness = (1.0 - hardness) * (1.0 - hardness);
        let seconds = 0.000_1 + 0.000_9 * softness + 0.000_1 * (1.0 - force);
        self.edge = (seconds * self.sample_rate).max(3.0);
        self.length = length.max(1.0);
        self.force = force;
        self.scratch = 0.12 * hardness;
    }

    fn is_done(&self) -> bool {
        self.age >= self.length + self.edge
    }

    /// Толчок струны и то, насколько медиатор её при этом глушит.
    #[inline]
    fn next(&mut self) -> (f32, f32) {
        if self.is_done() {
            return (0.0, 0.0);
        }
        let step = |age: f32| {
            let x = (age / self.edge).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let shape = step(self.age) - step(self.age - self.length);
        self.age += 1.0;
        let noise = self.scrape.process(self.noise.next()) * self.scratch;
        let push = shape * (self.side + noise) * self.force;
        (push, 0.6 * shape)
    }

    fn reset(&mut self) {
        self.age = f32::INFINITY;
        self.scrape.state = 0.0;
    }
}

/// Усилитель. Кабинет на дорожке уже даёт провал середины и спад верха.
struct Amp {
    bass: OnePoleLp,
    oversampler: Oversampler,
    gain: Smooth,
    makeup: Smooth,
    mix: Smooth,
    rest: f32,
    rumble: FixedSvf,
    boom: FixedSvf,
    bite: FixedSvf,
    presence: Smooth,
}

impl Amp {
    fn new(sample_rate: f32) -> Self {
        let filter = |hz, damping| {
            let mut filter = FixedSvf::new(sample_rate);
            filter.set(hz, damping);
            filter
        };
        let mut bass = OnePoleLp::new();
        bass.set_cutoff(170.0, sample_rate);
        Self {
            bass,
            oversampler: Oversampler::new(),
            gain: Smooth::new(sample_rate),
            makeup: Smooth::new(sample_rate),
            mix: Smooth::new(sample_rate),
            rest: saturate(BIAS),
            rumble: filter(65.0, 1.4),
            // У Cambridge 1×12 выраженный резонанс около 190 Гц.
            boom: filter(190.0, 0.65),
            bite: filter(2_700.0, 1.1),
            presence: Smooth::new(sample_rate),
        }
    }

    fn set(&mut self, crunch: f32, presence: f32) {
        // В нуле лампа не искажает даже самый сильный щипок.
        self.mix.set((crunch * 2.5).min(1.0));
        let gain = 0.25 * 40.0_f32.powf(crunch);
        self.gain.set(gain);
        // Ручка меняет окраску, а не громкость.
        let loud = saturate(BIAS + gain) - saturate(BIAS - gain);
        self.makeup.set(2.0 / loud);
        self.presence.set(presence - 0.6);
        self.bass.state = flush(self.bass.state);
        for filter in [&mut self.rumble, &mut self.boom, &mut self.bite] {
            filter.settle();
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        // Без лишнего низа хрип не бубнит.
        let x = x - 0.5 * self.bass.process(x);
        let (gain, rest) = (self.gain.next(), self.rest);
        let (mix, makeup) = (self.mix.next(), self.makeup.next());
        // Обе ветви проходят один и тот же фильтр передискретизации без сдвига между ними.
        let x = self.oversampler.process(x, |x| {
            if mix == 0.0 {
                return x;
            }
            let tube = (saturate(BIAS + x * gain) - rest) * makeup;
            x + mix * (tube - x)
        });
        let x = self.rumble.process(x).high;
        let x = x - 0.53 * self.boom.process(x).band;
        x + self.presence.next() * self.bite.process(x).band
    }

    fn reset(&mut self) {
        self.bass.state = 0.0;
        self.oversampler.reset();
        self.gain.reset();
        self.makeup.reset();
        self.mix.reset();
        self.presence.reset();
        self.rumble.reset();
        self.boom.reset();
        self.bite.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_amp_does_not_add_tube_harmonics() {
        // На входе синус 500 Гц. Измеряем вторую гармонику после переходного процесса.
        let second = |crunch| {
            let mut amp = Amp::new(48_000.0);
            amp.set(crunch, 0.6);
            let (mut sin, mut cos) = (0.0, 0.0);
            for i in 0..9_600 {
                let phase = TAU * (i % 96) as f32 / 96.0;
                let y = amp.process(phase.sin());
                if i >= 4_800 {
                    sin += y * (2.0 * phase).sin();
                    cos += y * (2.0 * phase).cos();
                }
            }
            sin.hypot(cos) / 2_400.0
        };
        assert!(second(0.0) < 1e-5);
        assert!(second(0.5) > 0.01);
    }
}
