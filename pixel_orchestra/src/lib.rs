//! «Пиксельный Оркестр»: ретро-бродилка, где дети собирают музыку из найденных предметов.

use bevy::prelude::*;
use bevy_seedling::prelude::{Audio, AudioTime};

pub mod art;
pub mod camera;
pub mod concert;
pub mod controls;
pub mod gates;
pub mod groovebox;
pub mod hud;
pub mod items;
pub mod light;
pub mod menu;
pub mod minimap;
pub mod minstrel;
pub mod nature;
pub mod pause;
pub mod phrases;
pub mod places;
pub mod player;
pub mod save;
pub mod scene;
pub mod sequencer;
pub mod settings;
pub mod sidebar;
pub mod song;
pub mod state;
pub mod studio;
pub mod synth;
pub mod traffic;
pub mod transition;
pub mod ui;
pub mod weather;
pub mod world;

/// Вся игра целиком. Окно и стандартные плагины Bevy подключает `main`.
pub struct GamePlugin {
    /// От номера зависит, где поселились животные и какой будет погода.
    pub seed: u32,
    /// Все находки собраны, MIDI-фразы звучат по кругу с эмбиент-пресетами.
    pub all_found: bool,
    /// Вместо партии усадьбы играет электропиано.
    pub rhodes: bool,
    /// Погода, которая не меняется. Без неё погода меняется сама.
    pub weather: Option<weather::Weather>,
    /// С какого времени года начать. Без него — с лета.
    pub season: Option<weather::Season>,
    /// Каким рисунком начать. Без него — как в прошлый раз. На ходу его меняют `V` и кнопка на паузе.
    pub style: Option<art::style::Style>,
    /// Кем начать. Без него — как в прошлый раз. На ходу героя меняют `C` и кнопки на паузе и в настройках.
    pub skin: Option<art::skin::Skin>,
    /// Папка для настроек. Без неё игра ничего не запоминает.
    pub save_folder: Option<std::path::PathBuf>,
}

/// С выбора локации в мир. С паузы и из настроек в мир возвращаются иначе.
const ENTER_WORLD: OnTransition<state::GameState> = OnTransition {
    exited: state::GameState::Places,
    entered: state::GameState::Explore,
};

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(world::Ramon);
        app.add_plugins(save::SavePlugin {
            folder: self.save_folder.clone(),
        });
        if let Some(style) = self.style {
            app.insert_resource(style);
        }
        if let Some(skin) = self.skin {
            app.insert_resource(skin);
        }
        if self.all_found {
            app.insert_resource(items::Backpack::full())
                .insert_resource(song::Song::ambient())
                .add_systems(Startup, fill_song)
                .add_systems(ENTER_WORLD, start_music);
        } else if !self.rhodes
            && let Some(folder) = &self.save_folder
        {
            save::load_album(app, folder);
        }
        if self.rhodes {
            app.add_plugins(concert::ConcertPlugin);
        } else if !self.all_found {
            song::ramon::install(app);
        }
        // Дождь и ветер заглушали бы электропиано.
        let calm = self.rhodes.then_some(weather::Weather::Sun);
        app.add_plugins((
            state::StatePlugin,
            art::ArtPlugin,
            camera::PixelCameraPlugin,
            (
                world::WorldGenPlugin { seed: self.seed },
                nature::NaturePlugin,
                gates::GatesPlugin,
                weather::WeatherPlugin {
                    seed: self.seed,
                    fixed: self.weather.or(calm),
                    season: self.season,
                },
            ),
            (
                player::PlayerPlugin,
                minstrel::MinstrelPlugin,
                traffic::TrafficPlugin,
            ),
            items::ItemsPlugin,
            (
                minimap::MinimapPlugin,
                light::LightPlugin,
                sidebar::SidebarPlugin,
                studio::StudioPlugin,
                hud::HudPlugin,
            ),
            synth::SynthPlugin,
            phrases::PhrasesPlugin,
            sequencer::SequencerPlugin,
            song::SongPlugin,
            groovebox::GrooveboxPlugin,
            (
                menu::MenuPlugin,
                places::PlacesPlugin,
                pause::PausePlugin,
                settings::SettingsPlugin,
            ),
            transition::TransitionPlugin,
        ));
        // У концерта и готовой песни своя музыка на тех же дорожках.
        if !self.rhodes && !self.all_found {
            app.add_plugins(scene::ScenePlugin {
                folder: self.save_folder.clone(),
            });
        }
    }
}

/// Сначала показываем первый такт, даже пока транспорт стоит.
fn fill_song(mut song: ResMut<song::Song>, phrases: Res<phrases::Phrases>) {
    song.start_playlist(&phrases);
}

fn start_music(mut sequencer: ResMut<sequencer::Sequencer>, clock: Res<Time<Audio>>) {
    while sequencer.tempo() > 0 {
        sequencer.slower();
    }
    sequencer.play(clock.now().0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filled_song_has_notes_on_every_track() {
        let mut app = App::new();
        app.init_resource::<song::Song>()
            .insert_resource(phrases::Phrases::built_in())
            .add_systems(Startup, fill_song);
        app.update();
        let song = app.world().resource::<song::Song>();
        for track in 0..song::TRACKS {
            let has_notes = (0..phrases::PHRASE_STEPS).any(|step| song.has(track, step));
            assert!(song.is_open(track) && has_notes, "дорожка {track}");
        }
    }
}
