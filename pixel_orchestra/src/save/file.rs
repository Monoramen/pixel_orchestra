//! Чтение и запись файлов игры. Без ECS.

use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

use bevy::log::warn;
use serde::{Serialize, de::DeserializeOwned};

/// `None`, если файла нет или он испорчен. Испорченный не удаляется, а получает конец `.bad`.
pub fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                warn!("{} не читается: {error}", path.display());
            }
            return None;
        }
    };
    match ron::de::from_bytes(&bytes) {
        Ok(value) => Some(value),
        Err(error) => {
            warn!("{} испорчен: {error}", path.display());
            put_aside(path);
            None
        }
    }
}

/// Испорченный файл получает конец `.bad`: новый его не затрёт.
pub fn put_aside(path: &Path) {
    if let Err(error) = fs::rename(path, with_ending(path, ".bad")) {
        warn!("Испорченный файл не переименован: {error}");
    }
}

/// Сначала пишет рядом, потом подменяет: выключенный компьютер не испортит прежний файл.
pub fn write<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let text = ron::ser::to_string_pretty(value, Default::default()).map_err(io::Error::other)?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let draft = with_ending(path, ".new");
    fs::write(&draft, text)?;
    fs::rename(draft, path)
}

fn with_ending(path: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(ending);
    name.into()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Папка, которой ещё нет: у каждого теста своя.
    pub fn folder(name: &str) -> PathBuf {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/save")
            .join(name);
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn file_is_written_over_the_old_one_and_read_back() {
        let path = folder("write").join("deep/one.ron");
        assert_eq!(read::<Vec<u32>>(&path), None);
        write(&path, &vec![1, 2]).unwrap();
        write(&path, &vec![3]).unwrap();
        assert_eq!(read(&path), Some(vec![3]));
        assert!(!with_ending(&path, ".new").exists());
    }

    #[test]
    fn broken_file_is_put_aside() {
        let folder = folder("broken");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("one.ron");
        fs::write(&path, "(((").unwrap();
        assert_eq!(read::<Vec<u32>>(&path), None);
        assert!(!path.exists());
        assert_eq!(fs::read(with_ending(&path, ".bad")).unwrap(), b"(((");
    }
}
