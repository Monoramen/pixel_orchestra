//! Разбор MIDI: байты одного сообщения → событие движка.

use crate::{BASE_KEY, Event, MIDI_TRACKS, ParamId};

/// Клавиша первой дорожки в режиме барабанов.
const FIRST_DRUM_KEY: u8 = 36;
/// Регулятор педали сустейна.
const PEDAL_CC: u8 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MidiMode {
    /// Канал не важен, клавиши 36–47 запускают дорожки 1–12.
    /// Регуляторы и Pitch Bend действуют на дорожку, по которой ударили последней.
    #[default]
    Drums,
    /// Каналы 1–12 — дорожки 1–12, клавиша задаёт высоту.
    Channels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiSettings {
    pub mode: MidiMode,
    /// На сколько полутонов сдвигает высоту крайнее положение Pitch Bend.
    pub bend_range: f32,
}

impl Default for MidiSettings {
    fn default() -> Self {
        Self {
            mode: MidiMode::default(),
            bend_range: 2.0,
        }
    }
}

/// Помнит дорожку, по которой ударили последней.
#[derive(Debug, Default)]
pub(crate) struct MidiInput {
    pub settings: MidiSettings,
    last_drum: u8,
}

impl MidiInput {
    /// Возвращает `None`, если сообщение неполное или движку не нужно.
    pub fn decode(&mut self, message: &[u8]) -> Option<Event> {
        let (&status, data) = message.split_first()?;
        let first = *data.first()?;
        let second = *data.get(1)?;
        if first > 127 || second > 127 {
            return None;
        }

        let channel = status & 0x0f;
        match status & 0xf0 {
            0x90 if second > 0 => {
                let (track, key) = self.note(channel, first)?;
                self.last_drum = track;
                Some(Event::NoteOn {
                    track,
                    key,
                    velocity: f32::from(second) / 127.0,
                })
            }
            // Нажатие с нулевой силой по стандарту означает отпускание.
            0x80 | 0x90 => {
                let (track, key) = self.note(channel, first)?;
                Some(Event::NoteOff { track, key })
            }
            0xb0 if first == 120 || first == 123 => Some(Event::AllOff),
            0xb0 if first == PEDAL_CC => Some(Event::Pedal {
                track: self.controlled_track(channel)?,
                down: second >= 64,
            }),
            0xb0 => Some(Event::Param {
                param: ParamId::from_midi_cc(first)?,
                track: self.controlled_track(channel)?,
                value: f32::from(second) / 127.0,
            }),
            0xe0 => {
                let position = i16::from(second) * 128 + i16::from(first) - 8192;
                Some(Event::Bend {
                    track: self.controlled_track(channel)?,
                    semitones: f32::from(position) / 8192.0 * self.settings.bend_range,
                })
            }
            _ => None,
        }
    }

    fn note(&self, channel: u8, key: u8) -> Option<(u8, u8)> {
        match self.settings.mode {
            MidiMode::Drums => {
                let track = key.checked_sub(FIRST_DRUM_KEY)?;
                existing(track).map(|track| (track, BASE_KEY))
            }
            MidiMode::Channels => existing(channel).map(|track| (track, key)),
        }
    }

    fn controlled_track(&self, channel: u8) -> Option<u8> {
        match self.settings.mode {
            MidiMode::Drums => Some(self.last_drum),
            MidiMode::Channels => existing(channel),
        }
    }
}

fn existing(track: u8) -> Option<u8> {
    (usize::from(track) < MIDI_TRACKS).then_some(track)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels() -> MidiInput {
        MidiInput {
            settings: MidiSettings {
                mode: MidiMode::Channels,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn drum_keys_start_tracks_at_the_base_pitch() {
        let mut midi = MidiInput::default();
        for (key, track) in [(36, 0), (47, 11)] {
            let event = midi.decode(&[0x99, key, 127]);
            let expected = Event::NoteOn {
                track,
                key: BASE_KEY,
                velocity: 1.0,
            };
            assert_eq!(event, Some(expected));
        }
        assert_eq!(midi.decode(&[0x90, 35, 100]), None);
        assert_eq!(midi.decode(&[0x90, 48, 100]), None);
    }

    #[test]
    fn channel_selects_the_track_and_key_the_pitch() {
        let mut midi = channels();
        assert!(matches!(
            midi.decode(&[0x92, 72, 64]),
            Some(Event::NoteOn {
                track: 2,
                key: 72,
                ..
            })
        ));
        assert_eq!(midi.decode(&[0x9c, 72, 64]), None);
    }

    #[test]
    fn zero_velocity_is_note_off() {
        let off = Some(Event::NoteOff { track: 0, key: 60 });
        assert_eq!(channels().decode(&[0x90, 60, 0]), off);
        assert_eq!(channels().decode(&[0x80, 60, 64]), off);
    }

    #[test]
    fn bend_covers_the_whole_range() {
        let mut midi = channels();
        for (low, high, expected) in [(0, 0, -2.0), (0, 64, 0.0), (127, 127, 2.0)] {
            let Some(Event::Bend { track, semitones }) = midi.decode(&[0xe1, low, high]) else {
                panic!("нет события");
            };
            assert_eq!(track, 1);
            assert!((semitones - expected).abs() < 0.001, "{semitones}");
        }
    }

    #[test]
    fn controllers_follow_the_last_drum() {
        let mut midi = MidiInput::default();
        midi.decode(&[0x90, 40, 100]);
        midi.decode(&[0x80, 36, 0]);
        let expected = Event::Param {
            track: 4,
            param: ParamId::Knob1,
            value: 1.0,
        };
        assert_eq!(midi.decode(&[0xb0, 16, 127]), Some(expected));
    }

    #[test]
    fn pedal_is_down_from_the_middle_of_its_range() {
        for (value, down) in [(0, false), (63, false), (64, true), (127, true)] {
            let expected = Event::Pedal { track: 3, down };
            assert_eq!(channels().decode(&[0xb3, 64, value]), Some(expected));
        }
        assert_eq!(ParamId::from_midi_cc(PEDAL_CC), None);
    }

    #[test]
    fn panic_controllers_stop_everything() {
        for cc in [120, 123] {
            assert_eq!(channels().decode(&[0xb0, cc, 0]), Some(Event::AllOff));
        }
    }

    #[test]
    fn broken_and_foreign_messages_are_ignored() {
        let messages: [&[u8]; 7] = [
            &[],
            &[0x90],
            &[0x90, 60],
            &[0x90, 200, 100],
            &[60, 60, 60],
            &[0xf8],
            &[0xd0, 10],
        ];
        for message in messages {
            assert_eq!(MidiInput::default().decode(message), None, "{message:?}");
        }
    }
}
