//! Песня для файла: ноты, звуки по именам и ручки. Без ECS.

use serde::{Deserialize, Serialize};
use synth_engine::{MachineKind, ParamId, TrackKit};

use super::{PHRASE_STEPS, Song, SongTrack, Step, TRACKS, chord, keys_of};
use crate::synth::bank::{BANK, find};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sheet(Vec<Row>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Row {
    /// Имя звука в банке. `None` — дорожку ещё не открыли.
    sound: Option<String>,
    machine: String,
    params: Vec<f32>,
    notes: Vec<Notes>,
}

/// Всё, что начинается в одном шаге.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Notes {
    step: usize,
    keys: Vec<u8>,
    length: u8,
    loud: bool,
}

/// Сколько ручек было, пока LFO было два, а фильтров, волн LFO и мест для него — меньше.
const OLD_COUNT: usize = 41;

/// Выбор из списка хранится долей от его длины, поэтому после удлинения списка старая доля
/// указала бы на соседа. Здесь старые ручки переводятся на нынешние, недостающие встают как обычно.
fn renewed(params: &[f32], machine: MachineKind) -> Vec<f32> {
    use ParamId::*;
    let mut params = params.to_vec();
    if params.len() != OLD_COUNT {
        return params;
    }
    for (param, old_count) in [
        (FilterType, 5.0),
        (Lfo1Dest, 18.0),
        (Lfo2Dest, 18.0),
        (Lfo1Wave, 7.0),
        (Lfo2Wave, 7.0),
    ] {
        let place = &mut params[param.index()];
        let choice = (*place * (old_count - 1.0)).round();
        // Испорченное число остаётся испорченным: его отсеет проверка границ.
        if (0.0..=1.0).contains(place) {
            *place = param.info(machine).to_position(choice);
        }
    }
    params.extend(&TrackKit::new(machine).params[OLD_COUNT..]);
    params
}

impl Row {
    fn new(track: &SongTrack) -> Self {
        let steps = track.steps.iter().enumerate();
        let notes = steps.filter(|(_, step)| step.keys != 0);
        Self {
            sound: track.source.map(|sound| BANK[sound].id.into()),
            machine: format!("{:?}", track.kit.machine),
            params: track.kit.params.into(),
            notes: notes
                .map(|(step, notes)| Notes {
                    step,
                    keys: keys_of(notes.keys).collect(),
                    length: notes.length,
                    loud: notes.loud,
                })
                .collect(),
        }
    }

    /// `None`, если в файле звук, которого нет, или числа вне границ.
    fn read(&self, index: usize, before: SongTrack) -> Option<SongTrack> {
        let source = match &self.sound {
            Some(id) => Some(find(id).filter(|sound| BANK[*sound].track.index() == index)?),
            None => None,
        };
        let mut machines = MachineKind::ALL.into_iter();
        let machine = machines.find(|machine| format!("{machine:?}") == self.machine)?;
        let params: [f32; ParamId::COUNT] = renewed(&self.params, machine).try_into().ok()?;
        if !params.iter().all(|param| (0.0..=1.0).contains(param)) {
            return None;
        }
        let mut steps = [Step::default(); PHRASE_STEPS];
        for notes in &self.notes {
            let is_right = (1..=PHRASE_STEPS).contains(&usize::from(notes.length))
                && !notes.keys.is_empty()
                && notes.keys.iter().all(|key| *key < 128);
            *steps.get_mut(notes.step).filter(|_| is_right)? = Step {
                keys: chord(&notes.keys),
                length: notes.length,
                loud: notes.loud,
            };
        }
        Some(SongTrack {
            source,
            kit: TrackKit { machine, params },
            steps,
            phrase: None,
            ..before
        })
    }
}

impl Song {
    pub fn sheet(&self) -> Sheet {
        Sheet(self.tracks.iter().map(Row::new).collect())
    }

    /// Кладёт записанную песню вместо своей. Испорченная ничего не меняет, тогда ответ `false`.
    pub fn lay_sheet(&mut self, sheet: &Sheet) -> bool {
        let rows = sheet.0.iter().zip(self.tracks).enumerate();
        let tracks: Option<Vec<_>> = rows
            .map(|(index, (row, now))| row.read(index, now))
            .collect();
        let tracks = tracks.and_then(|tracks| <[SongTrack; TRACKS]>::try_from(tracks).ok());
        if let Some(tracks) = tracks {
            self.tracks = tracks;
        }
        tracks.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::bank::Track;

    #[test]
    fn song_returns_from_the_file_with_notes_sounds_and_knobs() {
        let mut song = Song::all_open();
        song.put_sound(find("mushroom").unwrap());
        song.add_note(Track::Lead.index(), 2, 13);
        song.set_length(Track::Lead.index(), 13, 3);
        song.add_note(Track::Pad.index(), 0, 0);
        song.add_note(Track::Pad.index(), 3, 0);
        song.toggle_loud(Track::Pad.index(), 0);
        song.turn(Track::Pad.index(), ParamId::Cutoff, 0.31);
        let text = ron::to_string(&song.sheet()).unwrap();
        let mut other = Song::default();
        assert!(other.lay_sheet(&ron::from_str(&text).unwrap()));
        assert_eq!(other.tracks, song.tracks);
    }

    #[test]
    fn song_saved_with_two_lfos_keeps_its_filters() {
        use synth_engine::ParamId::*;
        let song = Song::all_open();
        let mut sheet = song.sheet();
        for row in &mut sheet.0 {
            row.params.truncate(OLD_COUNT);
            // Так это лежало в файле: номер из прежнего, короткого списка.
            for (param, place) in [
                (FilterType, 1.0 / 4.0),
                (Lfo1Dest, 13.0 / 17.0),
                (Lfo1Wave, 6.0 / 6.0),
                (Lfo2Dest, 0.0),
                (Lfo2Wave, 1.0 / 6.0),
            ] {
                row.params[param.index()] = place;
            }
        }
        let mut other = Song::default();
        assert!(other.lay_sheet(&sheet));
        for track in &other.tracks {
            let units = |param: ParamId| {
                let info = param.info(track.kit.machine);
                info.to_units(track.kit.params[param.index()])
            };
            assert_eq!(units(FilterType), 1.0);
            assert_eq!(units(Lfo1Dest), 13.0);
            assert_eq!(units(Lfo1Wave), 6.0);
            assert_eq!(units(Lfo3Depth), 0.0);
        }
    }

    #[test]
    fn unknown_sound_does_not_touch_the_song() {
        let mut sheet = Song::all_open().sheet();
        sheet.0[4].sound = Some("trombone".into());
        let mut song = Song::default();
        assert!(!song.lay_sheet(&sheet));
        assert!(!song.is_open(0));
        sheet.0.truncate(2);
        assert!(!song.lay_sheet(&sheet));
    }
}
