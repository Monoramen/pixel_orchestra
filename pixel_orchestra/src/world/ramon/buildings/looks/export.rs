//! Экспорт картинок из Blender и проверка, что они подходят к постройкам на карте.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Command,
};

use serde::Deserialize;

use super::*;
use crate::{
    art::palette::{PALETTE, TRANSPARENT},
    world::{
        iso::shaded,
        ramon::{SITES, bridge, stairs},
    },
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    scene: String,
    supersample: u8,
    houses: String,
    models: BTreeMap<String, Source>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    groups: Vec<String>,
    start: String,
    #[serde(default)]
    shift: (i32, i32, i32),
}

/// Одна картинка: `low` — левый нижний угол на экране от юго-западного угла постройки.
struct Job {
    name: String,
    file: &'static str,
    /// Этажи и крыша, если это дом с карты.
    house: Option<(i32, bool)>,
    base: (i32, i32),
    faces_east: bool,
    turn: i32,
    low: (i32, i32),
    size: (usize, usize),
    /// Цвета палитры, которыми постройка уже нарисована, и их тени.
    colors: String,
    /// Какой цвет стоит в каждой точке по файлу RON, строки идут сверху вниз.
    dots: String,
}

fn config() -> Export {
    ron::from_str(include_str!("../../../../../tools/ramon/buildings.ron")).unwrap()
}

fn jobs(config: &Export) -> Vec<Job> {
    let sites = SITES
        .iter()
        .map(|site| (site.building, site.size, site.turn));
    let walked = stairs::BUILT.map(|(building, ..)| (building, building.size(), 0));
    let bridge = (Building::LoversBridge, bridge::SIZE.as_ivec2(), 0);
    let mut known = BTreeSet::new();
    let mut jobs = Vec::new();
    for (building, size, turn) in sites.chain(walked).chain([bridge]) {
        let file = FILES[building.file()].0;
        let house = match building {
            Building::Service(floors, roofing) => Some((floors, roofing == Roofing::RedTiles)),
            _ if config.models.contains_key(file) => None,
            _ => continue,
        };
        let name = building.look(size, turn);
        if !known.insert(name.clone()) {
            continue;
        }
        let drawn = building.drawn(size, turn, 1);
        let mut colors: BTreeSet<char> = drawn.colors.iter().copied().collect();
        for _ in 0..2 {
            colors.extend(colors.clone().into_iter().map(shaded));
        }
        colors.remove(&TRANSPARENT);
        jobs.push(Job {
            name,
            file,
            house,
            base: size.into(),
            faces_east: building.structure().faces_east || building.is_turned(),
            turn,
            low: drawn.low.into(),
            size: (drawn.sheet.width, drawn.sheet.height),
            colors: colors.into_iter().collect(),
            dots: drawn.colors.iter().collect(),
        });
    }
    jobs
}

/// Пишет задания в `target/ramon-buildings/jobs.tsv`, по строке на картинку: колонки
/// перечислены в `Job` в `tools/ramon/building_looks.py`. Рядом ложатся рисунки по RON
/// и `shades.txt` — какой цвет палитры во что темнеет.
fn write_jobs() -> Export {
    let config = config();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon-buildings");
    let dots = folder.join("dots");
    fs::create_dir_all(&dots).unwrap();
    let shades = PALETTE.iter().map(|(symbol, _)| [*symbol, shaded(*symbol)]);
    fs::write(
        folder.join("shades.txt"),
        shades.flatten().collect::<String>(),
    )
    .unwrap();
    let mut lines = String::new();
    for job in jobs(&config) {
        let (start, shift, groups) = match (&job.house, config.models.get(job.file)) {
            (Some((floors, is_red)), _) => {
                let roof = if *is_red { "red" } else { "grey" };
                let house = format!("{floors} {roof}");
                (house, (0, 0, 0), config.houses.clone())
            }
            (None, Some(source)) => (source.start.clone(), source.shift, source.groups.join("|")),
            (None, None) => unreachable!("без модели задания нет"),
        };
        fs::write(dots.join(format!("{}.txt", job.name)), &job.dots).unwrap();
        let is_house = i32::from(job.house.is_some());
        let east = i32::from(job.faces_east);
        lines += &[
            job.name,
            is_house.to_string(),
            groups,
            start,
            format!("{} {} {}", shift.0, shift.1, shift.2),
            format!("{} {}", job.base.0, job.base.1),
            format!("{east} {}", job.turn),
            format!("{} {}", job.low.0, job.low.1),
            format!("{} {}", job.size.0, job.size.1),
            job.colors,
        ]
        .join("\t");
        lines.push('\n');
    }
    fs::write(folder.join("jobs.tsv"), lines).unwrap();
    config
}

#[test]
#[ignore = "пишет задания для Blender"]
fn save_building_jobs() {
    write_jobs();
}

#[test]
#[ignore = "запускает Blender и пишет картинки в assets/buildings/looks/"]
fn export_ramon_buildings() {
    let config = write_jobs();
    let status = Command::new("python")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["tools/ramon/buildings.py", &config.scene])
        .arg(config.supersample.to_string())
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn every_building_has_a_look_of_its_own_frame() {
    let jobs = jobs(&config());
    let wanted: BTreeSet<&str> = jobs.iter().map(|job| job.name.as_str()).collect();
    let built_in: BTreeSet<&str> = LOOKS.iter().map(|(name, _)| *name).collect();
    assert_eq!(wanted, built_in);
    for job in &jobs {
        let (_, bytes) = LOOKS.iter().find(|(name, _)| *name == job.name).unwrap();
        let look = crate::art::sources::decode(bytes);
        assert_eq!((look.width, look.height), job.size, "{}", job.name);
    }
}
