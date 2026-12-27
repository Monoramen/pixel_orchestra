//! Байты `.mid` → [`Phrase`]. Без ECS и файловой системы.

use std::{collections::HashMap, fmt};

use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
use synth_engine::BASE_KEY;

use super::{Chord, PHRASE_STEPS, Phrase, Step};
use crate::synth::bank::Track;

/// Нота с такой силой и сильнее — громкая.
const LOUD_VELOCITY: u8 = 80;
/// На сколько полутонов сдвинуть каждую из 12 нот, начиная с «до», до пентатоники до-ре-ми-соль-ля.
/// Если до двух ступеней одинаково далеко, берётся нижняя.
const TO_PENTATONIC: [i8; 12] = [0, -1, 0, -1, 0, -1, 1, 0, -1, 0, -1, 1];

/// Почему из файла не вышла фраза.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    NotMidi(String),
    /// Формат 2: в файле несколько отдельных мелодий.
    ManySongs,
    /// Время в кадрах SMPTE, а не в долях такта.
    Smpte,
    NoNotes,
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NotMidi(reason) => write!(f, "это не MIDI-файл или он испорчен ({reason})"),
            Self::ManySongs => write!(f, "нужен формат 0 или 1, а это формат 2"),
            Self::Smpte => write!(f, "время записано в кадрах SMPTE, а нужно в долях такта"),
            Self::NoNotes => write!(f, "в первом такте нет нот"),
        }
    }
}

/// Что пришлось поправить, чтобы файл стал фразой.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fixes {
    /// Сколько нот отброшено, потому что они после первого такта.
    pub late: usize,
    /// Сколько нот встало на ближайшую ступень пентатоники.
    pub moved: usize,
}

/// Нота как в файле, время в тиках от начала.
pub(crate) struct RawNote {
    pub(crate) channel: u8,
    pub(crate) key: u8,
    pub(crate) velocity: u8,
    pub(crate) start: u64,
    /// `None` — ноту так и не отпустили.
    pub(crate) end: Option<u64>,
}

/// Вся запись без округления до сетки и переноса на ступени пентатоники.
pub(crate) fn recording(bytes: &[u8]) -> Result<(u64, Vec<RawNote>), FileError> {
    // На такой частоте кадров midly 0.5.3 паникует: число −128 нельзя сменить на +128 в `i8`.
    // Заголовок ищется везде: файл бывает завёрнут в RIFF.
    let mut headers = bytes.windows(13);
    if headers.any(|header| header.starts_with(b"MThd") && header[12] == 0x80) {
        return Err(FileError::Smpte);
    }
    let smf = Smf::parse(bytes).map_err(|error| FileError::NotMidi(error.to_string()))?;
    if smf.header.format == Format::Sequential {
        return Err(FileError::ManySongs);
    }
    let Timing::Metrical(ticks_per_beat) = smf.header.timing else {
        return Err(FileError::Smpte);
    };
    let ticks_per_beat = u64::from(ticks_per_beat.as_int());
    if ticks_per_beat == 0 {
        return Err(FileError::NotMidi("в доле ноль тиков".into()));
    }
    let notes = smf.tracks.iter().flat_map(|events| notes(events)).collect();
    Ok((ticks_per_beat, notes))
}

/// Первый темп в файле, ударов в минуту. Файл уже должна была прочитать [`recording`].
pub(crate) fn tempo(bytes: &[u8]) -> Option<u32> {
    let smf = Smf::parse(bytes).ok()?;
    let mut events = smf.tracks.iter().flatten();
    events.find_map(|event| match event.kind {
        TrackEventKind::Meta(MetaMessage::Tempo(beat)) if beat.as_int() > 0 => {
            Some((60_000_000.0 / f64::from(beat.as_int())).round() as u32)
        }
        _ => None,
    })
}

/// Первый такт 4/4 из файла. Ударным высота не важна: они все встают на `BASE_KEY`.
pub fn parse(bytes: &[u8], track: Track) -> Result<(Phrase, Fixes), FileError> {
    let (ticks_per_beat, notes) = recording(bytes)?;
    // До ближайшей 1/16, в доле их четыре.
    let to_steps = |ticks: u64| ((ticks * 8 + ticks_per_beat) / (ticks_per_beat * 2)) as usize;

    let is_drum = track.is_drum();
    let mut steps = [Step::default(); PHRASE_STEPS];
    let mut fixes = Fixes::default();
    for note in notes {
        let start = to_steps(note.start);
        let Some(step) = steps.get_mut(start) else {
            fixes.late += 1;
            continue;
        };
        let length = match note.end {
            Some(end) => to_steps(end - note.start).clamp(1, PHRASE_STEPS),
            None => PHRASE_STEPS - start,
        };
        let key = if is_drum {
            BASE_KEY
        } else {
            let shift = TO_PENTATONIC[usize::from(note.key % 12)];
            fixes.moved += usize::from(shift != 0);
            note.key.saturating_add_signed(shift)
        };
        // У шага одна длина и одна сила: берутся наибольшие.
        step.keys |= (1 as Chord) << key;
        step.length = step.length.max(length as u8);
        step.loud |= note.velocity >= LOUD_VELOCITY;
    }
    if steps.iter().all(|step| step.keys == 0) {
        return Err(FileError::NoNotes);
    }
    Ok((Phrase { steps }, fixes))
}

fn notes(events: &[TrackEvent]) -> Vec<RawNote> {
    let mut notes: Vec<RawNote> = Vec::new();
    // Номера звучащих нот для каждого канала и клавиши, старые впереди.
    let mut sounding: HashMap<(u8, u8), Vec<usize>> = HashMap::new();
    let mut now = 0;
    for event in events {
        now += u64::from(event.delta.as_int());
        let TrackEventKind::Midi { channel, message } = event.kind else {
            continue;
        };
        let (key, velocity) = match message {
            MidiMessage::NoteOn { key, vel } => (key.as_int(), vel.as_int()),
            MidiMessage::NoteOff { key, .. } => (key.as_int(), 0),
            _ => continue,
        };
        let same_key = sounding.entry((channel.as_int(), key)).or_default();
        if velocity > 0 {
            same_key.push(notes.len());
            notes.push(RawNote {
                channel: channel.as_int(),
                key,
                velocity,
                start: now,
                end: None,
            });
        } else if !same_key.is_empty() {
            // В живой записи клавишу иногда отпускают позже, чем началась следующая такая же нота.
            // Поэтому отпускание закрывает самую старую, иначе новая оборвётся.
            notes[same_key.remove(0)].end = Some(now);
        }
    }
    notes
}
