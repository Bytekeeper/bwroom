//! Writes the game data that `bw-preview` embeds: what the simulation reads, minimap colours,
//! and the names and icons of units.
use bw_formats::dat::load_images;
use bw_formats::game_data::{DataFiles, TILESET_NAMES, load_game_data, tbl_string};
use bw_types::rules::unit_flags;
use std::collections::BTreeSet;
use std::process::ExitCode;

pub fn pack_preview(dir: &str, out: &str) -> ExitCode {
    let files = DataFiles::open(dir).expect("cannot open archives");
    let read = |name: &str| files.read(name).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let mut pack: Vec<(String, Vec<u8>)> = [
        "arr/units.dat",
        "arr/weapons.dat",
        "arr/upgrades.dat",
        "arr/techdata.dat",
        "arr/flingy.dat",
        "arr/sprites.dat",
        "arr/images.dat",
        "arr/orders.dat",
        "arr/images.tbl",
        "scripts/iscript.bin",
        "triggers/Melee.trg",
    ]
    .map(|name| (name.to_string(), read(name)))
    .into();

    let names = read("arr/images.tbl");
    let path = |index: i32| format!("unit/{}", tbl_string(&names, index as usize).unwrap());
    let images = load_images(&read("arr/images.dat")).expect("cannot read images.dat");
    let pictures: BTreeSet<i32> = images.iter().map(|i| i.grp_filename_index).collect();
    let points: BTreeSet<i32> = images
        .iter()
        .flat_map(|i| {
            [
                i.attack_filename_index,
                i.damage_filename_index,
                i.special_filename_index,
                i.landing_dust_filename_index,
                i.lift_off_filename_index,
                i.shield_filename_index,
            ]
        })
        .collect();
    // Index 0 means "no file".
    for name in pictures.into_iter().filter(|&i| i != 0).map(path) {
        let data = frame_sizes(read(&name));
        pack.push((name, data));
    }
    for name in points.into_iter().filter(|&i| i != 0).map(path) {
        let data = read(&name);
        pack.push((name, data));
    }

    let texts = read("rez/stat_txt.tbl");
    let icons = bw_render::CommandIcons::load(&files);
    let units = load_game_data(&files).expect("cannot read rules").units;
    for (i, unit) in units.iter().enumerate() {
        if unit.flags & unit_flags::BUILDING == 0 && unit.supply_required.0 > 0 {
            let name = tbl_string(&texts, i + 1).expect("unit without a name");
            pack.push((format!("name/{i}"), name.into_bytes()));
            let icon = icons.indexed(i).expect("unit without an icon");
            pack.push((format!("icon/{i}"), icon));
        }
    }

    for tileset in TILESET_NAMES {
        let colors = bw_render::MinimapColors::load(&files, tileset).expect("cannot read colours");
        pack.push((format!("minimap/{tileset}"), colors.to_bytes()));
        for extension in ["wpe", "vf4", "cv5"] {
            let name = format!("Tileset/{tileset}.{extension}");
            let data = read(&name);
            pack.push((name, data));
        }
    }
    std::fs::write(out, bw_formats::pack::write_pack(&pack)).expect("cannot write pack");
    ExitCode::SUCCESS
}

/// A GRP without its pixels. The frame headers point at them, so those pointers are cleared.
fn frame_sizes(mut grp: Vec<u8>) -> Vec<u8> {
    let frame_count = u16::from_le_bytes([grp[0], grp[1]]) as usize;
    grp.truncate(6 + 8 * frame_count);
    for frame in grp[6..].chunks_exact_mut(8) {
        frame[4..].fill(0);
    }
    grp
}
