//! Draws terrain, sprites and fog into an 8-bit picture, as openbw's `ui.h` does.
use crate::graphics::{Frame, Graphics};
use crate::overlay::{Overlay, draw_health_bars, draw_selection_circle, overlay_units};
use bw_sim::arena::ImageId;
use bw_sim::state::*;
use bw_types::ids::ImageTypeId;

/// What to draw: the map area whose top-left corner is at (x, y), and whose eyes to use.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    /// Players whose vision counts, one bit each; 0 shows everything.
    pub vision: u8,
}

/// Fills `out` (`view.width * view.height` palette indices) with the game as seen through `view`.
pub fn draw(sim: &Sim, gfx: &Graphics, view: &View, overlay: &Overlay, out: &mut [u8]) {
    assert_eq!(out.len(), view.width * view.height);
    out.fill(0);
    draw_tiles(sim, gfx, view, out);
    draw_sprites(sim, gfx, view, overlay, out);
    draw_fog(sim, gfx, view, out);
}

/// Turns palette indices into RGBA bytes.
pub fn to_rgba(gfx: &Graphics, indexed: &[u8], rgba: &mut [u8]) {
    for (i, &c) in indexed.iter().enumerate() {
        let p = &gfx.palette[4 * c as usize..4 * c as usize + 3];
        rgba[4 * i..4 * i + 4].copy_from_slice(&[p[0], p[1], p[2], 255]);
    }
}

/// The tiles the view touches: from inclusive, to exclusive.
fn tile_bounds(sim: &Sim, view: &View) -> (usize, usize, usize, usize) {
    let w = sim.map_tile_width as i32;
    let h = sim.map_tile_height as i32;
    let clamp = |v: i32, max: i32| v.clamp(0, max) as usize;
    (
        clamp(view.x.div_euclid(32), w),
        clamp(view.y.div_euclid(32), h),
        clamp((view.x + view.width as i32 + 31).div_euclid(32), w),
        clamp((view.y + view.height as i32 + 31).div_euclid(32), h),
    )
}

/// Calls `put(out, index, colour, frame_x, frame_y)` for every opaque pixel of a frame drawn with
/// its top-left corner at (sx, sy) on screen.
pub(crate) fn draw_frame(
    frame: &Frame,
    flipped: bool,
    view: &View,
    sx: i32,
    sy: i32,
    out: &mut [u8],
    mut put: impl FnMut(&mut [u8], usize, u8, usize, usize),
) {
    let (w, h) = (view.width as i32, view.height as i32);
    if sx >= w || sy >= h || sx + frame.width as i32 <= 0 || sy + frame.height as i32 <= 0 {
        return;
    }
    for fy in 0..frame.height {
        let y = sy + fy as i32;
        if y < 0 || y >= h {
            continue;
        }
        let mut d = frame.lines[fy];
        let mut fx = 0;
        while fx < frame.width {
            let Some(&v) = frame.data.get(d) else { return };
            d += 1;
            let mut pixel = |fx: usize, c: u8, out: &mut [u8]| {
                let x = sx
                    + if flipped {
                        (frame.width - 1 - fx) as i32
                    } else {
                        fx as i32
                    };
                if x >= 0 && x < w {
                    put(out, (y * w + x) as usize, c, fx, fy);
                }
            };
            if v & 0x80 != 0 {
                fx += (v & 0x7f) as usize;
            } else if v & 0x40 != 0 {
                let c = frame.data.get(d).copied().unwrap_or(0);
                d += 1;
                for _ in 0..v & 0x3f {
                    pixel(fx, c, out);
                    fx += 1;
                }
            } else {
                for _ in 0..v {
                    let c = frame.data.get(d).copied().unwrap_or(0);
                    d += 1;
                    pixel(fx, c, out);
                    fx += 1;
                }
            }
        }
    }
}

fn draw_megatile(gfx: &Graphics, index: usize, view: &View, sx: i32, sy: i32, out: &mut [u8]) {
    let Some(megatile) = gfx.megatiles.get(index) else {
        return;
    };
    let (w, h) = (view.width as i32, view.height as i32);
    for (i, &mini) in megatile.iter().enumerate() {
        let flipped = mini & 1 == 1;
        let Some(bitmap) = gfx.minitiles.get(mini as usize / 2) else {
            continue;
        };
        let (mx, my) = (sx + 8 * (i as i32 % 4), sy + 8 * (i as i32 / 4));
        for py in 0..8 {
            let y = my + py;
            if y < 0 || y >= h {
                continue;
            }
            for px in 0..8 {
                let x = mx + px;
                if x < 0 || x >= w {
                    continue;
                }
                let bx = if flipped { 7 - px } else { px };
                out[(y * w + x) as usize] = bitmap[(py * 8 + bx) as usize];
            }
        }
    }
}

fn draw_tiles(sim: &Sim, gfx: &Graphics, view: &View, out: &mut [u8]) {
    let (from_x, from_y, to_x, to_y) = tile_bounds(sim, view);
    let map_w = sim.map_tile_width;
    let map_h = sim.map_tile_height;
    let creep_group = sim
        .data
        .tilesets
        .cv5
        .get(sim.tileset_index)
        .and_then(|c| c.get(1));
    let has_creep = |x: i32, y: i32| {
        x >= 0
            && y >= 0
            && (x as usize) < map_w
            && (y as usize) < map_h
            && sim.tiles[y as usize * map_w + x as usize].flags & tile_flags::HAS_CREEP != 0
    };
    const DIRS: [(i32, i32); 9] = [
        (1, 1),
        (0, 1),
        (-1, 1),
        (1, 0),
        (-1, 0),
        (1, -1),
        (0, -1),
        (-1, -1),
        (0, 0),
    ];
    for ty in from_y..to_y {
        for tx in from_x..to_x {
            let sx = tx as i32 * 32 - view.x;
            let sy = ty as i32 * 32 - view.y;
            let t = ty * map_w + tx;
            let mut index = sim.tiles_mega_tile_index[t] as usize;
            let creep_here = sim.tiles[t].flags & tile_flags::HAS_CREEP != 0;
            if creep_here && let Some(group) = creep_group {
                index = group.mega_tile_index[gfx.minimap.creep_tiles
                    [(tx + ty * map_w) % gfx.minimap.creep_tiles.len()]
                    as usize] as usize;
            }
            draw_megatile(gfx, index, view, sx, sy, out);
            if !creep_here {
                let mut neighbours = 0;
                for (i, (dx, dy)) in DIRS.iter().enumerate() {
                    if has_creep(tx as i32 + dx, ty as i32 + dy) {
                        neighbours |= 1 << i;
                    }
                }
                let edge = gfx.creep_edge_frame[neighbours & 0xff];
                if edge != 0
                    && let Some(frame) = gfx.creep.frames.get(edge - 1)
                {
                    let (fx, fy) = (sx + frame.offset_x, sy + frame.offset_y);
                    draw_frame(frame, false, view, fx, fy, out, |o, i, c, _, _| o[i] = c);
                }
            }
        }
    }
}

pub(crate) fn depth_order(sprite: &Sprite) -> u32 {
    let mut score = sprite.elevation_level as u32;
    score <<= 13;
    score |= if sprite.elevation_level <= 4 {
        sprite.position.y as u32 & 0x1fff
    } else {
        0
    };
    score <<= 1;
    score |= (sprite.flags & sprite_flags::TURRET != 0) as u32;
    score
}

fn draw_sprites(sim: &Sim, gfx: &Graphics, view: &View, overlay: &Overlay, out: &mut [u8]) {
    let marked = overlay_units(sim, overlay);
    let (_, from_y, _, to_y) = tile_bounds(sim, view);
    // Sprites can reach a few tiles above and below the line they are sorted on.
    let from_y = from_y.saturating_sub(4);
    let to_y = (to_y + 4).min(sim.map_tile_height);
    let mut sorted = Vec::new();
    for y in from_y..to_y {
        for s in sim.sprites_on_tile_line[y].to_vec(&sim.sprite_links) {
            let sprite = &sim.sprites[s];
            if sprite.flags & sprite_flags::HIDDEN != 0 {
                continue;
            }
            if view.vision != 0 && sprite.visibility_flags as u8 & view.vision == 0 {
                continue;
            }
            sorted.push((depth_order(sprite), s));
        }
    }
    sorted.sort_by_key(|e| e.0);
    for (_, s) in sorted {
        let sprite = &sim.sprites[s];
        let color = sim.players[(sprite.owner as usize).min(11)].color as usize % 16;
        let mark = marked.get(&s).copied();
        // The selection circle goes under the unit but above its shadow.
        let mut circle = mark.filter(|m| m.1).map(|m| m.0);
        for image in sprite.images.to_vec(&sim.image_links).into_iter().rev() {
            if sim.images[image].flags & image_flags::HIDDEN != 0 {
                continue;
            }
            if let Some(u) = circle
                && sim.images[image].modifier != 10
            {
                draw_selection_circle(sim, gfx, view, u, out);
                circle = None;
            }
            draw_image(sim, gfx, view, image, color, out);
        }
        if let Some((u, _, true)) = mark {
            draw_health_bars(sim, gfx, view, u, out);
        }
    }
}

fn draw_image(
    sim: &Sim,
    gfx: &Graphics,
    view: &View,
    image: ImageId,
    color: usize,
    out: &mut [u8],
) {
    let img = &sim.images[image];
    let Some(frame) = gfx
        .grps
        .get(img.grp as usize)
        .and_then(|g| g.frames.get(img.frame_index))
    else {
        return;
    };
    let pos = sim.get_image_map_position(image);
    let (sx, sy) = (pos.x - view.x, pos.y - view.y);
    let flipped = img.flags & image_flags::HORIZONTALLY_FLIPPED != 0;
    let player = gfx.player_colors[color];
    let remap_player = move |c: u8| {
        if (8..16).contains(&c) {
            player[c as usize - 8]
        } else {
            c
        }
    };
    let glow = |table: usize, out: &mut [u8], remap: &dyn Fn(u8) -> u8| {
        let Some(light) = gfx.light.get(table) else {
            return;
        };
        draw_frame(frame, flipped, view, sx, sy, out, |o, i, c, _, _| {
            let row = remap(c).wrapping_sub(1) as usize;
            o[i] = if row < light.len() / 256 {
                light[256 * row + o[i] as usize]
            } else {
                0
            };
        });
    };
    match img.modifier {
        0 | 1 => draw_frame(frame, flipped, view, sx, sy, out, |o, i, c, _, _| {
            o[i] = remap_player(c)
        }),
        2 | 4 => {
            glow(4, out, &remap_player);
            let (fade, value) = (gfx.cloak_fade, img.modifier_data1);
            draw_frame(frame, flipped, view, sx, sy, out, |o, i, c, _, _| {
                if fade[c as usize] as i32 > value {
                    o[i] = remap_player(c);
                }
            });
        }
        3 => glow(4, out, &remap_player),
        8 => {
            let len = out.len();
            draw_frame(frame, flipped, view, sx, sy, out, |o, i, c, _, _| {
                let n = c as usize;
                if i >= n && len - i > n {
                    o[i] = o[i + n];
                }
            });
        }
        10 => {
            let dark = &gfx.dark[256 * 18..256 * 19];
            draw_frame(frame, flipped, view, sx, sy, out, |o, i, _, _, _| {
                o[i] = dark[o[i] as usize]
            });
        }
        9 => {
            let shift = sim.data.images[img.image_type.0 as usize].color_shift;
            glow((shift - 1).max(0) as usize, out, &|c| c);
        }
        12 => {
            // Warping in: the frame's shape filled with the warp texture.
            let texture = gfx
                .grps
                .get(sim.data.image_grp[ImageTypeId::IMAGEID_Warp_Texture.0 as usize] as usize)
                .and_then(|g| g.frames.get(img.modifier_data1 as usize));
            let Some(texture) = texture else { return };
            let mut buffer = vec![0u8; frame.width * frame.height];
            let tex_view = View {
                x: 0,
                y: 0,
                width: frame.width,
                height: frame.height,
                vision: 0,
            };
            draw_frame(
                texture,
                false,
                &tex_view,
                0,
                0,
                &mut buffer,
                |o, i, c, _, _| o[i] = c,
            );
            draw_frame(frame, flipped, view, sx, sy, out, |o, i, _, fx, fy| {
                o[i] = buffer[fy * frame.width + fx];
            });
        }
        17 => {
            let Some(light) = gfx.light.first() else {
                return;
            };
            let row = 256 * (img.modifier_data1 as usize).saturating_sub(1);
            draw_frame(frame, flipped, view, sx, sy, out, |o, i, _, _, _| {
                o[i] = light.get(row + o[i] as usize).copied().unwrap_or(0);
            });
        }
        _ => {}
    }
}

fn draw_fog(sim: &Sim, gfx: &Graphics, view: &View, out: &mut [u8]) {
    if view.vision == 0 {
        return;
    }
    let (from_x, from_y, to_x, to_y) = tile_bounds(sim, view);
    let dark = &gfx.dark[256 * 18..256 * 19];
    let (w, h) = (view.width as i32, view.height as i32);
    for ty in from_y..to_y {
        for tx in from_x..to_x {
            let tile = sim.tiles[ty * sim.map_tile_width + tx];
            // The tile bits mark players that do not see or have not explored the tile.
            let unexplored = !tile.explored & view.vision == 0;
            let fogged = !tile.visible & view.vision == 0;
            if !fogged {
                continue;
            }
            let (sx, sy) = (tx as i32 * 32 - view.x, ty as i32 * 32 - view.y);
            for y in sy.max(0)..(sy + 32).min(h) {
                for x in sx.max(0)..(sx + 32).min(w) {
                    let i = (y * w + x) as usize;
                    out[i] = if unexplored { 0 } else { dark[out[i] as usize] };
                }
            }
        }
    }
}
