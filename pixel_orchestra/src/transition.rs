//! Переход между экранами: круг света сужается до волшебника и раскрывается снова.

use bevy::prelude::*;

use crate::{
    art::{palette, pixels::PixelSheet},
    camera::{CameraFollow, Screen, UI_SIZE, UiCamera},
    menu::STAGE_SHIFT,
    state::GameState,
    ui::UI_Z,
};

/// Половина перехода: круг закрывается, затем столько же раскрывается.
const HALF_SECONDS: f32 = 0.2;
/// В мире герой стоит чуть ниже этой точки холста.
const CENTER: Vec2 = Vec2::new(160.0, 100.0);
/// На поляне сцена с героем правее.
const GLADE_CENTER: Vec2 = Vec2::new(CENTER.x + STAGE_SHIFT.x as f32, CENTER.y);
const Z: f32 = UI_Z + 50.0;

#[derive(Resource, Debug, Default)]
pub struct Transition(Option<Running>);

#[derive(Debug)]
struct Running {
    to: GameState,
    passed: f32,
    switched: bool,
}

impl Transition {
    /// Второй переход поверх первого не начинается.
    pub fn start(&mut self, to: GameState) {
        self.0.get_or_insert(Running {
            to,
            passed: 0.0,
            switched: false,
        });
    }

    pub fn is_running(&self) -> bool {
        self.0.is_some()
    }

    /// Возвращает новый экран в тот единственный кадр, когда всё закрыто.
    fn advance(&mut self, seconds: f32) -> Option<GameState> {
        let running = self.0.as_mut()?;
        if !running.switched {
            // Даже после долгого кадра круг сначала закрывается полностью.
            running.passed = (running.passed + seconds).min(HALF_SECONDS);
            running.switched = running.passed == HALF_SECONDS;
            return running.switched.then_some(running.to);
        }
        running.passed += seconds.min(HALF_SECONDS / 4.0);
        if running.passed >= HALF_SECONDS * 2.0 {
            self.0 = None;
        }
        None
    }

    /// Радиус открытого круга или `None`, если открыт весь экран.
    fn radius(&self, center: Vec2) -> Option<f32> {
        let running = self.0.as_ref()?;
        let open = (running.passed / HALF_SECONDS - 1.0).abs();
        let farthest = center.max(UI_SIZE.as_vec2() - center).length();
        Some(open * farthest)
    }
}

#[derive(Component)]
struct Curtain;

pub struct TransitionPlugin;

impl Plugin for TransitionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Transition>()
            .init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn_curtain)
            .add_systems(
                PostUpdate,
                (advance, draw_curtain)
                    .chain()
                    .after(CameraFollow)
                    .before(TransformSystems::Propagate)
                    .run_if(resource_exists_and_changed::<Transition>.or_else(is_running)),
            );
    }
}

fn is_running(transition: Res<Transition>) -> bool {
    transition.is_running()
}

fn spawn_curtain(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let image = images.add(paint(CENTER, None).into_image());
    commands.entity(*camera).with_children(|screen| {
        screen.spawn((
            Curtain,
            Sprite::from_image(image),
            Transform::from_xyz(0.0, 0.0, Z),
            Visibility::Hidden,
        ));
    });
}

/// На паузе время игры стоит, а круг должен закрыться, поэтому время здесь настоящее.
fn advance(
    time: Res<Time<Real>>,
    mut transition: ResMut<Transition>,
    mut next: ResMut<NextState<GameState>>,
) {
    if let Some(state) = transition.advance(time.delta_secs()) {
        next.set(state);
    }
}

fn draw_curtain(
    transition: Res<Transition>,
    state: Res<State<GameState>>,
    screen: Res<Screen>,
    curtain: Single<(&Sprite, &mut Transform, &mut Visibility), With<Curtain>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (sprite, mut transform, mut visibility) = curtain.into_inner();
    transform.scale = Vec2::splat(screen.cover()).extend(1.0);
    let center = if matches!(state.get(), GameState::Menu | GameState::Places) {
        // Картинка круга растянута на всё окно, а поляна нет.
        CENTER + (GLADE_CENTER - CENTER) / screen.cover()
    } else {
        CENTER
    };
    let radius = transition.radius(center);
    *visibility = if radius.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if let Some(mut image) = images.get_mut(&sprite.image) {
        image.data = Some(paint(center, radius).rgba);
    }
}

fn paint(center: Vec2, radius: Option<f32>) -> PixelSheet {
    let night = palette::rgba('z').expect("цвет ночи есть в палитре");
    let size = UI_SIZE.as_usizevec2();
    let rgba = (0..size.x * size.y).flat_map(|index| {
        let dot = Vec2::new((index % size.x) as f32, (index / size.x) as f32) + 0.5;
        let open = radius.is_none_or(|radius| dot.distance(center) < radius);
        if open { [0; 4] } else { night }
    });
    PixelSheet {
        width: size.x,
        height: size.y,
        rgba: rgba.collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_changes_once_and_only_when_everything_is_closed() {
        for frame in [1.0 / 240.0, 1.0 / 60.0, 1.0] {
            let mut transition = Transition::default();
            transition.start(GameState::Explore);
            transition.start(GameState::Sequencer);
            let mut changes = Vec::new();
            for _ in 0..200 {
                if let Some(state) = transition.advance(frame) {
                    assert_eq!(transition.radius(CENTER), Some(0.0));
                    changes.push(state);
                }
            }
            assert_eq!(changes, [GameState::Explore]);
            assert!(!transition.is_running() && transition.radius(CENTER).is_none());
        }
    }

    #[test]
    fn closed_curtain_hides_everything_and_open_hides_nothing() {
        let hidden = |radius| {
            paint(CENTER, radius)
                .rgba
                .chunks(4)
                .filter(|dot| dot[3] > 0)
                .count()
        };
        assert_eq!(hidden(Some(0.0)), 320 * 180);
        assert_eq!(hidden(None), 0);
    }
}
