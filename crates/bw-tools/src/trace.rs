//! The Rust twin of tools/reference/trace.cpp: it must hash the same values in the same order.
use bw_sim::arena::{BulletId, Id, Links, List, SpriteId, UnitId};
use bw_sim::state::*;
use bw_types::ids::*;
use std::fs::File;
use std::io::{BufWriter, Write};

struct Sink {
    hash: u64,
    dump: Option<BufWriter<File>>,
}

impl Sink {
    fn mix(&mut self, v: u64) {
        self.hash = (self.hash ^ v).wrapping_mul(1099511628211);
    }
    fn rec(&mut self, name: &str, id: i64) {
        self.mix(id as u64);
        if let Some(d) = &mut self.dump {
            write!(d, "\n{name} {id}:").unwrap();
        }
    }
    fn f(&mut self, name: &str, v: i64) {
        self.mix(v as u64);
        if let Some(d) = &mut self.dump {
            write!(d, " {name}={v}").unwrap();
        }
    }
}

/// The number of a type ID, whichever way that type stores it.
trait Raw {
    fn raw(self) -> u16;
}
macro_rules! raw_of_enum {
    ($($t:ty),*) => {$(impl Raw for $t { fn raw(self) -> u16 { self as u16 } })*};
}
macro_rules! raw_of_number {
    ($($t:ty),*) => {$(impl Raw for $t { fn raw(self) -> u16 { self.0 } })*};
}
raw_of_enum!(UnitTypeId, OrderId, WeaponTypeId, UpgradeTypeId, TechTypeId);
raw_of_number!(SpriteTypeId, ImageTypeId);

fn unit_ref(u: UnitId) -> i64 {
    if u.is_none() { -1 } else { u.idx() as i64 }
}

fn opt_type<T: Raw>(v: Option<T>) -> i64 {
    v.map_or(-1, |t| t.raw() as i64)
}

macro_rules! type_of {
    ($t:ty, $v:expr) => {
        if $v == <$t>::None {
            -1i64
        } else {
            $v.raw() as i64
        }
    };
}

fn write_players(s: &mut Sink, st: &Sim) {
    for p in 0..12 {
        s.rec("player", p as i64);
        s.f("controller", st.players[p].controller as i64);
        s.f("race", st.players[p].race as i64);
        s.f("force", st.players[p].force as i64);
        s.f("victory", st.players[p].victory_state as i64);
        s.f("minerals", st.current_minerals[p] as i64);
        s.f("gas", st.current_gas[p] as i64);
        s.f("minerals_total", st.total_minerals_gathered[p] as i64);
        s.f("gas_total", st.total_gas_gathered[p] as i64);
        // Scores are left out: openbw gets them wrong when a Zerg building is cancelled. The real
        // game's log checks them instead, see `write_stats`.
        s.f("vision", st.shared_vision[p] as i64);
        for race in 0..3 {
            s.f("supply_used", st.supply_used[p][race].0 as i64);
            s.f("supply_max", st.supply_available[p][race].0 as i64);
        }
        for other in 0..12 {
            s.f("ally", st.alliances[p][other] as i64);
        }
        for i in 0..61 {
            s.f("upgrade", st.upgrade_levels[p][i] as i64);
        }
        for i in 0..44 {
            s.f("tech", st.tech_researched[p][i] as i64);
        }
        for i in 0..228 {
            s.f("count", st.unit_counts[p][i] as i64);
        }
        for i in 0..228 {
            s.f("done", st.completed_unit_counts[p][i] as i64);
        }
        for i in 0..61 {
            s.f("upgrading", st.upgrade_upgrading[p][i] as i64);
        }
        for i in 0..44 {
            s.f("researching", st.tech_researching[p][i] as i64);
        }
        s.f("factories", st.factory_counts[p] as i64);
        s.f("buildings", st.building_counts[p] as i64);
        s.f("non_buildings", st.non_building_counts[p] as i64);
        s.f("factories_done", st.completed_factory_counts[p] as i64);
        s.f("buildings_done", st.completed_building_counts[p] as i64);
        s.f(
            "non_buildings_done",
            st.completed_non_building_counts[p] as i64,
        );
        s.f(
            "buildings_ever",
            st.total_buildings_ever_completed[p] as i64,
        );
        s.f(
            "non_buildings_ever",
            st.total_non_buildings_ever_completed[p] as i64,
        );
        s.f("trigger_wait", st.trigger_wait_timers[p] as i64);
        s.f("trigger_waiting", st.trigger_waiting[p] as i64);
    }
}

fn write_unit(s: &mut Sink, st: &Sim, id: UnitId, list: i64) {
    let u = &st.units[id];
    s.rec("unit", id.idx() as i64);
    s.f("list", list);
    s.f("generation", u.unit_id_generation as i64);
    s.f("type", u.unit_type.raw() as i64);
    s.f("prev_type", opt_type(u.previous_unit_type));
    s.f("owner", u.owner as i64);
    s.f("status", u.status_flags as u32 as i64);
    s.f("x", u.position.x as i64);
    s.f("y", u.position.y as i64);
    s.f("exact_x", u.exact_position.x.0 as i64);
    s.f("exact_y", u.exact_position.y.0 as i64);
    s.f("hp", u.hp.0 as i64);
    s.f("shield", u.shield_points.0 as i64);
    s.f("energy", u.energy.0 as i64);
    s.f("heading", u.heading.0 as i64);
    s.f("speed", u.current_speed.0 as i64);
    s.f("vel_x", u.velocity.x.0 as i64);
    s.f("vel_y", u.velocity.y.0 as i64);
    s.f("move_x", u.move_target.pos.x as i64);
    s.f("move_y", u.move_target.pos.y as i64);
    s.f("move_unit", unit_ref(u.move_target.unit));
    s.f("movement_flags", u.movement_flags as i64);
    s.f("movement_state", u.movement_state as i64);
    s.f("order", u.order_type.raw() as i64);
    s.f("order_state", u.order_state as i64);
    s.f("order_timer", u.main_order_timer as i64);
    s.f("order_x", u.order_target.pos.x as i64);
    s.f("order_y", u.order_target.pos.y as i64);
    s.f("order_unit", unit_ref(u.order_target.unit));
    s.f("order2", opt_type(u.secondary_order_type));
    s.f("order2_state", u.secondary_order_state as i64);
    s.f("ground_cd", u.ground_weapon_cooldown as i64);
    s.f("air_cd", u.air_weapon_cooldown as i64);
    s.f("spell_cd", u.spell_cooldown as i64);
    s.f("auto_target", unit_ref(u.auto_target_unit));
    s.f("connected", unit_ref(u.connected_unit));
    s.f("subunit", unit_ref(u.subunit));
    // The kill count is left out: openbw never counts kills. The real game's log checks it instead.
    s.f("carrying", u.carrying_flags as i64);
    s.f("build_time", u.remaining_build_time as i64);
    for &t in &u.build_queue {
        s.f("queue", t.raw() as i64);
    }
    let mut it = st.unit_order_queue[id.idx()].first;
    while it.is_some() {
        let o = &st.orders[it];
        s.f("q_order", o.order_type.raw() as i64);
        s.f("q_x", o.target.position.x as i64);
        s.f("q_y", o.target.position.y as i64);
        s.f("q_unit", unit_ref(o.target.unit));
        it = st.order_links[it].next;
    }
    s.f("remove_timer", u.remove_timer as i64);
    s.f("matrix_hp", u.defensive_matrix_hp.0 as i64);
    s.f("matrix_timer", u.defensive_matrix_timer as i64);
    s.f("stim", u.stim_timer as i64);
    s.f("ensnare", u.ensnare_timer as i64);
    s.f("lockdown", u.lockdown_timer as i64);
    s.f("irradiate", u.irradiate_timer as i64);
    s.f("stasis", u.stasis_timer as i64);
    s.f("plague", u.plague_timer as i64);
    s.f("storm", u.storm_timer as i64);
    s.f("parasite", u.parasite_flags as i64);
    s.f("blinded", u.blinded_by as i64);
    s.f("maelstrom", u.maelstrom_timer as i64);
    s.f("acid", u.acid_spore_count as i64);
    s.f("order_unit_type", opt_type(u.order_unit_type));
    s.f("order_queue_count", u.order_queue_count as i64);
    s.f("order_process_timer", u.order_process_timer as i64);
    s.f("order2_timer", u.secondary_order_timer as i64);
    s.f("cloak_counter", u.cloak_counter as i64);
    s.f("detected_flags", u.detected_flags as i64);
    s.f("damage_overlay_state", u.damage_overlay_state as i64);
    s.f("hp_rate", u.hp_construction_rate.0 as i64);
    s.f("shield_rate", u.shield_construction_rate.0 as i64);
    s.f("previous_hp", u.previous_hp as i64);
    s.f("rank_increase", u.rank_increase as i64);
    s.f("last_attacking_player", u.last_attacking_player as i64);
    s.f("user_action_flags", u.user_action_flags as i64);
    s.f("wireframe_randomizer", u.wireframe_randomizer as i64);
    s.f("move_target_timer", u.move_target_timer as i64);
    s.f("current_build_unit", unit_ref(u.current_build_unit));
    s.f("pathing_flags", u.pathing_flags as i64);
    s.f(
        "pathing_collision_counter",
        u.pathing_collision_counter as i64,
    );
    s.f("is_being_healed", u.is_being_healed as i64);
    s.f("irradiated_by", unit_ref(u.irradiated_by));
    s.f("irradiate_owner", u.irradiate_owner as i64);
    s.f("next_hit", u.next_hit_near_target_position_index as i64);
    s.f("air_strength", u.air_strength as i64);
    s.f("ground_strength", u.ground_strength as i64);
    s.f("repulse_flags", u.repulse_flags as i64);
    s.f("repulse_index", u.repulse_index as i64);
    s.f("turn_rate", u.flingy_turn_rate.0 as i64);
    s.f("top_speed", u.flingy_top_speed.0 as i64);
    s.f("next_speed", u.next_speed.0 as i64);
    s.f("accel", u.flingy_acceleration.0 as i64);
    s.f("movement_type", u.flingy_movement_type as i64);
    s.f("order_signal", u.order_signal as i64);
    s.f("wp_x", u.next_movement_waypoint.x as i64);
    s.f("wp_y", u.next_movement_waypoint.y as i64);
    s.f("twp_x", u.next_target_waypoint.x as i64);
    s.f("twp_y", u.next_target_waypoint.y as i64);
    s.f("heading_d", u.desired_velocity_direction.0 as i64);
    s.f("heading_c", u.current_velocity_direction.0 as i64);
    s.f("heading_n", u.next_velocity_direction.0 as i64);
    s.f("repulse_dir", u.repulse_direction.0 as i64);
    for &t in &u.acid_spore_time {
        s.f("acid_time", t as i64);
    }
    for r in &u.loaded_units {
        s.f("loaded", r.0 as i64);
    }
    let ut = u.unit_type;
    if st.ut_worker(ut) {
        s.f("w_powerup", unit_ref(u.worker_powerup));
        s.f("w_res_x", u.worker_target_resource_position.x as i64);
        s.f("w_res_y", u.worker_target_resource_position.y as i64);
        s.f("w_res", unit_ref(u.worker_target_resource_unit));
        s.f("w_repair", u.worker_repair_timer as i64);
        s.f("w_gathering", u.worker_is_gathering as i64);
        s.f("w_carried", u.worker_resources_carried as i64);
        s.f("w_target", unit_ref(u.worker_gather_target));
    }
    if st.ut_building(ut) {
        s.f("b_addon", unit_ref(u.building_addon));
        s.f("b_addon_type", opt_type(u.building_addon_build_type));
        s.f("b_time", u.building_upgrade_research_time as i64);
        s.f("b_tech", opt_type(u.building_researching_type));
        s.f("b_upgrade", opt_type(u.building_upgrading_type));
        s.f("b_larva", u.building_larva_timer as i64);
        s.f("b_landing", u.building_is_landing as i64);
        s.f("b_creep", u.building_creep_timer as i64);
        s.f("b_level", u.building_upgrading_level as i64);
        s.f("b_rally_x", u.building_rally.pos.x as i64);
        s.f("b_rally_y", u.building_rally.pos.y as i64);
        s.f("b_rally", unit_ref(u.building_rally.unit));
    }
    if st.ut_resource(ut) {
        s.f("r_count", u.resource_count as i64);
        s.f("r_iscript", u.resource_iscript as i64);
        s.f("r_gathered", u.resource_is_being_gathered as i64);
        collect(&st.resource_gather_queue[id.idx()], &st.gather_links, |n| {
            s.f("r_queue", n.idx() as i64)
        });
    }
    if ut == UnitTypeId::TerranNuclearSilo {
        s.f("silo_nuke", unit_ref(u.silo_nuke));
        s.f("silo_ready", u.silo_ready as i64);
    }
    if st.unit_is_hatchery(ut) {
        for &v in &u.hatchery_larva_spawn_side_values {
            s.f("larva_side", v as i64);
        }
    }
    if st.unit_is_nydus(ut) {
        s.f("nydus", unit_ref(u.nydus_exit));
    }
    if st.unit_is_vulture(ut) {
        s.f("mines", u.vulture_spider_mine_count as i64);
    }
    if st.unit_is_carrier(ut) || st.unit_is_reaver(ut) {
        s.f("c_inside", u.carrier_inside_count as i64);
        s.f("c_outside", u.carrier_outside_count as i64);
        collect(&st.carrier_inside_units[id.idx()], &st.fighter_links, |n| {
            s.f("c_in", n.idx() as i64)
        });
        collect(
            &st.carrier_outside_units[id.idx()],
            &st.fighter_links,
            |n| s.f("c_out", n.idx() as i64),
        );
    }
    if st.unit_is_fighter(ut) {
        s.f("f_parent", unit_ref(u.fighter_parent));
        s.f("f_outside", u.fighter_is_outside as i64);
    }
}

fn sprite_values(st: &Sim, id: SpriteId) -> Vec<i64> {
    let sp = &st.sprites[id];
    let mut v = vec![
        type_of!(SpriteTypeId, sp.sprite_type),
        sp.owner as i64,
        sp.position.x as i64,
        sp.position.y as i64,
        sp.elevation_level as i64,
        sp.visibility_flags as i64,
        sp.flags as i64,
    ];
    let mut it = sp.images.first;
    while it.is_some() {
        let im = &st.images[it];
        v.extend([
            type_of!(ImageTypeId, im.image_type),
            im.modifier as i64,
            im.flags as i64,
            im.offset.x as i64,
            im.offset.y as i64,
            im.frame_index as i64,
            im.iscript_state.animation as i64,
            im.iscript_state.wait as i64,
        ]);
        it = st.image_links[it].next;
    }
    v
}

fn bullet_values(st: &Sim, id: BulletId) -> Vec<i64> {
    let b = &st.bullets[id];
    vec![
        b.weapon_type.raw() as i64,
        b.owner as i64,
        b.bullet_state as i64,
        b.position.x as i64,
        b.position.y as i64,
        b.exact_position.x.0 as i64,
        b.exact_position.y.0 as i64,
        b.hp.0 as i64,
        b.heading.0 as i64,
        b.current_speed.0 as i64,
        b.remaining_time as i64,
        b.hit_flags as i64,
        b.remaining_bounces as i64,
        unit_ref(b.bullet_target),
        unit_ref(b.bullet_owner_unit),
        unit_ref(b.prev_bounce_unit),
        b.hit_near_target_position_index as i64,
        b.next_movement_waypoint.x as i64,
        b.next_movement_waypoint.y as i64,
        b.next_speed.0 as i64,
        b.velocity.x.0 as i64,
        b.velocity.y.0 as i64,
    ]
}

fn write_sorted(s: &mut Sink, name: &str, mut rows: Vec<Vec<i64>>) {
    rows.sort();
    s.rec(name, rows.len() as i64);
    for row in &rows {
        if let Some(d) = &mut s.dump {
            write!(d, "\n ").unwrap();
        }
        for &v in row {
            s.f("v", v);
        }
    }
}

fn collect<I: Id>(list: &List<I>, links: &Links<I>, mut f: impl FnMut(I)) {
    let mut it = list.first;
    while it.is_some() {
        f(it);
        it = links[it].next;
    }
}

fn write_state(s: &mut Sink, st: &Sim) {
    s.rec("game", -1);
    s.f("frame", st.current_frame as i64);
    s.f("random", st.lcg_rand_state as i64);
    s.f("random_calls", st.total_random_counts as i64);
    s.f("order_timer", st.order_timer_counter as i64);
    s.f("order2_timer", st.secondary_order_timer_counter as i64);
    s.f("tiles_countdown", st.update_tiles_countdown as i64);
    s.f("trigger_timer", st.trigger_timer as i64);
    s.f("webbed", st.disruption_webbed_units as i64);
    s.f("last_error", st.last_error as i64);
    s.f("psi_update", st.update_psionic_matrix as i64);
    s.f(
        "bullet_clockwise",
        st.prev_bullet_heading_offset_clockwise as i64,
    );
    s.f("lurker_index", st.recent_lurker_hit_current_index as i64);
    s.f("creep_recede", st.creep_life.recede_timer as i64);
    s.f("creep_dead", st.creep_life.check_dead_unit_timer as i64);
    for &v in &st.creep_life.lists_size {
        s.f("creep_list", v as i64);
    }
    s.f("creep_free", st.creep_life.free_list_size as i64);
    for &v in &st.repulse_field {
        s.mix(v as u64);
    }
    write_players(s, st);

    let mut units = Vec::new();
    collect(&st.visible_units, &st.unit_links, |u| units.push((u, 0)));
    collect(&st.hidden_units, &st.unit_links, |u| units.push((u, 1)));
    collect(&st.map_revealer_units, &st.unit_links, |u| {
        units.push((u, 2))
    });
    units.sort_by_key(|e: &(UnitId, i64)| e.0.idx());
    s.rec("units", units.len() as i64);
    for (u, list) in units {
        write_unit(s, st, u, list);
    }

    let mut rows = Vec::new();
    collect(&st.active_bullets, &st.bullet_links, |b| {
        rows.push(bullet_values(st, b))
    });
    write_sorted(s, "bullets", rows);

    let mut rows = Vec::new();
    for line in &st.sprites_on_tile_line {
        collect(line, &st.sprite_links, |sp| {
            rows.push(sprite_values(st, sp))
        });
    }
    write_sorted(s, "sprites", rows);

    s.rec("tiles", st.tiles.len() as i64);
    for (t, &mega) in st.tiles.iter().zip(&st.tiles_mega_tile_index) {
        s.mix(
            t.visible as u64
                | (t.explored as u64) << 8
                | (t.flags as u64) << 16
                | (mega as u64) << 32,
        );
    }
}

/// Writes "<frame> <random state> <state hash>", and optionally one frame's full values.
pub fn write_frame(st: &Sim, out: &mut impl Write, dump_path: Option<&str>) {
    let dump = dump_path.map(|p| BufWriter::new(File::create(p).expect("cannot create dump file")));
    let mut s = Sink {
        hash: 1469598103934665603,
        dump,
    };
    write_state(&mut s, st);
    writeln!(
        out,
        "{} {} {:016x}",
        st.current_frame, st.lcg_rand_state, s.hash
    )
    .unwrap();
}

/// The way the real game names a unit in its records: slot generation and type, 0 for no unit.
fn unit_identity(st: &Sim, id: UnitId) -> i64 {
    if id.is_none() {
        return 0;
    }
    let u = &st.units[id];
    (((u.unit_id_generation as i64) << 16) | u.unit_type.raw() as i64) + 1
}

/// Writes each change to the scores and kill counters, in the format of the real game's log from
/// sb-reference. `seen` holds the last values, as the real log only has changes too.
pub fn write_stats(
    st: &Sim,
    seen: &mut std::collections::HashMap<(char, u32, u32), i32>,
    out: &mut impl Write,
) {
    let frame = st.current_frame;
    let mut note = |kind: char, a: u32, b: u32, value: i32| {
        if seen.insert((kind, a, b), value).unwrap_or(0) != value {
            writeln!(out, "{kind} {frame} {a} {b} {value}").unwrap();
        }
    };
    // The real game's order of its score table; the rest of the table is not read through BWAPI.
    let scores: [(u32, &[i32; 12]); 10] = [
        (3, &st.units_lost),
        (4, &st.units_killed),
        (5, &st.unit_score),
        (6, &st.kill_score),
        (10, &st.buildings_lost),
        (11, &st.buildings_razed),
        (12, &st.building_score),
        (13, &st.razing_score),
        (16, &st.factories_lost),
        (17, &st.factories_razed),
    ];
    for (index, row) in scores {
        for (player, &value) in row.iter().enumerate() {
            note('S', index, player as u32, value);
        }
    }
    for unit_type in 0..228 {
        for player in 0..12 {
            note(
                'K',
                unit_type as u32,
                player as u32,
                st.unit_kills[player][unit_type],
            );
        }
    }
    for unit_type in 0..228 {
        for player in 0..12 {
            note(
                'D',
                unit_type as u32,
                player as u32,
                st.unit_deaths[player][unit_type],
            );
        }
    }
    let mut units = Vec::new();
    collect(&st.visible_units, &st.unit_links, |u| units.push(u));
    collect(&st.hidden_units, &st.unit_links, |u| units.push(u));
    for id in units {
        let u = &st.units[id];
        let unit_type = u.unit_type.raw() as u32;
        note('U', id.idx() as u32, unit_type, u.kill_count);
        if unit_type == 73 || unit_type == 85 {
            note('F', id.idx() as u32, unit_type, u.fighter_is_outside as i32);
        }
    }
}

/// Writes every unit and bullet as one line, in the format of the real game's log from
/// sb-reference, so the two can be compared field by field.
pub fn write_records(st: &Sim, out: &mut impl Write) {
    let frame = st.current_frame;
    for (i, t) in st.tiles.iter().enumerate() {
        let flag = t.visible as u32 | (t.explored as u32) << 8 | (t.flags as u32) << 16;
        writeln!(out, "T {frame} {i} {flag}").unwrap();
    }
    for (side, contours) in st.regions.contours.iter().enumerate() {
        for c in contours {
            writeln!(
                out,
                "C {side} {} {} {} {} {}",
                c.v[0], c.v[1], c.v[2], c.dir, c.flags
            )
            .unwrap();
        }
    }
    let mut units = Vec::new();
    collect(&st.visible_units, &st.unit_links, |u| units.push(u));
    collect(&st.hidden_units, &st.unit_links, |u| units.push(u));
    for id in units {
        let u = &st.units[id];
        let queue: Vec<u16> = u.build_queue.iter().map(|t| t.raw()).collect();
        writeln!(
            out,
            "U {frame} {} gen={} type={} owner={} hp={} x={} y={} speed={} facing={} move_dir={} \
             move_x={} move_y={} move_unit={} shield={} energy={} flags={} order={} \
             order_state={} order_timer={} order2={} order2_state={} ground_cd={} air_cd={} \
             spell_cd={} build_time={} queue={queue:?} order_x={} order_y={} order_unit={} subunit={} oq={} uaf={} mvf={}",
            id.idx(),
            u.unit_id_generation,
            u.unit_type.raw(),
            u.owner,
            u.hp.0,
            u.exact_position.x.0,
            u.exact_position.y.0,
            u.current_speed.0,
            u.heading.0 as u8,
            u.next_velocity_direction.0 as u8,
            u.move_target.pos.x,
            u.move_target.pos.y,
            unit_identity(st, u.move_target.unit),
            u.shield_points.0,
            u.energy.0,
            u.status_flags as u32,
            u.order_type.raw(),
            u.order_state,
            u.main_order_timer,
            opt_type(u.secondary_order_type),
            u.secondary_order_state,
            u.ground_weapon_cooldown,
            u.air_weapon_cooldown,
            u.spell_cooldown,
            u.remaining_build_time,
            u.order_target.pos.x,
            u.order_target.pos.y,
            unit_identity(st, u.order_target.unit),
            unit_identity(st, u.subunit),
            u.order_queue_count,
            u.user_action_flags as u8,
            u.movement_flags as u8,
        )
        .unwrap();
    }
    let mut bullets = Vec::new();
    collect(&st.active_bullets, &st.bullet_links, |b| bullets.push(b));
    for id in bullets {
        let b = &st.bullets[id];
        writeln!(
            out,
            "B {frame} hp={} x={} y={} speed={} facing={} move_dir={} move_x={} move_y={} \
             move_unit={} owner={} state={} weapon={} timer={} flags={} bounces={} target_x={} \
             target_y={} target_unit={} parent={}",
            b.hp.0,
            b.exact_position.x.0,
            b.exact_position.y.0,
            b.current_speed.0,
            b.heading.0 as u8,
            b.next_velocity_direction.0 as u8,
            b.move_target.pos.x,
            b.move_target.pos.y,
            unit_identity(st, b.move_target.unit),
            b.owner,
            b.bullet_state as i64,
            b.weapon_type.raw(),
            b.remaining_time,
            b.hit_flags,
            b.remaining_bounces,
            b.bullet_target_pos.x,
            b.bullet_target_pos.y,
            unit_identity(st, b.bullet_target),
            unit_identity(st, b.bullet_owner_unit),
        )
        .unwrap();
    }
}
