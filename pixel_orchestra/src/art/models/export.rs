//! Экспорт листов из Blender и проверка `tools/ramon/plants.ron` настоящими типами игры.

use std::{collections::HashSet, path::Path, process::Command};

use serde::Deserialize;

use super::*;
use crate::art::{foliage::Foliage, grand, shrubs::Shrub};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    scene: String,
    supersample: u8,
    camera: (i16, i16, i16),
    trees: Sheet<Plant>,
    shrubs: Sheet<Shrub>,
    flora: Sheet<Plant>,
    grass: Sheet<Grass>,
}

#[derive(Deserialize, PartialEq, Debug)]
enum Grass {
    Grass,
    TallGrass,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sheet<T> {
    floor: usize,
    models: Vec<(T, String)>,
}

impl<T> Sheet<T> {
    /// Задания для `plants.py`: лист, сторона, низ, колонка и коллекция сцены.
    fn jobs(&self, name: &str, side: usize) -> Vec<String> {
        let models = self.models.iter().enumerate();
        models
            .map(|(column, (_, model))| format!("{name}:{side}:{}:{column}:{model}", self.floor))
            .collect()
    }
}

fn config() -> Export {
    ron::from_str(include_str!("../../../tools/ramon/plants.ron")).unwrap()
}

#[test]
#[ignore = "запускает Blender и пишет листы в assets/plants/"]
fn export_ramon_plants() {
    let config = config();
    let (x, y, z) = config.camera;
    let mut jobs = config.trees.jobs("trees", GRAND_SIZE);
    jobs.extend(config.shrubs.jobs("shrubs", SHRUB_SIZE));
    jobs.extend(config.flora.jobs("flora", PLANT_SIZE));
    jobs.extend(config.grass.jobs("grass", SPRITE_SIZE));
    let status = Command::new("python")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["tools/ramon/plants.py", &config.scene, "assets/plants"])
        .args([i16::from(config.supersample), x, y, z].map(|number| number.to_string()))
        .args(jobs)
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn every_model_has_its_own_column_in_the_game() {
    let config = config();
    assert!((2..=8).contains(&config.supersample));
    let scene = Path::new(&config.scene);
    assert_eq!(scene.extension().unwrap(), "blend");
    for (column, (plant, _)) in config.trees.models.iter().enumerate() {
        assert_eq!(grand::column(*plant), Some(column), "{plant:?}");
    }
    for (column, (shrub, _)) in config.shrubs.models.iter().enumerate() {
        assert_eq!(shrub.index(), column, "{shrub:?}");
    }
    let wild: Vec<_> = config
        .flora
        .models
        .iter()
        .map(|(plant, _)| *plant)
        .collect();
    assert_eq!(wild, FLORA);
    assert_eq!(
        config
            .grass
            .models
            .iter()
            .map(|(kind, _)| kind)
            .collect::<Vec<_>>(),
        [&Grass::Grass, &Grass::TallGrass]
    );
    assert_eq!(GRASS.len(), config.grass.models.len());
    // Грибы берутся из листа подлеска, тени рисует код.
    assert_eq!(config.trees.models.len(), grand::shadow_column());
    assert_eq!(config.shrubs.models.len(), Shrub::Toadstools.index());
    assert_eq!(TREES.len(), config.trees.models.len());
    assert_eq!(SHRUBS.len(), config.shrubs.models.len());
    assert_eq!(WILD.len(), config.flora.models.len());
    let trees = config.trees.models.iter().map(|(_, model)| model);
    let names: HashSet<_> = trees
        .chain(config.shrubs.models.iter().map(|(_, model)| model))
        .chain(config.flora.models.iter().map(|(_, model)| model))
        .chain(config.grass.models.iter().map(|(_, model)| model))
        .collect();
    assert_eq!(
        names.len(),
        TREES.len() + SHRUBS.len() + WILD.len() + GRASS.len()
    );
}

fn count(symbols: &Symbols) -> usize {
    dots(symbols).count()
}

/// Летом слои видны так, как их нарисовал Blender: игра цвета листвы не меняет.
#[test]
fn summer_keeps_the_colors_of_the_scene() {
    for model in TREES.iter().chain(SHRUBS.iter()) {
        let summer = model.drawn(&model.same(Leaves::default()), true);
        let is_flower = |at: IVec2| model.flowers[at.y as usize][at.x as usize] != TRANSPARENT;
        for (at, dot) in dots(&model.leaves).filter(|(at, _)| !is_flower(*at)) {
            assert_eq!(summer[at.y as usize][at.x as usize], dot, "{}", model.seed);
        }
    }
}

#[test]
fn models_change_with_the_year() {
    let day = |model: &Model, moment| {
        let leaves = Foliage::at(moment).leaves(0.0);
        model.drawn(&model.autumn(&grand::GOLD, leaves), true)
    };
    for model in SHRUBS.iter().take(4).chain(&TREES[..9]).chain(&TREES[14..]) {
        let [summer, autumn, winter] = [0.5, 1.4, 2.5].map(|moment| day(model, moment));
        assert!(summer != autumn, "{}", model.seed);
        assert!(count(&winter) * 10 < count(&summer) * 9, "{}", model.seed);
        assert!(count(&winter) > 100, "зимой {} остаются ветви", model.seed);
    }
    // Липа цветёт: цветки мельче точки, но их видно.
    for model in &TREES[14..] {
        assert!(count(&model.flowers) > 20, "{}", model.seed);
    }
    // Шиповник и калина: летом цветы, осенью и зимой плоды.
    for model in &SHRUBS[2..4] {
        let shown = |layer: &Symbols, moment| {
            let frame = day(model, moment);
            dots(layer)
                .filter(|(at, dot)| frame[at.y as usize][at.x as usize] == *dot)
                .count()
        };
        assert!(shown(&model.flowers, 0.5) > 40, "{}", model.seed);
        assert!(shown(&model.fruit, 0.5) < 10, "{}", model.seed);
        assert!(shown(&model.fruit, 1.6) > 20, "{}", model.seed);
        assert!(shown(&model.fruit, 2.5) > 20, "{}", model.seed);
    }
}
