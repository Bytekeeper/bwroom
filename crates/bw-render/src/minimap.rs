//! The minimap: one pixel per map tile, as openbw's `draw_minimap`.
use crate::graphics::Graphics;
use bw_sim::state::*;
use bw_types::ids::UnitTypeId;

/// Fills `out` (`map_tile_width * map_tile_height` palette indices). Units are drawn as small
/// squares in their player's minimap colour; tiles the vision players do not see are darkened.
pub fn draw_minimap(sim: &Sim, gfx: &Graphics, vision: u8, out: &mut [u8]) {
    let (w, h) = (sim.map_tile_width, sim.map_tile_height);
    assert_eq!(out.len(), w * h);
    let dark = &gfx.dark[256 * 18..256 * 19];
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
                    [gfx.creep_tiles[(y * w + x) % gfx.creep_tiles.len()] as usize]
                    as usize;
            }
            // The colour of one pixel in the top-left minitile stands for the whole tile.
            let c = gfx
                .megatiles
                .get(index)
                .and_then(|m| gfx.minitiles.get(m[0] as usize / 2))
                .map_or(0, |bitmap| bitmap[55]);
            out[y * w + x] = if vision != 0 && !tile.visible & vision == 0 {
                dark[c as usize]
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
                gfx.minimap_colors[sim.players[(unit.owner as usize).min(11)].color as usize % 16];
            if sim.unit_is_mineral_field(ut) || ut == UnitTypeId::ResourceVespeneGeyser {
                color = gfx.resource_color;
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
