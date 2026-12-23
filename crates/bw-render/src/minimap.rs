//! The minimap: one pixel per map tile, as openbw's `draw_minimap`.
use crate::graphics::{Terrain, parse_pcx};
use bw_formats::Result;
use bw_formats::game_data::DataFiles;
use bw_sim::state::*;
use bw_types::ids::UnitTypeId;

/// The colours a minimap of one tileset needs, so it can be drawn without the full graphics.
pub struct MinimapColors {
    /// One palette colour per megatile.
    pub megatiles: Vec<u8>,
    /// What each palette colour turns into where the vision players do not see.
    pub dark: Vec<u8>,
    pub players: [u8; 16],
    /// The palette colour nearest to cyan.
    pub resource: u8,
    /// A fixed random creep tile per map tile, as the original picks one per game.
    pub creep_tiles: Vec<u8>,
}

impl MinimapColors {
    pub(crate) fn new(files: &DataFiles, terrain: &Terrain) -> Result<MinimapColors> {
        // The colour of one pixel in the top-left minitile stands for the whole tile.
        let megatiles = terrain
            .megatiles
            .iter()
            .map(|m| {
                terrain
                    .minitiles
                    .get(m[0] as usize / 2)
                    .map_or(0, |bitmap| bitmap[55])
            })
            .collect();
        let tminimap = parse_pcx(&files.read("game/tminimap.pcx")?)?.2;
        let distance = |i: usize| {
            let [r, g, b] = [0, 1, 2].map(|k| terrain.palette[4 * i + k] as i32);
            r * r + (g - 255) * (g - 255) + (b - 255) * (b - 255)
        };
        Ok(MinimapColors {
            megatiles,
            dark: terrain.dark[256 * 18..256 * 19].to_vec(),
            players: std::array::from_fn(|i| tminimap[i]),
            resource: (0..256).min_by_key(|&i| distance(i)).unwrap() as u8,
            creep_tiles: creep_tiles(),
        })
    }

    /// The colours for a classic replay on the tileset `name`.
    pub fn load(files: &DataFiles, name: &str) -> Result<MinimapColors> {
        MinimapColors::new(files, &Terrain::load(files, name, false)?)
    }

    /// Everything but the creep tiles, which are the same for all games.
    pub fn to_bytes(&self) -> Vec<u8> {
        [
            &self.dark,
            &self.players[..],
            &[self.resource],
            &self.megatiles,
        ]
        .concat()
    }

    /// Reads what `to_bytes` wrote.
    pub fn from_bytes(data: &[u8]) -> Option<MinimapColors> {
        let (dark, rest) = data.split_at_checked(256)?;
        let (players, rest) = rest.split_first_chunk::<16>()?;
        let (resource, megatiles) = rest.split_first()?;
        Some(MinimapColors {
            megatiles: megatiles.to_vec(),
            dark: dark.to_vec(),
            players: *players,
            resource: *resource,
            creep_tiles: creep_tiles(),
        })
    }
}

fn creep_tiles() -> Vec<u8> {
    // The original seeds this from the clock; a fixed seed keeps pictures repeatable.
    let mut state = 1u32;
    let mut rand = || {
        state = state.wrapping_mul(22695477).wrapping_add(1);
        (state >> 16) & 0x7fff
    };
    (0..256 * 256)
        .map(|_| {
            if rand() % 100 < 4 {
                (6 + rand() % 7) as u8
            } else {
                (rand() % 6) as u8
            }
        })
        .collect()
}

/// Fills `out` (`map_tile_width * map_tile_height` palette indices). Units are drawn as small
/// squares in their player's minimap colour; tiles the vision players do not see are darkened.
pub fn draw_minimap(sim: &Sim, colors: &MinimapColors, vision: u8, out: &mut [u8]) {
    let (w, h) = (sim.map_tile_width, sim.map_tile_height);
    assert_eq!(out.len(), w * h);
    let creep_group = sim
        .data
        .tilesets
        .cv5
        .get(sim.tileset_index)
        .and_then(|c| c.get(1));
    for y in 0..h {
        for x in 0..w {
            let tile = sim.tiles[y * w + x];
            let mut index = sim.tiles_mega_tile_index[y * w + x] as usize;
            if tile.flags & tile_flags::HAS_CREEP != 0
                && let Some(group) = creep_group
            {
                index = group.mega_tile_index
                    [colors.creep_tiles[(y * w + x) % colors.creep_tiles.len()] as usize]
                    as usize;
            }
            let c = colors.megatiles.get(index).copied().unwrap_or(0);
            out[y * w + x] = if vision != 0 && !tile.visible & vision == 0 {
                colors.dark[c as usize]
            } else {
                c
            };
        }
    }
    for owner in (0..12).rev() {
        for u in sim.player_units[owner].to_vec(&sim.player_unit_links) {
            let unit = &sim.units[u];
            let ut = unit.unit_type;
            let sprite = &sim.sprites[unit.flingy.thingy.sprite];
            if unit.owner < 8 && sprite.visibility_flags == 0 {
                continue;
            }
            if vision != 0 && sprite.visibility_flags as u8 & vision == 0 {
                continue;
            }
            if sim.ut_turret(ut)
                || sim.unit_is_trap(ut)
                || ut == UnitTypeId::SpellDarkSwarm
                || ut == UnitTypeId::SpellDisruptionWeb
            {
                continue;
            }
            let mut color =
                colors.players[sim.players[(unit.owner as usize).min(11)].color as usize % 16];
            if sim.unit_is_mineral_field(ut) || ut == UnitTypeId::ResourceVespeneGeyser {
                color = colors.resource;
            }
            let size = sim.unit_types[ut as usize].placement_size;
            let (mut uw, mut uh) = ((size.x / 32).max(0) as usize, (size.y / 32).max(0) as usize);
            if sim.ut_building(ut) {
                uw = uw.min(4);
                uh = uh.min(4);
            }
            uw = uw.max(2);
            uh = uh.max(2);
            let fx = (sprite.position.x - size.x / 2).div_euclid(32);
            let fy = (sprite.position.y - size.y / 2).div_euclid(32);
            for y in fy.max(0)..(fy + uh as i32).min(h as i32) {
                for x in fx.max(0)..(fx + uw as i32).min(w as i32) {
                    out[y as usize * w + x as usize] = color;
                }
            }
        }
    }
}
