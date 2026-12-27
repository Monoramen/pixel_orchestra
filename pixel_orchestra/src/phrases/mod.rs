//! Фразы: такты музыки из MIDI-файлов, по шесть на каждую дорожку.
//!
//! Файлы лежат в `assets/midi/` и вшиты в игру. Чтобы заменить фразу, положите рядом с программой
//! `assets/midi/<id>.mid`. Записывать в до мажоре: бас от клавиши 36, синты от 60.

pub mod file;

use bevy::prelude::*;

use crate::synth::bank::Track;

/// Шагов во фразе: один такт 4/4 шестнадцатыми.
pub const PHRASE_STEPS: usize = 16;
pub const PHRASES_PER_TRACK: usize = 6;

/// Набор клавиш: бит с номером клавиши. Так аккорд занимает одно число.
pub type Chord = u128;

pub fn keys_of(chord: Chord) -> impl Iterator<Item = u8> {
    (0..128).filter(move |key| chord >> key & 1 == 1)
}

pub fn chord(keys: &[u8]) -> Chord {
    keys.iter().fold(0, |chord, key| chord | 1 << key)
}

/// Восемь высот баса и синтов снизу вверх, в полутонах от нижней: до ре ми соль ля до ре ми.
pub const RUNGS: [u8; 8] = [0, 2, 4, 7, 9, 12, 14, 16];

/// Ближайшая из восьми высот и точно ли клавиша на ней стоит. Из двух одинаково близких берётся нижняя.
pub fn rung(track: Track, key: u8) -> (usize, bool) {
    let far = |rung: &usize| (track.home_keys()[0] + RUNGS[*rung]).abs_diff(key);
    let nearest = (0..RUNGS.len()).min_by_key(far).unwrap_or(0);
    (nearest, far(&nearest) == 0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Step {
    /// Клавиши в до мажоре, как в файле. Ноль — пустой шаг.
    pub keys: Chord,
    /// Сколько шагов тянется нота, от 1 до 16. У пустого шага ноль.
    pub length: u8,
    pub loud: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Phrase {
    pub steps: [Step; PHRASE_STEPS],
}

/// Вшитый файл фразы.
pub struct PhraseFile {
    /// Имя файла без `.mid`.
    pub id: &'static str,
    pub track: Track,
    bytes: &'static [u8],
}

macro_rules! phrase_files {
    ($($track:ident: $($id:literal)+;)+) => {
        [$($(PhraseFile {
            id: $id,
            track: Track::$track,
            bytes: include_bytes!(concat!("../../assets/midi/", $id, ".mid")),
        },)+)+]
    };
}

/// По дорожкам, в порядке `Track::ALL`.
pub const PHRASE_FILES: [PhraseFile; Track::ALL.len() * PHRASES_PER_TRACK] = phrase_files! {
    Kick: "kick_walk" "kick_stroll" "kick_heart" "kick_skip" "kick_train" "kick_swing";
    Snare: "snare_clap" "snare_echo" "snare_march" "snare_knock" "snare_slow" "snare_tag";
    Hat: "hat_tick" "hat_chirp" "hat_rain" "hat_gallop" "hat_rustle" "hat_sparks";
    Bass: "bass_croak" "bass_stomp" "bass_breath" "bass_ladder" "bass_swing" "bass_hop";
    Lead: "lead_down" "lead_steps" "lead_call" "lead_ask" "lead_sparks" "lead_echo";
    Pad: "pad_glow" "pad_evening" "pad_waves" "pad_beacon" "pad_round" "pad_glints";
};

/// Прочитанные фразы, в порядке `PHRASE_FILES`.
#[derive(Resource)]
pub struct Phrases(Vec<Phrase>);

impl Phrases {
    fn load() -> Self {
        let phrases = PHRASE_FILES
            .iter()
            .map(|file| read(file, own_file(file.id).as_deref()));
        Self(phrases.collect())
    }

    /// Только вшитые файлы, без замен.
    #[cfg(test)]
    pub fn built_in() -> Self {
        Self(PHRASE_FILES.iter().map(|file| read(file, None)).collect())
    }

    /// Шесть фраз дорожки.
    pub fn of(&self, track: Track) -> &[Phrase] {
        let start = track as usize * PHRASES_PER_TRACK;
        &self.0[start..start + PHRASES_PER_TRACK]
    }
}

pub struct PhrasesPlugin;

impl Plugin for PhrasesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, |mut commands: Commands| {
            commands.insert_resource(Phrases::load());
        });
    }
}

/// Фраза из файла игрока, а если его нет или он не подходит — из вшитого.
fn read(file: &PhraseFile, own: Option<&[u8]>) -> Phrase {
    let id = file.id;
    // При `cargo run` рядом с программой лежат те же файлы, что и вшиты.
    if let Some(bytes) = own.filter(|bytes| *bytes != file.bytes) {
        match parse(file, bytes) {
            Ok(phrase) => {
                info!("Фраза {id} взята из assets/midi/{id}.mid");
                return phrase;
            }
            Err(error) => warn!("{id}.mid не подходит: {error}. Беру встроенную фразу"),
        }
    }
    // Вшитые файлы проверяет тест, но испорченный при правке файл не должен ронять игру.
    parse(file, file.bytes).unwrap_or_else(|error| {
        error!("Встроенная фраза {id} испорчена: {error}. Она будет пустой");
        Phrase::default()
    })
}

fn parse(file: &PhraseFile, bytes: &[u8]) -> Result<Phrase, file::FileError> {
    let (phrase, fixes) = file::parse(bytes, file.track)?;
    let id = file.id;
    if fixes.late > 0 {
        warn!(
            "{id}.mid длиннее такта: отброшено нот после первого такта — {}",
            fixes.late
        );
    }
    if fixes.moved > 0 {
        warn!(
            "{id}.mid: нот не из до-мажорной пентатоники — {}, они встали на ближайшую ступень",
            fixes.moved
        );
    }
    Ok(phrase)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn own_file(id: &str) -> Option<Vec<u8>> {
    use std::io::ErrorKind;

    let path = bevy::asset::io::file::FileAssetReader::get_base_path()
        .join(format!("assets/midi/{id}.mid"));
    std::fs::read(&path)
        .inspect_err(|error| {
            if error.kind() != ErrorKind::NotFound {
                warn!("Не удалось прочитать {}: {error}", path.display());
            }
        })
        .ok()
}

/// В браузере нет файловой системы, там всегда встроенные фразы.
#[cfg(target_arch = "wasm32")]
pub(crate) fn own_file(_id: &str) -> Option<Vec<u8>> {
    None
}

#[cfg(test)]
mod tests;
