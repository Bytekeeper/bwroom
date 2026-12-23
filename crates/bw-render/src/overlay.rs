//! Selection circles, health bars and picking the unit under the mouse, as openbw's `ui.h`.
use crate::draw::{View, draw_frame};
use crate::graphics::Graphics;
use bw_sim::arena::{SpriteId, UnitId};
use bw_sim::state::*;
use bw_types::Xy;
use bw_types::ids::{ImageTypeId, UnitTypeId};
use std::collections::HashMap;

/// What to draw on top of the game.
#[derive(Clone, Debug, Default)]
pub struct Overlay {
    pub selected: Vec<UnitId>,
    /// Health bars for every player unit, not only the selected ones.
    pub all_health_bars: bool,
}

/// For each sprite that needs it: the unit, whether to draw its circle, whether its bars.
pub(crate) fn overlay_units(
    sim: &Sim,
    overlay: &Overlay,
) -> HashMap<SpriteId, (UnitId, bool, bool)> {
    let mut map = HashMap::new();
    if overlay.all_health_bars {
        for owner in 0..8 {
            for u in sim.player_units[owner].to_vec(&sim.player_unit_links) {
                map.insert(sim.units[u].sprite, (u, false, true));
            }
        }
    }
    for &u in &overlay.selected {
        if !sim.unit_dead(u) && sim.units[u].sprite.is_some() {
            map.insert(sim.units[u].sprite, (u, true, true));
        }
    }
    map
}

fn circle_image(sim: &Sim, sprite: &Sprite) -> ImageTypeId {
    let circle = sim.data.sprites[sprite.sprite_type.0 as usize].selection_circle;
    ImageTypeId(ImageTypeId::IMAGEID_Selection_Circle_22pixels.0 + circle as u16)
}

pub(crate) fn draw_selection_circle(
    sim: &Sim,
    gfx: &Graphics,
    view: &View,
    u: UnitId,
    out: &mut [u8],
) {
    let sprite = &sim.sprites[sim.units[u].sprite];
    let image = circle_image(sim, sprite);
    let grp_index = sim.data.image_grp[image.0 as usize] as usize;
    let (Some(grp), Some(pixels)) = (sim.data.grps.get(grp_index), gfx.grps.get(grp_index)) else {
        return;
    };
    let Some(frame) = pixels.frames.first() else {
        return;
    };
    let vpos = sim.data.sprites[sprite.sprite_type.0 as usize].selection_circle_vpos;
    let x = sprite.position.x + frame.offset_x - grp.width / 2 - view.x;
    let y = sprite.position.y + vpos + frame.offset_y - grp.height / 2 - view.y;
    let ut = sim.units[u].unit_type;
    let mut color =
        gfx.player_colors[sim.players[(sprite.owner as usize).min(11)].color as usize % 16][0];
    if sim.unit_is_mineral_field(ut) || ut == UnitTypeId::ResourceVespeneGeyser {
        color = gfx.minimap.resource;
    }
    draw_frame(frame, false, view, x, y, out, |o, i, c, _, _| {
        o[i] = if c < 8 { color } else { c }
    });
}

pub(crate) fn draw_health_bars(sim: &Sim, gfx: &Graphics, view: &View, u: UnitId, out: &mut [u8]) {
    if sim.u_invincible(u) {
        return;
    }
    let unit = &sim.units[u];
    let sprite = &sim.sprites[unit.sprite];
    let sprite_type = &sim.data.sprites[sprite.sprite_type.0 as usize];
    let image = circle_image(sim, sprite);
    let grp_index = sim.data.image_grp[image.0 as usize] as usize;
    let circle_height = gfx
        .grps
        .get(grp_index)
        .and_then(|g| g.frames.first())
        .map_or(0, |f| f.height as i32);
    let offset_y = sprite_type.selection_circle_vpos + circle_height / 2 + 8;
    let ut = unit.unit_type;
    let unit_type = &sim.unit_types[ut as usize];
    let has_shield = unit_type.has_shield;
    let has_energy =
        sim.ut_has_energy(ut) || sim.u_hallucination(u) || ut == UnitTypeId::ZergBroodling;

    let mut width = sprite_type.health_bar_size;
    width -= (width - 1).rem_euclid(3);
    let width = width.max(19);
    let height = 5 + if has_shield { 2 } else { 0 } + if has_energy { 6 } else { 0 };
    let filled = |percent: i32| {
        let r = percent * width / 100;
        if r < 3 {
            3
        } else if r % 3 > 1 {
            r + 3 - r % 3
        } else {
            r - r % 3
        }
        .min(width)
    };
    let hp_percent = sim.unit_hp_percent(u);
    let hp_w = filled(hp_percent);
    let shield_w = if has_shield {
        filled(unit.shield_points.integer_part() * 100 / unit_type.shield_points.max(1))
    } else {
        0
    };
    let energy_w = if has_energy {
        let percent = if sim.ut_has_energy(ut) {
            unit.energy.integer_part() * 100 / sim.unit_max_energy(u).integer_part().max(1)
        } else {
            unit.remove_timer / sim.default_remove_timer(u).max(1)
        };
        filled(percent)
    } else {
        0
    };

    // Rows of colour indices into thpbar.pcx: border, then shades, then border.
    let rows: &[[usize; 2]] = if has_shield {
        &[
            [18, 18],
            [0, 15],
            [0, 15],
            [1, 16],
            [1, 16],
            [2, 17],
            [18, 18],
        ]
    } else {
        &[[18, 18], [0, 15], [1, 16], [2, 17], [18, 18]]
    };
    // Low health uses darker shades: 3 further along the table, 6 below a third.
    let shade = if hp_percent >= 66 {
        0
    } else if hp_percent >= 33 {
        3
    } else {
        6
    };
    let mut bar = vec![0u8; (width * height) as usize];
    let mut set = |x: i32, y: i32, c: usize| bar[(y * width + x) as usize] = gfx.hp_bar_colors[c];
    for (y, row) in rows.iter().enumerate() {
        for x in 0..width {
            let c = if x < hp_w {
                if row[0] == 18 { 18 } else { row[0] + shade }
            } else {
                row[1]
            };
            set(x, y as i32, c);
        }
    }
    if has_shield {
        for (y, (on, off)) in [(18, 18), (10, 16), (11, 17), (18, 18)].iter().enumerate() {
            for x in 0..width {
                set(x, y as i32, if x < shield_w { *on } else { *off });
            }
        }
    }
    let energy_top = if has_shield { 8 } else { 6 };
    if has_energy {
        for (y, (on, off)) in [(18, 18), (12, 15), (13, 16), (14, 17), (18, 18)]
            .iter()
            .enumerate()
        {
            for x in 0..width {
                set(
                    x,
                    energy_top + y as i32,
                    if x < energy_w { *on } else { *off },
                );
            }
        }
    }
    // Dividers every third pixel.
    let hp_rows = rows.len() as i32;
    for x in (0..width).step_by(3) {
        for y in 0..hp_rows {
            set(x, y, 18);
        }
        if has_energy {
            for y in 0..5 {
                set(x, energy_top + y, 18);
            }
        }
    }
    let sx = sprite.position.x - width / 2 - view.x;
    let sy = sprite.position.y + offset_y - height / 2 - view.y;
    let (vw, vh) = (view.width as i32, view.height as i32);
    for y in 0..height {
        for x in 0..width {
            let (px, py) = (sx + x, sy + y);
            if px >= 0 && py >= 0 && px < vw && py < vh {
                out[(py * vw + px) as usize] = bar[(y * width + x) as usize];
            }
        }
    }
}

fn image_has_pixel_at(sim: &Sim, gfx: &Graphics, image: bw_sim::arena::ImageId, pos: Xy) -> bool {
    let img = &sim.images[image];
    let Some(frame) = gfx
        .grps
        .get(img.grp as usize)
        .and_then(|g| g.frames.get(img.frame_index))
    else {
        return false;
    };
    let at = sim.get_image_map_position(image);
    let mut x = pos.x - at.x;
    let y = pos.y - at.y;
    if img.flags & image_flags::HORIZONTALLY_FLIPPED != 0 {
        x = frame.width as i32 - 1 - x;
    }
    if x < 0 || y < 0 || x >= frame.width as i32 || y >= frame.height as i32 {
        return false;
    }
    let mut d = frame.lines[y as usize];
    let mut fx = 0;
    while fx <= x {
        let Some(&v) = frame.data.get(d) else {
            return false;
        };
        d += 1;
        let (n, opaque) = if v & 0x80 != 0 {
            ((v & 0x7f) as i32, false)
        } else if v & 0x40 != 0 {
            d += 1;
            ((v & 0x3f) as i32, true)
        } else {
            d += v as usize;
            (v as i32, true)
        };
        if x < fx + n {
            return opaque;
        }
        fx += n;
    }
    false
}

fn selectable(sim: &Sim, u: UnitId) -> bool {
    let ut = sim.units[u].unit_type;
    !matches!(
        ut,
        UnitTypeId::TerranNuclearMissile
            | UnitTypeId::ProtossScarab
            | UnitTypeId::SpellDisruptionWeb
            | UnitTypeId::SpellDarkSwarm
            | UnitTypeId::SpecialUpperLevelDoor
            | UnitTypeId::SpecialRightUpperLevelDoor
            | UnitTypeId::SpecialPitDoor
            | UnitTypeId::SpecialRightPitDoor
    )
}

/// Every unit that can be clicked: drawn, selectable, and seen by the vision players.
fn clickable_units(sim: &Sim, vision: u8) -> Vec<UnitId> {
    let mut units = Vec::new();
    for owner in 0..12 {
        for u in sim.player_units[owner].to_vec(&sim.player_unit_links) {
            let sprite = &sim.sprites[sim.units[u].sprite];
            if sprite.flags & sprite_flags::HIDDEN != 0 || !selectable(sim, u) {
                continue;
            }
            if vision != 0 && sprite.visibility_flags as u8 & vision == 0 {
                continue;
            }
            units.push(sim.unit_main_unit(u));
        }
    }
    units
}

/// The unit a click at map position `pos` selects: the front-most one whose picture is there.
pub fn unit_at(sim: &Sim, gfx: &Graphics, pos: Xy, vision: u8) -> Option<UnitId> {
    let mut best: Option<(u32, UnitId)> = None;
    for u in clickable_units(sim, vision) {
        let sprite = &sim.sprites[sim.units[u].sprite];
        let mut hit = false;
        for image in sprite.images.to_vec(&sim.image_links) {
            if sim.images[image].flags & image_flags::CLICKABLE != 0
                && image_has_pixel_at(sim, gfx, image, pos)
            {
                hit = true;
            }
        }
        if !hit {
            continue;
        }
        let depth = crate::draw::depth_order(sprite);
        if best.is_none_or(|(d, _)| depth >= d) {
            best = Some((depth, u));
        }
    }
    best.map(|b| b.1)
}

/// The units of the vision players whose position lies inside a dragged map rectangle.
pub fn units_in(sim: &Sim, from: Xy, to: Xy, vision: u8) -> Vec<UnitId> {
    let (x0, x1) = (from.x.min(to.x), from.x.max(to.x));
    let (y0, y1) = (from.y.min(to.y), from.y.max(to.y));
    clickable_units(sim, vision)
        .into_iter()
        .filter(|&u| {
            let p = sim.sprites[sim.units[u].sprite].position;
            sim.units[u].owner < 8 && p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1
        })
        .collect()
}
