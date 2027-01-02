//! Концерт электропиано: `cargo run -- rhodes`. Пока ребёнок гуляет, `Rhodes` играет длинную
//! последовательность аккордов из `music_theory` по общим часам музыки, поэтому сетку можно включить поверх.
//! Ручки электропиано крутят в приборе: там оно гость, `GUEST`.

pub(crate) mod score;
mod view;

use bevy::prelude::*;
use bevy_seedling::prelude::{Audio, AudioTime};
use synth_engine::{Destination, MachineKind, ParamId, ParamId::*, TrackKit};

use crate::{
    items::{SpawnItems, Wakes},
    sequencer::{SendSteps, Sequencer, StepAt, StepDue, step_seconds},
    song::{Beat, Beats, GUEST, PlaySong, Song},
    state::GameState,
    synth::{CONCERT, Sounds, When, bank::Track},
    world::{StreamChunks, WorldMap},
};
use score::Score;

/// Клавишу держат столько шагов, дальше ноту тянет педаль.
const PRESS: f64 = 0.9;
/// Педаль меняют вместе с аккордом, а нажимают, когда взят уже весь аккорд.
const PEDAL_DELAY: f64 = 0.08;

#[derive(Resource)]
struct Concert {
    score: Score,
    /// Такт и шаг, которые отправлены последними.
    sent: Option<(usize, usize)>,
    /// Отправленные аккорды, которых ещё не слышно: когда зазвучат, такт и шаг.
    upcoming: Vec<(f64, usize, usize)>,
    /// Такт и шаг аккорда, который слышно.
    heard: Option<(usize, usize)>,
}

impl Default for Concert {
    fn default() -> Self {
        Self {
            score: Score::new(),
            sent: None,
            upcoming: Vec::new(),
            heard: None,
        }
    }
}

/// С чего начинает звук: мягкий, со стереотремоло: он ходит между колонками четыре раза за такт.
pub(crate) fn piano() -> TrackKit {
    let to_pan = Destination::ALL
        .iter()
        .position(|place| *place == Destination::Param(ParamId::Pan))
        .expect("LFO умеет крутить панораму");
    TrackKit::new(MachineKind::Rhodes)
        .with(Level, -6.8)
        .with(AmpAttack, 0.003)
        .with(AmpRelease, 0.25)
        .with(Cutoff, 4_500.0)
        .with(Lfo1Speed, 32.0)
        .with(Lfo1Mult, 4.0)
        .with(Lfo1Dest, to_pan as f32)
        .with(Lfo1Depth, 0.2)
}

impl Concert {
    /// Отправляет ноты шага. Под аккорды вспыхивают фонари, под бас вздрагивают кусты.
    fn play(&mut self, at: StepAt, sounds: &mut Sounds, beats: &mut Beats) {
        // Круг пошёл сначала, значит, наступил следующий такт. После паузы тоже.
        let bar = match self.sent {
            Some((bar, step)) if at.step <= step => bar + 1,
            Some((bar, _)) => bar,
            None => 0,
        };
        self.sent = Some((bar, at.step));

        let chord = self.score.chord(bar, at.step);
        let step = step_seconds(at.bpm);
        if chord.start == at.step {
            sounds.pedal(CONCERT, false, When::At(at.seconds));
            sounds.pedal(CONCERT, true, When::At(at.seconds + PEDAL_DELAY));
            self.upcoming.push((at.seconds, bar, at.step));
        }
        let strikes = self.score.strikes(bar, at.step);
        for strike in &strikes {
            let key = strike.key.saturating_add_signed(at.shift);
            let start = When::At(at.seconds + strike.delay);
            sounds.press(CONCERT, key, strike.velocity, start);
            sounds.note_off(CONCERT, key, When::At(at.seconds + PRESS * step));
        }
        let has = |key: u8| strikes.iter().any(|strike| strike.key == key);
        for (track, key) in [(Track::Kick, chord.bass), (Track::Pad, chord.voices[0])] {
            if has(key) {
                beats.send(Beat {
                    track: track.index(),
                    start: at.seconds,
                    step,
                    length: step,
                    loud: chord.start == at.step,
                });
            }
        }
    }

    fn advance(&mut self, now: f64) {
        let heard = &mut self.heard;
        self.upcoming.retain(|(start, bar, step)| {
            if *start <= now {
                *heard = Some((*bar, *step));
            }
            *start > now
        });
    }
}

pub struct ConcertPlugin;

impl Plugin for ConcertPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Concert>().init_resource::<Song>();
        app.world_mut().resource_mut::<Song>().invite(piano());
        app.add_plugins(view::ViewPlugin)
            .add_systems(crate::ENTER_WORLD, crate::start_music)
            .add_systems(
                Update,
                (
                    play_concert.after(SendSteps).before(PlaySong),
                    light_lanterns.after(StreamChunks).before(SpawnItems),
                )
                    .run_if(not(in_state(GameState::Loading))),
            );
    }
}

fn play_concert(
    clock: Res<Time<Audio>>,
    sequencer: Res<Sequencer>,
    song: Res<Song>,
    mut due: MessageReader<StepDue>,
    mut concert: ResMut<Concert>,
    mut sounds: ResMut<Sounds>,
    mut beats: ResMut<Beats>,
) {
    sounds.set_kit(CONCERT, song.kit(GUEST));
    for StepDue(at) in due.read() {
        concert.play(*at, &mut sounds, &mut beats);
    }
    concert.advance(clock.now().0);
    if !sequencer.is_playing() {
        concert.upcoming.clear();
        concert.heard = None;
    }
}

/// Все фонари уже горят: карточки спящих спорили бы с аккордами.
fn light_lanterns(map: Res<WorldMap>, mut wakes: ResMut<Wakes>) {
    if map.is_changed() {
        for spot in map.chunks().filter_map(|(_, chunk)| chunk.lantern) {
            wakes.rouse(spot);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
