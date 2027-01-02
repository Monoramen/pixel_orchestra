//! Что игра помнит между запусками: настройки и общий для всех прогулок альбом.
//! План сохранения миров — в `docs/Menu.md`.

mod album;
pub(crate) mod file;
pub(crate) use album::load_album;

use std::path::PathBuf;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    art::{skin::Skin, style::Style},
    camera::FullScreen,
    controls::{Bindings, Names},
    song::ramon::composer::Wishes,
    synth::Loudness,
};

const FOLDER: &str = "PixelOrchestra";
const FILE: &str = "settings.ron";

/// Содержимое файла настроек. Чего в файле нет, то остаётся обычным.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    skin: Skin,
    style: Style,
    /// Ступень громкости от нуля.
    loudness: usize,
    full_screen: bool,
    /// Что выбрано в меню сочинителя.
    composer: Wishes,
    keys: Names,
    pads: Names,
}

impl Settings {
    fn new(
        skin: Skin,
        style: Style,
        loudness: Loudness,
        full_screen: FullScreen,
        composer: Wishes,
        bindings: &Bindings,
    ) -> Self {
        let (keys, pads) = bindings.names();
        Self {
            skin,
            style,
            loudness: loudness.level(),
            full_screen: full_screen.0,
            composer,
            keys,
            pads,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        let bindings = Bindings::default();
        Self::new(
            default(),
            default(),
            default(),
            default(),
            default(),
            &bindings,
        )
    }
}

/// Папка игры в настройках пользователя. В браузере её нет.
pub fn default_folder() -> Option<PathBuf> {
    Some(bevy::platform::dirs::preferences_dir()?.join(FOLDER))
}

/// Подключать раньше остальных: настройки должны лежать в ресурсах до первого кадра.
pub struct SavePlugin {
    /// Без папки ничего не читается и не пишется.
    pub folder: Option<PathBuf>,
}

/// Файл и то, что в нём уже записано.
#[derive(Resource)]
struct Saved {
    path: PathBuf,
    settings: Option<Settings>,
}

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        let path = self.folder.as_ref().map(|folder| folder.join(FILE));
        let settings: Settings = path.as_deref().and_then(file::read).unwrap_or_default();
        let mut loudness = Loudness::default();
        loudness.set(settings.loudness);
        app.insert_resource(settings.skin)
            .insert_resource(settings.style)
            .insert_resource(loudness)
            .insert_resource(FullScreen(settings.full_screen))
            .insert_resource(settings.composer.checked())
            .insert_resource(Bindings::from_names(&settings.keys, &settings.pads));
        if let Some(path) = path {
            app.insert_resource(Saved {
                path,
                settings: None,
            })
            .add_systems(Last, write);
        }
    }
}

/// Пишет, как только игрок что-то поменял.
fn write(
    skin: Res<Skin>,
    style: Res<Style>,
    loudness: Res<Loudness>,
    full_screen: Res<FullScreen>,
    composer: Res<Wishes>,
    bindings: Res<Bindings>,
    mut saved: ResMut<Saved>,
) {
    let changed = skin.is_changed()
        || style.is_changed()
        || loudness.is_changed()
        || full_screen.is_changed()
        || composer.is_changed()
        || bindings.is_changed();
    if !changed {
        return;
    }
    let now = Settings::new(*skin, *style, *loudness, *full_screen, *composer, &bindings);
    // В первом кадре менять было некому: слова `minstrel` и `painted` при запуске файл не трогают.
    let before = saved.settings.replace(now.clone());
    if before.is_some_and(|before| before != now)
        && let Err(error) = file::write(&saved.path, &now)
    {
        warn!("Настройки не сохранились: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::{Action, Input};

    fn game(folder: &std::path::Path) -> App {
        let mut app = App::new();
        app.add_plugins(SavePlugin {
            folder: Some(folder.into()),
        });
        app.update();
        app
    }

    #[test]
    fn choice_of_the_player_survives_a_restart() {
        let folder = file::tests::folder("restart");
        let mut app = game(&folder);
        assert!(!folder.join(FILE).exists(), "ничего ещё не меняли");
        *app.world_mut().resource_mut::<Skin>() = Skin::Minstrel;
        app.world_mut().resource_mut::<Loudness>().set(1);
        app.world_mut().resource_mut::<FullScreen>().0 = false;
        let mut bindings = app.world_mut().resource_mut::<Bindings>();
        bindings.bind(Action::Jump, Input::Key(KeyCode::KeyJ));
        app.update();

        let app = game(&folder);
        assert_eq!(*app.world().resource::<Skin>(), Skin::Minstrel);
        assert_eq!(app.world().resource::<Loudness>().level(), 1);
        assert!(!app.world().resource::<FullScreen>().0);
        let bindings = app.world().resource::<Bindings>();
        assert_eq!(bindings.key(Action::Jump), KeyCode::KeyJ);
    }

    #[test]
    fn missing_fields_stay_usual() {
        let folder = file::tests::folder("fields");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FILE), "(skin: Minstrel, loudness: 99)").unwrap();
        let app = game(&folder);
        assert_eq!(*app.world().resource::<Skin>(), Skin::Minstrel);
        let loudness = app.world().resource::<Loudness>();
        assert_eq!(loudness.level(), Loudness::COUNT - 1);
        assert!(app.world().resource::<FullScreen>().0);
        assert_eq!(*app.world().resource::<Bindings>(), Bindings::default());
    }

    #[test]
    fn old_settings_with_the_cat_are_still_read() {
        let folder = file::tests::folder("cat");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FILE), "(skin: Cat, loudness: 1)").unwrap();
        let app = game(&folder);
        assert_eq!(*app.world().resource::<Skin>(), Skin::Wizard);
        assert_eq!(app.world().resource::<Loudness>().level(), 1);
    }
}
