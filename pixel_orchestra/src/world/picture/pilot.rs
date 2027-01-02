//! Контрольный кадр парка. Только для ручного теста, ресурсы игры не меняются.
use super::*;
use std::{fs, process::Command};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Pilot {
    seed: u32,
    variants: u8,
    supersample: u8,
    camera: (i16, i16, i16),
}

#[test]
#[ignore = "запускает Blender и пишет кадр Рамони"]
fn ramon_blender_pilot() {
    let cfg: Pilot = ron::from_str(include_str!("../../../tools/ramon/pilot.ron")).unwrap();
    assert!((1..=8).contains(&cfg.variants));
    assert!((2..=6).contains(&cfg.supersample));
    let folder = Path::new("target/ramon-pilot");
    fs::create_dir_all(folder).unwrap();
    let palette = art::palette::PALETTE
        .iter()
        .map(|(key, rgb)| format!("{key}{rgb:06x}\n"))
        .collect::<String>();
    fs::write(folder.join("palette.txt"), palette).unwrap();
    let original = [grand::sheet(), shrubs::sheet(), plants::sheet()];
    let indices = [
        Plant::BigTree.index(),
        Shrub::Round.index(),
        Plant::Stone.index(),
    ];
    for (i, sheet) in original.iter().enumerate() {
        let side = sheet.height;
        let start = indices[i] * side * 4;
        let pixels: Vec<_> = sheet
            .rgba
            .chunks_exact(sheet.width * 4)
            .flat_map(|row| &row[start..start + side * 4])
            .copied()
            .collect();
        fs::write(folder.join(format!("ref{i}.rgba")), pixels).unwrap();
    }
    let sky = Sky::settled(Weather::Sun);
    // Газон западнее круглой клумбы парка.
    let middle = super::super::ramon::on_screen(Vec2::new(110., -1381.)) - Vec2::new(310., 10.);
    draw_world(&sky, Style::Classic, estate(), middle, stand).save(&folder.join("park.ppm"));
    let (x, y, z) = cfg.camera;
    let status = Command::new("python")
        .arg("tools/ramon/build.py")
        .args([
            cfg.seed.to_string(),
            cfg.variants.to_string(),
            cfg.supersample.to_string(),
            x.to_string(),
            y.to_string(),
            z.to_string(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    for variant in 0..cfg.variants {
        let frames = ["oak", "bush", "rock", "fence"].map(|id| {
            let path = folder.join(format!("sprites/{id}-{variant}.png"));
            let sheet = sources::decode(&fs::read(path).unwrap());
            let side = match id {
                "oak" => GRAND_SIZE,
                "bush" => SHRUB_SIZE,
                _ => PLANT_SIZE,
            };
            assert_eq!((sheet.width, sheet.height), (side, side));
            assert!(sheet.rgba.chunks_exact(4).all(|p| matches!(p[3], 0 | 255)));
            if id == "oak" {
                let top = (0..side).find(|y| {
                    (side / 2 - 1..=side / 2 + 1).any(|x| sheet.rgba[(y * side + x) * 4 + 3] > 0)
                });
                assert_eq!(top.map(|y| (side - y) as f32), grand::top(Plant::BigTree));
            }
            sheet
        });
        draw_scene(
            &sky,
            Style::Classic,
            estate(),
            middle,
            stand,
            120.,
            None,
            Some(&frames),
            None,
        )
        .save(&folder.join(format!("scene-{variant}.ppm")));
    }
}
