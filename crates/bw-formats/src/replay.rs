//! The replay file format: a series of compressed blocks, each with a checksum.
use crate::compress::implode;
use crate::reader::{Error, Reader, Result, err};
use bw_types::map::{GameVersion, ObjectLimits, Replay, ReplayFormat};

const SEGMENT_SIZE: usize = 8192;
const CLASSIC_MARKER: u32 = 0x53526572; // "reRS"
const REMASTERED_MARKER: u32 = 0x53526573; // "seRS"
const ZLIB_FIRST_BYTE: u8 = 0x78;
const PLAYER_NAME_BLOCK_SIZE: usize = 1152;

fn read_block(r: &mut Reader, size: usize, format: ReplayFormat) -> Result<Vec<u8>> {
    let crc = r.u32()?;
    let segments = r.u32()? as usize;
    let mut out = vec![0u8; size];
    let mut pos = 0;
    for _ in 0..segments {
        let input_size = r.u32()? as usize;
        let output_size = (size - pos).min(SEGMENT_SIZE);
        if input_size > output_size {
            return err("replay: compressed block larger than its output");
        }
        let input = r.bytes(input_size)?;
        let output = &mut out[pos..pos + output_size];
        if input_size == output_size {
            output.copy_from_slice(input);
        } else if format == ReplayFormat::Remastered && input.first() == Some(&ZLIB_FIRST_BYTE) {
            let inflated = miniz_oxide::inflate::decompress_to_vec_zlib(input)
                .map_err(|e| Error(format!("replay: bad zlib data: {e:?}")))?;
            if inflated.len() != output_size {
                return err("replay: zlib block has the wrong size");
            }
            output.copy_from_slice(&inflated);
        } else {
            implode(input, output)?;
        }
        pos += output_size;
    }
    if pos != size {
        return err(format!("replay: read {pos} bytes, expected {size}"));
    }
    if crate::crc32(&out) != crc {
        return err("replay: checksum mismatch");
    }
    Ok(out)
}

fn read_u32_block(r: &mut Reader, format: ReplayFormat) -> Result<u32> {
    let block = read_block(r, 4, format)?;
    Reader::new(&block).u32()
}

fn text(bytes: &[u8]) -> Vec<u8> {
    bytes
        .iter()
        .take_while(|&&c| c != 0)
        .filter(|&&c| c >= 21)
        .copied()
        .collect()
}

/// The 633-byte game info block of a classic replay, as stored.
pub fn classic_replay_info(data: &[u8]) -> Result<Vec<u8>> {
    let r = &mut Reader::new(data);
    if read_u32_block(r, ReplayFormat::Classic)? != CLASSIC_MARKER {
        return err("replay: not a classic replay".to_string());
    }
    read_block(r, 633, ReplayFormat::Classic)
}

/// Reads only the first block, so it is cheap to call before the whole replay is needed.
pub fn is_remastered(data: &[u8]) -> bool {
    read_u32_block(&mut Reader::new(data), ReplayFormat::Classic) == Ok(REMASTERED_MARKER)
}

pub fn parse_replay(data: &[u8]) -> Result<Replay> {
    let r = &mut Reader::new(data);
    let format = match read_u32_block(r, ReplayFormat::Classic)? {
        CLASSIC_MARKER => ReplayFormat::Classic,
        REMASTERED_MARKER => ReplayFormat::Remastered,
        other => return err(format!("replay: unsupported format {other:#x}")),
    };
    if format == ReplayFormat::Remastered {
        r.u32()?; // position of the extra sections
    }
    let info = read_block(r, 633, format)?;
    let g = &mut Reader::new(&info);
    let mut replay = Replay::default();
    g.u8()?; // Brood War flag
    replay.frame_count = g.u32()? as i32;
    g.bytes(3)?;
    replay.random_seed = g.u32()?;
    g.bytes(8 + 4)?;
    replay.recording_player = text(g.bytes(24)?);
    g.bytes(4)?;
    replay.map_tile_width = g.u16()? as i32;
    replay.map_tile_height = g.u16()? as i32;
    g.u8()?; // active player count
    replay.slot_count = g.u8()? as i32;
    g.bytes(2)?; // game speed, unknown
    replay.game_type = g.u16()? as i32;
    replay.game_subtype = g.u16()? as i32;
    g.bytes(4)?;
    replay.tileset = g.u16()? as i32;
    g.bytes(2)?;
    replay.game_name = text(g.bytes(25)?);
    replay.map_name = text(g.bytes(32)?);
    g.bytes(8)?;
    replay.victory_condition = g.u8()? as i32;
    replay.resource_type = g.u8()? as i32;
    g.bytes(2)?;
    replay.create_initial_units = g.u8()? as i32;
    g.bytes(5)?;
    replay.tournament_mode = g.u8()? as i32;
    g.u32()?;
    replay.starting_minerals = g.u32()? as i32;
    g.u32()?;
    g.u8()?;
    for i in 0..12 {
        g.u32()?;
        replay.player_id[i] = g.u32()? as i32;
        replay.controllers[i] = g.u8()? as i32;
        replay.races[i] = g.u8()? as i32;
        replay.forces[i] = g.u8()? as i32;
        replay.player_names.push(text(g.bytes(25)?));
    }
    for c in replay.player_colors.iter_mut() {
        *c = g.u32()?;
    }
    for c in replay.create_melee_units.iter_mut() {
        *c = g.u8()? != 0;
    }
    let actions_size = read_u32_block(r, format)? as usize;
    replay.actions = read_block(r, actions_size, format)?;
    let map_size = read_u32_block(r, format)? as usize;
    replay.map = read_block(r, map_size, format)?;
    replay.version.format = format;
    if format == ReplayFormat::Remastered {
        read_block(r, PLAYER_NAME_BLOCK_SIZE, format)?;
        read_sections(r, &mut replay.version)?;
    }
    Ok(replay)
}

/// The payload of a section, when it is stored uncompressed: checksum, segment count, size, data.
fn raw_section_data(body: &[u8]) -> Option<&[u8]> {
    let size = u32::from_le_bytes(body.get(8..12)?.try_into().ok()?) as usize;
    let data = body.get(12..)?;
    (size == data.len()).then_some(data)
}

fn words(data: &[u8]) -> Vec<u32> {
    data.as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect()
}

/// Named sections that replays of the remastered game end with. Unknown ones are skipped.
fn read_sections(r: &mut Reader, version: &mut GameVersion) -> Result<()> {
    while r.left() >= 8 {
        let tag: [u8; 4] = r.bytes(4)?.try_into().unwrap();
        let len = r.u32()? as usize;
        let body = r.bytes(len)?;
        let Some(data) = raw_section_data(body) else {
            continue;
        };
        let values = words(data);
        match &tag {
            b"LMTS" if values.len() == 7 => {
                version.limits = ObjectLimits {
                    images: values[0] as usize,
                    sprites: values[1] as usize,
                    thingies: values[2] as usize,
                    units: values[3] as usize,
                    bullets: values[4] as usize,
                    orders: values[5] as usize,
                    fog_sprites: values[6] as usize,
                };
            }
            b"BFIX" => version.bug_fixes = values,
            b"GCFG" if values.len() >= 2 => version.build = Some(values[1]),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(out: &mut Vec<u8>, data: &[u8]) {
        out.extend_from_slice(&crate::crc32(data).to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
    }

    fn section(out: &mut Vec<u8>, tag: &[u8; 4], values: &[u32]) {
        let data: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut body = Vec::new();
        block(&mut body, &data);
        out.extend_from_slice(tag);
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
    }

    #[test]
    fn a_remastered_replay_reports_its_version_and_limits() {
        let mut f = Vec::new();
        block(&mut f, &REMASTERED_MARKER.to_le_bytes());
        f.extend_from_slice(&0u32.to_le_bytes());
        block(&mut f, &[0u8; 633]);
        block(&mut f, &1u32.to_le_bytes());
        block(&mut f, &[7]);
        block(&mut f, &1u32.to_le_bytes());
        block(&mut f, &[8]);
        block(&mut f, &[0u8; PLAYER_NAME_BLOCK_SIZE]);
        section(&mut f, b"LMTS", &[10000, 5000, 1000, 3400, 400, 4000, 1000]);
        section(&mut f, b"BFIX", &[4, 0]);
        section(&mut f, b"GCFG", &[1, 13515, 99]);
        let v = parse_replay(&f).unwrap().version;
        assert_eq!(v.format, ReplayFormat::Remastered);
        assert_eq!(v.build, Some(13515));
        assert_eq!(v.limits.units, 3400);
        assert_eq!(v.bug_fixes, vec![4, 0]);
    }

    #[test]
    fn a_classic_replay_keeps_the_classic_limits() {
        assert_eq!(GameVersion::default().limits.units, 1700);
        assert_eq!(GameVersion::default().format, ReplayFormat::Classic);
    }
}
