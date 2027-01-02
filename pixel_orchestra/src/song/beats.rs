//! Что из песни слышно прямо сейчас: по этому танцует мир. Ноты уходят в звук заранее,
//! поэтому здесь они ждут своего момента по аудиочасам. Без рендера и звука.

use bevy::prelude::*;

use super::TRACKS;
use crate::{sequencer::LOOKAHEAD, synth::Delay};

/// Удар дорожки: одна нота или аккорд.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beat {
    pub track: usize,
    /// Когда прозвучит, в секундах аудиочасов.
    pub start: f64,
    /// Сколько секунд длится весь шаг и сколько тянется самая долгая нота, вместе с зазором.
    pub step: f64,
    pub length: f64,
    pub loud: bool,
}

/// Удар, который уже прозвучал.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulse {
    /// Сколько секунд назад он начался.
    pub age: f32,
    /// Какая часть шага прошла с тех пор. Больше единицы — шаг кончился.
    pub part: f32,
    /// Нота ещё тянется.
    pub is_held: bool,
    pub loud: bool,
}

#[derive(Resource, Debug, Default)]
pub struct Beats {
    now: f64,
    /// Отправленные удары, которых ещё не слышно.
    upcoming: Vec<Beat>,
    last: [Option<Beat>; TRACKS],
}

impl Beats {
    pub(crate) fn send(&mut self, beat: Beat) {
        self.upcoming.push(beat);
    }

    /// Наступил момент `now`: удары, до которых дошло время, становятся слышны.
    pub(crate) fn advance(&mut self, now: f64) {
        self.now = now;
        let last = &mut self.last;
        self.upcoming.retain(|beat| {
            if beat.start <= now {
                last[beat.track] = Some(*beat);
            }
            // Слишком далёкий удар остался от прежнего звукового устройства: часы начались сначала.
            beat.start > now && beat.start <= now + LOOKAHEAD + Delay::LONGEST
        });
    }

    /// Последний удар дорожки, который уже слышно.
    pub fn heard(&self, track: usize) -> Option<Pulse> {
        let beat = self.last[track].filter(|beat| beat.start <= self.now)?;
        let age = self.now - beat.start;
        Some(Pulse {
            age: age as f32,
            part: (age / beat.step) as f32,
            is_held: age < beat.length,
            loud: beat.loud,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f64 = 0.125;

    fn beat(start: f64) -> Beat {
        Beat {
            track: 3,
            start,
            step: STEP,
            length: 2.0 * STEP,
            loud: true,
        }
    }

    #[test]
    fn beat_is_seen_when_it_sounds_and_not_when_it_is_sent() {
        let mut beats = Beats::default();
        beats.advance(1.0);
        beats.send(beat(1.09));
        beats.advance(1.08);
        assert_eq!(beats.heard(3), None);
        beats.advance(1.09);
        assert_eq!(beats.heard(3).map(|heard| heard.age), Some(0.0));
        assert_eq!(beats.heard(2), None);
        beats.advance(1.09 + 1.5 * STEP);
        let heard = beats.heard(3).unwrap();
        assert!((heard.part - 1.5).abs() < 1e-6 && heard.is_held);
        beats.advance(1.09 + 2.5 * STEP);
        assert!(!beats.heard(3).unwrap().is_held);
    }

    #[test]
    fn restarted_clock_forgets_old_beats() {
        let mut beats = Beats::default();
        beats.send(beat(100.0));
        beats.advance(100.0);
        beats.send(beat(100.05));
        beats.advance(0.0);
        assert_eq!(beats.heard(3), None);
        assert!(beats.upcoming.is_empty());
    }
}
