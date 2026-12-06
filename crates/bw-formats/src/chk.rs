//! The map file format: a list of named sections.
use crate::reader::{Reader, Result, err};
use bw_types::map::*;

fn bytes(r: &mut Reader, n: usize) -> Result<Vec<u8>> {
    Ok(r.bytes(n)?.to_vec())
}
fn words(r: &mut Reader, n: usize) -> Result<Vec<u16>> {
    (0..n).map(|_| r.u16()).collect()
}

fn unit_settings(r: &mut Reader, broodwar: bool) -> Result<UnitSettings> {
    let weapons = if broodwar { 130 } else { 100 };
    Ok(UnitSettings {
        uses_default: bytes(r, 228)?,
        hp: (0..228).map(|_| r.u32()).collect::<Result<_>>()?,
        shield_points: words(r, 228)?,
        armor: bytes(r, 228)?,
        build_time: words(r, 228)?,
        mineral_cost: words(r, 228)?,
        gas_cost: words(r, 228)?,
        string_index: words(r, 228)?,
        weapon_damage: words(r, weapons)?,
        weapon_bonus_damage: words(r, weapons)?,
    })
}

fn upgrade_settings(r: &mut Reader, broodwar: bool) -> Result<UpgradeSettings> {
    let count = if broodwar { 61 } else { 46 };
    let uses_default = bytes(r, count)?;
    if broodwar {
        r.u8()?;
    }
    Ok(UpgradeSettings {
        uses_default,
        mineral_cost: words(r, count)?,
        mineral_cost_factor: words(r, count)?,
        gas_cost: words(r, count)?,
        gas_cost_factor: words(r, count)?,
        time_cost: words(r, count)?,
        time_cost_factor: words(r, count)?,
    })
}

fn tech_settings(r: &mut Reader, broodwar: bool) -> Result<TechSettings> {
    let count = if broodwar { 44 } else { 24 };
    Ok(TechSettings {
        uses_default: bytes(r, count)?,
        mineral_cost: words(r, count)?,
        gas_cost: words(r, count)?,
        build_time: words(r, count)?,
        energy_cost: words(r, count)?,
    })
}

fn upgrade_restrictions(r: &mut Reader, broodwar: bool) -> Result<UpgradeRestrictions> {
    let count = if broodwar { 61 } else { 46 };
    Ok(UpgradeRestrictions {
        count,
        player_max_level: bytes(r, 12 * count)?,
        player_cur_level: bytes(r, 12 * count)?,
        global_max_level: bytes(r, count)?,
        global_cur_level: bytes(r, count)?,
        player_uses_global_default: bytes(r, 12 * count)?,
    })
}

fn tech_restrictions(r: &mut Reader, broodwar: bool) -> Result<TechRestrictions> {
    let count = if broodwar { 44 } else { 24 };
    Ok(TechRestrictions {
        count,
        player_available: bytes(r, 12 * count)?,
        player_researched: bytes(r, 12 * count)?,
        global_available: bytes(r, count)?,
        global_researched: bytes(r, count)?,
        player_uses_global_default: bytes(r, 12 * count)?,
    })
}

/// Parses trigger records. Triggers that are enabled for nobody are dropped.
pub fn parse_triggers(data: &[u8]) -> Result<Vec<Trigger>> {
    let mut r = Reader::new(data);
    let mut triggers = Vec::new();
    while r.left() > 0 {
        let mut conditions = [TriggerCondition::default(); 16];
        for c in conditions.iter_mut() {
            c.location = r.u32()? as i32;
            c.group = r.u32()? as i32;
            c.count_n = r.u32()? as i32;
            c.unit_id = r.u16()? as i32;
            c.num_n = r.u8()? as i32;
            c.kind = r.u8()? as i32;
            c.extra_n = r.u8()? as i32;
            c.flags = r.u8()? as i32;
            c.unk = r.u16()? as i32;
        }
        let mut actions = [TriggerAction::default(); 64];
        for a in actions.iter_mut() {
            a.location = r.u32()? as i32;
            a.string_index = r.u32()? as i32;
            a.sound_index = r.u32()? as i32;
            a.time_n = r.u32()? as i32;
            a.group_n = r.u32()? as i32;
            a.group2_n = r.u32()? as i32;
            a.extra_n = r.u16()? as i32;
            a.kind = r.u8()? as i32;
            a.num_n = r.u8()? as i32;
            a.flags = r.u8()? as i32;
            a.unk = r.u16()? as i32;
            r.u8()?;
        }
        let execution_flags = r.u32()? as i32;
        let mut enabled = [false; 28];
        for e in enabled.iter_mut() {
            *e = r.u8()? != 0;
        }
        if enabled.iter().any(|&e| e) {
            triggers.push(Trigger {
                conditions,
                actions,
                execution_flags,
                enabled,
            });
        }
    }
    Ok(triggers)
}

pub fn parse_map(data: &[u8]) -> Result<Map> {
    const BASICS: [&[u8; 4]; 6] = [b"VER ", b"DIM ", b"ERA ", b"OWNR", b"SIDE", b"FORC"];
    const REQUIRED: [&[u8; 4]; 3] = [b"MTXM", b"THG2", b"UNIT"];

    let mut chunks: Vec<([u8; 4], &[u8])> = Vec::new();
    let mut r = Reader::new(data);
    while r.left() >= 8 {
        let tag: [u8; 4] = r.bytes(4)?.try_into().unwrap();
        let len = r.u32()? as usize;
        // Some map protectors write section lengths that run past the file; the game stops there.
        if len > r.left() {
            break;
        }
        chunks.push((tag, r.bytes(len)?));
    }

    let mut map = Map::default();
    map.sections = chunks.iter().map(|c| c.0).collect();
    for name in BASICS.iter().chain(&REQUIRED) {
        if !map.sections.contains(*name) {
            return err(format!(
                "map is missing section {}",
                String::from_utf8_lossy(*name)
            ));
        }
    }
    // Sections may come in any order, but the tile section needs the map size first.
    for (tag, chunk) in chunks.iter().filter(|c| BASICS.contains(&&c.0)) {
        parse_section(&mut map, tag, chunk)?;
    }
    for (tag, chunk) in chunks.iter().filter(|c| !BASICS.contains(&&c.0)) {
        if let Err(e) = parse_section(&mut map, tag, chunk) {
            if REQUIRED.contains(&tag) {
                return Err(e);
            }
            map.broken_sections.push(*tag);
        }
    }
    Ok(map)
}

fn parse_section(map: &mut Map, tag: &[u8; 4], chunk: &[u8]) -> Result<()> {
    let r = &mut Reader::new(chunk);
    match tag {
        b"VER " => map.version = r.u16()? as i32,
        b"DIM " => {
            map.tile_width = r.u16()? as i32;
            map.tile_height = r.u16()? as i32;
        }
        b"ERA " => map.tileset = (r.u16()? % 8) as i32,
        b"OWNR" => {
            for c in map.controllers.iter_mut() {
                *c = r.i8()? as i32;
            }
        }
        b"SIDE" => {
            for s in map.races.iter_mut() {
                *s = r.i8()? as i32;
            }
        }
        b"FORC" => {
            map.player_forces = [0; 8];
            map.force_flags = [0; 4];
            if r.left() > 0 {
                for f in map.player_forces.iter_mut() {
                    *f = r.u8()? as i32;
                }
                for _ in 0..4 {
                    r.u16()?; // force name
                }
                for f in map.force_flags.iter_mut() {
                    *f = r.u8()?;
                }
            }
        }
        b"MTXM" => {
            let count = (map.tile_width * map.tile_height) as usize;
            map.tiles.resize(count, 0);
            let mut i = 0;
            while r.left() > 0 {
                if r.left() == 1 {
                    if i >= count {
                        return err("MTXM: too much data");
                    }
                    map.tiles[i] = map.tiles[i] & 0xff00 | r.u8()? as u16;
                    break;
                }
                if i >= count {
                    break;
                }
                map.tiles[i] = r.u16()?;
                i += 1;
            }
        }
        b"THG2" => {
            while r.left() > 0 {
                let id = r.u16()?;
                let x = r.u16()? as i32;
                let y = r.u16()? as i32;
                let owner = r.u8()? as i32;
                r.u8()?;
                r.u8()?;
                let flags = r.u8()?;
                map.things.push(MapThing {
                    id,
                    x,
                    y,
                    owner,
                    flags,
                });
            }
        }
        b"MASK" => {
            let count = ((map.tile_width * map.tile_height) as usize).min(r.left());
            map.mask_sections.push(bytes(r, count)?);
        }
        b"UNIT" => {
            while r.left() > 0 {
                r.u32()?; // id
                let x = r.u16()? as i32;
                let y = r.u16()? as i32;
                let unit_type = r.u16()?;
                r.u16()?; // link
                let valid_flags = r.u16()?;
                let valid_properties = r.u16()?;
                let owner = r.u8()? as i32;
                let hp_percent = r.u8()? as i32;
                let shield_percent = r.u8()? as i32;
                let energy_percent = r.u8()? as i32;
                let resources = r.u32()? as i32;
                r.u16()?; // units in hangar
                let flags = r.u16()?;
                r.u32()?;
                r.u32()?; // related unit
                map.units.push(MapUnit {
                    x,
                    y,
                    unit_type,
                    valid_flags,
                    valid_properties,
                    owner,
                    hp_percent,
                    shield_percent,
                    energy_percent,
                    resources,
                    flags,
                });
            }
        }
        b"MRGN" => {
            while r.left() > 0 {
                let left = r.i32()?;
                let top = r.i32()?;
                let right = r.i32()?;
                let bottom = r.i32()?;
                r.u16()?; // name
                let elevation_flags = r.u16()? as i32;
                map.locations.push(MapLocation {
                    left,
                    top,
                    right,
                    bottom,
                    elevation_flags,
                });
            }
        }
        b"TRIG" => map.trigger_sections.push(parse_triggers(chunk)?),
        b"COLR" => {
            let mut colors = [0; 8];
            for c in colors.iter_mut() {
                *c = r.u8()? as i32;
            }
            map.colors = Some(colors);
        }
        b"UNIS" => map.unit_settings_vanilla.push(unit_settings(r, false)?),
        b"UNIx" => map.unit_settings_broodwar.push(unit_settings(r, true)?),
        b"UPGS" => map
            .upgrade_settings_vanilla
            .push(upgrade_settings(r, false)?),
        b"UPGx" => map
            .upgrade_settings_broodwar
            .push(upgrade_settings(r, true)?),
        b"TECS" => map.tech_settings_vanilla.push(tech_settings(r, false)?),
        b"TECx" => map.tech_settings_broodwar.push(tech_settings(r, true)?),
        b"UPGR" => map
            .upgrade_restrictions_vanilla
            .push(upgrade_restrictions(r, false)?),
        b"PUPx" => map
            .upgrade_restrictions_broodwar
            .push(upgrade_restrictions(r, true)?),
        b"PTEC" => map
            .tech_restrictions_vanilla
            .push(tech_restrictions(r, false)?),
        b"PTEx" => map
            .tech_restrictions_broodwar
            .push(tech_restrictions(r, true)?),
        b"PUNI" => map.unit_restrictions.push(UnitRestrictions {
            player_available: bytes(r, 12 * 228)?,
            global_available: bytes(r, 228)?,
            player_uses_global_default: bytes(r, 12 * 228)?,
        }),
        _ => {}
    }
    Ok(())
}

/// The map's text the game shows: its title and force names, as openbw reads them.
#[derive(Clone, Debug, Default)]
pub struct MapStrings {
    pub scenario_name: Vec<u8>,
    pub force_names: [Vec<u8>; 4],
}

pub fn parse_map_strings(data: &[u8]) -> Result<MapStrings> {
    let mut chunks: Vec<([u8; 4], &[u8])> = Vec::new();
    let mut r = Reader::new(data);
    while r.left() >= 8 {
        let tag: [u8; 4] = r.bytes(4)?.try_into().unwrap();
        let len = r.u32()? as usize;
        if len > r.left() {
            break;
        }
        chunks.push((tag, r.bytes(len)?));
    }
    // A section may repeat: each one replaces what came before, and a too-short table is skipped.
    let sections = |tag: [u8; 4]| chunks.iter().filter(move |c| c.0 == tag).map(|c| c.1);
    let read_table = |table: &[u8], wide: bool| -> Result<Vec<Vec<u8>>> {
        let mut r = Reader::new(table);
        let count = if wide {
            r.u32()? as usize
        } else {
            r.u16()? as usize
        };
        (0..count)
            .map(|_| {
                let offset = if wide {
                    r.u32()? as usize
                } else {
                    r.u16()? as usize
                };
                Ok(match table.get(offset..) {
                    Some(rest) => rest.iter().take_while(|&&c| c != 0).copied().collect(),
                    None => b"<invalid string offset>".to_vec(),
                })
            })
            .collect()
    };
    let mut strings: Vec<Vec<u8>> = Vec::new();
    let mut classic_table = false;
    for table in sections(*b"STR ").filter(|t| t.len() >= 2) {
        strings = read_table(table, false)?;
        classic_table = true;
    }
    if !classic_table {
        for table in sections(*b"STRx").filter(|t| t.len() >= 4) {
            strings = read_table(table, true)?;
        }
    }
    let map_string = |index: usize| -> Vec<u8> {
        if index == 0 {
            return b"<null string>".to_vec();
        }
        match strings.get(index - 1) {
            Some(s) => s.clone(),
            None => b"<invalid string index>".to_vec(),
        }
    };

    let mut result = MapStrings::default();
    for sprp in sections(*b"SPRP") {
        result.scenario_name = map_string(Reader::new(sprp).u16()? as usize);
    }
    for forc in sections(*b"FORC") {
        result.force_names = Default::default();
        if !forc.is_empty() {
            let mut r = Reader::new(forc);
            r.bytes(8)?;
            for name in result.force_names.iter_mut() {
                *name = map_string(r.u16()? as usize);
            }
        }
    }
    Ok(result)
}
