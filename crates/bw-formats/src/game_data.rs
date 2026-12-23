//! Reads everything the game needs from its archives, in the order the archives take priority.
use crate::dat;
use crate::mpq::Archive;
use crate::reader::{Error, Reader, Result, err};
use bw_types::Xy;
use bw_types::rules::*;
use std::collections::HashMap;
use std::path::Path;

/// The tilesets' file names, in the order maps number them.
pub const TILESET_NAMES: [&str; 8] = [
    "badlands", "platform", "install", "AshWorld", "Jungle", "Desert", "Ice", "Twilight",
];

/// The game's files: the classic archives, the files copied out of a remastered install, or both.
#[derive(Default)]
pub struct DataFiles {
    archives: Vec<Archive>,
    /// By lower-case name with `/` between the parts.
    remastered: HashMap<String, Vec<u8>>,
    /// The files of a preview pack, by the exact names the loaders ask for.
    packed: HashMap<String, Vec<u8>>,
}

impl DataFiles {
    /// Opens the three standard archives of a folder, or a preview pack if `dir` is a file.
    pub fn open(dir: impl AsRef<Path>) -> Result<DataFiles> {
        let dir = dir.as_ref();
        if dir.is_file() {
            let data = std::fs::read(dir).map_err(|e| Error(format!("{}: {e}", dir.display())))?;
            return DataFiles::from_pack(&data);
        }
        // The patch archive's name differs in case between installs.
        let patch = if dir.join("Patch_rt.mpq").exists() {
            "Patch_rt.mpq"
        } else {
            "patch_rt.mpq"
        };
        Ok(DataFiles {
            archives: vec![
                Archive::open(dir.join(patch))?,
                Archive::open(dir.join("BrooDat.mpq"))?,
                Archive::open(dir.join("StarDat.mpq"))?,
            ],
            ..Default::default()
        })
    }

    /// A pack made by `pack::write_pack`.
    pub fn from_pack(data: &[u8]) -> Result<DataFiles> {
        Ok(DataFiles {
            packed: crate::pack::read_pack(data)?,
            ..Default::default()
        })
    }

    /// Archives already in memory, in priority order: patch_rt, BrooDat, StarDat.
    pub fn from_archives(archives: Vec<Archive>) -> DataFiles {
        DataFiles {
            archives,
            ..Default::default()
        }
    }

    pub fn add_remastered(&mut self, files: HashMap<String, Vec<u8>>) {
        self.remastered = files;
    }

    pub fn take_remastered(self) -> HashMap<String, Vec<u8>> {
        self.remastered
    }

    pub fn has_classic(&self) -> bool {
        !self.archives.is_empty()
    }

    pub fn has_remastered(&self) -> bool {
        !self.remastered.is_empty()
    }

    /// Prefers the classic archives, so that classic replays get 1.16's data when it is there.
    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        if let Some(data) = self.packed.get(name) {
            return Ok(data.clone());
        }
        match self.archives.iter().find(|a| a.contains(name)) {
            Some(a) => a.read(name),
            None => self.remastered_file(name),
        }
    }

    /// Prefers the remastered files, for the parts where remastered replays need its own data.
    pub fn read_remastered(&self, name: &str) -> Result<Vec<u8>> {
        self.remastered_file(name).or_else(|_| self.read(name))
    }

    fn remastered_file(&self, name: &str) -> Result<Vec<u8>> {
        match self.remastered.get(&name.to_lowercase().replace('\\', "/")) {
            Some(data) => Ok(data.clone()),
            None => err(format!("{name}: file not found")),
        }
    }
}

/// A .tbl file: numbered strings, where number 0 means "none".
pub fn tbl_string(data: &[u8], index: usize) -> Result<String> {
    let r = &mut Reader::new(data);
    r.pos = 2 + (index - 1) * 2;
    let offset = r.u16()? as usize;
    let rest = data.get(offset..).ok_or(Error("tbl: bad offset".into()))?;
    let len = rest
        .iter()
        .position(|&c| c == 0)
        .ok_or(Error("tbl: unterminated string".into()))?;
    Ok(String::from_utf8_lossy(&rest[..len]).into_owned())
}

pub fn parse_grp(data: &[u8]) -> Result<Grp> {
    let r = &mut Reader::new(data);
    let frame_count = r.u16()? as usize;
    let width = r.u16()? as i32;
    let height = r.u16()? as i32;
    let mut frames = Vec::with_capacity(frame_count);
    for _ in 0..frame_count {
        let offset = Xy::new(r.u8()? as i32, r.u8()? as i32);
        let size = Xy::new(r.u8()? as i32, r.u8()? as i32);
        r.u32()?; // where the pixels are
        frames.push(GrpFrame { offset, size });
    }
    Ok(Grp {
        width,
        height,
        frames,
    })
}

pub fn parse_lo(data: &[u8]) -> Result<Vec<LoFrame>> {
    let r = &mut Reader::new(data);
    let frame_count = r.u32()? as usize;
    let offset_count = r.u32()? as usize;
    let mut frames = Vec::with_capacity(frame_count);
    for _ in 0..frame_count {
        let frame = &mut Reader::new(data);
        frame.pos = r.u32()? as usize;
        let mut offsets = Vec::with_capacity(offset_count);
        for _ in 0..offset_count {
            offsets.push(Xy::new(frame.i8()? as i32, frame.i8()? as i32));
        }
        frames.push(offsets);
    }
    Ok(frames)
}

pub fn parse_iscript(data: Vec<u8>) -> Result<Iscript> {
    let mut scripts = HashMap::new();
    let list = &mut Reader::new(&data);
    list.pos = list.u32()? as usize;
    while list.left() > 0 {
        let id = list.i16()? as i32;
        if id == -1 {
            break;
        }
        let script = &mut Reader::new(&data);
        script.pos = list.u16()? as usize;
        script.bytes(4)?; // signature
        let highest_animation = script.u32()? as usize;
        // The table is padded to an even length.
        let animations = (highest_animation + 2) & !1;
        let mut offsets = Vec::with_capacity(animations);
        for _ in 0..animations {
            offsets.push(script.u16()?);
        }
        scripts.insert(id, offsets);
    }
    Ok(Iscript { data, scripts })
}

fn parse_vf4(data: &[u8]) -> Result<Vec<Vf4Entry>> {
    let r = &mut Reader::new(data);
    let mut out = Vec::with_capacity(data.len() / 32);
    while r.left() >= 32 {
        let mut flags = [0u16; 16];
        for f in flags.iter_mut() {
            *f = r.u16()?;
        }
        out.push(flags);
    }
    Ok(out)
}

fn parse_cv5(data: &[u8]) -> Result<Vec<Cv5Entry>> {
    let r = &mut Reader::new(data);
    let mut out = Vec::with_capacity(data.len() / 52);
    while r.left() >= 52 {
        r.u16()?;
        let flags = r.u16()?;
        r.bytes(16)?;
        let mut mega_tile_index = [0u16; 16];
        for m in mega_tile_index.iter_mut() {
            *m = r.u16()?;
        }
        out.push(Cv5Entry {
            flags,
            mega_tile_index,
        });
    }
    Ok(out)
}

/// Copies the tilesets of the remastered game out of its install folder, so that playing its
/// replays only needs the copy. Writes `<name>.vf4` and `<name>.cv5` to `out_dir`.
pub fn export_remastered_tilesets(
    install_dir: impl AsRef<Path>,
    out_dir: impl AsRef<Path>,
) -> Result<()> {
    let (casc, source) = crate::casc::Casc::open(install_dir)?;
    let out_dir = out_dir.as_ref();
    std::fs::create_dir_all(out_dir).map_err(|e| Error(format!("{}: {e}", out_dir.display())))?;
    for name in TILESET_NAMES {
        for extension in ["vf4", "cv5"] {
            let path = out_dir.join(format!("{name}.{extension}"));
            let data =
                crate::casc::block_on(casc.read(&source, &format!("TileSet/{name}.{extension}")))?;
            std::fs::write(&path, data).map_err(|e| Error(format!("{}: {e}", path.display())))?;
        }
    }
    Ok(())
}

/// The files of a remastered install that the game and the viewer read; the rest, such as the
/// high-resolution graphics, is many gigabytes. Unit pictures and sounds are the ones the image and
/// sound tables name.
fn wanted_from_remastered(name: &str, named: &std::collections::HashSet<String>) -> bool {
    let tile_file = [".cv5", ".vf4", ".vr4", ".vx4ex", ".wpe", ".grp", ".pcx"]
        .iter()
        .any(|e| name.ends_with(e))
        && !name.contains(".dds.");
    name.starts_with("arr/")
        || named.contains(name)
        || (name.starts_with("tileset/") && tile_file)
        || matches!(
            name,
            "scripts/iscript.bin"
                | "rez/stat_txt.tbl"
                | "triggers/melee.trg"
                | "game/icons.grp"
                | "game/ticon.pcx"
                | "unit/cmdicons/cmdicons.grp"
                | "game/tunit.pcx"
                | "game/tminimap.pcx"
                | "game/thpbar.pcx"
        )
}

/// Every string of a .tbl file, with `folder` in front, in lower case.
fn tbl_names(data: &[u8], folder: &str) -> std::collections::HashSet<String> {
    let count = data
        .get(..2)
        .map_or(0, |c| u16::from_le_bytes([c[0], c[1]]) as usize);
    (1..=count)
        .filter_map(|i| tbl_string(data, i).ok())
        .map(|n| format!("{folder}/{}", n.to_lowercase().replace('\\', "/")))
        .collect()
}

/// Remastered sounds are mostly 44.1 kHz stereo with 16 bits, many times the classic size and too
/// much to keep in a browser; this makes them 22.05 kHz mono with 8 bits.
fn shrink_wav(data: &[u8]) -> Option<Vec<u8>> {
    let u16_at = |p: usize| Some(u16::from_le_bytes(data.get(p..p + 2)?.try_into().ok()?));
    let u32_at = |p: usize| Some(u32::from_le_bytes(data.get(p..p + 4)?.try_into().ok()?));
    if data.get(0..4)? != b"RIFF" || data.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut format, mut samples) = (None, None);
    let mut p = 12;
    while p + 8 <= data.len() {
        let size = u32_at(p + 4)? as usize;
        let body = data.get(p + 8..(p + 8 + size).min(data.len()))?;
        match &data[p..p + 4] {
            b"fmt " => {
                format = Some((
                    u16_at(p + 8)?,
                    u16_at(p + 10)?,
                    u32_at(p + 12)?,
                    u16_at(p + 22)?,
                ))
            }
            b"data" => samples = Some(body),
            _ => {}
        }
        p += 8 + size + (size & 1);
    }
    let (Some((1, channels @ 1..=2, rate @ (22050 | 44100), 16)), Some(samples)) =
        (format, samples)
    else {
        return None;
    };
    // Each output sample averages the input values it stands for.
    let group = channels as usize * (rate / 22050) as usize;
    let out: Vec<u8> = samples
        .chunks_exact(2 * group)
        .map(|c| {
            let sum: i32 = c
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| i16::from_le_bytes(*s) as i32)
                .sum();
            (((sum / group as i32) >> 8) + 128) as u8
        })
        .collect();
    let mut wav = Vec::with_capacity(44 + out.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + out.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    for v in [16u32, 1 | 1 << 16, 22050, 22050, 1 | 8 << 16] {
        wav.extend_from_slice(&v.to_le_bytes());
    }
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(out.len() as u32).to_le_bytes());
    wav.extend(out);
    Some(wav)
}

/// Copies what `DataFiles` needs out of a remastered install. `progress` gets the files done
/// and the total, so a page can show how far it is.
pub async fn extract_remastered(
    source: &impl crate::casc::Source,
    mut progress: impl FnMut(usize, usize),
) -> Result<HashMap<String, Vec<u8>>> {
    let casc = crate::casc::Casc::open_source(source).await?;
    let mut named = tbl_names(&casc.read(source, "arr/images.tbl").await?, "unit");
    named.extend(tbl_names(
        &casc.read(source, "arr/sfxdata.tbl").await?,
        "sound",
    ));
    let mut names: Vec<String> = casc
        .names()
        .filter(|n| wanted_from_remastered(n, &named))
        .map(String::from)
        .collect();
    names.sort();
    let mut files = HashMap::new();
    for (i, name) in names.iter().enumerate() {
        progress(i, names.len());
        let mut data = casc.read(source, name).await?;
        if name.starts_with("sound/") {
            data = shrink_wav(&data).unwrap_or(data);
        }
        files.insert(name.clone(), data);
    }
    progress(names.len(), names.len());
    Ok(files)
}

/// Reads the copied tilesets, which replays recorded with the remastered game need. Its maps use
/// tiles the classic tilesets do not have, and some shared tiles have different flags.
pub fn load_remastered_tilesets(dir: impl AsRef<Path>) -> Result<Tilesets> {
    let dir = dir.as_ref();
    let read = |name: &str, extension: &str| {
        let path = dir.join(format!("{name}.{extension}"));
        std::fs::read(&path).map_err(|e| Error(format!("{}: {e}", path.display())))
    };
    let mut tilesets = Tilesets::default();
    for name in TILESET_NAMES {
        tilesets.vf4.push(parse_vf4(&read(name, "vf4")?)?);
        tilesets.cv5.push(parse_cv5(&read(name, "cv5")?)?);
    }
    Ok(tilesets)
}

pub fn load_game_data(files: &DataFiles) -> Result<GameData> {
    let units = dat::load_units(&files.read("arr/units.dat")?)
        .map_err(|e| Error(format!("arr/units.dat: {e}")))?;
    let weapons = dat::load_weapons(&files.read("arr/weapons.dat")?)
        .map_err(|e| Error(format!("arr/weapons.dat: {e}")))?;
    let upgrades = dat::load_upgrades(&files.read("arr/upgrades.dat")?)
        .map_err(|e| Error(format!("arr/upgrades.dat: {e}")))?;
    let techs = dat::load_techs(&files.read("arr/techdata.dat")?)
        .map_err(|e| Error(format!("arr/techdata.dat: {e}")))?;
    let flingies = dat::load_flingies(&files.read("arr/flingy.dat")?)
        .map_err(|e| Error(format!("arr/flingy.dat: {e}")))?;
    let sprites = dat::load_sprites(&files.read("arr/sprites.dat")?)
        .map_err(|e| Error(format!("arr/sprites.dat: {e}")))?;
    let images = dat::load_images(&files.read("arr/images.dat")?)
        .map_err(|e| Error(format!("arr/images.dat: {e}")))?;
    let orders = dat::load_orders(&files.read("arr/orders.dat")?)
        .map_err(|e| Error(format!("arr/orders.dat: {e}")))?;
    let iscript = parse_iscript(files.read("scripts/iscript.bin")?)?;
    let melee_triggers = files.read("triggers/Melee.trg")?;

    let image_names = files.read("arr/images.tbl")?;
    let mut grps = vec![Grp::default()];
    let mut lo_files = vec![Vec::new()];
    let mut loaded_grp: HashMap<i32, u32> = HashMap::new();
    let mut loaded_lo: HashMap<i32, u32> = HashMap::new();
    let mut image_grp = Vec::with_capacity(images.len());
    let mut image_lo = Vec::with_capacity(images.len());
    for image in &images {
        let grp = match image.grp_filename_index {
            0 => 0,
            name => match loaded_grp.get(&name) {
                Some(&i) => i,
                None => {
                    let file = format!("unit/{}", tbl_string(&image_names, name as usize)?);
                    grps.push(parse_grp(&files.read(&file)?)?);
                    let i = grps.len() as u32 - 1;
                    loaded_grp.insert(name, i);
                    i
                }
            },
        };
        image_grp.push(grp);
        let mut lo = [0u32; 6];
        let names = [
            image.attack_filename_index,
            image.damage_filename_index,
            image.special_filename_index,
            image.landing_dust_filename_index,
            image.lift_off_filename_index,
            image.shield_filename_index,
        ];
        for (slot, name) in lo.iter_mut().zip(names) {
            *slot = match name {
                0 => 0,
                name => match loaded_lo.get(&name) {
                    Some(&i) => i,
                    None => {
                        let file = format!("unit/{}", tbl_string(&image_names, name as usize)?);
                        lo_files.push(parse_lo(&files.read(&file)?)?);
                        let i = lo_files.len() as u32 - 1;
                        loaded_lo.insert(name, i);
                        i
                    }
                },
            };
        }
        image_lo.push(lo);
    }

    let tilesets = |read: &dyn Fn(&str) -> Result<Vec<u8>>| -> Result<Tilesets> {
        let mut tilesets = Tilesets::default();
        for name in TILESET_NAMES {
            tilesets
                .vf4
                .push(parse_vf4(&read(&format!("Tileset/{name}.vf4"))?)?);
            tilesets
                .cv5
                .push(parse_cv5(&read(&format!("Tileset/{name}.cv5"))?)?);
        }
        Ok(tilesets)
    };
    let remastered_tilesets = if files.has_remastered() {
        Some(tilesets(&|n| files.read_remastered(n))?)
    } else {
        None
    };
    let tilesets = tilesets(&|n| files.read(n))?;

    Ok(GameData {
        units,
        weapons,
        upgrades,
        techs,
        flingies,
        sprites,
        images,
        orders,
        iscript,
        grps,
        image_grp,
        lo_files,
        image_lo,
        melee_triggers,
        tilesets,
        remastered_tilesets,
    })
}
