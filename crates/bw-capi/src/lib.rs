//! A plain C view of the simulation, for the C++ BWAPI. Everything runs on the one thread that
//! created the game. A panic here aborts the process, which is the loud failure we want for a
//! request the original would crash on as well.
use bw_sim::arena::{BulletId, RegionId, UnitId};
use bw_sim::state::{FlingyId, Sim};
use bw_types::Xy;
use bw_types::ids::*;
use bw_types::map::{CONTROLLER_OCCUPIED, ReplayFormat};
use std::ffi::{CStr, CString, c_char, c_void};
use std::rc::Rc;

mod live;

pub struct BwGame {
    sim: Sim,
    /// Present for a game that bots play; absent for a replay.
    live: Option<live::Live>,
    game_type: i32,
    map: Vec<u8>,
    player_names: Vec<CString>,
    scenario_name: CString,
    force_names: Vec<CString>,
}

#[repr(C)]
pub struct BwPoint {
    x: i32,
    y: i32,
}

#[repr(C)]
pub struct BwRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

fn game<'a>(g: *mut BwGame) -> &'a mut BwGame {
    // BWAPI is the only caller and uses one thread and one game at a time.
    unsafe { g.as_mut() }.expect("BWAPI asked for game state before a game was loaded")
}

fn point(pos: Xy) -> BwPoint {
    BwPoint { x: pos.x, y: pos.y }
}

fn tile_pos(tile_x: i32, tile_y: i32) -> Xy {
    Xy::new(
        (tile_x as u32).wrapping_mul(32) as i32,
        (tile_y as u32).wrapping_mul(32) as i32,
    )
}

fn c_text(bytes: &[u8]) -> CString {
    CString::new(
        bytes
            .iter()
            .copied()
            .take_while(|&c| c != 0)
            .collect::<Vec<u8>>(),
    )
    .unwrap()
}

/// Same rule as openbw's replay reader, so names read the same through BWAPI.
fn player_name(bytes: &[u8]) -> CString {
    let name: Vec<u8> = bytes
        .iter()
        .copied()
        .take_while(|&c| c != 0)
        .filter(|&c| c >= 21)
        .collect();
    CString::new(name).unwrap()
}

fn load(data_dir: &str, replay_path: &str) -> Result<BwGame, String> {
    let bytes = std::fs::read(replay_path).map_err(|e| format!("{replay_path}: {e}"))?;
    let replay = bw_formats::replay::parse_replay(&bytes).map_err(|e| e.to_string())?;
    let files = bw_formats::game_data::DataFiles::open(data_dir).map_err(|e| e.to_string())?;
    let mut data = bw_formats::game_data::load_game_data(&files).map_err(|e| e.to_string())?;
    let melee = bw_formats::chk::parse_triggers(&data.melee_triggers).map_err(|e| e.to_string())?;
    if replay.version.format == ReplayFormat::Remastered {
        let dir = std::path::Path::new(data_dir).join("remastered-tilesets");
        data.remastered_tilesets =
            Some(bw_formats::game_data::load_remastered_tilesets(dir).map_err(|e| e.to_string())?);
    }
    let map = bw_formats::chk::parse_map(&replay.map).map_err(|e| e.to_string())?;
    let strings = bw_formats::chk::parse_map_strings(&replay.map).map_err(|e| e.to_string())?;

    let mut create_melee_units_for_player = [false; 12];
    create_melee_units_for_player[..8].copy_from_slice(&replay.create_melee_units);
    let setup = bw_sim::map_load::MapSetup {
        create_melee_units_for_player,
        victory_condition: replay.victory_condition,
        tournament_mode: replay.tournament_mode,
        starting_units: replay.create_initial_units,
        resource_type: replay.resource_type,
        starting_minerals: replay.starting_minerals,
        create_no_units: false,
        controllers: replay.controllers,
        races: replay.races,
        forces: replay.forces,
        random_seed: replay.random_seed,
        player_colors: replay.player_colors,
        melee_triggers: &melee,
    };
    let mut sim = Sim::new(Rc::new(data), replay.version.clone());
    sim.action_st.player_id = replay.player_id;
    sim.replay_actions = replay.actions.clone();
    sim.replay_end_frame = replay.frame_count;
    sim.load_map(&map, &setup);

    Ok(BwGame {
        sim,
        live: None,
        game_type: replay.game_type,
        player_names: replay.player_names.iter().map(|n| player_name(n)).collect(),
        scenario_name: c_text(&strings.scenario_name),
        force_names: strings.force_names.iter().map(|n| c_text(n)).collect(),
        map: replay.map,
    })
}

/// Returns null and prints the reason when the replay cannot be loaded.
///
/// # Safety
/// Both arguments must be valid NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bw_game_load_replay(
    data_dir: *const c_char,
    replay_path: *const c_char,
) -> *mut BwGame {
    let (data_dir, replay_path) = unsafe {
        (
            CStr::from_ptr(data_dir).to_string_lossy(),
            CStr::from_ptr(replay_path).to_string_lossy(),
        )
    };
    match load(&data_dir, &replay_path) {
        Ok(g) => Box::into_raw(Box::new(g)),
        Err(e) => {
            eprintln!("cannot load {replay_path}: {e}");
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `g` must be null or a game from `bw_game_load_replay` that was not freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bw_game_free(g: *mut BwGame) {
    if !g.is_null() {
        drop(unsafe { Box::from_raw(g) });
    }
}

// Getters are many and all alike: the macros keep each one to the line that says what it reads.
macro_rules! game_int {
    ($($name:ident($s:ident) = $body:expr;)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(g: *mut BwGame) -> i32 {
            // A connected client makes the server read these before any game is loaded.
            if g.is_null() {
                return 0;
            }
            let $s = &game(g).sim;
            ($body) as i32
        }
    )*};
}
macro_rules! player_int {
    ($($name:ident($s:ident, $p:ident) = $body:expr;)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(g: *mut BwGame, owner: i32) -> i32 {
            let $s = &game(g).sim;
            let $p = owner as usize;
            ($body) as i32
        }
    )*};
}
macro_rules! player_index_int {
    ($($name:ident($s:ident, $o:ident, $n:ident) = $body:expr;)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(g: *mut BwGame, $o: i32, $n: i32) -> i32 {
            let $s = &game(g).sim;
            ($body) as i32
        }
    )*};
}
macro_rules! unit_int {
    ($($name:ident($s:ident, $u:ident) = $body:expr;)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(g: *mut BwGame, u: u32) -> i32 {
            let $s = &game(g).sim;
            let $u = &$s.units[UnitId(u)];
            ($body) as i32
        }
    )*};
}
macro_rules! unit_ref {
    ($($name:ident($s:ident, $u:ident) = $body:expr;)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(g: *mut BwGame, u: u32) -> u32 {
            let $s = &game(g).sim;
            let $u = &$s.units[UnitId(u)];
            let id: UnitId = $body;
            id.0
        }
    )*};
}
macro_rules! bullet_int {
    ($($name:ident($b:ident) = $body:expr;)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(g: *mut BwGame, b: u32) -> i32 {
            let $b = &game(g).sim.bullets[BulletId(b)];
            ($body) as i32
        }
    )*};
}
macro_rules! region_int {
    ($($name:ident($r:ident) = $body:expr;)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(g: *mut BwGame, index: usize) -> i32 {
            let $r = &game(g).sim.regions.regions[index];
            ($body) as i32
        }
    )*};
}

fn upgrade(n: i32) -> UpgradeTypeId {
    UpgradeTypeId::from_raw(n).unwrap_or_else(|| panic!("BWAPI asked for upgrade {n}"))
}
fn tech(n: i32) -> TechTypeId {
    TechTypeId::from_raw(n).unwrap_or_else(|| panic!("BWAPI asked for tech {n}"))
}

game_int! {
    bw_current_frame(s) = s.current_frame;
    bw_replay_end_frame(s) = s.replay_end_frame;
    bw_replay_is_done(s) = s.replay_is_done();
    bw_map_tile_width(s) = s.map_tile_width;
    bw_map_tile_height(s) = s.map_tile_height;
    bw_unit_finder_count(s) = s.unit_finder_x.len();
    bw_region_count(s) = s.regions.regions.len();
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_game_type(g: *mut BwGame) -> i32 {
    game(g).game_type
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_replay_next_frame(g: *mut BwGame) {
    game(g).sim.replay_next_frame();
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_set_random_seed(g: *mut BwGame, value: u32) {
    game(g).sim.lcg_rand_state = value;
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_disable_triggers(g: *mut BwGame) {
    game(g).sim.trigger_timer = -1;
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_enable_cheats(g: *mut BwGame) {
    game(g).sim.cheats_enabled = true;
}

/// # Safety
/// `size` must point to writable memory. The returned bytes live as long as the game.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bw_scenario_chk(g: *mut BwGame, size: *mut usize) -> *const u8 {
    let map = &game(g).map;
    unsafe { *size = map.len() };
    map.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_map_title(g: *mut BwGame) -> *const c_char {
    game(g).scenario_name.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_force_name(g: *mut BwGame, n: usize) -> *const c_char {
    game(g).force_names[n].as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_player_name(g: *mut BwGame, owner: i32) -> *const c_char {
    game(g).player_names[owner as usize].as_ptr()
}

/// The tile's vision bytes and flags together, as `visible | explored << 8 | flags << 16`.
#[unsafe(no_mangle)]
pub extern "C" fn bw_tile(g: *mut BwGame, tile_x: i32, tile_y: i32) -> u32 {
    let s = &game(g).sim;
    let t = s.tiles[s.tile_index(tile_pos(tile_x, tile_y))];
    t.visible as u32 | (t.explored as u32) << 8 | (t.flags as u32) << 16
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_is_walkable(g: *mut BwGame, walk_x: i32, walk_y: i32) -> bool {
    game(g).sim.is_walkable(Xy::new(walk_x * 8, walk_y * 8))
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_tile_has_creep(g: *mut BwGame, tile_x: i32, tile_y: i32) -> bool {
    game(g).sim.tile_has_creep(tile_pos(tile_x, tile_y))
}

/// Mirrors openbw's lookup: a slot never handed out and a dead unit both count as no unit.
#[unsafe(no_mangle)]
pub extern "C" fn bw_get_unit(g: *mut BwGame, index: usize) -> u32 {
    let s = &game(g).sim;
    if index >= s.units.items.len() {
        return UnitId::NONE.0;
    }
    let u = UnitId(index as u32);
    if s.unit_dead(u) { UnitId::NONE.0 } else { u.0 }
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_get_bullet(g: *mut BwGame, index: usize) -> u32 {
    if index < game(g).sim.bullets.items.len() {
        index as u32
    } else {
        BulletId::NONE.0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_first_visible_unit(g: *mut BwGame) -> u32 {
    game(g).sim.visible_units.first.0
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_first_hidden_unit(g: *mut BwGame) -> u32 {
    game(g).sim.hidden_units.first.0
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_first_scanner_sweep(g: *mut BwGame) -> u32 {
    game(g).sim.map_revealer_units.first.0
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_next_unit(g: *mut BwGame, u: u32) -> u32 {
    game(g).sim.unit_links[UnitId(u)].next.0
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_first_bullet(g: *mut BwGame) -> u32 {
    game(g).sim.active_bullets.first.0
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_next_bullet(g: *mut BwGame, b: u32) -> u32 {
    game(g).sim.bullet_links[BulletId(b)].next.0
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_unit_finder_x(g: *mut BwGame) -> *const c_void {
    game(g).sim.unit_finder_x.as_ptr().cast()
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_unit_finder_y(g: *mut BwGame) -> *const c_void {
    game(g).sim.unit_finder_y.as_ptr().cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_triggers_can_allow_gameplay(g: *mut BwGame, n: i32) -> bool {
    let s = &game(g).sim;
    let player_can_match = |owner: i32, player: i32| {
        if !s.player_slot_active(n) {
            return false;
        }
        if player < 12 {
            return n == player;
        }
        match player {
            13 => n == owner,
            14 | 15 | 16 | 26 => owner != n,
            17 => true,
            18..=21 => n < 8 && s.players[n as usize].force == player - 17,
            _ => false,
        }
    };
    for i in 0..8 {
        if s.players[i].controller != CONTROLLER_OCCUPIED {
            continue;
        }
        for rt in &s.running_triggers[i] {
            if rt.flags & 8 != 0 {
                continue;
            }
            let t = &s.triggers[rt.trigger];
            if rt.flags & 1 == 0 {
                let mut can_execute = true;
                for c in &t.conditions {
                    if c.kind == 0 {
                        break;
                    }
                    if c.kind == 23 {
                        can_execute = false;
                    }
                }
                if !can_execute {
                    continue;
                }
            }
            for a in &t.actions {
                if a.kind == 0 {
                    break;
                }
                if a.flags & 2 != 0 {
                    continue;
                }
                let group = match a.kind {
                    11 | 44 => a.group_n,
                    48 => a.group2_n,
                    _ => continue,
                };
                if player_can_match(i as i32, group) {
                    return true;
                }
            }
        }
    }
    false
}

player_int! {
    bw_player_color(s, p) = s.players[p].color;
    bw_player_race(s, p) = s.players[p].race;
    bw_player_controller(s, p) = s.players[p].controller;
    bw_player_force(s, p) = s.players[p].force;
    bw_player_victory_state(s, p) = s.players[p].victory_state;
    bw_player_minerals(s, p) = s.current_minerals[p];
    bw_player_gas(s, p) = s.current_gas[p];
    bw_player_total_minerals(s, p) = s.total_minerals_gathered[p];
    bw_player_total_gas(s, p) = s.total_gas_gathered[p];
    bw_player_vision(s, p) = s.shared_vision[p];
    bw_player_units_lost(s, p) = s.units_lost[p];
    bw_player_buildings_lost(s, p) = s.buildings_lost[p];
    bw_player_factories_lost(s, p) = s.factories_lost[p];
    bw_player_units_killed(s, p) = s.units_killed[p];
    bw_player_buildings_razed(s, p) = s.buildings_razed[p];
    bw_player_factories_razed(s, p) = s.factories_razed[p];
    bw_player_unit_score(s, p) = s.unit_score[p];
    bw_player_kill_score(s, p) = s.kill_score[p];
    bw_player_building_score(s, p) = s.building_score[p];
    bw_player_razing_score(s, p) = s.razing_score[p];
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_player_start(g: *mut BwGame, owner: i32) -> BwPoint {
    point(game(g).sim.start_locations[owner as usize])
}

player_index_int! {
    bw_player_alliance(s, o, n) = s.alliances[o as usize][n as usize];
    bw_player_upgrade_level(s, o, n) = s.player_upgrade_level(o, upgrade(n));
    bw_player_max_upgrade_level(s, o, n) = s.player_max_upgrade_level(o, upgrade(n));
    bw_player_has_researched(s, o, n) = s.player_has_researched(o, tech(n));
    bw_player_tech_available(s, o, n) = s.player_tech_available(o, tech(n));
    bw_player_is_upgrading(s, o, n) = s.player_is_upgrading(o, upgrade(n));
    bw_player_is_researching(s, o, n) = s.player_is_researching(o, tech(n));
    bw_player_unit_allowed(s, o, n) = s.unit_type_allowed[o as usize][n as usize];
    bw_player_supply_available(s, o, n) = s.supply_available[o as usize][n as usize].0;
    bw_player_supply_used(s, o, n) = s.supply_used[o as usize][n as usize].0;
    bw_player_unit_count(s, o, n) = s.unit_counts[o as usize][n as usize];
    bw_player_unit_deaths(s, o, n) = s.unit_deaths[o as usize][n as usize];
    bw_player_unit_kills(s, o, n) = s.unit_kills[o as usize][n as usize];
}

unit_int! {
    bw_unit_x(_s, u) = u.position.x;
    bw_unit_y(_s, u) = u.position.y;
    bw_unit_has_sprite(_s, u) = u.sprite.is_some();
    bw_unit_visibility_flags(s, u) = s.sprites[u.sprite].visibility_flags;
    bw_unit_type(_s, u) = u.unit_type;
    bw_unit_detected_flags(_s, u) = u.detected_flags;
    bw_unit_order(_s, u) = u.order_type;
    bw_unit_ground_cooldown(_s, u) = u.ground_weapon_cooldown;
    bw_unit_air_cooldown(_s, u) = u.air_weapon_cooldown;
    bw_unit_owner(_s, u) = u.owner;
    bw_unit_hp(_s, u) = u.hp.0;
    bw_unit_resource_count(s, u) = if s.ut_resource(u.unit_type) { u.resource_count } else { 0 };
    bw_unit_heading(_s, u) = u.heading.0 as u8;
    bw_unit_velocity_x(_s, u) = u.velocity.x.0;
    bw_unit_velocity_y(_s, u) = u.velocity.y.0;
    bw_unit_main_order_timer(_s, u) = u.main_order_timer;
    bw_unit_spell_cooldown(_s, u) = u.spell_cooldown;
    bw_unit_has_main_image(s, u) = s.sprites[u.sprite].main_image.is_some();
    bw_unit_main_image_animation(s, u) = s.images[s.sprites[u.sprite].main_image].iscript_state.animation;
    bw_unit_main_image_frame_base(s, u) = s.images[s.sprites[u.sprite].main_image].frame_index_base;
    bw_unit_shield(_s, u) = u.shield_points.0;
    bw_unit_energy(_s, u) = u.energy.0;
    bw_unit_acid_spores(_s, u) = u.acid_spore_count;
    bw_unit_kill_count(_s, u) = u.kill_count;
    bw_unit_matrix_hp(_s, u) = u.defensive_matrix_hp.0;
    bw_unit_matrix_timer(_s, u) = u.defensive_matrix_timer;
    bw_unit_ensnare_timer(_s, u) = u.ensnare_timer;
    bw_unit_irradiate_timer(_s, u) = u.irradiate_timer;
    bw_unit_lockdown_timer(_s, u) = u.lockdown_timer;
    bw_unit_maelstrom_timer(_s, u) = u.maelstrom_timer;
    bw_unit_plague_timer(_s, u) = u.plague_timer;
    bw_unit_remove_timer(_s, u) = u.remove_timer;
    bw_unit_stasis_timer(_s, u) = u.stasis_timer;
    bw_unit_stim_timer(_s, u) = u.stim_timer;
    bw_unit_secondary_order(_s, u) = u.secondary_order_type.map_or(0, |o| o as i32);
    bw_unit_gather_queue_count(s, u) = s.ut_resource(u.unit_type) && u.resource_is_being_gathered;
    bw_unit_blinded_by(_s, u) = u.blinded_by;
    bw_unit_carrying_flags(_s, u) = u.carrying_flags;
    bw_unit_parasite_flags(_s, u) = u.parasite_flags;
    bw_unit_storm_timer(_s, u) = u.storm_timer;
    bw_unit_movement_state(_s, u) = u.movement_state;
    bw_unit_inside_count(s, u) = if s.unit_is_carrier(u.unit_type) || s.unit_is_reaver(u.unit_type) { u.carrier_inside_count } else { 0 };
    bw_unit_outside_count(s, u) = if s.unit_is_carrier(u.unit_type) || s.unit_is_reaver(u.unit_type) { u.carrier_outside_count } else { 0 };
    bw_unit_spider_mines(s, u) = if s.unit_is_vulture(u.unit_type) { u.vulture_spider_mine_count } else { 0 };
    bw_unit_remaining_build_time(_s, u) = u.remaining_build_time;
    bw_unit_silo_ready(s, u) = s.unit_is(u.unit_type, UnitTypeId::TerranNuclearSilo) && u.silo_ready;
    bw_unit_larva_timer(_s, u) = u.building_larva_timer;
    bw_unit_order_process_timer(_s, u) = u.order_process_timer;
    bw_unit_researching(_s, u) = u.building_researching_type.map_or(0, |t| t as i32);
    bw_unit_research_time(_s, u) = u.building_upgrade_research_time;
    bw_unit_upgrading(_s, u) = u.building_upgrading_type.map_or(0, |t| t as i32);
    bw_unit_order_state(_s, u) = u.order_state;
    bw_unit_fighter_is_outside(s, u) = s.unit_is_fighter(u.unit_type) && u.fighter_is_outside;
}

unit_ref! {
    bw_unit_fighter_parent(s, u) = if s.unit_is_fighter(u.unit_type) { u.fighter_parent } else { UnitId::NONE };
    bw_unit_connected(_s, u) = u.connected_unit;
    bw_unit_subunit(_s, u) = u.subunit;
    bw_unit_order_target_unit(_s, u) = u.order_target.unit;
    bw_unit_current_build_unit(_s, u) = u.current_build_unit;
    bw_unit_move_target_unit(_s, u) = u.move_target.unit;
    bw_unit_addon(_s, u) = u.building_addon;
    bw_unit_nydus_exit(s, u) = if s.unit_is_nydus(u.unit_type) { u.nydus_exit } else { UnitId::NONE };
    bw_unit_powerup(s, u) = if s.ut_worker(u.unit_type) { u.worker_powerup } else { UnitId::NONE };
    bw_unit_rally_unit(_s, u) = u.building_rally.unit;
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_unit_id_raw(g: *mut BwGame, u: u32) -> u16 {
    game(g).sim.get_unit_id(UnitId(u)).0
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_unit_next_gatherer(g: *mut BwGame, u: u32) -> u32 {
    let s = &game(g).sim;
    if s.ut_resource(s.units[UnitId(u)].unit_type) {
        s.resource_gather_queue[u as usize].first.0
    } else {
        UnitId::NONE.0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_unit_status_flag(g: *mut BwGame, u: u32, flag: i32) -> bool {
    game(g).sim.u_status_flag(UnitId(u), flag)
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_unit_movement_flag(g: *mut BwGame, u: u32, flag: i32) -> bool {
    game(g).sim.u_movement_flag(FlingyId::Unit(UnitId(u)), flag)
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_unit_queue_at(g: *mut BwGame, u: u32, index: usize) -> i32 {
    game(g).sim.units[UnitId(u)]
        .build_queue
        .get(index)
        .map_or(228, |t| *t as i32)
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_unit_move_target(g: *mut BwGame, u: u32) -> BwPoint {
    point(game(g).sim.units[UnitId(u)].move_target.pos)
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_unit_order_target(g: *mut BwGame, u: u32) -> BwPoint {
    point(game(g).sim.units[UnitId(u)].order_target.pos)
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_unit_rally(g: *mut BwGame, u: u32) -> BwPoint {
    point(game(g).sim.units[UnitId(u)].building_rally.pos)
}

bullet_int! {
    bw_bullet_has_sprite(b) = b.sprite.is_some();
    bw_bullet_x(b) = b.position.x;
    bw_bullet_y(b) = b.position.y;
    bw_bullet_flingy_type(b) = b.flingy_type.0;
    bw_bullet_direction(b) = b.current_velocity_direction.0;
    bw_bullet_velocity_x(b) = b.velocity.x.0;
    bw_bullet_velocity_y(b) = b.velocity.y.0;
    bw_bullet_waypoint_x(b) = b.next_movement_waypoint.x;
    bw_bullet_waypoint_y(b) = b.next_movement_waypoint.y;
    bw_bullet_remaining_time(b) = b.remaining_time;
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_bullet_sprite_position(g: *mut BwGame, b: u32) -> BwPoint {
    let s = &game(g).sim;
    point(s.sprites[s.bullets[BulletId(b)].sprite].position)
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_bullet_owner_unit(g: *mut BwGame, b: u32) -> u32 {
    game(g).sim.bullets[BulletId(b)].bullet_owner_unit.0
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_bullet_target_unit(g: *mut BwGame, b: u32) -> u32 {
    game(g).sim.bullets[BulletId(b)].bullet_target.0
}

region_int! {
    bw_region_group(r) = r.group_index;
    bw_region_flags(r) = r.flags;
    bw_region_walkable_neighbor_count(r) = r.walkable_neighbors.len();
    bw_region_non_walkable_neighbor_count(r) = r.non_walkable_neighbors.len();
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_region_center(g: *mut BwGame, index: usize) -> BwPoint {
    let s = &game(g).sim;
    point(s.to_xy(s.regions.regions[index].center))
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_region_area(g: *mut BwGame, index: usize) -> BwRect {
    let a = game(g).sim.regions.regions[index].area;
    BwRect {
        left: a.from.x,
        top: a.from.y,
        right: a.to.x,
        bottom: a.to.y,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_region_walkable_neighbor(g: *mut BwGame, index: usize, n: usize) -> usize {
    game(g).sim.regions.regions[index].walkable_neighbors[n].idx()
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_region_non_walkable_neighbor(g: *mut BwGame, index: usize, n: usize) -> usize {
    game(g).sim.regions.regions[index].non_walkable_neighbors[n].idx()
}

/// Returns the region under a position, or `usize::MAX` outside the map.
#[unsafe(no_mangle)]
pub extern "C" fn bw_region_at(g: *mut BwGame, x: i32, y: i32) -> usize {
    let s = &game(g).sim;
    let pos = Xy::new(x, y);
    if !s.is_in_map_bounds(pos) {
        return usize::MAX;
    }
    let region: RegionId = s.get_region_at(pos);
    region.idx()
}
