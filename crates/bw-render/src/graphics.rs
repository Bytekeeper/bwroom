//! Loads the pixel data the simulation does not need: unit images, terrain and colour tables.
use crate::draw::{View, draw_frame};
use crate::minimap::MinimapColors;
use bw_formats::game_data::{DataFiles, TILESET_NAMES, tbl_string};
use bw_formats::{Error, Result};
use bw_sim::state::Sim;
use bw_types::ids::UnitTypeId;
use bw_types::map::ReplayFormat;
use std::collections::HashMap;

pub const ICON_SIZE: usize = 14;
/// The size of a command icon, which holds a unit type or a research.
pub const COMMAND_ICON_SIZE: [usize; 2] = [36, 34];

/// One frame of a GRP: run-length coded lines, as the file stores them.
pub struct Frame {
    pub offset_x: i32,
    pub offset_y: i32,
    pub width: usize,
    pub height: usize,
    /// Where each line's codes start in `data`.
    pub lines: Vec<usize>,
    pub data: Vec<u8>,
}

#[derive(Default)]
pub struct GrpPixels {
    pub frames: Vec<Frame>,
}

pub struct Graphics {
    /// The tileset palette: red, green, blue and an unused byte per colour.
    pub palette: Vec<u8>,
    pub minitiles: Vec<[u8; 64]>,
    pub megatiles: Vec<[u32; 16]>,
    /// 32 rows of 256: row 18 darkens for shadows and fog.
    pub dark: Vec<u8>,
    /// ofire, gfire, bfire, bexpl, trans50, red, green: rows of 256 indexed by source and destination.
    pub light: Vec<Vec<u8>>,
    pub player_colors: [[u8; 8]; 16],
    pub hp_bar_colors: [u8; 19],
    pub creep: GrpPixels,
    pub creep_edge_frame: [usize; 256],
    pub cloak_fade: [u8; 256],
    /// In the order of `GameData::grps`.
    pub grps: Vec<GrpPixels>,
    pub minimap: MinimapColors,
    /// Status bar pictures of `game/icons.grp`; browsers that stored the game files earlier lack it.
    pub icons: Vec<Vec<u8>>,
    pub command_icons: CommandIcons,
}

/// Pictures of unit types, upgrades and research, as the command buttons show them.
pub struct CommandIcons {
    pub grp: GrpPixels,
    /// Maps the colours of the pictures to the palette; browsers can lack it as they do `icons`.
    colors: Vec<u8>,
}

impl CommandIcons {
    // The classic archives and the remastered game keep them in different folders.
    pub fn load(files: &DataFiles) -> CommandIcons {
        CommandIcons {
            grp: files
                .read("unit\\cmdbtns\\cmdicons.grp")
                .or_else(|_| files.read("unit/cmdicons/cmdicons.grp"))
                .and_then(|d| parse_grp_pixels(&d))
                .unwrap_or_default(),
            colors: files
                .read("unit\\cmdbtns\\ticon.pcx")
                .or_else(|_| files.read("game/ticon.pcx"))
                .and_then(|d| parse_pcx(&d))
                .map_or(Vec::new(), |t| t.2),
        }
    }

    /// A picture in palette colours, in `COMMAND_ICON_SIZE`. Colour 0 is transparent.
    pub fn indexed(&self, index: usize) -> Option<Vec<u8>> {
        let frame = self.grp.frames.get(index)?;
        let [width, height] = COMMAND_ICON_SIZE;
        let mut pixels = vec![0; width * height];
        let view = View {
            x: 0,
            y: 0,
            width,
            height,
            vision: 0,
        };
        let (x, y) = (frame.offset_x, frame.offset_y);
        draw_frame(frame, false, &view, x, y, &mut [], |_, i, c, _, _| {
            pixels[i] = *self.colors.get(c as usize).unwrap_or(&c);
        });
        Some(pixels)
    }
}

/// `game/icons.grp` holds plain rows of pixels, unlike the run-length coded lines of other GRPs.
fn parse_icons(data: &[u8]) -> Vec<Vec<u8>> {
    let count = data
        .get(..2)
        .map_or(0, |c| u16::from_le_bytes([c[0], c[1]]) as usize);
    (0..count)
        .map_while(|i| {
            let header = data.get(6 + 8 * i..14 + 8 * i)?;
            let size = header[2] as usize * header[3] as usize;
            let start = u32::from_le_bytes(header[4..8].try_into().ok()?) as usize;
            Some(data.get(start..start + size)?.to_vec())
        })
        .collect()
}

pub fn parse_grp_pixels(data: &[u8]) -> Result<GrpPixels> {
    let u16_at = |p: usize| -> Result<usize> {
        match data.get(p..p + 2) {
            Some(b) => Ok(u16::from_le_bytes([b[0], b[1]]) as usize),
            None => Err(Error("grp: truncated".into())),
        }
    };
    let count = u16_at(0)?;
    let mut frames = Vec::with_capacity(count);
    for i in 0..count {
        let h = 6 + 8 * i;
        let header = data.get(h..h + 8).ok_or(Error("grp: truncated".into()))?;
        let (width, height) = (header[2] as usize, header[3] as usize);
        let start = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let mut lines = Vec::with_capacity(height);
        for y in 0..height {
            lines.push(u16_at(start + 2 * y)?);
        }
        frames.push(Frame {
            offset_x: header[0] as i32,
            offset_y: header[1] as i32,
            width,
            height,
            lines,
            data: data.get(start..).unwrap_or(&[]).to_vec(),
        });
    }
    Ok(GrpPixels { frames })
}

/// An 8-bit run-length coded PCX picture.
pub fn parse_pcx(data: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    let bad = || Error("pcx: invalid".into());
    if data.len() < 128 || data[0] != 10 || data[2] != 1 || data[3] != 8 {
        return Err(bad());
    }
    let word = |p: usize| u16::from_le_bytes([data[p], data[p + 1]]) as usize;
    let (width, height) = (word(8) + 1, word(10) + 1);
    let mut out = Vec::with_capacity(width * height);
    let mut p = 128;
    while out.len() < width * height {
        let v = *data.get(p).ok_or_else(bad)?;
        p += 1;
        if v >= 0xc0 {
            let c = *data.get(p).ok_or_else(bad)?;
            p += 1;
            for _ in 0..v & 0x3f {
                out.push(c);
            }
        } else {
            out.push(v);
        }
    }
    out.truncate(width * height);
    Ok((width, height, out))
}

fn creep_edge_frames() -> [usize; 256] {
    let mut index = [0usize; 256];
    for (i, slot) in index.iter_mut().enumerate() {
        let mut v = 0;
        if i & 2 != 0 {
            v |= 0x10;
        }
        if i & 8 != 0 {
            v |= 0x24;
        }
        if i & 0x10 != 0 {
            v |= 9;
        }
        if i & 0x40 != 0 {
            v |= 2;
        }
        if i & 0xc0 == 0xc0 {
            v |= 1;
        }
        if i & 0x60 == 0x60 {
            v |= 4;
        }
        if i & 3 == 3 {
            v |= 0x20;
        }
        if i & 6 == 6 {
            v |= 8;
        }
        if v & 0x21 == 0x21 {
            v |= 0x40;
        }
        if v & 0xc == 0xc {
            v |= 0x40;
        }
        *slot = v;
    }
    // Each value that occurs gets the next frame number, in the order of the values.
    let mut numbered = [0usize; 128];
    let mut n = 0;
    for (v, slot) in numbered.iter_mut().enumerate() {
        if index.contains(&v) {
            *slot = n;
            n += 1;
        }
    }
    index.map(|v| numbered[v])
}

/// The pictures and colours of one tileset's terrain.
pub(crate) struct Terrain {
    pub palette: Vec<u8>,
    pub minitiles: Vec<[u8; 64]>,
    pub megatiles: Vec<[u32; 16]>,
    pub dark: Vec<u8>,
}

impl Terrain {
    pub fn load(files: &DataFiles, name: &str, remastered: bool) -> Result<Terrain> {
        let palette = files.read(&format!("Tileset/{name}.wpe"))?;
        let (minitiles, megatiles) = if remastered {
            let megatiles = files
                .read_remastered(&format!("Tileset/{name}.vx4ex"))?
                .as_chunks::<64>()
                .0
                .iter()
                .map(|c| {
                    std::array::from_fn(|i| {
                        u32::from_le_bytes(c[4 * i..4 * i + 4].try_into().unwrap())
                    })
                })
                .collect();
            (
                files.read_remastered(&format!("Tileset/{name}.vr4"))?,
                megatiles,
            )
        } else {
            let megatiles = files
                .read(&format!("Tileset/{name}.vx4"))?
                .as_chunks::<32>()
                .0
                .iter()
                .map(|c| {
                    std::array::from_fn(|i| u16::from_le_bytes([c[2 * i], c[2 * i + 1]]) as u32)
                })
                .collect();
            (files.read(&format!("Tileset/{name}.vr4"))?, megatiles)
        };
        let minitiles = minitiles.as_chunks::<64>().0.to_vec();
        let mut dark = parse_pcx(&files.read(&format!("Tileset/{name}/dark.pcx"))?)?.2;
        for x in 0..256 {
            dark[256 * 31 + x] = x as u8;
        }
        Ok(Terrain {
            palette,
            minitiles,
            megatiles,
            dark,
        })
    }
}

impl Graphics {
    /// Loads everything for the game's tileset. The unit images follow the order in which
    /// `load_game_data` numbered them, so that `Image::grp` indexes `grps` too.
    pub fn load(files: &DataFiles, sim: &Sim) -> Result<Graphics> {
        let name = TILESET_NAMES[sim.tileset_index % 8];
        // Remastered maps use tiles the classic pictures lack; its pictures have them, with wider
        // entries because there are more pieces than 16 bits can number.
        let remastered = files.has_remastered()
            && (sim.version.format == ReplayFormat::Remastered || !files.has_classic());
        let terrain = Terrain::load(files, name, remastered)?;
        let minimap = MinimapColors::new(files, &terrain)?;
        let Terrain {
            palette,
            minitiles,
            megatiles,
            dark,
        } = terrain;
        let mut light = Vec::new();
        for l in [
            "ofire", "gfire", "bfire", "bexpl", "trans50", "red", "green",
        ] {
            light.push(parse_pcx(&files.read(&format!("Tileset/{name}/{l}.pcx"))?)?.2);
        }
        let tunit = parse_pcx(&files.read("game/tunit.pcx")?)?.2;
        let player_colors = std::array::from_fn(|i| std::array::from_fn(|j| tunit[i * 8 + j]));
        let thpbar = parse_pcx(&files.read("game/thpbar.pcx")?)?.2;
        let hp_bar_colors = std::array::from_fn(|i| thpbar[i]);
        let creep = parse_grp_pixels(&files.read(&format!("Tileset/{name}.grp"))?)?;
        let cloak_fade = std::array::from_fn(|i| {
            let (r, g, b) = (
                palette[4 * i] as i32,
                palette[4 * i + 1] as i32,
                palette[4 * i + 2] as i32,
            );
            ((r * 28 + g * 77 + b * 151 + 4096) / 8192) as u8
        });

        let image_names = files.read("arr/images.tbl")?;
        let mut grps = vec![GrpPixels::default()];
        let mut loaded = HashMap::new();
        for image in &sim.data.images {
            let n = image.grp_filename_index;
            if n == 0 || loaded.contains_key(&n) {
                continue;
            }
            let file = format!("unit/{}", tbl_string(&image_names, n as usize)?);
            grps.push(parse_grp_pixels(&files.read(&file)?)?);
            loaded.insert(n, grps.len() - 1);
        }

        Ok(Graphics {
            palette,
            minitiles,
            megatiles,
            dark,
            light,
            player_colors,
            hp_bar_colors,
            creep,
            creep_edge_frame: creep_edge_frames(),
            cloak_fade,
            grps,
            minimap,
            icons: files
                .read("game/icons.grp")
                .map_or(Vec::new(), |d| parse_icons(&d)),
            command_icons: CommandIcons::load(files),
        })
    }

    /// A 14x14 picture of `game/icons.grp` as red, green, blue and alpha.
    pub fn icon_rgba(&self, index: usize) -> Option<Vec<u8>> {
        let mut rgba = vec![0; ICON_SIZE * ICON_SIZE * 4];
        for (i, &c) in self.icons.get(index)?.iter().enumerate() {
            rgba[i * 4..i * 4 + 4].copy_from_slice(&self.opaque_color(c));
        }
        Some(rgba)
    }

    /// A unit type's picture facing right, with `color`'s player colours, as width, height and
    /// red, green, blue and alpha.
    pub fn unit_rgba(
        &self,
        sim: &Sim,
        unit_type: UnitTypeId,
        color: usize,
    ) -> Option<(usize, usize, Vec<u8>)> {
        let flingy = sim.unit_types[unit_type as usize].flingy;
        let sprite = sim.data.flingies[flingy.0 as usize].sprite;
        let image = sim.data.sprites[sprite.0 as usize].image;
        let grp = sim.data.image_grp[image.0 as usize] as usize;
        let frames = &self.grps.get(grp)?.frames;
        let frame = frames.get(8).or(frames.first())?;
        let (width, height) = (frame.width, frame.height);
        let mut rgba = vec![0; width * height * 4];
        let view = View {
            x: 0,
            y: 0,
            width,
            height,
            vision: 0,
        };
        draw_frame(frame, false, &view, 0, 0, &mut [], |_, i, c, _, _| {
            // Palette colours 8 to 15 show the owner's colour.
            let c = if (8..16).contains(&c) {
                self.player_colors[color % 16][c as usize - 8]
            } else {
                c
            };
            rgba[i * 4..i * 4 + 4].copy_from_slice(&self.opaque_color(c));
        });
        Some((width, height, rgba))
    }

    /// A frame of the command icons as red, green, blue and alpha, in `COMMAND_ICON_SIZE`.
    pub fn command_icon_rgba(&self, index: usize) -> Option<Vec<u8>> {
        let pixels = self.command_icons.indexed(index)?;
        Some(pixels.iter().flat_map(|&c| self.opaque_color(c)).collect())
    }

    fn opaque_color(&self, c: u8) -> [u8; 4] {
        let p = &self.palette[c as usize * 4..c as usize * 4 + 3];
        [p[0], p[1], p[2], if c == 0 { 0 } else { 255 }]
    }
}
