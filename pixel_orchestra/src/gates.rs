//! Калитки и ворота дворов: кнопка действия открывает их и закрывает. Сначала все закрыты.
//!
//! Где они стоят и что загораживают, знает `world::ramon::gates`, что открыто — `WorldMap`.

use bevy::prelude::*;

use crate::{
    art::hints,
    items::{ActionButton, Touched, outlined},
    light::LIGHT_Z,
    player::{MovePlayer, Player},
    scene::Walk,
    sequencer::Sequencer,
    state::{GameState, in_world},
    synth::{Foley, Sounds, When},
    ui::{Canvas, rect},
    world::{StreamChunks, WorldMap, gates},
};

/// Середина ступней выше точки земли, и на столько герой дотягивается вперёд.
const FEET_MIDDLE: f32 = 3.0;
const ARM: f32 = 13.0;
/// На таком расстоянии от прицела калитка уже под рукой, в точках плана.
const REACH: f32 = 20.0;
/// Подсказка выше столбов и вечерней темноты.
const HINT_HEIGHT: f32 = 62.0;
const HINT_Z: f32 = LIGHT_Z + 1.0;
/// Ступени звука: открывается выше, закрывается ниже.
const OPENS: usize = 4;
const CLOSES: usize = 1;

/// Калитка, которую кнопка действия сейчас повернёт.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
pub struct NearGate(Option<usize>);

impl NearGate {
    pub fn is_some(&self) -> bool {
        self.0.is_some()
    }
}

/// Калитка выбрана и повёрнута: остальные действия — после.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct TurnGates;

pub struct GatesPlugin;

impl Plugin for GatesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NearGate>()
            .add_systems(OnExit(GameState::Loading), spawn_hint)
            .add_systems(
                Update,
                (find, turn.run_if(in_state(GameState::Explore)), show_hint)
                    .chain()
                    .in_set(TurnGates)
                    .after(MovePlayer)
                    .after(StreamChunks)
                    .run_if(in_world),
            );
    }
}

/// Ближайшая калитка перед героем.
fn nearest(map: &WorldMap, player: &Player) -> Option<usize> {
    if player.is_on_bridge() {
        return None;
    }
    let aim = player.ground() + Vec2::Y * FEET_MIDDLE + player.facing() * ARM;
    let gates = map.gates_near(aim).iter();
    let gates = gates.map(|gate| (gates::away(*gate, aim), *gate));
    gates
        .filter(|(away, _)| *away < REACH)
        .min_by(|one, other| one.0.total_cmp(&other.0))
        .map(|(_, gate)| gate)
}

fn find(
    player: Single<&Player>,
    map: Res<WorldMap>,
    touched: Res<Touched>,
    scene: Option<Res<Walk>>,
    mut near: ResMut<NearGate>,
) {
    let is_taken = touched.is_some() || scene.is_some_and(|scene| scene.takes_action());
    let found = nearest(&map, &player).filter(|_| !is_taken);
    near.set_if_neq(NearGate(found));
}

fn turn(
    button: ActionButton,
    near: Res<NearGate>,
    mut player: Single<&mut Player>,
    sequencer: Res<Sequencer>,
    mut map: ResMut<WorldMap>,
    mut sounds: ResMut<Sounds>,
) {
    let Some(gate) = near.0.filter(|_| button.just_pressed()) else {
        return;
    };
    map.turn_gate(gate);
    player.reach();
    let rung = if map.is_gate_open(gate) {
        OPENS
    } else {
        CLOSES
    };
    sounds.touch(Foley::Wood, rung, sequencer.shift(), 1.0, When::Now);
}

#[derive(Component)]
struct GateHint;

fn picture() -> Canvas {
    let side = hints::HINT_SIZE as i32 + 2;
    // Сторона чётная: точки картинки попадают в точки мира.
    let mut canvas = Canvas::new(rect(0, 0, side + 1, side + 1));
    canvas.symbols(IVec2::ZERO, &outlined(&hints::GATE));
    canvas
}

fn spawn_hint(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.spawn((
        GateHint,
        Sprite::from_image(images.add(picture().into_sheet().into_image())),
        Transform::from_scale(Vec3::new(2.0, 2.0, 1.0)),
        Visibility::Hidden,
    ));
}

fn show_hint(
    time: Res<Time>,
    state: Res<State<GameState>>,
    near: Res<NearGate>,
    hint: Single<(&mut Transform, &mut Visibility), With<GateHint>>,
) {
    let (mut transform, mut visibility) = hint.into_inner();
    let Some(gate) = near.0.filter(|_| *state.get() == GameState::Explore) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let bob = (time.elapsed_secs() * 6.0).sin().round();
    let place = gates::place(gate) + Vec2::Y * (HINT_HEIGHT + bob);
    transform.translation = place.round().extend(HINT_Z);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::estate_around;

    #[test]
    fn gate_is_in_reach_only_when_the_hero_is_close() {
        let place = gates::place(0);
        let mut map = WorldMap::new(IVec2::ZERO);
        estate_around(&mut map, place);
        let mut player = Player::new(Vec2::ZERO);
        player.place(place - player.facing() * ARM);
        assert_eq!(nearest(&map, &player), Some(0));
        player.place(place + Vec2::new(0.0, 80.0));
        assert_ne!(nearest(&map, &player), Some(0));
    }

    #[test]
    fn hint_uses_known_colors() {
        assert!(picture().rgba.chunks(4).any(|dot| dot[3] > 0));
    }
}
