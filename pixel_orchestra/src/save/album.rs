use std::path::{Path, PathBuf};

use bevy::prelude::*;

use super::file;
use crate::{
    ENTER_WORLD,
    items::Backpack,
    phrases::{PHRASES_PER_TRACK, Phrases},
    song::Song,
    start_music,
    synth::SOURCES,
};

#[derive(Resource)]
struct Album {
    path: PathBuf,
    saved: Backpack,
}

pub(crate) fn load_album(app: &mut App, folder: &Path) {
    let path = folder.join("album.ron");
    let saved: Backpack = file::read(&path).unwrap_or_default();
    if !saved.is_empty() {
        app.add_systems(Startup, restore_tracks);
        if !app.world().contains_resource::<crate::world::Ramon>() {
            app.add_systems(ENTER_WORLD, start_music);
        }
    }
    app.insert_resource(saved.clone())
        .insert_resource(Album { path, saved })
        .add_systems(Last, write);
}

// Партия для новой прогулки: по одной найденной карточке на дорожку.
fn restore_tracks(
    bag: Res<Backpack>,
    phrases: Res<Phrases>,
    mut song: ResMut<Song>,
    ramon: Option<Res<crate::world::Ramon>>,
) {
    for (index, source) in SOURCES.iter().enumerate() {
        if !song.is_open(source.track().index())
            && let Some(phrase) = (0..PHRASES_PER_TRACK).find(|&p| bag.has(index, p))
        {
            if ramon.is_some() {
                song.open(source.sound());
            } else {
                song.take_card(source.sound(), &phrases.of(source.track())[phrase]);
            }
        }
    }
}

fn write(bag: Res<Backpack>, mut album: ResMut<Album>) {
    if !bag.is_changed() || album.saved == *bag {
        return;
    }
    match file::write(&album.path, &*bag) {
        Ok(()) => album.saved = bag.clone(),
        Err(error) => warn!("Альбом не сохранился: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_walk_starts_with_collected_cards_only() {
        let folder = file::tests::folder("album");
        let mut app = App::new();
        load_album(&mut app, &folder);
        app.world_mut().resource_mut::<Backpack>().add(1, 4);
        app.update();

        let mut next = App::new();
        next.init_resource::<Song>()
            .insert_resource(Phrases::built_in());
        load_album(&mut next, &folder);
        next.update();
        assert!(next.world().resource::<Backpack>().has(1, 4));
        let song = next.world().resource::<Song>();
        assert_eq!(song.source(0), Some(SOURCES[1].sound()));
        assert!(!song.is_empty());
        assert!(!song.is_open(1));
    }
}
