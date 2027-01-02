//! Графика игры. Спрайты записаны в коде символами палитры и собираются при запуске.
//!
//! Чтобы заменить спрайты на свои, положите PNG того же размера в `assets/sprites/`:
//! `icons.png` (432×16, 27 значков), `ground.png` (768×128, образцы земли),
//! `tiles.png` (48×16, мелочи на земле) или `plants.png` (1872×48, деревья, подлесок, камни, фонарь и тени)
//! или `animals.png` (64×240, живность), или `sources.png` (96×320, источники в мире; обычный собирает `tools/instruments.py`).
//! Героя заменить картинкой нельзя: он рисуется заново каждый кадр по позе.
//! Замена действует в варианте 1, вариант 2 всегда рисуется кодом из `painted`.

pub mod animals;
pub mod axe;
pub mod beasts;
pub mod cliff;
pub mod flora;
pub mod foliage;
pub mod folk;
pub mod grand;
pub mod ground;
pub mod hero;
pub mod hints;
pub mod icons;
pub mod modelled;
mod models;
pub mod painted;
pub mod palette;
pub mod pixels;
pub mod plants;
pub mod shrubs;
pub mod skin;
pub mod sources;
pub mod style;
pub mod tiles;

use std::sync::Arc;

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{ComputeTaskPool, TaskPool},
};

use crate::{camera::VIEW_SIZE, state::GameState};
use pixels::{PixelSheet, SPRITE_SIZE, with_silhouettes};
use style::Style;

/// Готовые текстуры. Ресурс существует во всех состояниях после `Loading`.
#[derive(Resource, Default)]
pub struct GameArt {
    /// Каким рисунком сейчас заполнены все картинки.
    pub style: Style,
    /// Пустая картинка: героя в ней рисует `player`.
    pub player: Handle<Image>,
    /// Образцы земли: из них картинки чанков собираются на процессоре.
    pub ground: Arc<PixelSheet>,
    pub tiles: Handle<Image>,
    pub plants: Handle<Image>,
    pub plants_layout: Handle<TextureAtlasLayout>,
    /// Большие деревья для изометрии, общие для двух вариантов рисунка.
    pub grand: Handle<Image>,
    pub grand_layout: Handle<TextureAtlasLayout>,
    /// Кусты и цветы для изометрии, тоже общие.
    pub shrubs: Handle<Image>,
    pub shrubs_layout: Handle<TextureAtlasLayout>,
    /// Животные для изометрии: колонка на каждую из восьми сторон.
    pub beasts: Handle<Image>,
    pub beasts_layout: Handle<TextureAtlasLayout>,
    /// Ряд на каждое животное.
    pub animals: Handle<Image>,
    pub animals_layout: Handle<TextureAtlasLayout>,
    /// Источники в мире, ряд на каждый.
    pub sources: Handle<Image>,
    pub sources_layout: Handle<TextureAtlasLayout>,
    /// Верхний ряд цветной, нижний — силуэты для ненайденных предметов.
    pub icons: Handle<Image>,
    pub icons_layout: Handle<TextureAtlasLayout>,
}

pub struct ArtPlugin;

impl Plugin for ArtPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Style>()
            .add_systems(OnEnter(GameState::Loading), prepare_art)
            // До всех, кто рисует: стиль во всём кадре один.
            .add_systems(PreUpdate, change_style.run_if(resource_exists::<GameArt>));
    }
}

/// Перерисовывает общие картинки, когда игрок просит другой стиль. Сущности мира те же:
/// размер спрайта задан в точках мира и от плотности картинки не зависит.
fn change_style(
    style: Res<Style>,
    mut art: ResMut<GameArt>,
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    if art.style == *style {
        return;
    }
    art.style = *style;
    let sheets = [
        (
            &art.plants,
            &art.plants_layout,
            plants_sheet(*style),
            plants::PLANT_SIZE,
        ),
        (
            &art.animals,
            &art.animals_layout,
            animals_sheet(*style),
            SPRITE_SIZE,
        ),
        (
            &art.sources,
            &art.sources_layout,
            sources_sheet(*style),
            sources::SOURCE_SIZE,
        ),
    ];
    for (image, layout, sheet, side) in sheets {
        if let Some(mut layout) = layouts.get_mut(layout) {
            *layout = grid(&sheet, side * style.detail());
        }
        if let Some(mut image) = images.get_mut(image) {
            sheet.show_in(&mut image);
        }
    }
}

fn grid(sheet: &PixelSheet, side: usize) -> TextureAtlasLayout {
    let count = |length: usize| (length / side) as u32;
    let (columns, rows) = (count(sheet.width), count(sheet.height));
    TextureAtlasLayout::from_grid(UVec2::splat(side as u32), columns, rows, None, None)
}

pub(crate) fn plants_sheet(style: Style) -> PixelSheet {
    match style {
        Style::Classic => sheet("plants", plants::sheet()),
        Style::Painted => painted::plants::sheet(),
    }
}

pub(crate) fn animals_sheet(style: Style) -> PixelSheet {
    match style {
        Style::Classic => sheet("animals", animals::sheet()),
        Style::Painted => painted::sharpened(&animals::sheet()),
    }
}

pub(crate) fn sources_sheet(style: Style) -> PixelSheet {
    match style {
        Style::Classic => sheet("sources", sources::sheet()),
        Style::Painted => sources::painted_sheet(),
    }
}

/// Рисует слой полосами на всех ядрах сразу: в нём полмиллиона точек.
/// `paint` получает номер первой строки полосы и её точки, строки идут сверху вниз.
pub fn in_bands(rgba: &mut [u8], width: usize, paint: impl Fn(usize, &mut [u8]) + Sync) {
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    let rows = rgba.len() / 4 / width;
    // Полос больше, чем ядер: пустые заканчиваются быстро, и ядра не простаивают.
    let in_band = rows.div_ceil(pool.thread_num().max(1) * 2).max(1);
    let paint = &paint;
    pool.scope(|scope| {
        for (index, band) in rgba.chunks_mut(in_band * width * 4).enumerate() {
            scope.spawn(async move { paint(index * in_band, band) });
        }
    });
}

/// Место полосы в мире: левый нижний пиксель и размер. `center` — середина экрана.
pub fn band_area(center: IVec2, first_row: usize, band: &[u8]) -> (IVec2, IVec2) {
    let view = VIEW_SIZE.as_ivec2();
    let size = IVec2::new(view.x, band.len() as i32 / 4 / view.x);
    let below = view.y - first_row as i32 - size.y;
    (center - view / 2 + IVec2::Y * below, size)
}

/// Обновляет слой размером с холст. `draw` рисует точками мира и цветами варианта 1,
/// а вариант 2 меняет цвета на свои и сглаживает края. `scratch` — место для черновика.
pub fn draw_layer<T>(
    style: Style,
    image: &mut Image,
    scratch: &mut Vec<u8>,
    draw: impl FnOnce(&mut [u8]) -> T,
) -> T {
    let detail = style.detail() as u32;
    let size = VIEW_SIZE * detail;
    if image.size() != size || image.data.is_none() {
        *image = empty_layer(detail);
    }
    let rgba = image
        .data
        .as_mut()
        .expect("картинка слоя только что проверена");
    match style {
        Style::Classic => draw(rgba),
        Style::Painted => {
            scratch.resize((VIEW_SIZE.x * VIEW_SIZE.y * 4) as usize, 0);
            let result = draw(scratch);
            let width = VIEW_SIZE.x as usize;
            in_bands(scratch, width, |_, band| painted::recolor(band));
            // Одна строка черновика — две строки картинки, каждая вдвое шире.
            in_bands(rgba, width * 4, |first, band| {
                painted::enlarge_rows(scratch, width, first, band);
            });
            result
        }
    }
}

fn empty_layer(detail: u32) -> Image {
    let size = VIEW_SIZE * detail;
    let sheet = PixelSheet {
        width: size.x as usize,
        height: size.y as usize,
        rgba: vec![0; (size.x * size.y * 4) as usize],
    };
    sheet.into_image()
}

/// Пустой слой размером с холст. Сколько бы в картинке ни было точек, на экране он один и тот же.
pub fn layer(images: &mut Assets<Image>) -> Sprite {
    Sprite {
        custom_size: Some(VIEW_SIZE.as_vec2()),
        ..Sprite::from_image(images.add(empty_layer(1)))
    }
}

fn prepare_art(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let icons_layout = TextureAtlasLayout::from_grid(
        UVec2::splat(SPRITE_SIZE as u32),
        icons::ICON_COLUMNS as u32,
        2,
        None,
        None,
    );
    let plants = plants_sheet(Style::Classic);
    let plants_layout = grid(&plants, plants::PLANT_SIZE);
    let grand = grand::sheet();
    let grand_layout = grid(&grand, grand::GRAND_SIZE);
    let shrubs = shrubs::sheet();
    let shrubs_layout = grid(&shrubs, shrubs::SHRUB_SIZE);
    let beasts = beasts::sheet();
    let beasts_layout = grid(&beasts, beasts::BEAST_SIZE);
    let animals = animals_sheet(Style::Classic);
    let animals_layout = grid(&animals, SPRITE_SIZE);
    let sources = sources_sheet(Style::Classic);
    let sources_layout = grid(&sources, sources::SOURCE_SIZE);
    let empty_hero = PixelSheet {
        width: hero::HERO_SIZE,
        height: hero::HERO_SIZE,
        rgba: vec![0; hero::HERO_SIZE * hero::HERO_SIZE * 4],
    };
    commands.insert_resource(GameArt {
        style: Style::Classic,
        player: images.add(empty_hero.into_image()),
        ground: Arc::new(sheet("ground", ground::sheet())),
        plants: images.add(plants.into_image()),
        plants_layout: layouts.add(plants_layout),
        grand: images.add(grand.into_image()),
        grand_layout: layouts.add(grand_layout),
        shrubs: images.add(shrubs.into_image()),
        shrubs_layout: layouts.add(shrubs_layout),
        beasts: images.add(beasts.into_image()),
        beasts_layout: layouts.add(beasts_layout),
        animals: images.add(animals.into_image()),
        animals_layout: layouts.add(animals_layout),
        sources: images.add(sources.into_image()),
        sources_layout: layouts.add(sources_layout),
        tiles: images.add(sheet("tiles", tiles::sheet()).into_image()),
        icons: images.add(with_silhouettes(sheet("icons", icons::sheet())).into_image()),
        icons_layout: layouts.add(icons_layout),
    });
    next_state.set(GameState::Menu);
}

impl PixelSheet {
    /// Заменяет картинку этой, в том числе другого размера.
    pub fn show_in(self, image: &mut Image) {
        let size = UVec2::new(self.width as u32, self.height as u32);
        if image.size() == size {
            image.data = Some(self.rgba);
        } else {
            *image = self.into_image();
        }
    }

    pub fn into_image(self) -> Image {
        Image::new(
            Extent3d {
                width: self.width as u32,
                height: self.height as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            self.rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }
}

/// Берёт PNG из `assets/sprites/`, если он есть и подходит, иначе встроенный лист.
fn sheet(name: &str, built_in: PixelSheet) -> PixelSheet {
    let Some(image) = png_override(name) else {
        return built_in;
    };
    let size = UVec2::new(built_in.width as u32, built_in.height as u32);
    let eight_bit = image.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
    match image.data {
        Some(rgba)
            if image.texture_descriptor.size.width == size.x
                && image.texture_descriptor.size.height == size.y
                && eight_bit =>
        {
            PixelSheet { rgba, ..built_in }
        }
        _ => {
            warn!(
                "{name}.png не подходит: нужен размер {size} и 8 бит на канал. Беру встроенный спрайт"
            );
            built_in
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn png_override(name: &str) -> Option<Image> {
    use bevy::{
        asset::io::file::FileAssetReader,
        image::{CompressedImageFormats, ImageSampler, ImageType},
    };

    let path = FileAssetReader::get_base_path().join(format!("assets/sprites/{name}.png"));
    let bytes = std::fs::read(&path).ok()?;
    Image::from_buffer(
        &bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .inspect_err(|error| warn!("Не удалось прочитать {}: {error}", path.display()))
    .ok()
}

/// В браузере нет файловой системы, там всегда встроенные спрайты.
#[cfg(target_arch = "wasm32")]
fn png_override(_name: &str) -> Option<Image> {
    None
}
