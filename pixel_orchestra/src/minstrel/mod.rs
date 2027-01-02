//! Странствующий музыкант: чем он занят, когда не идёт, и как мир на него светит.
//!
//! Ходит, прыгает и рубит он как все герои, этим ведает `player`. Здесь — игра на лютне в такт песне,
//! внимание к спящим источникам, радость находке и частицы вокруг. Кадры ему даёт `art::modelled`.

pub(crate) mod aura;
mod strum;

use std::sync::Arc;

use bevy::prelude::*;
use bevy_seedling::prelude::{Audio, AudioTime};

use crate::{
    art::{
        GameArt,
        folk::{Clip, Shot},
        hero::Figure,
        modelled::{self, Who},
        painted,
        pixels::PixelSheet,
        skin::Skin,
        style::Style,
    },
    controls::{Action, Bindings, Controls},
    items::{SourceWoke, Wakes},
    light::{Glow, LIGHT_Z},
    player::{DrawPlayer, MovePlayer, Player},
    sequencer::{Sequencer, StepDue},
    song::{Beats, PlaySong},
    state::{GameState, in_world},
    synth::{Foley, Sounds, When, bank::Track},
    world::SHADOWS_Z,
};
use aura::{Aura, Source};
use strum::{Strum, Strummer};

const JOY_FRAME: f32 = 0.09;
const LISTEN_FRAME: f32 = 0.28;
/// Столько музыкант стоит без дела, прежде чем начнёт прислушиваться.
const UNTIL_LISTENING: f32 = 1.6;
/// С такого расстояния слышно спящий источник.
const HEARING: f32 = 88.0;
/// Радость — два круга движения.
const JOYS: usize = 2;
/// Свет музыканта шире на столько пикселей в миг удара.
const FLASH_LIGHT: f32 = 12.0;
/// Аккорды: ступени пентатоники, поэтому лютня не спорит ни с одной фразой.
const CHORDS: [[usize; 3]; 4] = [[0, 3, 5], [4, 5, 7], [2, 3, 5], [1, 3, 6]];
/// Струны аккорда звучат одна за другой.
const STRING_GAP: f64 = 0.022;
/// Поверх песни лютня тише, чем одна.
const ALONE: f32 = 0.75;
const WITH_SONG: f32 = 0.4;

/// Дело, которое длится сколько положено и кончается само.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Act {
    #[default]
    None,
    Rejoice(f32),
    Listen(f32),
}

impl Act {
    /// Движение и кадр. `None` — дело сделано.
    fn frame(self) -> Option<(Clip, usize)> {
        let (clip, age, long, rounds) = match self {
            Self::None => return None,
            Self::Rejoice(age) => (Clip::Celebrate, age, JOY_FRAME, JOYS),
            Self::Listen(age) => (Clip::Listen, age, LISTEN_FRAME, usize::MAX),
        };
        let frame = (age / long) as usize;
        (frame / clip.frames() < rounds).then_some((clip, frame % clip.frames()))
    }

    fn advance(&mut self, seconds: f32) {
        match self {
            Self::None => {}
            Self::Rejoice(age) | Self::Listen(age) => *age += seconds,
        }
        if self.frame().is_none() {
            *self = Self::None;
        }
    }
}

#[derive(Resource, Default)]
pub struct Minstrel {
    act: Act,
    strummer: Strummer,
    aura: Aura,
    /// Сколько секунд стоит без дела.
    idle: f32,
    /// Номер последней показанной ноты мелодии.
    melody: u32,
}

impl Minstrel {
    /// Что музыкант делает в этой позе. Шаг, прыжок и топор важнее всего остального.
    fn shot(&self, figure: &Figure) -> Shot {
        let shot = Shot::of(figure);
        if shot.clip != Clip::Idle || figure.deed.is_some() {
            return shot;
        }
        match self.act.frame() {
            Some((clip, frame)) if clip != Clip::Listen || self.strummer.is_away() => {
                shot.doing(clip, frame)
            }
            _ if !self.strummer.is_away() => shot.doing(Clip::Play, self.strummer.frame()),
            _ => shot,
        }
    }

    pub fn picture(&self, figure: &Figure, style: Style) -> Arc<PixelSheet> {
        let shot = self.shot(figure);
        let clip = match shot.clip {
            Clip::Play => modelled::Clip::Play,
            Clip::Listen => modelled::Clip::Listen,
            Clip::Celebrate => modelled::Clip::Celebrate,
            _ => return modelled::picture(Who::Bard, figure, style),
        };
        modelled::still(Who::Bard, figure, clip, shot.frame.into(), style)
    }
}

/// Слой с частицами: на земле или в воздухе.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum AuraLayer {
    Waves,
    Sparks,
}

pub struct MinstrelPlugin;

impl Plugin for MinstrelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Minstrel>()
            .init_resource::<Bindings>()
            .add_systems(OnExit(GameState::Loading), spawn_aura)
            .add_systems(
                Update,
                (
                    (
                        (rejoice, act, listen).run_if(in_state(GameState::Explore)),
                        strike,
                        flash,
                    )
                        .chain()
                        .after(MovePlayer)
                        .after(PlaySong)
                        .before(DrawPlayer)
                        .run_if(in_world.and_then(is_minstrel)),
                    (stop.run_if(not(is_minstrel)), show_aura)
                        .chain()
                        .after(DrawPlayer)
                        .run_if(not(in_state(GameState::Loading))),
                ),
            )
            .add_systems(OnExit(GameState::Explore), put_away);
    }
}

fn is_minstrel(skin: Res<Skin>) -> bool {
    *skin == Skin::Minstrel
}

fn spawn_aura(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    for (layer, z) in [
        (AuraLayer::Waves, SHADOWS_Z + 0.05),
        (AuraLayer::Sparks, LIGHT_Z + 0.5),
    ] {
        let empty = Aura::default().waves().into_image();
        commands.spawn((
            layer,
            Sprite {
                custom_size: Some(Vec2::splat(aura::SIZE as f32)),
                ..Sprite::from_image(images.add(empty))
            },
            Transform::from_xyz(0.0, 0.0, z),
            Visibility::Hidden,
        ));
    }
}

/// Источник проснулся: это праздник.
fn rejoice(mut woke: MessageReader<SourceWoke>, mut minstrel: ResMut<Minstrel>) {
    if woke.read().count() > 0 {
        minstrel.act = Act::Rejoice(0.0);
    }
}

/// Клавиша музыки достаёт и убирает лютню.
fn act(
    time: Res<Time>,
    controls: Controls,
    player: Single<&Player>,
    mut minstrel: ResMut<Minstrel>,
) {
    if player.is_reaching() {
        // Сначала возьмёт предмет, потом обрадуется.
        minstrel.strummer.drop_at_once();
        return;
    }
    minstrel.act.advance(time.delta_secs());
    let is_busy = player.is_airborne() || player.is_swinging() || player.is_low();
    if is_busy || player.velocity() != Vec2::ZERO {
        minstrel.strummer.drop_at_once();
        if matches!(minstrel.act, Act::Listen(_)) {
            minstrel.act = Act::None;
        }
        return;
    }
    if controls.just_pressed(Action::Play) {
        minstrel.strummer.toggle();
        minstrel.act = Act::None;
    }
}

/// Постоял без дела рядом со спящим источником — прислушался к нему.
fn listen(
    time: Res<Time>,
    player: Single<&Player>,
    wakes: Res<Wakes>,
    mut minstrel: ResMut<Minstrel>,
) {
    let is_idle = player.velocity() == Vec2::ZERO
        && !player.is_airborne()
        && !player.is_swinging()
        && !player.is_low()
        && !player.is_reaching()
        && minstrel.strummer.is_away();
    let is_listening = matches!(minstrel.act, Act::Listen(_));
    if !is_idle || !(is_listening || minstrel.act == Act::None) {
        minstrel.idle = 0.0;
        return;
    }
    minstrel.idle += time.delta_secs();
    let hears = minstrel.idle > UNTIL_LISTENING
        && wakes
            .sleeping()
            .any(|place| place.distance(player.pixel_position()) < HEARING);
    if hears && !is_listening {
        minstrel.act = Act::Listen(0.0);
    } else if !hears && is_listening {
        minstrel.act = Act::None;
    }
}

/// Удары по струнам: звук уходит заранее, а рука, круги и ноты ждут, пока его станет слышно.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn strike(
    time: Res<Time>,
    clock: Res<Time<Audio>>,
    sequencer: Res<Sequencer>,
    beats: Res<Beats>,
    mut due: MessageReader<StepDue>,
    mut minstrel: ResMut<Minstrel>,
    mut sounds: ResMut<Sounds>,
    mut last_melody: Local<Option<f64>>,
) {
    let seconds = time.delta_secs();
    let now = clock.now().0;
    let is_song = sequencer.is_playing();
    let steps = due.read().map(|StepDue(step)| *step);
    let (sent, heard) = minstrel
        .strummer
        .advance(now, seconds, steps, sequencer.bpm(), is_song);
    for strum in &sent {
        let strength = if is_song { WITH_SONG } else { ALONE };
        pluck(strum, strength, sequencer.shift(), &mut sounds);
    }
    minstrel.aura.advance(seconds);
    if let Some(strum) = heard {
        let source = if strum.is_down {
            Source::Down
        } else {
            Source::Up
        };
        minstrel.aura.add(source, strum.index);
    }
    // Громкие ноты мелодии тоже вылетают из-под пальцев.
    let melody = beats.heard(Track::Lead.index()).filter(|note| note.loud);
    let start = melody.map(|note| now - f64::from(note.age));
    let is_new = match (start, *last_melody) {
        (Some(start), Some(last)) => (start - last).abs() > 0.02,
        (Some(_), None) => true,
        _ => false,
    };
    if is_new {
        *last_melody = start;
        if is_song && minstrel.strummer.is_playing() {
            let index = minstrel.melody;
            minstrel.melody += 1;
            // Соседние номера дают похожие места, поэтому мелодия идёт своим рядом.
            minstrel.aura.add(Source::Melody, 10_000 + index);
        }
    }
}

fn pluck(strum: &Strum, strength: f32, shift: i8, sounds: &mut Sounds) {
    let bar = (strum.index / 2) as usize;
    let chord = CHORDS[bar % CHORDS.len()];
    if strum.is_down {
        for (string, rung) in chord.into_iter().enumerate() {
            let when = When::At(strum.at + STRING_GAP * string as f64);
            sounds.touch(Foley::Lute, rung, shift, strength, when);
        }
    } else {
        // Вверх задевает одну верхнюю струну.
        let rung = chord[1 + bar / 2 % 2];
        sounds.touch(Foley::Lute, rung, shift, strength * 0.7, When::At(strum.at));
    }
}

/// В миг удара по струнам свет вокруг музыканта шире.
fn flash(minstrel: Res<Minstrel>, mut glow: Single<&mut Glow, With<Player>>) {
    let (flash, _) = minstrel.strummer.flash();
    // Свет вокруг меняется ступенями: каждая перемена перерисовывает темноту.
    glow.set_if_neq(Glow::HERO.wider((flash * 3.0).ceil() / 3.0 * FLASH_LIGHT));
}

/// Открыли сетку, прибор или паузу: играть в это время нельзя.
fn put_away(mut minstrel: ResMut<Minstrel>) {
    minstrel.strummer.stow();
    minstrel.act = Act::None;
}

/// Героя сменили посреди песни.
fn stop(mut minstrel: ResMut<Minstrel>, mut glow: Single<&mut Glow, With<Player>>) {
    if !minstrel.strummer.is_away() || !minstrel.aura.is_empty() || minstrel.act != Act::None {
        *minstrel = Minstrel::default();
    }
    glow.set_if_neq(Glow::HERO);
}

fn show_aura(
    art: Res<GameArt>,
    minstrel: Res<Minstrel>,
    player: Single<&Player>,
    mut layers: Query<(&AuraLayer, &Sprite, &mut Transform, &mut Visibility)>,
    mut images: ResMut<Assets<Image>>,
) {
    for (layer, sprite, mut transform, mut visibility) in &mut layers {
        if minstrel.aura.is_empty() {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        let place = player.ground().round() + Vec2::Y * aura::center_above_ground();
        transform.translation = place.extend(transform.translation.z);
        if let Some(mut image) = images.get_mut(&sprite.image) {
            let sheet = match layer {
                AuraLayer::Waves => minstrel.aura.waves(),
                AuraLayer::Sparks => minstrel.aura.sparks(),
            };
            let sheet = match art.style {
                Style::Classic => sheet,
                Style::Painted => painted::enlarge(&sheet),
            };
            sheet.show_in(&mut image);
        }
    }
}

#[cfg(test)]
mod tests;
