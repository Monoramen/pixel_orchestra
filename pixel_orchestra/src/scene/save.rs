//! Память прогулки: черновик и отдельно открытка последнего концерта.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::story::{Place, Variant, Walk};
use crate::{
    save::file,
    song::{Sheet, Song},
};

const VERSION: u32 = 1;
const PROGRESS: &str = "walk.ron";
const CARD: &str = "evening_windows.ron";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    version: u32,
    pub done: [bool; Place::ALL.len()],
    /// Незаконченный ответ дятлу.
    pub answer: u8,
    pub leaves: [bool; 4],
    pub variant: Variant,
    pub tempo: usize,
    pub song: Sheet,
}

impl Progress {
    pub fn new(walk: &Walk, song: &Song, tempo: usize) -> Self {
        Self {
            version: VERSION,
            done: walk.done,
            answer: walk.answer,
            leaves: walk.leaves,
            variant: walk.variant,
            tempo,
            song: song.sheet(),
        }
    }
}

/// Концерт целиком. Черновик после него можно менять, открытка останется прежней.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Card {
    version: u32,
    pub tempo: usize,
    pub song: Sheet,
}

impl Card {
    pub fn new(song: &Song, tempo: usize) -> Self {
        Self {
            version: VERSION,
            tempo,
            song: song.sheet(),
        }
    }
}

/// Последнее, что записано. Без папки помнит до выхода из игры.
#[derive(Resource, Default)]
pub struct Keeper {
    folder: Option<PathBuf>,
    pub progress: Option<Progress>,
    pub card: Option<Card>,
}

fn read<T: for<'a> Deserialize<'a>>(path: &Path, is_right: impl Fn(&T) -> bool) -> Option<T> {
    let value = file::read(path)?;
    if is_right(&value) {
        return Some(value);
    }
    warn!("{} записан другой версией игры", path.display());
    file::put_aside(path);
    None
}

fn fits(version: u32, sheet: &Sheet) -> bool {
    version == VERSION && Song::default().lay_sheet(sheet)
}

impl Keeper {
    pub fn load(folder: Option<PathBuf>) -> Self {
        let path = |name| folder.as_ref().map(|folder| folder.join(name));
        let progress = path(PROGRESS)
            .and_then(|path| read(&path, |one: &Progress| fits(one.version, &one.song)));
        let card =
            path(CARD).and_then(|path| read(&path, |one: &Card| fits(one.version, &one.song)));
        Self {
            folder,
            progress,
            card,
        }
    }

    fn write(&self, name: &str, value: &impl Serialize) -> bool {
        let Some(folder) = &self.folder else {
            return true;
        };
        let result = file::write(&folder.join(name), value);
        if let Err(error) = &result {
            warn!("Прогулка не сохранилась: {error}");
        }
        result.is_ok()
    }

    /// Записывает, если что-то изменилось. `false` — на диск не попало.
    pub fn keep(&mut self, progress: Progress) -> Option<bool> {
        if self.progress.as_ref() == Some(&progress) {
            return None;
        }
        let is_written = self.write(PROGRESS, &progress);
        self.progress = Some(progress);
        Some(is_written)
    }

    pub fn keep_card(&mut self, card: Card) -> bool {
        let is_written = self.write(CARD, &card);
        self.card = Some(card);
        is_written
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::file::tests::folder;

    #[test]
    fn walk_and_card_are_read_back_and_live_apart() {
        let folder = folder("walk");
        let mut song = Song::all_open();
        song.add_note(4, 1, 4);
        let mut walk = Walk::default();
        walk.finish(Place::Gate);
        walk.answer = 0b1010;
        let mut keeper = Keeper::load(Some(folder.clone()));
        assert!(keeper.progress.is_none());
        assert_eq!(keeper.keep(Progress::new(&walk, &song, 2)), Some(true));
        assert_eq!(keeper.keep(Progress::new(&walk, &song, 2)), None);
        assert!(keeper.keep_card(Card::new(&song, 2)));
        song.clear();
        keeper.keep(Progress::new(&walk, &song, 2));

        let again = Keeper::load(Some(folder));
        assert_eq!(again.progress, keeper.progress);
        assert_eq!(again.card, keeper.card);
        assert_ne!(again.card.unwrap().song, song.sheet());
    }

    #[test]
    fn save_of_another_version_is_put_aside() {
        let folder = folder("walk-version");
        let mut card = Card::new(&Song::default(), 2);
        card.version = VERSION + 1;
        file::write(&folder.join(CARD), &card).unwrap();
        assert!(Keeper::load(Some(folder.clone())).card.is_none());
        assert!(!folder.join(CARD).exists());
        assert!(folder.join(format!("{CARD}.bad")).exists());
    }
}
