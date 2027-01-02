//! Боковая панель справа: трек, темп, громкость, скорость бега, погода, время года и суток.
//! Открывается на прогулке кнопкой с шестерёнкой или клавишей, мир при этом не останавливается.

mod layout;
mod view;

use bevy::{
    ecs::system::SystemParam,
    input::{
        InputSystems,
        mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    },
    prelude::*,
    window::PrimaryWindow,
};
use bevy_seedling::prelude::{Audio, AudioTime};

use crate::{
    camera::{Corner, Screen, cursor_in_corner},
    controls::{Action, Controls},
    hud::OpenPanels,
    light::{Daytime, Hour},
    player::Pace,
    sequencer::Sequencer,
    song::ramon::{Arrangement, Tune},
    state::GameState,
    synth::Loudness,
    weather::{Season, Sky, Weather},
};
use layout::{PANEL, Row, Target, lift};

/// За столько секунд панель выезжает.
const SLIDE_SECONDS: f32 = 0.18;

/// Состояние панели. От рендера не зависит.
#[derive(Resource, Debug, Default)]
pub struct Sidebar {
    is_open: bool,
    /// Насколько она выехала, от 0 до 1.
    shown: f32,
    /// Что под курсором.
    hover: Option<Target>,
}

impl Sidebar {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn toggle(&mut self) {
        self.is_open = !self.is_open;
    }

    fn advance(&mut self, seconds: f32) {
        let step = seconds / SLIDE_SECONDS;
        let goal = f32::from(u8::from(self.is_open));
        self.shown += (goal - self.shown).clamp(-step, step);
    }

    /// На сколько точек панель ещё спрятана за краем окна.
    fn slide(&self) -> i32 {
        let left = 1.0 - self.shown;
        (left * left * PANEL.width() as f32).round() as i32
    }
}

/// Всё, что крутит панель.
#[derive(SystemParam)]
struct World<'w> {
    clock: Res<'w, Time<Audio>>,
    /// Партитуры есть не при всяком запуске: со словами `all` и `rhodes` играет другое.
    score: Option<ResMut<'w, Arrangement>>,
    sequencer: ResMut<'w, Sequencer>,
    loudness: ResMut<'w, Loudness>,
    pace: ResMut<'w, Pace>,
    sky: ResMut<'w, Sky>,
    daytime: ResMut<'w, Daytime>,
}

/// Сосед в списке по кругу. Первым стоит `None` — «само».
fn turn<T: Copy + PartialEq>(
    now: Option<T>,
    all: impl IntoIterator<Item = T>,
    forward: bool,
) -> Option<T> {
    let list: Vec<_> = [None]
        .into_iter()
        .chain(all.into_iter().map(Some))
        .collect();
    let place = list.iter().position(|one| *one == now).unwrap_or(0);
    let step = if forward { 1 } else { list.len() - 1 };
    list[(place + step) % list.len()]
}

impl World<'_> {
    fn change(&mut self, row: Row, forward: bool) {
        match row {
            Row::Tune => {
                let Some(score) = &mut self.score else {
                    return;
                };
                let tune: Option<Tune> = turn(score.choice(), score.tunes(), forward);
                score.choose(tune);
                // Выбрали музыку — значит, хотят её услышать.
                self.sequencer.play(self.clock.now().0);
            }
            Row::Tempo if forward => self.sequencer.faster(),
            Row::Tempo => self.sequencer.slower(),
            Row::Loudness => {
                let level = self.loudness.level();
                let level = if forward {
                    level + 1
                } else {
                    level.saturating_sub(1)
                };
                if level < Loudness::COUNT {
                    self.loudness.set(level);
                }
            }
            Row::Pace => self.pace.change(forward),
            Row::Weather => {
                let weather = turn(self.sky.chosen_weather(), Weather::ALL, forward);
                self.sky.choose_weather(weather);
            }
            Row::Season => {
                let season = turn(self.sky.chosen_season(), Season::ALL, forward);
                self.sky.choose_season(season);
            }
            Row::Hour => {
                let count = Hour::ALL.len();
                let step = if forward { 1 } else { count - 1 };
                let hour = Hour::ALL[(self.daytime.hour() as usize + step) % count];
                self.daytime.choose(hour);
            }
        }
    }

    /// Надпись между стрелками. `None` — крутить здесь нечего.
    fn value(&self, row: Row) -> Option<String> {
        let value = match row {
            Row::Tune => {
                let choice = self.score.as_ref()?.choice();
                choice.map_or("По сезону", Tune::name).into()
            }
            Row::Tempo => self.sequencer.chosen_bpm().to_string(),
            Row::Loudness => format!("{}/{}", self.loudness.level() + 1, Loudness::COUNT),
            Row::Pace => format!("{}%", self.pace.percent()),
            Row::Weather => {
                let weather = self.sky.chosen_weather();
                weather.map_or("Сама", Weather::name).into()
            }
            Row::Season if !self.sky.has_year() => return None,
            Row::Season => {
                let season = self.sky.chosen_season();
                season.map_or("Само", Season::name).into()
            }
            Row::Hour => self.daytime.hour().name().into(),
        };
        Some(value)
    }

    fn values(&self) -> [Option<String>; Row::ALL.len()] {
        Row::ALL.map(|row| self.value(row))
    }
}

pub struct SidebarPlugin;

impl Plugin for SidebarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sidebar>()
            .init_resource::<Daytime>()
            .init_resource::<Pace>()
            .init_resource::<AccumulatedMouseScroll>()
            .add_plugins(view::ViewPlugin)
            // Раньше мира: нажатие по панели до него не доходит.
            .add_systems(
                PreUpdate,
                (use_key, use_mouse)
                    .chain()
                    .in_set(OpenPanels)
                    .after(InputSystems)
                    .run_if(in_state(GameState::Explore)),
            );
    }
}

fn use_key(time: Res<Time>, controls: Controls, mut sidebar: ResMut<Sidebar>) {
    if controls.just_pressed(Action::Sidebar) {
        sidebar.is_open = !sidebar.is_open;
    }
    sidebar.advance(time.delta_secs());
}

fn use_mouse(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    state: Res<State<GameState>>,
    scroll: Res<AccumulatedMouseScroll>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut sidebar: ResMut<Sidebar>,
    mut world: World,
) {
    let target = window.and_then(|window| {
        let point = cursor_in_corner(&window, *state.get(), Corner::TopRight)?;
        let screen = Screen::new(window.physical_size(), *state.get());
        Target::at(point, IVec2::new(sidebar.slide(), -lift(&screen)))
    });
    sidebar.hover = target;
    let Some(target) = target else {
        return;
    };
    if mouse.just_pressed(MouseButton::Left) {
        // Иначе герой махнул бы топором.
        mouse.reset(MouseButton::Left);
        match target {
            Target::Close => sidebar.is_open = !sidebar.is_open,
            Target::Row(row, Some(forward)) => world.change(row, forward),
            Target::Row(_, None) | Target::Panel => {}
        }
    }
    // Тачпад присылает доли точек, по ним значения мелькали бы.
    if let Target::Row(row, _) = target
        && scroll.unit == MouseScrollUnit::Line
        && scroll.delta.y != 0.0
    {
        world.change(row, scroll.delta.y > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use bevy::{ecs::system::RunSystemOnce, state::app::StatesPlugin};

    use super::*;
    use crate::{controls::Bindings, state::StatePlugin, weather::Year};

    fn game() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin))
            .init_resource::<Time<Audio>>()
            .init_resource::<Bindings>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Arrangement>()
            .init_resource::<Sequencer>()
            .init_resource::<Loudness>()
            .init_resource::<Pace>()
            .init_resource::<Daytime>()
            .init_resource::<Sidebar>()
            .insert_resource(Sky::new(1, None).with_year(Year::new(Season::Summer)))
            .add_systems(PreUpdate, (use_key, use_mouse).chain());
        app
    }

    fn change(app: &mut App, row: Row, forward: bool) -> String {
        let turned = move |mut world: World| {
            world.change(row, forward);
            world.value(row)
        };
        app.world_mut().run_system_once(turned).unwrap().unwrap()
    }

    #[test]
    fn every_row_changes_the_game() {
        let mut app = game();
        assert_eq!(change(&mut app, Row::Tune, true), "AMI");
        assert!(app.world().resource::<Sequencer>().is_playing());
        assert_eq!(change(&mut app, Row::Tune, true), "CALLIMBA");
        // Своего файла нет, поэтому за сочинителем снова «по сезону».
        assert_eq!(change(&mut app, Row::Tune, true), "Просёлок");
        assert_eq!(change(&mut app, Row::Tune, true), "Сочинитель");
        assert_eq!(change(&mut app, Row::Tune, true), "По сезону");
        assert_eq!(change(&mut app, Row::Tune, false), "Сочинитель");
        assert_eq!(change(&mut app, Row::Pace, true), "125%");
        assert_eq!(change(&mut app, Row::Weather, false), "Снег");
        assert_eq!(change(&mut app, Row::Season, true), "Лето");
        assert_eq!(change(&mut app, Row::Hour, true), "Ночь");
        assert_eq!(change(&mut app, Row::Loudness, true), "5/5");
        assert_eq!(change(&mut app, Row::Loudness, true), "5/5");
        let bpm = change(&mut app, Row::Tempo, true);
        assert_ne!(bpm, change(&mut app, Row::Tempo, false));
    }

    #[test]
    fn cross_closes_the_panel_and_the_click_never_reaches_the_world() {
        let mut app = game();
        let mut window = Window {
            resolution: crate::camera::WINDOW_SIZE.into(),
            ..default()
        };
        // В окне 1280×720 точка интерфейса — два пикселя, а панель стоит у правого края.
        let cross = layout::CLOSE.center() * 2;
        let place = bevy::math::DVec2::new(f64::from(cross.x + 640), f64::from(cross.y));
        window.set_physical_cursor_position(Some(place));
        app.world_mut().spawn((window, PrimaryWindow));
        app.insert_resource(Sidebar {
            is_open: true,
            shown: 1.0,
            hover: None,
        });
        app.insert_state(GameState::Explore);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.press(MouseButton::Left);
        app.update();
        assert!(!app.world().resource::<Sidebar>().is_open);
        let mouse = app.world().resource::<ButtonInput<MouseButton>>();
        assert!(!mouse.pressed(MouseButton::Left) && !mouse.just_pressed(MouseButton::Left));
    }

    #[test]
    fn panel_slides_all_the_way_there_and_back() {
        let mut sidebar = Sidebar::default();
        assert_eq!(sidebar.slide(), PANEL.width());
        for is_open in [true, false] {
            sidebar.is_open = is_open;
            for _ in 0..20 {
                sidebar.advance(1.0 / 60.0);
            }
            assert_eq!(sidebar.slide(), if is_open { 0 } else { PANEL.width() });
        }
    }
}
