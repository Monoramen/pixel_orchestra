//! Кадры интерфейса для просмотра глазами, как на экране 1920×1080. Только для тестов.

use std::path::Path;

use bevy::math::IRect;

use super::Canvas;

/// Плотность кадров: столько пикселей экрана в точке меню при 1920×1080.
pub const UNIT: i32 = 4;

/// Складывает картинки на сплошной фон `back` и пишет их в `target/<path>.ppm`.
pub fn save(path: &str, area: IRect, back: char, pictures: &[Canvas]) {
    let mut whole = Canvas::dense(area, pictures.first().map_or(UNIT, Canvas::unit));
    whole.fill(area, back);
    for picture in pictures {
        whole.overlay(picture);
    }
    let sheet = whole.into_sheet();
    let mut file = format!("P6\n{} {}\n255\n", sheet.width, sheet.height).into_bytes();
    file.extend(sheet.rgba.chunks(4).flat_map(|dot| &dot[..3]));
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let path = target.join(format!("{path}.ppm"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, file).unwrap();
}
