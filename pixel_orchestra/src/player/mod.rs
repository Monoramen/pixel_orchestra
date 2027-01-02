//! Герой: ввод, ходьба и прыжки по миру, показ.

mod cloth;
mod deed;
mod movement;
mod rig;
mod swing;

use std::sync::Arc;

use bevy::prelude::*;

use crate::{
    art::{
        GameArt,
        hero::{self, CAPE_COLUMNS, GROUND_TO_CENTER, HERO_HEIGHT, HERO_SIZE, TILT},
        pixels::PixelSheet,
        skin::Skin,
        style::Style,
    },
    controls::{Action, Bindings, Controls},
    light::Glow,
    minstrel::Minstrel,
    scene::Walk,
    state::GameState,
    world::{
        Level, Ramon, SHADOWS_Z, TILE_SIZE, WorldMap, along_deck, along_ground, bridge_floor,
        depth, height_at,
    },
};
use deed::Deeds;
use movement::{FEET, Jump, change_speed, move_with_collisions};
pub use movement::{FULL_SPEED, Pace, along_paths};
use rig::{Motion, Rig};
use swing::Swing;

/// После долгой паузы кадра герой не должен прыгать далеко вперёд.
const MAX_FRAME_SECONDS: f32 = 0.05;
/// Где земля под ступнями относительно места героя.
const GROUND: f32 = -6.0;
/// Приземлился настолько ниже, чем оттолкнулся, — не устоял на ногах. В точках, это больше полутора метров:
/// так бывает на крутом склоне и лестницах, а на пологой дорожке — никогда.
const TOO_HIGH: f32 = 18.0;

/// Герой делает шаг. Всё, что зависит от его места, идёт после.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MovePlayer;

/// Картинка героя обновлена. Чем он занят, надо решить раньше.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct DrawPlayer;

#[derive(Component)]
pub struct Player {
    /// Точное положение. На экран выводится округлённым до пикселя.
    position: Vec2,
    /// На земле он или на мосту.
    level: Level,
    velocity: Vec2,
    pace: Pace,
    jump: Jump,
    swing: Swing,
    deeds: Deeds,
    /// Высота земли, с которой начат прыжок.
    takeoff: Option<f32>,
    rig: Rig,
    /// Ветер вокруг: направление на экране, длина от 0 до 1.
    wind: Vec2,
}

impl Player {
    pub fn new(position: Vec2) -> Self {
        Self {
            position,
            level: Level::Ground,
            velocity: Vec2::ZERO,
            pace: Pace::default(),
            jump: Jump::default(),
            swing: Swing::default(),
            deeds: Deeds::default(),
            takeoff: None,
            rig: Rig::new(),
            wind: Vec2::ZERO,
        }
    }

    /// Переносит героя: он стоит на земле. `ground` — точка под ступнями.
    pub fn place(&mut self, ground: Vec2) {
        self.position = ground - Vec2::Y * GROUND;
        self.level = Level::Ground;
        self.velocity = Vec2::ZERO;
        self.jump = Jump::default();
        self.swing = Swing::default();
        self.deeds = Deeds::default();
        self.takeoff = None;
    }

    pub fn pixel_position(&self) -> Vec2 {
        self.position.round()
    }

    /// Центр картинки. Чем ниже ноги на экране, тем ближе герой к зрителю.
    /// Прыжок поднимает картинку, но не меняет, кто кого закрывает.
    pub(crate) fn sprite_position(&self) -> Vec3 {
        let center = self.shadow_position().truncate() + Vec2::Y * self.jump.height().round();
        center.extend(self.depth())
    }

    fn depth(&self) -> f32 {
        depth(self.floor())
    }

    /// Высота на экране, по которой герой встаёт в глубину.
    pub(crate) fn floor(&self) -> f32 {
        let place = self.pixel_position();
        match self.level {
            Level::Ground => place.y + FEET.min.y,
            Level::Bridge => bridge_floor(place.x),
        }
    }

    /// Идёт ли по мосту. То, что лежит на земле под ним, до героя не достаёт.
    pub fn is_on_bridge(&self) -> bool {
        self.level == Level::Bridge
    }

    /// Куда на экране ведут стрелки в изометрии: вдоль дорожек и по уклону под ногами.
    pub fn along(&self, arrows: Vec2) -> Vec2 {
        let wanted = along_paths(arrows);
        let on_deck = match self.level {
            Level::Ground => None,
            Level::Bridge => along_deck(self.ground(), wanted),
        };
        on_deck.unwrap_or_else(|| along_ground(self.ground(), wanted))
    }

    /// Центр картинки с тенью: она всегда на земле.
    fn shadow_position(&self) -> Vec3 {
        let center = self.pixel_position() + Vec2::Y * (GROUND + GROUND_TO_CENTER);
        match self.level {
            Level::Ground => center.extend(SHADOWS_Z),
            // На мосту тень лежит на досках, сразу за героем.
            Level::Bridge => center.extend(self.depth() - 1e-5),
        }
    }

    /// Прыгает, если стоит на земле и не занят топором.
    pub fn jump(&mut self) {
        if !self.swing.is_busy() && !self.deeds.is_planted() {
            self.deeds.let_go();
            self.jump.start();
        }
    }

    /// Бьёт топором туда, куда смотрит. В воздухе не бьёт.
    pub fn swing(&mut self) {
        if !self.is_airborne() && !self.deeds.is_planted() {
            self.deeds.let_go();
            self.swing.start();
        }
    }

    /// Тянется к предмету перед собой. На ходу и в воздухе некогда.
    pub fn reach(&mut self) {
        if !self.is_airborne() && !self.swing.is_busy() && self.velocity == Vec2::ZERO {
            self.deeds.reach();
        }
    }

    pub fn is_reaching(&self) -> bool {
        self.deeds.is_reaching()
    }

    /// Сидит на корточках или лежит.
    pub fn is_low(&self) -> bool {
        self.deeds.is_planted()
    }

    /// Сверяет высоту земли до прыжка и после него: спрыгнул слишком далеко вниз — упал.
    /// Мост не в счёт, на нём высота своя.
    fn watch_height(&mut self, can_fall: bool, height: impl FnOnce(Vec2) -> f32) {
        if self.is_airborne() == self.takeoff.is_some() {
            return;
        }
        if self.is_on_bridge() {
            self.takeoff = None;
            return;
        }
        let here = height(self.ground());
        match self.takeoff.take() {
            None => self.takeoff = Some(here),
            Some(before) if can_fall && before - here > TOO_HIGH => self.deeds.fall(),
            Some(_) => {}
        }
    }

    pub fn is_swinging(&self) -> bool {
        self.swing.is_busy()
    }

    /// Вошёл ли топор в дерево за последний кадр.
    pub fn has_struck(&self) -> bool {
        self.swing.has_struck()
    }

    pub fn is_airborne(&self) -> bool {
        self.jump.is_airborne()
    }

    /// Место, которое занимает герой на экране, без развевающегося плаща. Низ — на земле и в прыжке.
    pub fn sprite_rect(&self) -> Rect {
        let bottom = self.pixel_position() + Vec2::Y * FEET.min.y;
        let half = Vec2::X * TILE_SIZE / 2.0;
        let top = bottom + Vec2::Y * (HERO_HEIGHT + self.jump.height().round());
        Rect::from_corners(bottom - half, top + half)
    }

    /// Точка земли под героем.
    pub fn ground(&self) -> Vec2 {
        self.position + Vec2::Y * GROUND
    }

    /// Ветер треплет волосы, шарф и хвост, но идти не мешает.
    pub fn set_wind(&mut self, wind: Vec2) {
        self.wind = wind;
    }

    pub fn velocity(&self) -> Vec2 {
        self.velocity
    }

    /// Куда герой повёрнут на экране.
    pub fn facing(&self) -> Vec2 {
        on_screen(self.rig.heading())
    }

    /// Где встали ступни за последний кадр.
    pub fn footfalls(&self) -> impl Iterator<Item = Vec2> {
        let ground = self.ground();
        self.rig
            .footfalls()
            .map(move |place| ground + on_screen(place))
    }

    /// Подол плаща: точка земли под ним с высотой и скорость.
    pub fn hem(&self) -> [(Vec3, Vec3); CAPE_COLUMNS] {
        let ground = self.ground();
        self.rig.hem().map(|(place, velocity)| {
            let below = ground + on_screen(place.truncate());
            let across = on_screen(velocity.truncate());
            (
                below.extend(place.z + self.jump.height()),
                across.extend(velocity.z),
            )
        })
    }

    /// Шаг без клавиатуры.
    #[cfg(test)]
    pub fn walk(&mut self, map: &WorldMap, wanted: Vec2, seconds: f32) {
        self.advance(map, wanted, seconds);
    }

    pub fn figure(&self) -> hero::Figure {
        hero::Figure {
            deed: self.deeds.shown(),
            ..self.rig.figure(self.position - self.pixel_position())
        }
    }

    /// Картинка героя в нынешней позе.
    pub fn picture(&self, skin: Skin, style: Style) -> PixelSheet {
        skin.draw(&self.figure(), style)
    }

    fn advance(&mut self, map: &WorldMap, wanted: Vec2, seconds: f32) {
        if seconds <= 0.0 {
            return;
        }
        self.swing.advance(seconds);
        if wanted != Vec2::ZERO {
            self.deeds.let_go();
        }
        self.deeds.advance(seconds);
        // Во время удара ноги стоят, и герой смотрит на дерево. Сидя и лёжа тоже не уйти.
        let wanted = if self.swing.is_planted() || self.deeds.is_planted() {
            Vec2::ZERO
        } else {
            wanted
        };
        let before = self.velocity;
        let velocity = change_speed(before, wanted * self.pace.times(), seconds);
        // Средняя скорость за кадр: путь не зависит от частоты кадров.
        let delta = (before + velocity) / 2.0 * seconds;
        let position = move_with_collisions(map, self.level, self.position, delta);
        // Упёрся в стену — скорость в её сторону пропала, и ноги не идут на месте.
        let free = (position - self.position - delta)
            .abs()
            .cmplt(Vec2::splat(0.01));
        self.velocity = Vec2::select(free, velocity, Vec2::ZERO);
        self.position = position;
        self.level = map.level_at(self.ground(), self.level);
        self.jump.advance(seconds);
        let motion = Motion {
            velocity: self.velocity,
            acceleration: (self.velocity - before) / seconds,
            wanted,
            wind: self.wind,
            height: self.jump.height(),
            swing: self.swing,
        };
        self.rig.advance(motion, seconds);
    }
}

/// Земля на экране сжата по вертикали.
fn on_screen(ground: Vec2) -> Vec2 {
    ground * Vec2::new(1.0, TILT)
}

/// Герой на сцене меню.
pub struct Conductor(Rig);

impl Default for Conductor {
    fn default() -> Self {
        Self(Rig::new())
    }
}

impl Conductor {
    pub fn advance(&mut self, seconds: f32) {
        let seconds = seconds.min(MAX_FRAME_SECONDS);
        self.0.advance(Motion::default(), seconds);
    }

    /// Картинка и пиксель той кисти, что справа на экране, если в ней палочка.
    pub fn picture(&self, skin: Skin, beat: f32) -> (PixelSheet, Option<IVec2>) {
        let figure = self.0.conducting(beat);
        skin.draw_conductor(&figure, beat)
    }
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Skin>()
            .init_resource::<Pace>()
            .init_resource::<Bindings>()
            .add_systems(OnExit(GameState::Loading), spawn_player)
            .add_systems(
                Update,
                (walk.in_set(MovePlayer), draw_player.in_set(DrawPlayer))
                    .chain()
                    .run_if(not(in_state(GameState::Loading))),
            );
    }
}

/// Тень героя в прыжке. На земле её рисует сама картинка героя.
#[derive(Component)]
struct HeroShadow;

type OnlyShadow = (With<HeroShadow>, Without<Player>);

fn spawn_player(
    mut commands: Commands,
    art: Res<GameArt>,
    skin: Res<Skin>,
    map: Res<WorldMap>,
    mut images: ResMut<Assets<Image>>,
) {
    let player = Player::new(map.start_position());
    let size = Some(Vec2::splat(HERO_SIZE as f32));
    commands.spawn((
        HeroShadow,
        Sprite {
            custom_size: size,
            ..Sprite::from_image(images.add(skin.shadow(art.style).into_image()))
        },
        Transform::from_translation(player.shadow_position()),
        Visibility::Hidden,
    ));
    commands.spawn((
        Sprite {
            custom_size: size,
            ..Sprite::from_image(art.player.clone())
        },
        Transform::from_translation(player.sprite_position()),
        Glow::HERO,
        player,
    ));
}

/// Пока открыта сетка, прибор или задание прогулки, герой останавливается и стоит, но дышит.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn walk(
    time: Res<Time>,
    state: Res<State<GameState>>,
    controls: Controls,
    map: Res<WorldMap>,
    isometry: Option<Res<Ramon>>,
    pace: Res<Pace>,
    skin: Res<Skin>,
    scene: Option<Res<Walk>>,
    player: Single<(&mut Player, &mut Transform)>,
) {
    let (mut player, mut transform) = player.into_inner();
    player.pace = *pace;
    let is_busy = scene.is_some_and(|scene| scene.is_busy());
    let is_free = *state.get() == GameState::Explore && !is_busy;
    // У волшебницы таких движений нет.
    let is_modelled = *skin != Skin::Wizard;
    let wants_low = is_free && is_modelled && controls.is_pressed(Action::Crouch);
    let is_still = !player.is_airborne() && !player.is_swinging();
    player.deeds.crouch(wants_low && is_still);
    let has_heights = isometry.is_some();
    let wanted = if is_free {
        if controls.just_pressed(Action::Jump) {
            player.jump();
        }
        match isometry {
            Some(_) => player.along(controls.direction()),
            None => controls.direction(),
        }
    } else {
        Vec2::ZERO
    };
    if has_heights {
        // Земля под ногами до отрыва и после приземления.
        player.watch_height(is_modelled, height_at);
    }
    player.advance(&map, wanted, time.delta_secs().min(MAX_FRAME_SECONDS));
    transform.translation = player.sprite_position();
}

fn draw_player(
    player: Single<(&Player, &mut Sprite), Without<HeroShadow>>,
    shadow: Single<(&Sprite, &mut Transform, &mut Visibility), OnlyShadow>,
    art: Res<GameArt>,
    skin: Res<Skin>,
    minstrel: Option<Res<Minstrel>>,
    mut images: ResMut<Assets<Image>>,
    mut shown: Local<Option<Arc<PixelSheet>>>,
) {
    let (player, mut sprite) = player.into_inner();
    // У волшебницы картинка меньше, чем у остальных.
    let size = Some(Vec2::splat(skin.side() as f32));
    if sprite.custom_size != size {
        sprite.custom_size = size;
    }
    let picture = match minstrel {
        Some(minstrel) if *skin == Skin::Minstrel => minstrel.picture(&player.figure(), art.style),
        _ => Arc::new(player.picture(*skin, art.style)),
    };
    // Готовый кадр приходит из памяти: пока он тот же, видеокарте отправлять нечего.
    if !shown.as_ref().is_some_and(|old| Arc::ptr_eq(old, &picture))
        && let Some(mut image) = images.get_mut(&sprite.image)
    {
        (*picture).clone().show_in(&mut image);
        *shown = Some(picture);
    }
    let (sprite, mut transform, mut visibility) = shadow.into_inner();
    if !player.figure().airborne {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    // Рисунок и героя могут сменить прямо в прыжке.
    if let Some(mut image) = images.get_mut(&sprite.image) {
        skin.shadow(art.style).show_in(&mut image);
    }
    transform.translation = player.shadow_position();
    visibility.set_if_neq(Visibility::Inherited);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::drawn_map::parse;

    const FRAME: f32 = 1.0 / 60.0;

    #[test]
    fn hero_stops_at_a_wall_and_softly_on_free_ground() {
        let map = parse(&["@.T....."]);
        let mut player = Player::new(map.start_position());
        for _ in 0..60 {
            player.advance(&map, Vec2::X, FRAME);
        }
        assert!(player.velocity.x < 15.0, "у стены ноги не бегут");

        let map = parse(&["@......."]);
        let mut player = Player::new(map.start_position());
        for _ in 0..30 {
            player.advance(&map, Vec2::X, FRAME);
        }
        let released = player.position;
        for _ in 0..30 {
            player.advance(&map, Vec2::ZERO, FRAME);
        }
        let slide = player.position.x - released.x;
        assert!(slide > 1.0 && slide < 6.0, "{slide}");
        assert_eq!(player.velocity, Vec2::ZERO);
    }

    #[test]
    fn pace_changes_how_far_the_hero_runs() {
        let map = parse(&["@..................."]);
        let run = |faster: Option<bool>| {
            let mut player = Player::new(map.start_position());
            for _ in 0..10 {
                if let Some(faster) = faster {
                    player.pace.change(faster);
                }
            }
            let start = player.position.x;
            for _ in 0..90 {
                player.advance(&map, Vec2::X, FRAME);
            }
            player.position.x - start
        };
        let usual = run(None);
        assert!((1.8..2.05).contains(&(run(Some(true)) / usual)));
        assert!((0.45..0.6).contains(&(run(Some(false)) / usual)));
    }

    #[test]
    fn jump_lifts_the_picture_but_not_the_shadow_or_the_ground() {
        let map = parse(&["@......."]);
        let mut player = Player::new(map.start_position());
        let (ground, sprite, shadow) = (
            player.ground(),
            player.sprite_position(),
            player.shadow_position(),
        );
        player.jump();
        for _ in 0..15 {
            player.advance(&map, Vec2::ZERO, FRAME);
        }
        assert!(player.is_airborne());
        assert!(player.sprite_position().y > sprite.y + 10.0);
        assert_eq!(player.sprite_position().z, sprite.z);
        assert_eq!(
            (player.ground(), player.shadow_position()),
            (ground, shadow)
        );
        for _ in 0..20 {
            player.advance(&map, Vec2::ZERO, FRAME);
        }
        assert!(!player.is_airborne());
        assert_eq!(player.sprite_position(), sprite);
    }

    #[test]
    fn only_a_jump_far_down_ends_with_a_fall() {
        let map = parse(&["@......."]);
        for (drop, falls) in [(4.0, false), (30.0, true), (-30.0, false)] {
            let mut player = Player::new(map.start_position());
            player.jump();
            for frame in 0..40 {
                let height = if frame < 10 { 0.0 } else { -drop };
                player.watch_height(true, |_| height);
                player.advance(&map, Vec2::ZERO, FRAME);
            }
            assert_eq!(player.is_low(), falls, "перепад {drop}");
        }
    }

    #[test]
    fn hero_never_leaves_the_picture() {
        let mut rows = ["........"; 8];
        rows[3] = "....@...";
        let map = parse(&rows);
        let ways = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y, Vec2::ZERO];
        let walks = ways.iter().flat_map(|a| ways.map(|b| (*a, b, Vec2::ZERO)));
        // И ещё раз в каждую сторону на самом сильном ветру.
        let windy = ways.map(|way| (way, Vec2::ZERO, Vec2::new(0.98, -0.2)));
        let walks = walks.chain(windy).map(|walk| (walk, false));
        // И в прыжке: на месте, на бегу и по ветру.
        let jumps = ways.iter().flat_map(|way| {
            [Vec2::ZERO, Vec2::new(0.98, -0.2)].map(|wind| ((*way, *way, wind), true))
        });
        // И с топором, во все восемь сторон.
        let around =
            (0..8).map(|index| Vec2::from_angle(index as f32 * std::f32::consts::FRAC_PI_4));
        let swings = around.map(|way| ((way, Vec2::ZERO, Vec2::ZERO), false, true));
        let walks = walks
            .chain(jumps)
            .map(|(walk, is_jumping)| (walk, is_jumping, false));
        for ((first, second, wind), is_jumping, is_chopping) in walks.chain(swings) {
            let mut player = Player::new(map.start_position());
            player.set_wind(wind);
            for frame in 0..80 {
                let wanted = if frame < 40 { first } else { second };
                if is_jumping && frame >= 15 {
                    player.jump();
                }
                if is_chopping && frame >= 20 {
                    player.swing();
                }
                player.advance(&map, wanted, FRAME);
                let looks = Skin::ALL
                    .into_iter()
                    .flat_map(|skin| Style::ALL.map(|style| (skin, style)));
                for (skin, style) in looks {
                    let picture = player.picture(skin, style);
                    let side = skin.side() * style.detail();
                    let filled = |x: usize, y: usize| picture.rgba[(y * side + x) * 4 + 3] > 0;
                    let last = side - 1;
                    for at in 0..side {
                        let edge = filled(at, 0) || filled(0, at) || filled(last, at);
                        assert!(
                            !edge && !filled(at, last),
                            "{skin:?}, {style:?}: {first} → {second}, ветер {wind}, кадр {frame}"
                        );
                    }
                }
            }
        }
    }
}
