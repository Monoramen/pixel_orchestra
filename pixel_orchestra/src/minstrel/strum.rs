//! Бой по струнам: когда рука идёт вниз и вверх. Если играет песня, удары берутся из её шагов,
//! а в тишине музыкант держит тот же темп сам. Без ECS и звука.

use std::collections::VecDeque;

use crate::{
    art::folk::{DRAW_FRAMES, STRUM_FRAMES},
    sequencer::{LOOKAHEAD, StepAt, step_seconds},
};

/// Кадр доставания инструмента длится столько секунд.
const DRAW_SECONDS: f32 = 0.09;
/// Первый удар в тишине — через столько секунд после того, как инструмент в руках.
const START_DELAY: f64 = 0.12;
/// Рука бьёт через шаг: на каждую восьмую.
const STEPS_PER_STRUM: usize = 2;
/// Вспышка от удара гаснет за столько секунд.
const FLASH_SECONDS: f32 = 0.22;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strum {
    /// Когда прозвучит, в секундах аудиочасов.
    pub at: f64,
    /// Сколько секунд до следующего удара.
    pub long: f64,
    /// Удар вниз приходится на сильную долю.
    pub is_down: bool,
    /// Номер удара: по нему выбираются ноты и частицы.
    pub index: u32,
}

/// Где инструмент.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Hold {
    #[default]
    Away,
    Drawing(f32),
    Playing,
    Stowing(f32),
}

#[derive(Debug, Default)]
pub struct Strummer {
    hold: Hold,
    /// Отправленные удары, которых ещё не слышно.
    upcoming: VecDeque<Strum>,
    heard: Option<Strum>,
    now: f64,
    count: u32,
    /// Следующий удар, если темп держит сам музыкант.
    next: Option<Strum>,
}

impl Strummer {
    pub fn is_away(&self) -> bool {
        self.hold == Hold::Away
    }

    pub fn is_playing(&self) -> bool {
        self.hold == Hold::Playing
    }

    /// Достаёт инструмент или убирает его.
    pub fn toggle(&mut self) {
        match self.hold {
            Hold::Away | Hold::Stowing(_) => self.hold = Hold::Drawing(0.0),
            Hold::Drawing(_) | Hold::Playing => self.stow(),
        }
    }

    /// Убирает инструмент за спину не торопясь.
    pub fn stow(&mut self) {
        if matches!(self.hold, Hold::Drawing(_) | Hold::Playing) {
            self.forget();
            self.hold = Hold::Stowing(0.0);
        }
    }

    /// Инструмент сразу за спиной: руки нужны для другого.
    pub fn drop_at_once(&mut self) {
        self.forget();
        self.hold = Hold::Away;
    }

    fn forget(&mut self) {
        self.upcoming.clear();
        self.next = None;
        self.heard = None;
    }

    /// Возвращает удары, которые пора отправить в звук, и удар, который стало слышно.
    ///
    /// `steps` — шаги песни, которые скоро зазвучат. `song_bpm` — темп, `is_song` — играет ли песня.
    pub fn advance(
        &mut self,
        now: f64,
        seconds: f32,
        steps: impl Iterator<Item = StepAt>,
        song_bpm: u32,
        is_song: bool,
    ) -> (Vec<Strum>, Option<Strum>) {
        // Часы начались сначала: сменилось звуковое устройство.
        if now < self.now {
            self.forget();
        }
        self.now = now;
        let total = DRAW_FRAMES as f32 * DRAW_SECONDS;
        match &mut self.hold {
            Hold::Drawing(age) => {
                *age += seconds;
                if *age >= total {
                    self.hold = Hold::Playing;
                }
            }
            Hold::Stowing(age) => {
                *age += seconds;
                if *age >= total {
                    self.hold = Hold::Away;
                }
            }
            Hold::Away | Hold::Playing => {}
        }
        if !self.is_playing() {
            return (Vec::new(), None);
        }

        let mut due = Vec::new();
        if is_song {
            self.next = None;
            for step in steps.filter(|step| step.step.is_multiple_of(STEPS_PER_STRUM)) {
                due.push(self.strum(
                    step.seconds,
                    step.bpm,
                    step.step % (2 * STEPS_PER_STRUM) == 0,
                ));
            }
        } else {
            let mut next = self.next.filter(|next| next.at >= now).unwrap_or_else(|| {
                let after_last = self.upcoming.back().or(self.heard.as_ref());
                let after_last = after_last.map_or(0.0, |last| last.at + last.long);
                self.strum(after_last.max(now + START_DELAY), song_bpm, true)
            });
            while next.at < now + LOOKAHEAD {
                due.push(next);
                next = self.strum(next.at + next.long, song_bpm, !next.is_down);
            }
            self.next = Some(next);
        }
        self.upcoming.extend(&due);

        let mut heard = None;
        while let Some(strum) = self.upcoming.pop_front_if(|strum| strum.at <= now) {
            heard = Some(strum);
        }
        self.heard = heard.or(self.heard);
        (due, heard)
    }

    fn strum(&mut self, at: f64, bpm: u32, is_down: bool) -> Strum {
        self.count += 1;
        Strum {
            at,
            long: step_seconds(bpm) * STEPS_PER_STRUM as f64,
            is_down,
            index: self.count - 1,
        }
    }

    /// Кадр движения `Clip::Play`: кисть касается струн ровно в тот миг, когда их слышно.
    pub fn frame(&self) -> usize {
        let drawn = |age: f32| ((age / DRAW_SECONDS) as usize).min(DRAW_FRAMES - 1);
        match self.hold {
            Hold::Away => 0,
            Hold::Drawing(age) => drawn(age),
            Hold::Stowing(age) => DRAW_FRAMES - 1 - drawn(age),
            Hold::Playing => {
                let half = STRUM_FRAMES / 2;
                // До первого удара рука ждёт над струнами.
                let Some(strum) = self.heard else {
                    return DRAW_FRAMES + STRUM_FRAMES - 1;
                };
                let part = ((self.now - strum.at) / strum.long).clamp(0.0, 0.999);
                let start = if strum.is_down { 0 } else { half };
                DRAW_FRAMES + start + (part * half as f64) as usize
            }
        }
    }

    /// Насколько ярка вспышка последнего удара, от 0 до 1, и был ли он вниз.
    pub fn flash(&self) -> (f32, bool) {
        let Some(strum) = self.heard.filter(|_| self.is_playing()) else {
            return (0.0, false);
        };
        let age = (self.now - strum.at) as f32;
        ((1.0 - age / FLASH_SECONDS).clamp(0.0, 1.0), strum.is_down)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;
    const BPM: u32 = 90;

    fn ready() -> Strummer {
        let mut strummer = Strummer::default();
        strummer.toggle();
        for frame in 0..DRAW_FRAMES {
            assert_eq!(strummer.frame(), frame);
            strummer.advance(0.0, DRAW_SECONDS + 1e-4, std::iter::empty(), BPM, false);
        }
        assert!(strummer.is_playing());
        strummer
    }

    #[test]
    fn alone_he_keeps_the_tempo_and_strikes_when_it_is_heard() {
        let mut strummer = ready();
        let (mut sent, mut heard) = (Vec::new(), Vec::new());
        for frame in 1..240 {
            let now = f64::from(frame) * FRAME;
            let (due, strum) = strummer.advance(now, FRAME as f32, std::iter::empty(), BPM, false);
            assert!(
                due.iter().all(|strum| strum.at > now),
                "звук отправлен заранее"
            );
            sent.extend(due);
            if let Some(strum) = strum {
                assert!(now - strum.at < FRAME + 1e-9);
                let first = if strum.is_down { 0 } else { STRUM_FRAMES / 2 };
                assert_eq!(strummer.frame(), DRAW_FRAMES + first);
                assert!(strummer.flash().0 > 0.8);
                heard.push(strum);
            }
        }
        assert!(heard.len() > 8 && sent.starts_with(&heard));
        for pair in heard.windows(2) {
            let step = pair[1].at - pair[0].at;
            assert!((step - 2.0 * step_seconds(BPM)).abs() < 1e-9);
            assert_ne!(pair[0].is_down, pair[1].is_down);
        }
    }

    #[test]
    fn with_the_song_he_strikes_on_its_steps() {
        let mut strummer = ready();
        let steps = (0..4).map(|step| StepAt {
            step,
            seconds: 0.05 + step as f64 * 0.01,
            bpm: BPM,
            shift: 0,
        });
        let (due, _) = strummer.advance(0.0, 0.0, steps, BPM, true);
        let due: Vec<_> = due.iter().map(|strum| (strum.at, strum.is_down)).collect();
        assert_eq!(due, [(0.05, true), (0.07, false)]);
    }

    #[test]
    fn after_a_pause_missed_strikes_stay_silent() {
        let mut strummer = ready();
        strummer.advance(1.0, 0.0, std::iter::empty(), BPM, false);
        let (due, _) = strummer.advance(60.0, 0.0, std::iter::empty(), BPM, false);
        assert!(due.len() <= 1 && due.iter().all(|strum| strum.at >= 60.0));
    }

    #[test]
    fn stowed_instrument_makes_no_sound() {
        let mut strummer = ready();
        strummer.advance(1.0, 0.0, std::iter::empty(), BPM, false);
        strummer.toggle();
        let (due, heard) = strummer.advance(2.0, 1.0, std::iter::empty(), BPM, false);
        assert!(due.is_empty() && heard.is_none() && strummer.is_away());
    }
}
