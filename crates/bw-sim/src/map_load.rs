use crate::arena::*;
use crate::isqrt;
use crate::state::*;
use bw_types::ids::*;
use bw_types::map::*;
use bw_types::rules::*;
use bw_types::{Fp1, Fp8, Rect, Xy};

/// What the replay decides about a game, read while the map loads.
pub struct MapSetup<'a> {
    pub create_melee_units_for_player: [bool; 12],
    pub victory_condition: i32,
    pub tournament_mode: i32,
    pub starting_units: i32,
    pub resource_type: i32,
    pub starting_minerals: i32,
    pub create_no_units: bool,
    pub controllers: [i32; 12],
    pub races: [i32; 12],
    pub forces: [i32; 12],
    pub random_seed: u32,
    pub player_colors: [u32; 8],
    pub melee_triggers: &'a [Trigger],
}

/// A simulation at the start of a replay, ready for `replay_next_frame`.
pub fn start_replay(
    data: std::rc::Rc<GameData>,
    replay: &Replay,
    map: &Map,
    melee_triggers: &[Trigger],
) -> Result<Sim, String> {
    // The game's built-in AI is not part of this port.
    if replay
        .controllers
        .iter()
        .any(|&c| c == CONTROLLER_COMPUTER_GAME || c == CONTROLLER_COMPUTER)
    {
        return Err("replays with a computer player are not supported".into());
    }
    let mut create_melee_units_for_player = [false; 12];
    create_melee_units_for_player[..8].copy_from_slice(&replay.create_melee_units);
    let setup = MapSetup {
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
        melee_triggers,
    };
    let mut sim = Sim::new(data, replay.version.clone());
    sim.action_st.player_id = replay.player_id;
    sim.replay_actions = replay.actions.clone();
    sim.replay_end_frame = replay.frame_count;
    sim.load_map(map, &setup);
    Ok(sim)
}

fn sight_mask(base_mask: &mut [(usize, bool)], index: i32) {
    let index = index as usize;
    if index >= base_mask.len() {
        panic!(
            "attempt to mask invalid base mask index {} (size {})",
            index,
            base_mask.len()
        );
    }
    base_mask[index].1 = true;
}

const MAP_VERSION_REMASTERED: i32 = 206;

/// Whether a section in the list for the current game mode gets applied. Using a broken section
/// is an error in any case, because the original fails while reading it.
fn chunk_in_use(map: &Map, tag: &[u8; 4], mut required: bool) -> bool {
    // These maps keep their text in another section, which nothing here reads.
    if map.version == MAP_VERSION_REMASTERED && tag == b"STR " {
        required = false;
    }
    if !map.sections.contains(tag) {
        if required {
            panic!(
                "map is missing required chunk '{}'",
                String::from_utf8_lossy(tag)
            );
        }
        return false;
    }
    if map.broken_sections.contains(tag) {
        panic!("map has a broken chunk '{}'", String::from_utf8_lossy(tag));
    }
    true
}

impl Sim {
    pub(crate) fn reset(&mut self) {
        let limits = self.version.limits;
        self.unit_types = self.data.units.clone();
        self.weapon_types = self.data.weapons.clone();
        self.upgrade_types = self.data.upgrades.clone();
        self.tech_types = self.data.techs.clone();

        let pos_coord = |v: &mut i32| {
            if *v < 0 {
                *v = 0;
            }
            if *v >= 256 * 32 {
                *v = 256 * 32 - 1;
            }
        };

        for v in self.unit_types.iter_mut() {
            pos_coord(&mut v.placement_size.x);
            pos_coord(&mut v.placement_size.y);
            pos_coord(&mut v.dimensions.from.x);
            pos_coord(&mut v.dimensions.from.y);
            pos_coord(&mut v.dimensions.to.x);
            pos_coord(&mut v.dimensions.to.y);
        }

        for v in self.unit_type_allowed.iter_mut() {
            v.fill(true);
        }
        for v in self.tech_available.iter_mut() {
            v.fill(true);
        }
        for p in 0..self.max_upgrade_levels.len() {
            for i in 0..61 {
                self.max_upgrade_levels[p][i] = self.upgrade_types[i].max_level;
            }
        }

        self.alliances = [[0; 12]; 12];
        for i in 0..12 {
            self.alliances[i] = [0; 12];
            self.alliances[i][i] = 1;
        }
        for i in 0..12 {
            self.alliances[i][11] = 1;
            self.alliances[11][i] = 1;
        }

        for v in self.upgrade_levels.iter_mut() {
            v.fill(0);
        }
        for v in self.upgrade_upgrading.iter_mut() {
            v.fill(false);
        }
        for v in self.tech_researched.iter_mut() {
            v.fill(false);
        }
        for v in self.tech_researching.iter_mut() {
            v.fill(false);
        }

        for v in self.unit_counts.iter_mut() {
            v.fill(0);
        }
        for v in self.completed_unit_counts.iter_mut() {
            v.fill(0);
        }

        self.factory_counts = [0; 12];
        self.building_counts = [0; 12];
        self.non_building_counts = [0; 12];

        self.completed_factory_counts = [0; 12];
        self.completed_building_counts = [0; 12];
        self.completed_non_building_counts = [0; 12];

        self.total_buildings_ever_completed = [0; 12];
        self.total_non_buildings_ever_completed = [0; 12];

        self.unit_score = [0; 12];
        self.building_score = [0; 12];
        self.kill_score = [0; 12];
        self.razing_score = [0; 12];
        self.units_lost = [0; 12];
        self.units_killed = [0; 12];
        self.buildings_lost = [0; 12];
        self.buildings_razed = [0; 12];
        self.factories_lost = [0; 12];
        self.factories_razed = [0; 12];
        self.unit_deaths = [[0; 228]; 12];
        self.unit_kills = [[0; 228]; 12];

        self.supply_used = [[Fp1(0); 3]; 12];
        self.supply_available = [[Fp1(0); 3]; 12];

        for i in 0..228 {
            let unit_type = UnitTypeId::from_raw(i as i32).unwrap();
            let mut attacking_type = unit_type;
            if let Some(turret_unit_type) = self.ut(unit_type).turret_unit_type {
                attacking_type = turret_unit_type;
            }
            let ground_weapon = self.ut(attacking_type).ground_weapon;
            let air_weapon = self.ut(attacking_type).air_weapon;
            let mut acq_range = self.ut(attacking_type).target_acquisition_range;
            if let Some(ground_weapon) = ground_weapon {
                acq_range = acq_range.max(self.wt(ground_weapon).max_range / 32);
            }
            if let Some(air_weapon) = air_weapon {
                acq_range = acq_range.max(self.wt(air_weapon).max_range / 32);
            }
            self.unit_types[i].target_acquisition_range = acq_range;
        }

        self.calculate_unit_strengths();

        self.generate_sight_values();

        self.load_tile_stuff();

        self.tiles.clear();
        self.tiles
            .resize(self.map_tile_width * self.map_tile_height, Tile::default());
        for v in self.tiles.iter_mut() {
            v.visible = 0xff;
            v.explored = 0xff;
        }
        self.tiles_mega_tile_index.clear();
        self.tiles_mega_tile_index.resize(self.tiles.len(), 0);

        self.update_tiles_countdown = 1;

        self.order_timer_counter = 10;
        self.secondary_order_timer_counter = 150;
        self.current_frame = 0;

        self.visible_units.clear();
        self.hidden_units.clear();
        self.map_revealer_units.clear();
        self.dead_units.clear();
        for v in self.player_units.iter_mut() {
            v.clear();
        }

        // Emptying a C++ container destroys its objects, including the links and list heads kept
        // inside them, so the next allocation starts from fresh objects.
        self.units = Arena::with_size(limits.units);
        self.unit_links = Arena::with_size(limits.units);
        self.player_unit_links = Arena::with_size(limits.units);
        self.cloaked_unit_links = Arena::with_size(limits.units);
        self.psionic_matrix_links = Arena::with_size(limits.units);
        self.fighter_links = Arena::with_size(limits.units);
        self.gather_links = Arena::with_size(limits.units);
        self.unit_order_queue = vec![List::default(); limits.units];
        self.carrier_inside_units = vec![List::default(); limits.units];
        self.carrier_outside_units = vec![List::default(); limits.units];
        self.resource_gather_queue = vec![List::default(); limits.units];
        self.units_pool = Pool::new(limits.units, 17);

        self.active_bullets_size = 0;
        self.active_bullets.clear();
        self.bullets = Arena::with_size(limits.bullets);
        self.bullet_links = Arena::with_size(limits.bullets);
        self.bullets_pool = Pool::new(limits.bullets, 10);

        self.sprites = Arena::with_size(limits.sprites);
        self.sprite_links = Arena::with_size(limits.sprites);
        self.sprites_pool = Pool::new(limits.sprites, 25);
        self.sprites_on_tile_line.clear();
        self.sprites_on_tile_line
            .resize(self.map_tile_height, List::default());

        self.images = Arena::with_size(limits.images);
        self.image_links = Arena::with_size(limits.images);
        self.images_pool = Pool::new(limits.images, 50);

        self.active_orders_size = 0;
        self.orders = Arena::with_size(limits.orders);
        self.order_links = Arena::with_size(limits.orders);
        self.orders_pool = Pool::new(limits.orders, 20);

        self.active_thingies_size = 0;
        self.active_thingies.clear();
        self.free_thingies.clear();
        self.thingies = Arena::new();
        self.thingy_links = Arena::new();

        let cursor = self.create_thingy(SpriteTypeId::SPRITEID_Cursor_Marker, Xy::default(), 0);
        if cursor.is_some() {
            let sprite = self.thingies[cursor].sprite;
            self.sprites[sprite].flags |= sprite_flags::HIDDEN;
        }

        self.last_error = 0;
        self.recent_lurker_hit_current_index = 0;

        self.trigger_timer = 1;
        self.running_triggers = Default::default();
        self.trigger_wait_timers = [0; 12];
        self.trigger_waiting = [false; 12];

        let mut max_unit_width = 0;
        let mut max_unit_height = 0;
        for v in self.unit_types.iter() {
            let width = v.dimensions.from.x + 1 + v.dimensions.to.x;
            let height = v.dimensions.from.y + 1 + v.dimensions.to.y;
            if width > max_unit_width {
                max_unit_width = width;
            }
            if height > max_unit_height {
                max_unit_height = height;
            }
        }
        self.max_unit_width = max_unit_width;
        self.max_unit_height = max_unit_height;

        self.random_counts = [0; 256];
        self.total_random_counts = 0;
        self.lcg_rand_state = 42;

        self.repulse_field_width = self.map_width.div_ceil(48);
        self.repulse_field_height = self.map_height.div_ceil(48);
        self.repulse_field
            .resize(self.repulse_field_width * self.repulse_field_height, 0);

        self.triggers.clear();

        self.prev_bullet_source_unit = UnitId::NONE;
        self.consider_collision_with_unit_bug = UnitId::NONE;

        self.current_minerals = [0; 12];
        self.current_gas = [0; 12];
        self.total_minerals_gathered = [0; 12];
        self.total_gas_gathered = [0; 12];

        self.creep_life = CreepLife::default();
        self.update_psionic_matrix = false;
        self.disruption_webbed_units = 0;
        self.cheats_enabled = false;
        self.cheat_operation_cwal = false;

        self.locations.clear();
    }

    pub(crate) fn get_unit_type_strength(
        &self,
        unit_type: UnitTypeId,
        weapon_type: WeaponTypeId,
    ) -> i32 {
        let id = self.ut(unit_type).id;
        if id == UnitTypeId::TerranVultureSpiderMine
            || id == UnitTypeId::ProtossInterceptor
            || id == UnitTypeId::ProtossScarab
        {
            return 0;
        }
        let mut hp = self.ut(unit_type).hitpoints.integer_part();
        if self.ut(unit_type).has_shield {
            hp += self.ut(unit_type).shield_points;
        }
        if hp == 0 {
            return 0;
        }
        let bullet_count = self.wt(weapon_type).bullet_count;
        let cd = self.wt(weapon_type).cooldown;
        let dmg = self.wt(weapon_type).damage_amount;
        let range = self.wt(weapon_type).max_range;
        let a = ((range as u32) / (cd as u32))
            .wrapping_mul(bullet_count as u32)
            .wrapping_mul(dmg as u32);
        let b = ((hp as i64
            * ((bullet_count.wrapping_mul(dmg).wrapping_shl(11)) as i64 / cd as i64))
            >> 8) as u32;
        // Computes (int)(sqrt(x) * 7.58) without floating point.
        let sqrt_x_times_7_58 = |x: u32| -> u32 {
            if x == 0 {
                return 0;
            }
            let mut value = (isqrt(x as u64) as u32).wrapping_mul(758) / 100;
            let mut n: u32 = 8;
            while n > 0 {
                let nv = value + n / 2 + 1;
                let r =
                    ((nv as u64).wrapping_mul(nv as u64).wrapping_mul(10000) / (758 * 758)) as u32;
                if r < x {
                    value = nv;
                    n -= n / 2 + 1;
                } else {
                    n /= 2;
                }
            }
            value
        };
        let score = sqrt_x_times_7_58(a.wrapping_add(b)) as i32;
        if id == UnitTypeId::TerranSCV
            || id == UnitTypeId::ZergDrone
            || id == UnitTypeId::ProtossProbe
        {
            score / 4
        } else if id == UnitTypeId::TerranFirebat
            || id == UnitTypeId::ZergMutalisk
            || id == UnitTypeId::ProtossZealot
        {
            score.wrapping_mul(2)
        } else if id == UnitTypeId::ZergScourge || id == UnitTypeId::ZergInfestedTerran {
            score / 16
        } else if id == UnitTypeId::ProtossReaver {
            score / 10
        } else {
            score
        }
    }

    pub(crate) fn calculate_unit_strengths(&mut self) {
        for idx in 0..228 {
            let unit_type = UnitTypeId::from_raw(idx as i32).unwrap();
            let mut attacking_type = unit_type;
            let mut air_strength = 0;
            let mut ground_strength = 0;
            if self.ut(attacking_type).id != UnitTypeId::ZergLarva
                && !self.unit_is_egg(attacking_type)
            {
                if self.unit_is_carrier(attacking_type) {
                    attacking_type = UnitTypeId::ProtossInterceptor;
                } else if self.unit_is_reaver(attacking_type) {
                    attacking_type = UnitTypeId::ProtossScarab;
                } else if let Some(turret_unit_type) = self.ut(attacking_type).turret_unit_type {
                    attacking_type = turret_unit_type;
                }

                let air_weapon = self.ut(attacking_type).air_weapon;
                if let Some(air_weapon) = air_weapon {
                    air_strength = self.get_unit_type_strength(unit_type, air_weapon);
                } else {
                    air_strength = 1;
                }

                let ground_weapon = self.ut(attacking_type).ground_weapon;
                if let Some(ground_weapon) = ground_weapon {
                    ground_strength = self.get_unit_type_strength(unit_type, ground_weapon);
                } else {
                    ground_strength = 1;
                }
            }
            if air_strength == 1 && ground_strength > air_strength {
                air_strength = 0;
            }
            if ground_strength == 1 && air_strength > ground_strength {
                ground_strength = 0;
            }

            self.unit_air_strength[idx] = air_strength;
            self.unit_ground_strength[idx] = ground_strength;
        }
    }

    pub(crate) fn generate_sight_values(&mut self) {
        for i in 0..self.sight_values.len() {
            let v = &mut self.sight_values[i];
            v.max_width = 3 + i as i32 * 2;
            v.max_height = 3 + i as i32 * 2;
            v.min_width = 3;
            v.min_height = 3;
            v.min_mask_size = 0;
            v.ext_masked_count = 0;
        }

        let map_tile_width = self.map_tile_width as i32;

        for v in self.sight_values.iter_mut() {
            // Each entry: the index of its node in maskdat (usize::MAX for none), and whether it is masked.
            let mut base_mask: Vec<(usize, bool)> =
                vec![(usize::MAX, false); (v.max_width * v.max_height) as usize];
            v.min_mask_size = v.min_width * v.min_height;
            let offx = v.max_width / 2 - v.min_width / 2;
            let offy = v.max_height / 2 - v.min_height / 2;
            for y in 0..v.min_height {
                for x in 0..v.min_width {
                    sight_mask(&mut base_mask, (offy + y) * v.max_width + offx + x);
                }
            }

            {
                let offset = v.max_height / 2 - v.max_width / 2;
                let half_width = v.max_width / 2;
                let mut max_x2 = half_width;
                let mut max_x1 = half_width * 2;
                let mut cur_x1 = 0;
                let mut cur_x2 = half_width;
                let mut i = 0;
                let mut max_i = half_width;
                let mut cursize1 = 0;
                let mut cursize2 = half_width * half_width;
                let mut min_cursize2 = half_width * (half_width - 1);
                let mut min_cursize2_chg = half_width * 2;
                loop {
                    if cur_x1 <= max_x1 {
                        for k in 0..=(max_x1 - cur_x1) {
                            sight_mask(
                                &mut base_mask,
                                (offset + cur_x2) * v.max_width + cur_x1 + k,
                            );
                            sight_mask(
                                &mut base_mask,
                                (offset + max_x2) * v.max_width + cur_x1 + k,
                            );
                        }
                    }
                    if cur_x2 <= max_x2 {
                        for k in 0..=(max_x2 - cur_x2) {
                            sight_mask(
                                &mut base_mask,
                                (offset + cur_x1) * v.max_width + cur_x2 + k,
                            );
                            sight_mask(
                                &mut base_mask,
                                (offset + max_x1) * v.max_width + cur_x2 + k,
                            );
                        }
                    }
                    cursize2 += 1 - cursize1 - 2;
                    cursize1 += 2;
                    cur_x2 -= 1;
                    max_x2 += 1;
                    if cursize2 <= min_cursize2 {
                        max_i -= 1;
                        cur_x1 += 1;
                        max_x1 -= 1;
                        min_cursize2 -= min_cursize2_chg - 2;
                        min_cursize2_chg -= 2;
                    }

                    i += 1;
                    if i > max_i {
                        break;
                    }
                }
            }

            let mut masked_count = 0;
            for m in base_mask.iter() {
                if m.1 {
                    masked_count += 1;
                }
            }

            v.ext_masked_count = masked_count - v.min_mask_size;
            v.maskdat.clear();
            v.maskdat
                .resize(masked_count as usize, MaskdatNode::default());

            let center_index = (v.max_height / 2 * v.max_width + v.max_width / 2) as usize;
            base_mask[center_index].0 = 0;

            let base_mask_len = base_mask.len();
            let at = |relative_index: i32| -> usize {
                let index = center_index.wrapping_add(relative_index as usize);
                if index >= base_mask_len {
                    panic!(
                        "attempt to access invalid base mask center-relative index {} (size {})",
                        index, base_mask_len
                    );
                }
                index
            };

            let mut next_entry_index = 1;

            let mut cur_x = -1;
            let mut cur_y = -1;
            let mut added_count = 1;
            let mut i = 2;
            while added_count < masked_count {
                for dir in 0..4usize {
                    const DIRECTION_X: [i32; 4] = [1, 0, -1, 0];
                    const DIRECTION_Y: [i32; 4] = [0, 1, 0, -1];
                    let mut this_x;
                    let mut this_y;
                    let max_i = [v.max_height, v.max_width, v.max_height, v.max_width];
                    let n;
                    if i > max_i[dir] {
                        this_x = cur_x + i * DIRECTION_X[dir];
                        this_y = cur_y + i * DIRECTION_Y[dir];
                        n = 1;
                    } else {
                        this_x = cur_x + DIRECTION_X[dir];
                        this_y = cur_y + DIRECTION_Y[dir];
                        n = (max_i[(dir + 1) % 4] - 1).min(i);
                    }
                    for _ in 0..n {
                        if base_mask[at(this_y * v.max_width + this_x)].1 {
                            if this_x != 0 || this_y != 0 {
                                let this_entry = next_entry_index;
                                next_entry_index += 1;

                                let mut prev_x = this_x;
                                let mut prev_y = this_y;
                                if prev_x > 0 {
                                    prev_x -= 1;
                                } else if prev_x < 0 {
                                    prev_x += 1;
                                }
                                if prev_y > 0 {
                                    prev_y -= 1;
                                } else if prev_y < 0 {
                                    prev_y += 1;
                                }
                                if prev_x.abs() == prev_y.abs()
                                    || (this_x == 0 && DIRECTION_X[dir] != 0)
                                    || (this_y == 0 && DIRECTION_Y[dir] != 0)
                                {
                                    v.maskdat[this_entry].prev =
                                        base_mask[at(prev_y * v.max_width + prev_x)].0;
                                    v.maskdat[this_entry].prev2 = usize::MAX;
                                } else {
                                    v.maskdat[this_entry].prev =
                                        base_mask[at(prev_y * v.max_width + prev_x)].0;
                                    let mut prev2_x = prev_x;
                                    let mut prev2_y = prev_y;
                                    if prev2_x.abs() <= prev2_y.abs() {
                                        if this_x >= 0 {
                                            prev2_x += 1;
                                        } else {
                                            prev2_x -= 1;
                                        }
                                    } else {
                                        if this_y >= 0 {
                                            prev2_y += 1;
                                        } else {
                                            prev2_y -= 1;
                                        }
                                    }
                                    v.maskdat[this_entry].prev2 =
                                        base_mask[at(prev2_y * v.max_width + prev2_x)].0;
                                }
                                v.maskdat[this_entry].relative_tile_index =
                                    this_y * map_tile_width + this_x;
                                v.maskdat[this_entry].x = this_x;
                                v.maskdat[this_entry].y = this_y;
                                base_mask[at(this_y * v.max_width + this_x)].0 = this_entry;
                                added_count += 1;
                            }
                        }
                        this_x += DIRECTION_X[dir];
                        this_y += DIRECTION_Y[dir];
                    }
                    cur_x = this_x - DIRECTION_X[dir];
                    cur_y = this_y - DIRECTION_Y[dir];
                }
                if i < v.max_width - 1 {
                    cur_x -= 1;
                }
                if i < v.max_height - 1 {
                    cur_y -= 1;
                }
                i += 2;
            }
        }
    }

    pub(crate) fn load_tile_stuff(&mut self) {
        let data = self.data.clone();
        let tilesets = if self.version.format == ReplayFormat::Remastered {
            data.remastered_tilesets
                .as_ref()
                .expect("remastered replays need the remastered tilesets")
        } else {
            &data.tilesets
        };
        self.vf4
            .extend_from_slice(&tilesets.vf4[self.tileset_index]);
        self.cv5
            .extend_from_slice(&tilesets.cv5[self.tileset_index]);

        self.mega_tile_flags.resize(self.vf4.len(), 0);
        for i in 0..self.mega_tile_flags.len() {
            let mut flags: u16 = 0;
            let mt = &self.vf4[i];
            let mut walkable_count = 0;
            let mut middle_count = 0;
            let mut high_count = 0;
            let mut very_high_count = 0;
            for y in 0..4 {
                for x in 0..4 {
                    if mt[y * 4 + x] & vf4_flags::WALKABLE != 0 {
                        walkable_count += 1;
                    }
                    if mt[y * 4 + x] & vf4_flags::MIDDLE != 0 {
                        middle_count += 1;
                    }
                    if mt[y * 4 + x] & vf4_flags::HIGH != 0 {
                        high_count += 1;
                    }
                    if mt[y * 4 + x] & vf4_flags::VERY_HIGH != 0 {
                        very_high_count += 1;
                    }
                }
            }
            if walkable_count > 12 {
                flags |= tile_flags::WALKABLE;
            } else {
                flags |= tile_flags::UNWALKABLE;
            }
            if walkable_count != 0 && walkable_count != 0x10 {
                flags |= tile_flags::PARTIALLY_WALKABLE;
            }
            if high_count < 12 && middle_count + high_count >= 12 {
                flags |= tile_flags::MIDDLE;
            }
            if high_count >= 12 {
                flags |= tile_flags::HIGH;
            }
            if very_high_count != 0 {
                flags |= tile_flags::VERY_HIGH;
            }
            self.mega_tile_flags[i] = flags;
        }
    }

    pub(crate) fn create_starting_unit(
        &mut self,
        unit_type: UnitTypeId,
        pos: Xy,
        owner: i32,
    ) -> UnitId {
        let u = self.create_unit(unit_type, pos, owner);
        if u.is_none() {
            return UnitId::NONE;
        }
        self.finish_building_unit(u);
        if self.place_completed_unit(u) {
            self.complete_unit(u);
        }
        u
    }

    pub(crate) fn create_starting_units(&mut self, owner: i32, position: Xy, race: i32) {
        let resource_depot_type = if race == RACE_ZERG {
            UnitTypeId::ZergHatchery
        } else if race == RACE_TERRAN {
            UnitTypeId::TerranCommandCenter
        } else {
            UnitTypeId::ProtossNexus
        };

        let placement_size = self.ut(resource_depot_type).placement_size;
        let half = Xy::new(placement_size.x / 2, placement_size.y / 2);
        // C++ divides by an unsigned 32 here, so a negative position wraps instead of rounding towards zero.
        let aligned = position - half;
        let aligned = Xy::new(
            (aligned.x as u32 / 32).wrapping_mul(32) as i32,
            (aligned.y as u32 / 32).wrapping_mul(32) as i32,
        );
        let resource_depot_pos = aligned + half;
        let mut placement_rect = Rect::default();
        placement_rect.from = resource_depot_pos - half;
        placement_rect.to = placement_rect.from + placement_size - Xy::new(1, 1);
        let mut finder = self.finder_begin(placement_rect, true);
        loop {
            let u = self.finder_next(&mut finder);
            if u.is_none() {
                break;
            }
            self.units[u].user_action_flags |= 4;
            self.kill_unit(u);
        }
        self.finder_end(finder);
        let resource_depot =
            self.create_starting_unit(resource_depot_type, resource_depot_pos, owner);
        if resource_depot.is_some() {
            let depot_unit_type = self.units[resource_depot].unit_type;
            if self.unit_type_spreads_creep(resource_depot_type, true)
                || self.ut_requires_creep(depot_unit_type)
            {
                let sprite_position = self.sprites[self.units[resource_depot].sprite].position;
                self.spread_creep_completely(depot_unit_type, sprite_position);
                self.spawn_larva(resource_depot);
                self.spawn_larva(resource_depot);
            }
        }
        if race == RACE_ZERG {
            let mut overlord_pos = position;
            let dimensions = self.ut(resource_depot_type).dimensions;
            let add = dimensions.from + dimensions.to + Xy::new(1, 1);
            if overlord_pos.x >= (self.map_width / 2) as i32 {
                overlord_pos.x -= add.x;
            } else {
                overlord_pos.x += add.x;
            }
            if overlord_pos.y >= (self.map_height / 2) as i32 {
                overlord_pos.y -= add.y;
            } else {
                overlord_pos.y += add.y;
            }
            self.create_starting_unit(UnitTypeId::ZergOverlord, overlord_pos, owner);
        }

        let worker_type = if race == RACE_ZERG {
            UnitTypeId::ZergDrone
        } else if race == RACE_TERRAN {
            UnitTypeId::TerranSCV
        } else {
            UnitTypeId::ProtossProbe
        };

        for _ in 0..4 {
            self.create_starting_unit(worker_type, position, owner);
        }
    }

    fn chunk_mtxm(&mut self, map: &Map) {
        self.gfx_tiles.resize(
            self.map_tile_width * self.map_tile_height,
            TileId::default(),
        );
        for (i, &raw) in map.tiles.iter().enumerate() {
            self.gfx_tiles[i] = TileId(raw);
        }
        for i in 0..self.gfx_tiles.len() {
            let mut tile_id = self.gfx_tiles[i];
            if tile_id.group_index() >= self.cv5.len() {
                tile_id = TileId::default();
            }
            let megatile_index =
                self.cv5[tile_id.group_index()].mega_tile_index[tile_id.subtile_index()] as usize;
            let mask = tile_flags::WALKABLE
                | tile_flags::UNWALKABLE
                | tile_flags::VERY_HIGH
                | tile_flags::MIDDLE
                | tile_flags::HIGH
                | tile_flags::PARTIALLY_WALKABLE;
            let cv5_flags = self.cv5[tile_id.group_index()].flags & !mask;
            self.tiles_mega_tile_index[i] = megatile_index as u16;
            self.tiles[i].flags = self.mega_tile_flags[megatile_index] | cv5_flags;
            if tile_id.has_creep() {
                self.tiles_mega_tile_index[i] |= 0x8000;
                self.tiles[i].flags |= tile_flags::HAS_CREEP;
            }
        }

        let clear = !((tile_flags::WALKABLE
            | tile_flags::HAS_CREEP
            | tile_flags::PARTIALLY_WALKABLE) as i32);
        let unbuildable = tile_flags::UNBUILDABLE as i32;
        let w = self.map_tile_width;
        let h = self.map_tile_height;
        self.tiles_flags_and(0, h.wrapping_sub(2), 5, 1, clear);
        self.tiles_flags_or(0, h.wrapping_sub(2), 5, 1, unbuildable);
        self.tiles_flags_and(w.wrapping_sub(5), h.wrapping_sub(2), 5, 1, clear);
        self.tiles_flags_or(w.wrapping_sub(5), h.wrapping_sub(2), 5, 1, unbuildable);

        self.tiles_flags_and(0, h.wrapping_sub(1), w, 1, clear);
        self.tiles_flags_or(0, h.wrapping_sub(1), w, 1, unbuildable);

        self.regions_create();
    }

    fn chunk_thg2(&mut self, map: &Map, use_map_settings: bool) {
        for thing in map.things.iter() {
            let id = thing.id as i32;
            let x = thing.x;
            let y = thing.y;
            let mut owner = thing.owner;
            let flags = thing.flags;
            if flags & 0x10 != 0 {
                if id == 0xffff {
                    continue;
                }
                if id >= 517 {
                    panic!("invalid sprite id {}", id);
                }
                self.create_thingy(SpriteTypeId(id as u16), Xy::new(x, y), owner);
            } else {
                // An unknown number only stops the game if the unit below is really created.
                let unit_type = UnitTypeId::from_raw(id);
                if matches!(
                    unit_type,
                    Some(
                        UnitTypeId::SpecialUpperLevelDoor
                            | UnitTypeId::SpecialRightUpperLevelDoor
                            | UnitTypeId::SpecialPitDoor
                            | UnitTypeId::SpecialRightPitDoor
                    )
                ) {
                    owner = 11;
                }
                if use_map_settings || owner == 11 {
                    if id >= 228 {
                        panic!("invalid unit id {}", id);
                    }
                    let u = self.create_initial_unit(unit_type.unwrap(), Xy::new(x, y), owner);
                    if flags & 0x80 != 0 {
                        // The real remastered game places a door with this flag open; other types are unmeasured.
                        if !matches!(
                            unit_type,
                            Some(
                                UnitTypeId::SpecialUpperLevelDoor
                                    | UnitTypeId::SpecialRightUpperLevelDoor
                                    | UnitTypeId::SpecialPitDoor
                                    | UnitTypeId::SpecialRightPitDoor
                            )
                        ) {
                            panic!("disable thingy unit");
                        }
                        self.u_set_status_flag(u, unit_status::DISABLED);
                        self.u_set_status_flag(u, unit_status::NO_COLLIDE);
                        self.u_unset_status_flag(u, unit_status::CLOAKED);
                        self.u_unset_status_flag(u, unit_status::REQUIRES_DETECTOR);
                        self.sprite_run_anim(self.units[u].sprite, Anim::Disable);
                    }
                }
            }
        }
    }

    fn chunk_mask(&mut self, map: &Map) {
        for mask in &map.mask_sections {
            for i in 0..mask.len() {
                self.tiles[i].visible = mask[i];
                self.tiles[i].explored = mask[i];
            }
        }
    }

    fn chunk_unit_settings(&mut self, s: &UnitSettings) {
        for i in 0..228 {
            if s.uses_default[i] != 0 {
                continue;
            }
            let unit_type = &mut self.unit_types[i];
            unit_type.hitpoints = Fp8(s.hp[i] as i32);
            unit_type.shield_points = s.shield_points[i] as i32;
            unit_type.armor = s.armor[i] as i32;
            unit_type.build_time = s.build_time[i] as i32;
            unit_type.mineral_cost = s.mineral_cost[i] as i32;
            unit_type.gas_cost = s.gas_cost[i] as i32;
            unit_type.unit_map_string_index = s.string_index[i] as u32;
            let turret = unit_type.turret_unit_type;
            let attacking_type = if let Some(turret) = turret {
                turret
            } else {
                UnitTypeId::from_raw(i as i32).unwrap()
            };
            let ground_weapon = self.ut(attacking_type).ground_weapon;
            let air_weapon = self.ut(attacking_type).air_weapon;
            if let Some(ground_weapon) = ground_weapon
                && (self.wt(ground_weapon).id as usize) < s.weapon_damage.len()
            {
                let w = self.wt(ground_weapon).id as usize;
                self.weapon_types[ground_weapon as usize].damage_amount = s.weapon_damage[w] as i32;
                self.weapon_types[ground_weapon as usize].damage_bonus =
                    s.weapon_bonus_damage[w] as i32;
            }
            if let Some(air_weapon) = air_weapon
                && (self.wt(air_weapon).id as usize) < s.weapon_damage.len()
            {
                let w = self.wt(air_weapon).id as usize;
                self.weapon_types[air_weapon as usize].damage_amount = s.weapon_damage[w] as i32;
                self.weapon_types[air_weapon as usize].damage_bonus =
                    s.weapon_bonus_damage[w] as i32;
            }
        }
    }

    fn chunk_upgrade_settings(&mut self, s: &UpgradeSettings) {
        for i in 0..s.uses_default.len() {
            if s.uses_default[i] != 0 {
                continue;
            }
            let upg = &mut self.upgrade_types[i];
            upg.mineral_cost_base = s.mineral_cost[i] as i32;
            upg.mineral_cost_factor = s.mineral_cost_factor[i] as i32;
            upg.gas_cost_base = s.gas_cost[i] as i32;
            upg.gas_cost_factor = s.gas_cost_factor[i] as i32;
            upg.time_cost_base = s.time_cost[i] as i32;
            upg.time_cost_factor = s.time_cost_factor[i] as i32;
        }
    }

    fn chunk_tech_settings(&mut self, s: &TechSettings) {
        for i in 0..s.uses_default.len() {
            if s.uses_default[i] != 0 {
                continue;
            }
            let tech = &mut self.tech_types[i];
            tech.mineral_cost = s.mineral_cost[i] as i32;
            tech.gas_cost = s.gas_cost[i] as i32;
            tech.research_time = s.build_time[i] as i32;
            tech.energy_cost = s.energy_cost[i] as i32;
        }
    }

    fn chunk_upgrade_restrictions(&mut self, s: &UpgradeRestrictions) {
        let count = s.count;
        for player in 0..12 {
            for upgrade in 0..count {
                let global = s.player_uses_global_default[player * count + upgrade] != 0;
                self.max_upgrade_levels[player][upgrade] = if global {
                    s.global_max_level[upgrade]
                } else {
                    s.player_max_level[player * count + upgrade]
                } as i32;
                self.upgrade_levels[player][upgrade] = if global {
                    s.global_cur_level[upgrade]
                } else {
                    s.player_cur_level[player * count + upgrade]
                } as i32;
            }
        }
    }

    fn chunk_tech_restrictions(&mut self, s: &TechRestrictions) {
        let count = s.count;
        for player in 0..12 {
            for tech in 0..count {
                let global = s.player_uses_global_default[player * count + tech] != 0;
                self.tech_available[player][tech] = (if global {
                    s.global_available[tech]
                } else {
                    s.player_available[player * count + tech]
                }) != 0;
                self.tech_researched[player][tech] = (if global {
                    s.global_researched[tech]
                } else {
                    s.player_researched[player * count + tech]
                }) != 0;
            }
        }
    }

    fn chunk_puni(&mut self, s: &UnitRestrictions) {
        for player in 0..12 {
            for unit in 0..228 {
                let global = s.player_uses_global_default[player * 228 + unit] != 0;
                self.unit_type_allowed[player][unit] = (if global {
                    s.global_available[unit]
                } else {
                    s.player_available[player * 228 + unit]
                }) != 0;
            }
        }
    }

    fn chunk_unit(
        &mut self,
        map: &Map,
        use_map_settings: bool,
        create_melee_units_for_player: &[bool; 12],
        create_no_units: bool,
    ) {
        for mu in map.units.iter() {
            let x = mu.x;
            let y = mu.y;
            let mut raw_unit_type = mu.unit_type;
            let valid_flags = mu.valid_flags as i32;
            let valid_properties = mu.valid_properties as i32;
            let mut owner = mu.owner;
            let hp_percent = mu.hp_percent;
            let shield_percent = mu.shield_percent;
            let energy_percent = mu.energy_percent;
            let resources = mu.resources;
            let flags = mu.flags as i32;
            let is_invalid = raw_unit_type == 0xffff;
            if is_invalid {
                raw_unit_type = 0;
                owner = 8;
            }

            if raw_unit_type as usize >= 228 {
                panic!("UNIT: invalid unit type {}", raw_unit_type);
            }
            let unit_type_id = UnitTypeId::from_raw(raw_unit_type as i32).unwrap();
            if owner as usize >= 12 {
                panic!("UNIT: invalid owner {}", owner);
            }

            let unit_type = unit_type_id;
            let type_id = self.ut(unit_type).id;

            if type_id == UnitTypeId::SpecialStartLocation {
                self.start_locations[owner as usize] = Xy::new(x, y);
                continue;
            }
            let should_create_units_for_this_player = if create_no_units {
                false
            } else if owner >= 8 {
                true
            } else {
                let controller = self.players[owner as usize].controller;
                controller == CONTROLLER_COMPUTER_GAME
                    || controller == CONTROLLER_OCCUPIED
                    || controller == CONTROLLER_RESCUE_PASSIVE
                    || controller == CONTROLLER_UNUSED_RESCUE_ACTIVE
                    || controller == CONTROLLER_NEUTRAL
            };
            let is_neutral_unit = owner == 11
                || self.unit_is_mineral_field(unit_type)
                || type_id == UnitTypeId::ResourceVespeneGeyser
                || self.unit_is_critter(unit_type);
            if !should_create_units_for_this_player {
                continue;
            }
            if !use_map_settings && !is_neutral_unit {
                continue;
            }
            if use_map_settings {
                if owner < 8
                    && create_melee_units_for_player[owner as usize]
                    && !self.ut(unit_type).group_flags & group_flags::NEUTRAL != 0
                {
                    continue;
                }
            }

            if is_invalid {
                self.lcg_rand(14);
                if self.is_in_map_bounds(Xy::new(x, y)) {
                    panic!("attempt to create invalid initial unit in valid map bounds");
                }
                continue;
            }

            // Remastered skips a unit that the map's decorations already created at the same place.
            // Seen on one map only (Lobotomy 2.81); whether 1.16 does the same is not checked.
            if self.version.format == ReplayFormat::Remastered
                && map.things.iter().any(|t| {
                    t.flags & 0x10 == 0
                        && t.id == raw_unit_type
                        && t.x == x
                        && t.y == y
                        && (use_map_settings || t.owner == 11)
                })
            {
                continue;
            }
            let u = self.create_initial_unit(unit_type, Xy::new(x, y), owner);

            if u.is_none() {
                continue;
            }

            if valid_properties & 0x2 != 0 {
                let u_type = self.units[u].unit_type;
                let hitpoints = self.ut(u_type).hitpoints.0 as i64;
                let tmp = (hitpoints * hp_percent as i64 / 100).max(1);
                self.set_unit_hp(u, Fp8(tmp as i32));
            }
            if valid_properties & 0x4 != 0 {
                let u_type = self.units[u].unit_type;
                let shield_points = self.ut(u_type).shield_points;
                self.set_unit_shield_points(u, Fp8::integer(shield_points * shield_percent / 100));
            }
            if valid_properties & 0x8 != 0 {
                let energy = self.unit_max_energy(u).mul_int(energy_percent).div_int(100);
                self.set_unit_energy(u, energy);
            }
            if valid_properties & 0x10 != 0 {
                self.set_unit_resources(u, resources);
            }

            if valid_flags & 8 != 0 && flags & 8 != 0 {
                self.make_unit_hallucination(u);
            }

            if valid_flags & 0x10 != 0 && flags & 0x10 != 0 {
                self.u_set_status_flag(u, unit_status::INVINCIBLE);
            }

            let u_type = self.units[u].unit_type;
            if self.unit_is(u_type, UnitTypeId::ZergBroodling) {
                self.set_default_remove_timer(u);
            }
        }

        let mut it = self.visible_units.first;
        while it.is_some() {
            let u = it;
            self.update_unit_sprite(u);
            it = self.unit_links[u].next;
        }
        self.update_psionic_matrix = true;
    }

    fn chunk_mrgn(&mut self, map: &Map) {
        for l in map.locations.iter() {
            self.locations.push(Location {
                area: Rect {
                    from: Xy::new(l.left, l.top),
                    to: Xy::new(l.right, l.bottom),
                },
                elevation_flags: l.elevation_flags,
            });
        }
    }

    /// The end of the TRIG handling. It walks all triggers, not only those just added, so every
    /// applied section appends the earlier triggers again.
    fn fill_running_triggers(&mut self) {
        for t in 0..self.triggers.len() {
            for i in 0..8 {
                if self.players[i].controller != CONTROLLER_OCCUPIED {
                    continue;
                }
                let trigger = &self.triggers[t];
                if !trigger.enabled[i]
                    && !trigger.enabled[(17 + self.players[i].force) as usize]
                    && !trigger.enabled[17]
                {
                    continue;
                }
                let flags = trigger.execution_flags;
                self.running_triggers[i].push(RunningTrigger {
                    action_flags: [0; 64],
                    trigger: t,
                    flags,
                    current_action_index: 0,
                });
            }
        }
    }

    fn apply_chunk(
        &mut self,
        tag: &[u8; 4],
        map: &Map,
        use_map_settings: bool,
        create_melee_units_for_player: &[bool; 12],
        create_no_units: bool,
    ) {
        // These sections only hold map strings or unused values, which the parser skips.
        if tag == b"STR " || tag == b"UPRP" {
            return;
        }
        if tag == b"MTXM" {
            self.chunk_mtxm(map);
        } else if tag == b"THG2" {
            self.chunk_thg2(map, use_map_settings);
        } else if tag == b"MASK" {
            self.chunk_mask(map);
        } else if tag == b"UNIT" {
            self.chunk_unit(
                map,
                use_map_settings,
                create_melee_units_for_player,
                create_no_units,
            );
        } else if tag == b"MRGN" {
            self.chunk_mrgn(map);
        } else if tag == b"TRIG" {
            // A repeated section lists all earlier triggers again, as the original does.
            for section in &map.trigger_sections {
                self.triggers.extend(section.iter().cloned());
                self.fill_running_triggers();
            }
        } else if tag == b"COLR" {
            let colors = map.colors.expect("COLR section is present");
            for i in 0..8 {
                self.players[i].color = colors[i];
            }
        } else {
            if !use_map_settings {
                panic!("wrong game mode");
            }
            if tag == b"UNIS" {
                for s in map.unit_settings_vanilla.iter() {
                    self.chunk_unit_settings(s);
                }
            } else if tag == b"UPGS" {
                for s in map.upgrade_settings_vanilla.iter() {
                    self.chunk_upgrade_settings(s);
                }
            } else if tag == b"TECS" {
                for s in map.tech_settings_vanilla.iter() {
                    self.chunk_tech_settings(s);
                }
            } else if tag == b"PUNI" {
                for s in map.unit_restrictions.iter() {
                    self.chunk_puni(s);
                }
            } else if tag == b"UPGR" {
                for s in map.upgrade_restrictions_vanilla.iter() {
                    self.chunk_upgrade_restrictions(s);
                }
            } else if tag == b"PTEC" {
                for s in map.tech_restrictions_vanilla.iter() {
                    self.chunk_tech_restrictions(s);
                }
            } else if tag == b"UNIx" {
                for s in map.unit_settings_broodwar.iter() {
                    self.chunk_unit_settings(s);
                }
            } else if tag == b"UPGx" {
                for s in map.upgrade_settings_broodwar.iter() {
                    self.chunk_upgrade_settings(s);
                }
            } else if tag == b"TECx" {
                for s in map.tech_settings_broodwar.iter() {
                    self.chunk_tech_settings(s);
                }
            } else if tag == b"PUPx" {
                for s in map.upgrade_restrictions_broodwar.iter() {
                    self.chunk_upgrade_restrictions(s);
                }
            } else if tag == b"PTEx" {
                for s in map.tech_restrictions_broodwar.iter() {
                    self.chunk_tech_restrictions(s);
                }
            } else {
                panic!(
                    "tag '{}' is missing a function",
                    String::from_utf8_lossy(tag)
                );
            }
        }
    }

    pub fn load_map(&mut self, map: &Map, setup: &MapSetup) {
        self.players = [Player::default(); 12];

        for tag in [
            b"VER ", b"DIM ", b"ERA ", b"OWNR", b"SIDE", b"STR ", b"SPRP", b"FORC", b"VCOD",
        ] {
            chunk_in_use(map, tag, true);
        }

        let version = map.version;

        self.map_tile_width = map.tile_width as usize;
        self.map_tile_height = map.tile_height as usize;
        self.map_width = self.map_tile_width * 32;
        self.map_height = self.map_tile_height * 32;
        self.map_walk_width = self.map_tile_width * 4;
        self.map_walk_height = self.map_tile_height * 4;

        self.tileset_index = map.tileset as usize;

        for i in 0..12 {
            self.players[i].controller = map.controllers[i];
        }
        for i in 0..12 {
            self.players[i].race = map.races[i];
        }

        for i in 0..12 {
            self.players[i].force = 0;
        }
        for i in 0..8 {
            self.players[i].force = map.player_forces[i];
        }
        self.force_flags = map.force_flags;

        self.reset();

        let mut use_map_settings = false;

        for i in 0..12 {
            self.shared_vision[i] = 1 << i;
            self.players[i].color = i as i32;
            if self.players[i].controller == CONTROLLER_RESCUE_PASSIVE
                || self.players[i].controller == CONTROLLER_NEUTRAL
            {
                for i2 in 0..12 {
                    self.alliances[i][i2] = 1;
                    self.alliances[i2][i] = 1;
                }
            }
            if !use_map_settings {
                if self.players[i].controller == CONTROLLER_OPEN
                    || self.players[i].controller == CONTROLLER_COMPUTER
                {
                    self.players[i].race = 5;
                }
            }
        }

        // The replay's setup step. The melee flags stay false unless this condition holds.
        let mut create_melee_units_for_player = [false; 12];
        for i in 0..12 {
            self.players[i].controller = setup.controllers[i];
            self.players[i].race = setup.races[i];
            self.players[i].force = setup.forces[i];
            if setup.victory_condition == 0 && setup.tournament_mode == 0 {
                if i >= 8 {
                    create_melee_units_for_player[i] = false;
                } else {
                    create_melee_units_for_player[i] = setup.create_melee_units_for_player[i];
                }
            }
        }
        self.lcg_rand_state = setup.random_seed;

        use_map_settings =
            setup.victory_condition == 0 && setup.tournament_mode == 0 && setup.starting_units == 0;

        let chunks: &[(&[u8; 4], bool)] = if version == 59 || version == 63 {
            if use_map_settings {
                &[
                    (b"STR ", true),
                    (b"MTXM", true),
                    (b"THG2", true),
                    (b"MASK", true),
                    (b"UNIS", true),
                    (b"UPGS", true),
                    (b"TECS", true),
                    (b"PUNI", true),
                    (b"UPGR", true),
                    (b"PTEC", true),
                    (b"UNIx", false),
                    (b"UPGx", false),
                    (b"TECx", false),
                    (b"PUPx", false),
                    (b"PTEx", false),
                    (b"UNIT", true),
                    (b"UPRP", true),
                    (b"MRGN", true),
                    (b"TRIG", true),
                ]
            } else {
                &[
                    (b"STR ", true),
                    (b"MTXM", true),
                    (b"THG2", true),
                    (b"UNIT", true),
                ]
            }
        } else if version == 205 || version == MAP_VERSION_REMASTERED {
            if use_map_settings {
                &[
                    (b"STR ", true),
                    (b"MTXM", true),
                    (b"THG2", true),
                    (b"MASK", true),
                    (b"UNIx", true),
                    (b"UPGx", true),
                    (b"TECx", true),
                    (b"PUNI", true),
                    (b"PUPx", true),
                    (b"PTEx", true),
                    (b"UNIT", true),
                    (b"UPRP", true),
                    (b"MRGN", true),
                    (b"TRIG", true),
                    (b"COLR", true),
                ]
            } else {
                &[
                    (b"STR ", true),
                    (b"MTXM", true),
                    (b"THG2", true),
                    (b"UNIT", true),
                    (b"COLR", true),
                ]
            }
        } else {
            panic!("unsupported map version {}", version);
        };

        for &(tag, required) in chunks {
            if chunk_in_use(map, tag, required) {
                self.apply_chunk(
                    tag,
                    map,
                    use_map_settings,
                    &create_melee_units_for_player,
                    setup.create_no_units,
                );
            }
        }

        if !use_map_settings {
            if setup.victory_condition == 1 {
                self.triggers.extend(setup.melee_triggers.iter().cloned());
                self.fill_running_triggers();
            }
        }

        for v in self.players.iter_mut() {
            v.initially_active = false;
        }
        let active_players: Vec<_> = self.active_players().into_iter().collect();
        for p in active_players {
            self.players[p as usize].initially_active = true;
        }

        let mut i = 8;
        while i != 0 {
            i -= 1;
            let controller = self.players[i].controller;
            let race = self.players[i].race;
            if controller != CONTROLLER_OCCUPIED && controller != CONTROLLER_COMPUTER_GAME {
                continue;
            }
            if (!use_map_settings || create_melee_units_for_player[i]) && !setup.create_no_units {
                let start_location = self.start_locations[i];
                self.create_starting_units(i as i32, start_location, race);
            }
        }
        if setup.resource_type == 1 {
            for i in 0..12 {
                self.current_minerals[i] = setup.starting_minerals;
                self.total_minerals_gathered[i] = setup.starting_minerals;
            }
        }
        for i in 0..12 {
            if self.players[i].controller != CONTROLLER_OCCUPIED {
                continue;
            }
            if self.players[i].force >= 1 && self.players[i].force <= 4 {
                // openbw only gave shared vision; the allies and allied-victory flags were unused.
                let flags = self.force_flags[(self.players[i].force - 1) as usize];
                if flags & 2 != 0 {
                    for i2 in 0..12 {
                        if i2 != i
                            && self.players[i2].controller == CONTROLLER_OCCUPIED
                            && self.players[i2].force == self.players[i].force
                        {
                            self.alliances[i][i2] = if flags & 4 != 0 { 2 } else { 1 };
                        }
                    }
                }
                if self.force_flags[(self.players[i].force - 1) as usize] & 8 != 0 {
                    for i2 in 0..12 {
                        if self.players[i2].controller != CONTROLLER_OCCUPIED {
                            continue;
                        }
                        if self.players[i2].force == self.players[i].force {
                            self.shared_vision[i] |= 1 << i2;
                        }
                    }
                }
            }
        }

        self.process_frame();
        self.process_frame();

        for i in 0..8 {
            self.players[i].color = setup.player_colors[i] as i32;
        }
    }
}
