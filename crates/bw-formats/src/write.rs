//! Writes map and replay files, so test scenarios can be fed to any program that reads the game's formats.
use bw_types::map::*;

fn section(out: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(tag);
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body);
}

fn words(out: &mut Vec<u8>, values: &[u16]) {
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn unit_settings_bytes(s: &UnitSettings) -> Vec<u8> {
    let mut b = s.uses_default.clone();
    for v in &s.hp {
        b.extend_from_slice(&v.to_le_bytes());
    }
    words(&mut b, &s.shield_points);
    b.extend_from_slice(&s.armor);
    words(&mut b, &s.build_time);
    words(&mut b, &s.mineral_cost);
    words(&mut b, &s.gas_cost);
    words(&mut b, &s.string_index);
    words(&mut b, &s.weapon_damage);
    words(&mut b, &s.weapon_bonus_damage);
    b
}

fn upgrade_settings_bytes(s: &UpgradeSettings) -> Vec<u8> {
    let mut b = s.uses_default.clone();
    b.push(0);
    words(&mut b, &s.mineral_cost);
    words(&mut b, &s.mineral_cost_factor);
    words(&mut b, &s.gas_cost);
    words(&mut b, &s.gas_cost_factor);
    words(&mut b, &s.time_cost);
    words(&mut b, &s.time_cost_factor);
    b
}

fn tech_settings_bytes(s: &TechSettings) -> Vec<u8> {
    let mut b = s.uses_default.clone();
    words(&mut b, &s.mineral_cost);
    words(&mut b, &s.gas_cost);
    words(&mut b, &s.build_time);
    words(&mut b, &s.energy_cost);
    b
}

fn trigger_bytes(triggers: &[Trigger]) -> Vec<u8> {
    let mut b = Vec::with_capacity(triggers.len() * 2400);
    for t in triggers {
        for c in &t.conditions {
            b.extend_from_slice(&(c.location as u32).to_le_bytes());
            b.extend_from_slice(&(c.group as u32).to_le_bytes());
            b.extend_from_slice(&(c.count_n as u32).to_le_bytes());
            b.extend_from_slice(&(c.unit_id as u16).to_le_bytes());
            b.extend_from_slice(&[c.num_n as u8, c.kind as u8, c.extra_n as u8, c.flags as u8]);
            b.extend_from_slice(&(c.unk as u16).to_le_bytes());
        }
        for a in &t.actions {
            for v in [
                a.location,
                a.string_index,
                a.sound_index,
                a.time_n,
                a.group_n,
                a.group2_n,
            ] {
                b.extend_from_slice(&(v as u32).to_le_bytes());
            }
            b.extend_from_slice(&(a.extra_n as u16).to_le_bytes());
            b.extend_from_slice(&[a.kind as u8, a.num_n as u8, a.flags as u8]);
            b.extend_from_slice(&(a.unk as u16).to_le_bytes());
            b.push(0);
        }
        b.extend_from_slice(&(t.execution_flags as u32).to_le_bytes());
        b.extend(t.enabled.iter().map(|&e| e as u8));
    }
    b
}

/// Writes a Brood War map (version 205) from `map`, with the single settings entry the format expects.
pub fn write_map(map: &Map) -> Vec<u8> {
    let mut out = Vec::new();
    section(&mut out, b"VER ", &(map.version as u16).to_le_bytes());
    let mut dim = Vec::new();
    words(&mut dim, &[map.tile_width as u16, map.tile_height as u16]);
    section(&mut out, b"DIM ", &dim);
    section(&mut out, b"ERA ", &(map.tileset as u16).to_le_bytes());
    section(&mut out, b"OWNR", &map.controllers.map(|c| c as u8));
    section(&mut out, b"SIDE", &map.races.map(|r| r as u8));
    section(&mut out, b"STR ", &0u16.to_le_bytes());
    section(&mut out, b"SPRP", &[0; 4]);
    let mut forces = map.player_forces.map(|f| f as u8).to_vec();
    forces.extend_from_slice(&[0; 8]);
    forces.extend_from_slice(&map.force_flags);
    section(&mut out, b"FORC", &forces);
    section(&mut out, b"VCOD", &[]);

    let mut tiles = Vec::new();
    words(&mut tiles, &map.tiles);
    section(&mut out, b"MTXM", &tiles);
    section(&mut out, b"THG2", &[]);
    section(&mut out, b"MASK", &map.mask_sections[0]);
    section(
        &mut out,
        b"UNIx",
        &unit_settings_bytes(&map.unit_settings_broodwar[0]),
    );
    section(
        &mut out,
        b"UPGx",
        &upgrade_settings_bytes(&map.upgrade_settings_broodwar[0]),
    );
    section(
        &mut out,
        b"TECx",
        &tech_settings_bytes(&map.tech_settings_broodwar[0]),
    );
    let puni = &map.unit_restrictions[0];
    section(
        &mut out,
        b"PUNI",
        &[
            &puni.player_available[..],
            &puni.global_available,
            &puni.player_uses_global_default,
        ]
        .concat(),
    );
    let up = &map.upgrade_restrictions_broodwar[0];
    section(
        &mut out,
        b"PUPx",
        &[
            &up.player_max_level[..],
            &up.player_cur_level,
            &up.global_max_level,
            &up.global_cur_level,
            &up.player_uses_global_default,
        ]
        .concat(),
    );
    let te = &map.tech_restrictions_broodwar[0];
    section(
        &mut out,
        b"PTEx",
        &[
            &te.player_available[..],
            &te.player_researched,
            &te.global_available,
            &te.global_researched,
            &te.player_uses_global_default,
        ]
        .concat(),
    );

    let mut units = Vec::new();
    for (i, u) in map.units.iter().enumerate() {
        units.extend_from_slice(&(i as u32).to_le_bytes());
        words(
            &mut units,
            &[
                u.x as u16,
                u.y as u16,
                u.unit_type,
                0,
                u.valid_flags,
                u.valid_properties,
            ],
        );
        units.extend_from_slice(&[
            u.owner as u8,
            u.hp_percent as u8,
            u.shield_percent as u8,
            u.energy_percent as u8,
        ]);
        units.extend_from_slice(&(u.resources as u32).to_le_bytes());
        words(&mut units, &[0, u.flags]);
        units.extend_from_slice(&[0; 8]);
    }
    section(&mut out, b"UNIT", &units);
    section(&mut out, b"UPRP", &[0; 64 * 20]);

    let mut locations = Vec::new();
    for l in &map.locations {
        for v in [l.left, l.top, l.right, l.bottom] {
            locations.extend_from_slice(&v.to_le_bytes());
        }
        words(&mut locations, &[0, l.elevation_flags as u16]);
    }
    section(&mut out, b"MRGN", &locations);
    let triggers: Vec<Trigger> = map.trigger_sections.iter().flatten().cloned().collect();
    section(&mut out, b"TRIG", &trigger_bytes(&triggers));
    section(
        &mut out,
        b"COLR",
        &map.colors
            .unwrap_or([0, 1, 2, 3, 4, 5, 6, 7])
            .map(|c| c as u8),
    );
    out
}

/// A replay block in 8 KB segments. A segment is imploded unless that does not make it smaller;
/// the format copies a segment as is when its stored size is its full size.
fn block(out: &mut Vec<u8>, data: &[u8]) {
    out.extend_from_slice(&crate::crc32(data).to_le_bytes());
    let segments: Vec<&[u8]> = data.chunks(8192).collect();
    out.extend_from_slice(&(segments.len() as u32).to_le_bytes());
    for segment in segments {
        let packed = crate::compress::implode_compress(segment);
        let stored = if packed.len() < segment.len() {
            &packed[..]
        } else {
            segment
        };
        out.extend_from_slice(&(stored.len() as u32).to_le_bytes());
        out.extend_from_slice(stored);
    }
}

pub fn write_replay(r: &Replay) -> Vec<u8> {
    let mut info = vec![0u8; 633];
    let mut at = |pos: usize, bytes: &[u8]| info[pos..pos + bytes.len()].copy_from_slice(bytes);
    at(0, &[1]); // Brood War
    at(1, &(r.frame_count as u32).to_le_bytes());
    at(8, &r.random_seed.to_le_bytes());
    at(24, &r.recording_player[..r.recording_player.len().min(23)]);
    at(52, &(r.map_tile_width as u16).to_le_bytes());
    at(54, &(r.map_tile_height as u16).to_le_bytes());
    at(56, &[1, r.slot_count as u8, 3]); // one recording player, the slots, fastest speed's index
    at(60, &(r.game_type as u16).to_le_bytes());
    at(62, &(r.game_subtype as u16).to_le_bytes());
    at(68, &(r.tileset as u16).to_le_bytes());
    at(70, &[1]); // saved as a replay
    at(72, &r.game_name[..r.game_name.len().min(24)]);
    at(97, &r.map_name[..r.map_name.len().min(31)]);
    at(129, &(r.game_type as u16).to_le_bytes());
    at(131, &(r.game_subtype as u16).to_le_bytes());
    at(139, &[1, 2]); // standard unit stats, fog of war
    at(137, &[r.victory_condition as u8, r.resource_type as u8]);
    at(141, &[r.create_initial_units as u8]);
    at(147, &[r.tournament_mode as u8]);
    at(152, &(r.starting_minerals as u32).to_le_bytes());
    for i in 0..12 {
        let slot = 161 + 36 * i;
        // Real 1.16.1 plays a different game when a slot does not hold its own index.
        at(slot, &(i as u32).to_le_bytes());
        at(slot + 4, &(r.player_id[i] as u32).to_le_bytes());
        at(
            slot + 8,
            &[r.controllers[i] as u8, r.races[i] as u8, r.forces[i] as u8],
        );
        if let Some(name) = r.player_names.get(i) {
            at(slot + 11, &name[..name.len().min(24)]);
        }
    }
    for i in 0..8 {
        at(593 + 4 * i, &r.player_colors[i].to_le_bytes());
        at(625 + i, &[r.create_melee_units[i] as u8]);
    }

    write_classic_replay(&info, &r.actions, &r.map)
}

/// Writes a classic replay from its three parts: the 633-byte game info, the actions and the map.
pub fn write_classic_replay(info: &[u8], actions: &[u8], map: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    block(&mut out, &0x53526572u32.to_le_bytes());
    block(&mut out, info);
    block(&mut out, &(actions.len() as u32).to_le_bytes());
    block(&mut out, actions);
    block(&mut out, &(map.len() as u32).to_le_bytes());
    block(&mut out, map);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_replay_reads_back_the_same() {
        let mut r = Replay {
            frame_count: 1234,
            random_seed: 99,
            game_type: 10,
            map_name: b"test".to_vec(),
            victory_condition: 0,
            resource_type: 1,
            starting_minerals: 5000,
            actions: vec![1, 2, 3],
            map: vec![7; 20000],
            map_tile_width: 128,
            map_tile_height: 96,
            tileset: 4,
            slot_count: 2,
            recording_player: b"Pluto".to_vec(),
            game_name: b"a game".to_vec(),
            game_subtype: 1,
            ..Replay::default()
        };
        r.player_id = [3; 12];
        r.controllers[2] = 7;
        r.races[1] = 2;
        r.player_colors[7] = 5;
        r.create_melee_units[4] = true;
        let back = crate::replay::parse_replay(&write_replay(&r)).unwrap();
        assert_eq!(back.frame_count, 1234);
        assert_eq!(back.random_seed, 99);
        assert_eq!(back.game_type, 10);
        assert_eq!(back.map_name, b"test");
        assert_eq!(back.resource_type, 1);
        assert_eq!(back.starting_minerals, 5000);
        assert_eq!(back.player_id, r.player_id);
        assert_eq!(back.controllers[2], 7);
        assert_eq!(back.races[1], 2);
        assert_eq!(back.player_colors[7], 5);
        assert!(back.create_melee_units[4]);
        assert_eq!(back.actions, r.actions);
        assert_eq!(back.map, r.map);
        assert_eq!((back.map_tile_width, back.map_tile_height), (128, 96));
        assert_eq!((back.tileset, back.slot_count), (4, 2));
        assert_eq!(back.recording_player, b"Pluto");
        assert_eq!(back.game_name, b"a game");
        assert_eq!(back.game_subtype, 1);
    }

    #[test]
    fn every_slot_holds_its_own_index() {
        let info = crate::replay::classic_replay_info(&write_replay(&Replay::default())).unwrap();
        for i in 0..12 {
            let at = 161 + 36 * i;
            assert_eq!(info[at..at + 4], (i as u32).to_le_bytes());
        }
    }
}
