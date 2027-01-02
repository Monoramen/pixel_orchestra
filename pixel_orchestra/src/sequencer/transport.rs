//! Расчёт времени шагов. Время приходит снаружи, в секундах аудиочасов.

use std::collections::VecDeque;

use crate::{phrases::PHRASE_STEPS, world::Biome};

/// Шагов в одной доле.
pub const STEPS_PER_BEAT: usize = 4;
/// Шагов в круге музыки.
pub const LOOP_STEPS: usize = PHRASE_STEPS;

/// С каким запасом ноты отправляются в звуковой поток.
pub const LOOKAHEAD: f64 = 0.1;
/// Пауза между нажатием «играть» и первой нотой: успеть отправить её вовремя.
const START_DELAY: f64 = 0.06;

/// Скорости от черепахи до зайца, в процентах от обычной скорости местности.
pub const TEMPOS: [u32; 5] = [67, 83, 100, 117, 133];
const DEFAULT_TEMPO: usize = 2;

pub fn step_seconds(bpm: u32) -> f64 {
    60.0 / f64::from(bpm) / STEPS_PER_BEAT as f64
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepAt {
    /// Место в круге из `LOOP_STEPS`.
    pub step: usize,
    pub seconds: f64,
    /// Темп и сдвиг высоты в полутонах, с которыми звучит этот шаг.
    pub bpm: u32,
    pub shift: i8,
}

#[derive(Debug)]
pub struct Transport {
    tempo: usize,
    score_bpm: Option<u32>,
    /// Тональность партитуры, в полутонах от до мажора.
    score_shift: i8,
    /// Задаёт обычную скорость и высоту.
    biome: Biome,
    playback: Option<Playback>,
}

#[derive(Debug)]
struct Playback {
    /// Его темп и высота — это темп и высота круга: новые вступают только с первого шага.
    next: StepAt,
    /// Отправленные шаги, которые ещё не прозвучали.
    upcoming: VecDeque<StepAt>,
    current: Option<StepAt>,
}

impl Default for Transport {
    fn default() -> Self {
        Self {
            tempo: DEFAULT_TEMPO,
            score_bpm: None,
            score_shift: 0,
            biome: Biome::default(),
            playback: None,
        }
    }
}

impl Transport {
    /// Номер скорости в `TEMPOS`.
    pub fn tempo(&self) -> usize {
        self.tempo
    }

    /// Новая местность — новая скорость и высота. Вступают с начала круга.
    pub fn set_biome(&mut self, biome: Biome) {
        self.biome = biome;
    }

    /// Темп, который звучит сейчас. Пока музыка стоит — тот, с которым она начнётся.
    pub fn current_bpm(&self) -> u32 {
        match &self.playback {
            Some(playback) => playback.next.bpm,
            None => self.chosen_bpm(),
        }
    }

    /// Сдвиг высоты, который звучит сейчас.
    pub fn current_shift(&self) -> i8 {
        match &self.playback {
            Some(playback) => playback.next.shift,
            None => self.chosen_shift(),
        }
    }

    /// Выбранный темп. Если музыка играет, он вступит с начала круга.
    pub fn chosen_bpm(&self) -> u32 {
        let base = self.score_bpm.unwrap_or_else(|| self.biome.bpm());
        (base * TEMPOS[self.tempo] + 50) / 100
    }

    fn chosen_shift(&self) -> i8 {
        self.biome.shift() + self.score_shift
    }

    pub(super) fn set_score_shift(&mut self, shift: i8) {
        self.score_shift = shift;
    }

    pub(super) fn set_score_bpm(&mut self, bpm: Option<u32>) {
        self.score_bpm = bpm;
    }

    /// `None` — обычная скорость.
    pub(super) fn set_tempo(&mut self, tempo: Option<usize>) {
        self.tempo = tempo.unwrap_or(DEFAULT_TEMPO).min(TEMPOS.len() - 1);
    }

    pub fn slower(&mut self) {
        self.tempo = self.tempo.saturating_sub(1);
    }

    pub fn faster(&mut self) {
        self.tempo = (self.tempo + 1).min(TEMPOS.len() - 1);
    }

    pub fn is_playing(&self) -> bool {
        self.playback.is_some()
    }

    pub fn start(&mut self, now: f64) {
        self.playback = Some(Playback {
            next: StepAt {
                step: 0,
                seconds: now + START_DELAY,
                bpm: self.chosen_bpm(),
                shift: self.chosen_shift(),
            },
            upcoming: VecDeque::new(),
            current: None,
        });
    }

    pub fn stop(&mut self) {
        self.playback = None;
    }

    /// Шаг, который слышен сейчас.
    pub fn current(&self) -> Option<StepAt> {
        self.playback.as_ref()?.current
    }

    /// Когда зазвучит ближайший шаг.
    pub fn next_after(&self, now: f64) -> Option<f64> {
        let playback = self.playback.as_ref()?;
        let steps = playback.upcoming.iter().chain([&playback.next]);
        steps.map(|step| step.seconds).find(|at| *at >= now)
    }

    /// Возвращает шаги, которые пора отправить в звуковой поток.
    ///
    /// Если игра надолго замерла, пропущенные шаги молчат, но ритм не сбивается.
    pub fn advance(&mut self, now: f64) -> Vec<StepAt> {
        let (bpm, shift) = (self.chosen_bpm(), self.chosen_shift());
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };

        // После смены звукового устройства часы могут начаться сначала.
        if playback.next.seconds > now + LOOKAHEAD + 2.0 * step_seconds(playback.next.bpm) {
            playback.next.seconds = now + START_DELAY;
            playback.upcoming.clear();
        }

        let mut due = Vec::new();
        while playback.next.seconds < now + LOOKAHEAD {
            let mut step = playback.next;
            if step.step == 0 {
                (step.bpm, step.shift) = (bpm, shift);
            }
            if step.seconds >= now {
                due.push(step);
            }
            playback.upcoming.push_back(step);
            playback.next = StepAt {
                step: (step.step + 1) % LOOP_STEPS,
                seconds: step.seconds + step_seconds(step.bpm),
                ..step
            };
        }
        due
    }

    /// До колонок дошёл момент `heard`: он отстаёт от часов на задержку устройства.
    pub fn hear(&mut self, heard: f64) {
        let Some(playback) = &mut self.playback else {
            return;
        };
        while let Some(step) = playback.upcoming.pop_front_if(|step| step.seconds <= heard) {
            playback.current = Some(step);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Прокручивает время кадрами и собирает все отправленные шаги.
    fn run(transport: &mut Transport, from: f64, to: f64, frame: f64) -> Vec<StepAt> {
        let mut steps = Vec::new();
        let mut now = from;
        while now < to {
            steps.extend(transport.advance(now));
            now += frame;
        }
        steps
    }

    #[test]
    fn step_length_follows_the_formula() {
        assert!((step_seconds(120) - 0.125).abs() < 1e-12);
        assert!((step_seconds(90) - 1.0 / 6.0).abs() < 1e-12);
    }

    #[test]
    fn next_step_is_found_among_the_sent_ones() {
        let mut transport = Transport::default();
        assert_eq!(transport.next_after(5.0), None);
        transport.start(5.0);
        let steps = run(&mut transport, 5.0, 6.0, 0.01);
        let now = 5.99;
        let next = transport.next_after(now).unwrap();
        assert!(next >= now && next - now <= step_seconds(90));
        let sent = steps.iter().any(|step| step.seconds == next);
        assert!(sent || next >= now + LOOKAHEAD - 0.02);
    }

    #[test]
    fn steps_are_even_and_do_not_depend_on_frame_rate() {
        for frame in [0.001, 1.0 / 60.0, 0.09] {
            let mut transport = Transport::default();
            transport.start(5.0);
            let steps = run(&mut transport, 5.0, 65.0, frame);
            assert!(steps.len() > 350);
            for (index, step) in steps.iter().enumerate() {
                let expected = 5.0 + START_DELAY + index as f64 * step_seconds(90);
                assert!((step.seconds - expected).abs() < 1e-9);
                assert_eq!(step.step, index % LOOP_STEPS);
            }
        }
    }

    #[test]
    fn steps_are_sent_ahead_but_not_too_early() {
        let mut transport = Transport::default();
        transport.start(0.0);
        for frame in 0..600 {
            let now = f64::from(frame) / 60.0;
            for step in transport.advance(now) {
                assert!(step.seconds >= now && step.seconds < now + LOOKAHEAD);
            }
        }
    }

    #[test]
    fn tempo_and_pitch_change_only_at_the_start_of_a_round() {
        let mut transport = Transport::default();
        transport.start(0.0);
        let mut steps = run(&mut transport, 0.0, 0.5, 0.01);
        transport.faster();
        transport.set_biome(Biome::Beach);
        steps.extend(run(&mut transport, 0.5, 6.0, 0.01));
        assert!(steps.len() > LOOP_STEPS + 5);
        for (index, pair) in steps.windows(2).enumerate() {
            let (bpm, shift) = if index < LOOP_STEPS {
                (90, 0)
            } else {
                (117, -5)
            };
            assert_eq!((pair[0].bpm, pair[0].shift), (bpm, shift));
            let gap = pair[1].seconds - pair[0].seconds;
            assert!((gap - step_seconds(bpm)).abs() < 1e-9, "шаг {index}");
        }
    }

    #[test]
    fn biome_sets_the_usual_speed() {
        let mut transport = Transport::default();
        let speeds = |transport: &mut Transport| {
            (0..TEMPOS.len()).for_each(|_| transport.slower());
            TEMPOS.map(|_| {
                let bpm = transport.chosen_bpm();
                transport.faster();
                bpm
            })
        };
        assert_eq!(speeds(&mut transport), [60, 75, 90, 105, 120]);
        transport.set_biome(Biome::Beach);
        assert_eq!(speeds(&mut transport), [67, 83, 100, 117, 133]);
    }

    #[test]
    fn long_freeze_skips_steps_and_keeps_the_beat() {
        let mut transport = Transport::default();
        transport.start(0.0);
        run(&mut transport, 0.0, 1.0, 0.01);
        let after = transport.advance(4.0);
        assert!(after.len() <= 1);
        for step in run(&mut transport, 4.0, 5.0, 0.01) {
            let position = (step.seconds - START_DELAY) / step_seconds(90);
            assert!((position - position.round()).abs() < 1e-6);
            assert_eq!(step.step, position.round() as usize % LOOP_STEPS);
        }
    }

    #[test]
    fn clock_restart_does_not_silence_the_song() {
        let mut transport = Transport::default();
        transport.start(100.0);
        run(&mut transport, 100.0, 101.0, 0.01);
        assert!(!run(&mut transport, 0.0, 0.5, 0.01).is_empty());
    }

    #[test]
    fn cursor_shows_the_audible_step() {
        let mut transport = Transport::default();
        transport.start(0.0);
        let hear = |transport: &mut Transport, now, delay| {
            transport.advance(now);
            transport.hear(now - delay);
            transport.current().map(|step| step.step)
        };
        let second = START_DELAY + step_seconds(90) + 0.001;
        assert_eq!(hear(&mut transport, 0.0, 0.0), None);
        assert_eq!(hear(&mut transport, START_DELAY + 0.001, 0.0), Some(0));
        // Наушники отстают: второй шаг уже играет, а слышен ещё первый.
        assert_eq!(hear(&mut transport, second, 0.05), Some(0));
        assert_eq!(hear(&mut transport, second, 0.0), Some(1));
        transport.stop();
        assert_eq!(transport.current(), None);
    }

    #[test]
    fn tempo_stays_in_range() {
        let mut transport = Transport::default();
        (0..10).for_each(|_| transport.slower());
        assert_eq!(transport.tempo(), 0);
        (0..10).for_each(|_| transport.faster());
        assert_eq!(transport.tempo(), TEMPOS.len() - 1);
    }
}
