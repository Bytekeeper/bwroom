use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::map::*;
use bw_types::rules::*;
use bw_types::{Rect, Xy};

#[derive(Clone, Debug)]
pub struct BringUnitCounters {
    pub unit_counts: Vec<Vec<i32>>,
    pub completed_unit_counts: Vec<Vec<i32>>,
    pub factory_counts: [i32; 12],
    pub building_counts: [i32; 12],
    pub non_building_counts: [i32; 12],
    pub completed_factory_counts: [i32; 12],
    pub completed_building_counts: [i32; 12],
    pub completed_non_building_counts: [i32; 12],
}

#[derive(Clone, Debug, Default)]
pub struct ExecuteTriggerStruct {
    pub victory_state: [i32; 12],
}

impl Sim {
    pub(crate) fn process_triggers(&mut self) {
        let timer_step = 42;

        for i in 0..12 {
            if !self.trigger_waiting[i] {
                continue;
            }
            let t = self.trigger_wait_timers[i];
            if t == -1 {
                continue;
            }
            if t < timer_step {
                self.trigger_wait_timers[i] = 0;
                self.trigger_waiting[i] = false;
                self.trigger_timer = 0;
            } else {
                self.trigger_wait_timers[i] -= timer_step;
            }
        }

        if self.trigger_timer != 0 {
            self.trigger_timer -= 1;
            return;
        }
        self.trigger_timer = 30;

        let mut ets = ExecuteTriggerStruct {
            victory_state: [0; 12],
        };

        let mut any_triggers_executed = false;
        // The active check runs per step as in the original, since a trigger can change a player's state.
        for i in 0..12i32 {
            if !self.player_slot_active(i) {
                continue;
            }
            // Nothing a trigger runs touches this player's list, so it can leave `self` for the walk.
            // A wait holds up all of the player's triggers, and the pass goes on with the trigger
            // that waited; openbw only held up other triggers that reached a wait.
            if self.trigger_waiting[i as usize] {
                continue;
            }
            let resume = std::mem::take(&mut self.trigger_resume[i as usize]);
            let mut running_triggers = std::mem::take(&mut self.running_triggers[i as usize]);
            for (k, rt) in running_triggers.iter_mut().enumerate().skip(resume) {
                if rt.flags & 8 != 0 {
                    continue;
                }
                let mut execute_now = true;
                if !rt.flags & 1 != 0 {
                    for c in self.triggers[rt.trigger].conditions.iter() {
                        if c.kind == 0 {
                            break;
                        }
                        if !self.test_trigger_condition(c, i) {
                            execute_now = false;
                            break;
                        }
                    }
                }
                if execute_now {
                    // A running trigger goes on after its wait; openbw started it again from the
                    // first action, so a trigger with two waits never finished.
                    if rt.flags & 1 == 0 {
                        rt.current_action_index = 0;
                    }
                    let t = rt.trigger;
                    self.execute_trigger(&mut ets, i, rt, t);
                    any_triggers_executed = true;
                    if self.trigger_waiting[i as usize] {
                        self.trigger_resume[i as usize] = k;
                        break;
                    }
                }
            }
            self.running_triggers[i as usize] = running_triggers;
        }

        if any_triggers_executed {
            let mut winners = 0;
            for p in 0..12i32 {
                if !self.player_slot_active(p) {
                    continue;
                }
                if self.player_won(p) {
                    winners += 1;
                }
            }
            if winners != 0 {
                for p in 0..12i32 {
                    if !self.player_slot_active(p) {
                        continue;
                    }
                    if ets.victory_state[p as usize] == 0 {
                        ets.victory_state[p as usize] = 2;
                    }
                }
                let mut initially_active_count = 0;
                for v in self.players.iter() {
                    if v.initially_active {
                        initially_active_count += 1;
                    }
                }
                if winners == initially_active_count {
                    for (index, v) in self.players.iter().enumerate() {
                        if v.initially_active {
                            ets.victory_state[index] = 5;
                        }
                    }
                }
            }
            for i in 0..8i32 {
                let s = ets.victory_state[i as usize];
                if s != self.players[i as usize].victory_state {
                    self.players[i as usize].victory_state = s;
                    if s == 2 {
                        self.remove_player(i);
                    }
                }
                if s != 0 && s != 4 {
                    self.running_triggers[i as usize].clear();
                }
            }
        }
    }

    pub(crate) fn trigger_players(
        &self,
        owner: i32,
        player: i32,
    ) -> impl Iterator<Item = i32> + '_ {
        (0..12).filter(move |&n| self.trigger_players_pred(owner, player, n))
    }

    /// `count_obj` is the C++ template argument: `None` counts the live game state, `Some` the given counters.
    pub(crate) fn trigger_command_count(
        &self,
        count_obj: Option<&BringUnitCounters>,
        owner: i32,
        player: i32,
        unit_id: i32,
        completed_units: bool,
    ) -> i32 {
        let (
            unit_counts,
            completed_unit_counts,
            factory_counts,
            building_counts,
            non_building_counts,
            completed_factory_counts,
            completed_building_counts,
            completed_non_building_counts,
        ) = match count_obj {
            Some(c) => (
                &c.unit_counts,
                &c.completed_unit_counts,
                &c.factory_counts,
                &c.building_counts,
                &c.non_building_counts,
                &c.completed_factory_counts,
                &c.completed_building_counts,
                &c.completed_non_building_counts,
            ),
            None => (
                &self.unit_counts,
                &self.completed_unit_counts,
                &self.factory_counts,
                &self.building_counts,
                &self.non_building_counts,
                &self.completed_factory_counts,
                &self.completed_building_counts,
                &self.completed_non_building_counts,
            ),
        };
        let mut r = 0;
        for p in self.trigger_players(owner, player) {
            let p = p as usize;
            if completed_units {
                if unit_id == 229 {
                    r += completed_non_building_counts[p] + completed_building_counts[p];
                } else if unit_id == 230 {
                    r += completed_non_building_counts[p];
                } else if unit_id == 231 {
                    r += completed_building_counts[p];
                } else if unit_id == 232 {
                    r += completed_factory_counts[p];
                } else {
                    r += completed_unit_counts[p][unit_id as usize];
                }
            } else {
                if unit_id == 229 {
                    r += non_building_counts[p] + building_counts[p];
                } else if unit_id == 230 {
                    r += non_building_counts[p];
                } else if unit_id == 231 {
                    r += building_counts[p];
                } else if unit_id == 232 {
                    r += factory_counts[p];
                }
                // openbw reads `owner` here where the other branches read `p`; the game state depends on it.
                else {
                    r += unit_counts[owner as usize][unit_id as usize];
                }
            }
        }
        r
    }

    fn find_units_in(&self, area: Rect) -> Vec<UnitId> {
        let mut units = Vec::new();
        let mut f = self.finder_begin(area, true);
        loop {
            let u = self.finder_next(&mut f);
            if u.is_none() {
                break;
            }
            units.push(u);
        }
        self.finder_end(f);
        units
    }

    /// Sums a per-player, per-unit-type counter such as kills or deaths.
    fn trigger_type_count(
        &self,
        counts: &[[i32; 228]; 12],
        owner: i32,
        player: i32,
        unit_id: i32,
    ) -> i32 {
        if unit_id > 232 {
            panic!("a trigger reads game memory outside the counters (EUD), unit {unit_id}");
        }
        let mut r = 0i32;
        for p in self.trigger_players(owner, player) {
            for (t, &n) in counts[p as usize].iter().enumerate() {
                let flags = self.unit_types[t].group_flags;
                let counted = match unit_id {
                    229 => flags & (group_flags::MEN | group_flags::BUILDING) != 0,
                    230 => flags & group_flags::MEN != 0,
                    231 => flags & group_flags::BUILDING != 0,
                    232 => flags & group_flags::FACTORY != 0,
                    _ => t as i32 == unit_id,
                };
                if counted {
                    r = r.wrapping_add(n);
                }
            }
        }
        r
    }

    pub(crate) fn trigger_count_comparison(&self, c: &TriggerCondition, count: i32) -> bool {
        if c.num_n == 0 {
            count >= c.count_n
        } else if c.num_n == 1 {
            count <= c.count_n
        // The map format stores "exactly" as 10; openbw tests 2, so it never matched.
        } else if c.num_n == 10 {
            count == c.count_n
        } else {
            false
        }
    }

    pub(crate) fn trigger_bring_count(&self, loc: &Location) -> BringUnitCounters {
        let mut r = BringUnitCounters {
            unit_counts: vec![vec![0; 228]; 12],
            completed_unit_counts: vec![vec![0; 228]; 12],
            factory_counts: [0; 12],
            building_counts: [0; 12],
            non_building_counts: [0; 12],
            completed_factory_counts: [0; 12],
            completed_building_counts: [0; 12],
            completed_non_building_counts: [0; 12],
        };
        fn add_completed(sim: &Sim, r: &mut BringUnitCounters, u: UnitId) {
            let owner = sim.units[u].owner as usize;
            let ut = sim.units[u].unit_type;
            r.completed_unit_counts[owner][ut as usize] += 1;
            if sim.unit_provides_space(u) {
                for i in 0..sim.units[u].loaded_units.len() {
                    let n = sim.get_unit(sim.units[u].loaded_units[i]);
                    if n.is_none() {
                        continue;
                    }
                    add_completed(sim, r, n);
                }
            }
            if sim.unit_is_carrier(ut) {
                r.completed_unit_counts[owner][UnitTypeId::ProtossInterceptor as usize] +=
                    sim.units[u].carrier_inside_count as i32;
            } else if sim.unit_is_reaver(ut) {
                r.completed_unit_counts[owner][UnitTypeId::ProtossReaver as usize] +=
                    sim.units[u].carrier_inside_count as i32;
            }
            if sim.ut_worker(ut) && sim.units[u].worker_powerup.is_some() {
                let powerup = sim.units[u].worker_powerup;
                let powerup_type = sim.units[powerup].unit_type;
                if sim.unit_is(powerup_type, UnitTypeId::PowerupFlag) {
                    add_completed(sim, r, powerup);
                } else {
                    r.completed_unit_counts[owner][powerup_type as usize] += 1;
                }
            }
            if sim.unit_is(ut, UnitTypeId::TerranNuclearSilo) && sim.units[u].silo_ready {
                r.completed_unit_counts[owner][UnitTypeId::TerranNuclearMissile as usize] += 1;
            }
            let flags = sim.ut(ut).group_flags;
            if flags & group_flags::FACTORY != 0 {
                r.completed_factory_counts[owner] += 1;
            }
            if flags & group_flags::MEN != 0 {
                r.completed_non_building_counts[owner] += 1;
            } else if flags & group_flags::BUILDING != 0 {
                r.completed_building_counts[owner] += 1;
            }
        }
        let mut f = self.finder_begin(loc.area, true);
        loop {
            let u = self.finder_next(&mut f);
            if u.is_none() {
                break;
            }
            let ut = self.units[u].unit_type;
            if self.ut_turret(ut) {
                continue;
            }
            if !self.unit_is_at_elevation_flags(u, loc.elevation_flags) {
                continue;
            }

            let owner = self.units[u].owner as usize;
            r.unit_counts[owner][ut as usize] += 1;
            let flags = self.ut(ut).group_flags;
            if flags & group_flags::FACTORY != 0 {
                r.factory_counts[owner] += 1;
            }
            if flags & group_flags::MEN != 0 {
                r.non_building_counts[owner] += 1;
            } else if flags & group_flags::BUILDING != 0 {
                r.building_counts[owner] += 1;
            } else if self.unit_is_egg(ut) {
                r.non_building_counts[owner] += 1;
            }

            if self.u_completed(u) {
                add_completed(self, &mut r, u);
            }
        }
        self.finder_end(f);
        r
    }

    pub(crate) fn trigger_opponent_count(&self, owner: i32, player: i32) -> i32 {
        let mut r = 0;
        for p in self.trigger_players(owner, player) {
            r += self.trigger_players(p, 26).count() as i32;
        }
        r
    }

    pub(crate) fn test_trigger_condition(&self, c: &TriggerCondition, owner: i32) -> bool {
        match c.kind {
            2 => self.trigger_count_comparison(
                c,
                self.trigger_command_count(None, owner, c.group, c.unit_id, c.num_n != 1),
            ),
            3 => {
                let counters = self.trigger_bring_count(&self.locations[(c.location - 1) as usize]);
                self.trigger_count_comparison(
                    c,
                    self.trigger_command_count(
                        Some(&counters),
                        owner,
                        c.group,
                        c.unit_id,
                        c.num_n != 1,
                    ),
                )
            }
            // The game counts elapsed time in seconds of 16 frames; openbw compares frames.
            12 => self.trigger_count_comparison(c, self.current_frame / 16),
            14 => self.trigger_count_comparison(c, self.trigger_opponent_count(owner, c.group)),
            4 => {
                let mut sum = 0i32;
                for p in self.trigger_players(owner, c.group) {
                    let p = p as usize;
                    if c.extra_n == 0 || c.extra_n == 2 {
                        sum = sum.wrapping_add(self.current_minerals[p]);
                    }
                    if c.extra_n == 1 || c.extra_n == 2 {
                        sum = sum.wrapping_add(self.current_gas[p]);
                    }
                }
                self.trigger_count_comparison(c, sum)
            }
            5 => self.trigger_count_comparison(
                c,
                self.trigger_type_count(&self.unit_kills, owner, c.group, c.unit_id),
            ),
            11 => self.switches[c.extra_n as usize] == (c.num_n == 2),
            15 => self.trigger_count_comparison(
                c,
                self.trigger_type_count(&self.unit_deaths, owner, c.group, c.unit_id),
            ),
            22 => true,
            23 => false,
            _ => panic!("unknown trigger condition {}", c.kind),
        }
    }

    pub(crate) fn trigger_create_unit(
        &mut self,
        unit_type: UnitTypeId,
        pos: Xy,
        owner: i32,
    ) -> UnitId {
        let mut pos = pos;
        if !self.ut(unit_type).staredit_availability_flags & 2 != 0 {
            return UnitId::NONE;
        }
        pos = self.restrict_unit_pos_to_bounds(pos, unit_type, self.map_bounds());
        if self.ut_building(unit_type) {
            let ps = self.ut(unit_type).placement_size;
            let half = Xy::new(ps.x / 2, ps.y / 2);
            let top_left = self.restrict_pos_to_map_bounds(pos - half);
            pos = Xy::new(top_left.x / 32 * 32, top_left.y / 32 * 32) + half;
            if !self.can_place_building(UnitId::NONE, owner, unit_type, pos, true, false) {
                return UnitId::NONE;
            }
        }
        let u = self.create_unit(unit_type, pos, owner);
        if u.is_none() {
            self.display_last_error_for_player(owner);
            return UnitId::NONE;
        }
        let spreads_creep = self.unit_type_spreads_creep(self.units[u].unit_type, true);
        if spreads_creep {
            let position = self.sprites[self.units[u].sprite].position;
            self.set_creep_building_tiles(self.units[u].unit_type, position);
            self.add_creep_provider(u);
        } else if self.ut_requires_creep(self.units[u].unit_type) {
            let position = self.sprites[self.units[u].sprite].position;
            self.spread_creep_completely(self.units[u].unit_type, position);
            self.add_creep_provider(u);
        }

        self.finish_building_unit(u);
        if !self.place_completed_unit(u) {
            self.kill_unit(u);
            return UnitId::NONE;
        }
        self.complete_unit(u);

        if spreads_creep {
            self.add_creep_provider(u);
        }
        if self.ut_addon(self.units[u].unit_type) {
            self.set_unit_owner(u, 11, false);
        }
        if self.u_grounded_building(u) && self.unit_race(self.units[u].unit_type) == RACE_TERRAN {
            self.find_and_connect_addon(u);
        }
        self.update_psionic_matrix = true;
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ResourceVespeneGeyser)
            || self.unit_is_refinery(self.units[u].unit_type)
        {
            self.set_unit_resources(u, 5000);
        } else if self.unit_is_mineral_field(self.units[u].unit_type) {
            self.set_unit_resources(u, 1500);
        }
        u
    }

    pub(crate) fn trigger_players_pred(&self, owner: i32, player: i32, n: i32) -> bool {
        if !self.player_slot_active(n) {
            return false;
        }
        if player < 12 {
            return n == player;
        }
        let o = owner as usize;
        let m = n as usize;
        match player {
            12 => false,
            13 => n == owner,
            14 => owner != n && self.alliances[o][m] == 0,
            15 => owner != n && self.alliances[o][m] == 2,
            16 => owner != n && self.alliances[o][m] == 1,
            17 => true,
            18 => n < 8 && self.players[m].force == 1,
            19 => n < 8 && self.players[m].force == 2,
            20 => n < 8 && self.players[m].force == 3,
            21 => n < 8 && self.players[m].force == 4,
            26 => owner != n && (self.alliances[o][m] != 2 || self.alliances[m][o] != 2),
            _ => false,
        }
    }

    pub(crate) fn unit_is_at_elevation_flags(&self, u: UnitId, elevation_flags: i32) -> bool {
        let ground_height = self.get_ground_height_at(self.sprites[self.units[u].sprite].position);
        // A set bit leaves out that elevation: bits 0-2 for ground, 3-5 for air. openbw had them
        // the other way round.
        if !self.u_flying(u) {
            if ground_height == 0 {
                return (elevation_flags & 1) == 0;
            }
            if ground_height == 1 {
                return (elevation_flags & 2) == 0;
            }
            if ground_height == 2 {
                return (elevation_flags & 4) == 0;
            }
        } else {
            if ground_height == 0 {
                return (elevation_flags & 8) == 0;
            }
            if ground_height == 1 {
                return (elevation_flags & 0x10) == 0;
            }
            if ground_height == 2 {
                return (elevation_flags & 0x20) == 0;
            }
        }
        true
    }

    pub(crate) fn trigger_unit_pred(&self, owner: i32, u: UnitId, player: i32, uid: i32) -> bool {
        if self.unit_provides_space(u) {
            for i in 0..self.units[u].loaded_units.len() {
                let n = self.get_unit(self.units[u].loaded_units[i]);
                if n.is_none() {
                    continue;
                }
                if self.trigger_unit_pred(owner, n, player, uid) {
                    return true;
                }
            }
        }
        let ut = self.units[u].unit_type;
        if self.ut_worker(ut) && self.units[u].worker_powerup.is_some() {
            if self.trigger_unit_pred(owner, self.units[u].worker_powerup, player, uid) {
                return true;
            }
        }

        if self.unit_dying(u) {
            return false;
        }
        if self.ut_powerup(ut) {
            panic!("trigger_unit_pred: powerup");
        }
        if !self.trigger_players_pred(owner, player, self.units[u].owner) {
            return false;
        }
        let flags = self.ut(ut).group_flags;
        if uid == 229 {
            return true;
        } else if uid == 230 {
            if flags & group_flags::MEN != 0 {
                return true;
            }
        } else if uid == 231 {
            if flags & group_flags::BUILDING != 0 {
                return true;
            }
        } else if uid == 232 {
            if flags & group_flags::FACTORY != 0 {
                return true;
            }
        } else {
            if ut as i32 == uid {
                return true;
            }
        }
        false
    }

    pub(crate) fn trigger_find_unit(
        &mut self,
        owner: i32,
        loc: &Location,
        player: i32,
        unit_id: i32,
    ) -> UnitId {
        let mut f = self.finder_begin(loc.area, true);
        loop {
            let u = self.finder_next(&mut f);
            if u.is_none() {
                break;
            }
            if !self.unit_is_at_elevation_flags(u, loc.elevation_flags) {
                continue;
            }
            if self.trigger_unit_pred(owner, u, player, unit_id) {
                self.finder_end(f);
                return u;
            }
        }
        self.finder_end(f);
        UnitId::NONE
    }

    /// `ra` is the action's index: the C++ `ra.flags` is `rt.action_flags[ra]`.
    pub(crate) fn execute_trigger_action(
        &mut self,
        ets: &mut ExecuteTriggerStruct,
        owner: i32,
        rt: &mut RunningTrigger,
        ra: usize,
        a: &TriggerAction,
    ) -> bool {
        let o = owner as usize;
        match a.kind {
            1 => {
                if self.players[o].controller == CONTROLLER_OCCUPIED
                    || self.players[o].controller == CONTROLLER_COMPUTER_GAME
                {
                    ets.victory_state[o] = 3;
                }
                true
            }
            2 => {
                if self.players[o].controller == CONTROLLER_OCCUPIED
                    || self.players[o].controller == CONTROLLER_COMPUTER_GAME
                {
                    ets.victory_state[o] = 2;
                }
                true
            }
            3 => {
                rt.flags |= 4;
                true
            }
            4 => {
                if self.trigger_waiting[o] {
                    return false;
                }
                if rt.action_flags[ra] & 1 != 0 {
                    rt.action_flags[ra] &= !1;
                    return true;
                }
                if rt.flags & 0x10 != 0 {
                    return true;
                }
                self.trigger_waiting[o] = true;
                self.trigger_wait_timers[o] = a.time_n;
                rt.action_flags[ra] |= 1;
                false
            }
            15 => {
                match a.group2_n {
                    0x3069562b => self.shared_vision[0] |= 1u32 << owner,
                    0x3169562b => self.shared_vision[1] |= 1u32 << owner,
                    0x3269562b => self.shared_vision[2] |= 1u32 << owner,
                    0x3369562b => self.shared_vision[3] |= 1u32 << owner,
                    0x3469562b => self.shared_vision[4] |= 1u32 << owner,
                    0x3569562b => self.shared_vision[5] |= 1u32 << owner,
                    0x3669562b => self.shared_vision[6] |= 1u32 << owner,
                    0x3769562b => self.shared_vision[7] |= 1u32 << owner,
                    _ => panic!("unknown ai script"),
                }
                true
            }
            22 => {
                for p in 0..12 {
                    if !self.trigger_players_pred(owner, a.group_n, p) {
                        continue;
                    }
                    let uid = a.extra_n;
                    let mut it = self.player_units[p as usize].first;
                    while it.is_some() {
                        // The C++ iterator steps before the body runs, so the next unit is read here.
                        let u = it;
                        it = self.player_unit_links[u].next;
                        let ut = self.units[u].unit_type;
                        if self.ut_turret(ut) {
                            continue;
                        }
                        if self.unit_dying(u) {
                            continue;
                        }
                        if self.ut_powerup(ut) {
                            panic!("trigger kill unit fixme: powerup");
                        }
                        if self.units[u].owner != p {
                            continue;
                        }
                        let flags = self.ut(ut).group_flags;
                        if uid == 229 {
                            self.kill_unit(u);
                        } else if uid == 230 {
                            if flags & group_flags::MEN != 0 {
                                self.kill_unit(u);
                            }
                        } else if uid == 231 {
                            if flags & group_flags::BUILDING != 0 {
                                self.kill_unit(u);
                            }
                        } else if uid == 232 {
                            if flags & group_flags::FACTORY != 0 {
                                self.kill_unit(u);
                            }
                        } else {
                            if ut as i32 == uid {
                                self.kill_unit(u);
                            }
                        }
                    }
                }
                true
            }
            24 => {
                for p in 0..12 {
                    if !self.trigger_players_pred(owner, a.group_n, p) {
                        continue;
                    }
                    let uid = a.extra_n;
                    let mut it = self.player_units[p as usize].first;
                    while it.is_some() {
                        // The C++ iterator steps before the body runs, so the next unit is read here.
                        let u = it;
                        it = self.player_unit_links[u].next;
                        let ut = self.units[u].unit_type;
                        if self.ut_turret(ut) {
                            continue;
                        }
                        if self.unit_dying(u) {
                            continue;
                        }
                        if self.ut_powerup(ut) {
                            panic!("trigger kill unit fixme: powerup");
                        }
                        if self.units[u].owner != p {
                            continue;
                        }
                        let flags = self.ut(ut).group_flags;
                        let mut ok = false;
                        if uid == 229 {
                            ok = true;
                        } else if uid == 230 {
                            if flags & group_flags::MEN != 0 {
                                ok = true;
                            }
                        } else if uid == 231 {
                            if flags & group_flags::BUILDING != 0 {
                                ok = true;
                            }
                        } else if uid == 232 {
                            if flags & group_flags::FACTORY != 0 {
                                ok = true;
                            }
                        } else {
                            if ut as i32 == uid {
                                ok = true;
                            }
                        }
                        if !ok {
                            continue;
                        }
                        self.hide_unit(u, true);
                        self.kill_unit(u);
                    }
                }
                true
            }
            25 => {
                let uid = a.extra_n;
                fn proc_unit(sim: &mut Sim, owner: i32, a: &TriggerAction, uid: i32, u: UnitId) {
                    let elevation_flags = sim.locations[(a.location - 1) as usize].elevation_flags;
                    if !sim.unit_is_at_elevation_flags(u, elevation_flags) {
                        return;
                    }

                    if sim.unit_provides_space(u) {
                        for i in 0..sim.units[u].loaded_units.len() {
                            let n = sim.get_unit(sim.units[u].loaded_units[i]);
                            if n.is_none() {
                                continue;
                            }
                            proc_unit(sim, owner, a, uid, n);
                        }
                    }
                    if sim.ut_worker(sim.units[u].unit_type)
                        && sim.units[u].worker_powerup.is_some()
                    {
                        let powerup = sim.units[u].worker_powerup;
                        proc_unit(sim, owner, a, uid, powerup);
                    }

                    let ut = sim.units[u].unit_type;
                    if sim.ut_turret(ut) {
                        return;
                    }
                    if sim.unit_dying(u) {
                        return;
                    }
                    if sim.ut_powerup(ut) {
                        panic!("trigger remove unit fixme: powerup");
                    }
                    if !sim.trigger_players_pred(owner, a.group_n, sim.units[u].owner) {
                        return;
                    }
                    let flags = sim.ut(ut).group_flags;
                    let mut ok = false;
                    if uid == 229 {
                        ok = true;
                    } else if uid == 230 {
                        if flags & group_flags::MEN != 0 {
                            ok = true;
                        }
                    } else if uid == 231 {
                        if flags & group_flags::BUILDING != 0 {
                            ok = true;
                        }
                    } else if uid == 232 {
                        if flags & group_flags::FACTORY != 0 {
                            ok = true;
                        }
                    } else {
                        if ut as i32 == uid {
                            ok = true;
                        }
                    }
                    if !ok {
                        return;
                    }
                    sim.hide_unit(u, true);
                    sim.kill_unit(u);
                }
                // openbw collects the units first; removing them changes the unit search.
                for u in self.find_units_in(self.locations[(a.location - 1) as usize].area) {
                    proc_unit(self, owner, a, uid, u);
                }
                true
            }
            26 => {
                for p in 0..12 {
                    if !self.trigger_players_pred(owner, a.group_n, p) {
                        continue;
                    }
                    if p >= 8 {
                        continue;
                    }
                    let q = p as usize;
                    if a.num_n == 7 {
                        if a.extra_n == 0 || a.extra_n == 2 {
                            self.current_minerals[q] = a.group2_n;
                            self.total_minerals_gathered[q] = a.group2_n;
                        }
                        if a.extra_n == 1 || a.extra_n == 2 {
                            self.current_gas[q] = a.group2_n;
                            self.total_gas_gathered[q] = a.group2_n;
                        }
                    } else if a.num_n == 8 {
                        if a.extra_n == 0 || a.extra_n == 2 {
                            self.current_minerals[q] =
                                self.current_minerals[q].wrapping_add(a.group2_n);
                            self.total_minerals_gathered[q] =
                                self.total_minerals_gathered[q].wrapping_add(a.group2_n);
                        }
                        if a.extra_n == 1 || a.extra_n == 2 {
                            self.current_gas[q] = self.current_gas[q].wrapping_add(a.group2_n);
                            self.total_gas_gathered[q] =
                                self.total_gas_gathered[q].wrapping_add(a.group2_n);
                        }
                    // openbw tests 8 here a second time, so its subtract never runs; the game's is 9.
                    } else if a.num_n == 9 {
                        if a.extra_n == 0 || a.extra_n == 2 {
                            if self.current_minerals[q] < a.group2_n {
                                self.current_minerals[q] = 0;
                            } else {
                                self.current_minerals[q] =
                                    self.current_minerals[q].wrapping_sub(a.group2_n);
                            }
                        }
                        if a.extra_n == 1 || a.extra_n == 2 {
                            if self.current_gas[q] < a.group2_n {
                                self.current_gas[q] = 0;
                            } else {
                                self.current_gas[q] = self.current_gas[q].wrapping_sub(a.group2_n);
                            }
                        }
                    }
                }
                true
            }
            38 => {
                let loc = self.locations[(a.location - 1) as usize];
                let center = loc.area.from + loc.area.to;
                let center = Xy::new(center.x / 2, center.y / 2);
                let mut pos = center;
                let u = self.trigger_find_unit(owner, &loc, a.group_n, a.extra_n);
                if u.is_some() {
                    pos = self.sprites[self.units[u].sprite].position;
                }
                let target_index = (a.group2_n - 1) as usize;
                let target_area = self.locations[target_index].area;
                let diff = pos - center;
                let mut from = target_area.from + diff;
                let mut to = target_area.to + diff;
                if from.x < 0 {
                    to.x -= from.x;
                    from.x = 0;
                }
                if from.y < 0 {
                    to.y -= from.y;
                    from.y = 0;
                }
                if to.x >= self.map_width as i32 {
                    from.x += self.map_width as i32 - 1 - to.x;
                    to.x = self.map_width as i32 - 1;
                }
                if to.y >= self.map_height as i32 {
                    from.y += self.map_height as i32 - 1 - to.y;
                    to.y = self.map_height as i32 - 1;
                }
                self.locations[target_index].area.from = from;
                self.locations[target_index].area.to = to;
                true
            }
            44 => {
                for n in 0..12 {
                    if !self.trigger_players_pred(owner, a.group_n, n) {
                        continue;
                    }
                    let mut p = n;
                    if a.extra_n as usize >= 228 {
                        panic!("invalid unit id {}", a.extra_n as usize);
                    }
                    let ut = UnitTypeId::from_raw(a.extra_n)
                        .unwrap_or_else(|| panic!("invalid unit id {}", a.extra_n));
                    if self.unit_is_mineral_field(ut)
                        || self.unit_is(ut, UnitTypeId::ResourceVespeneGeyser)
                    {
                        p = 11;
                    }
                    let loc = self.locations[(a.location - 1) as usize];
                    let sum = loc.area.from + loc.area.to;
                    let pos = Xy::new(sum.x / 2, sum.y / 2);
                    let mut i = 0;
                    while i != a.num_n {
                        self.trigger_create_unit(ut, pos, p);
                        i = i.wrapping_add(1);
                    }
                }
                true
            }
            46 => {
                let mut f = self.finder_begin(self.locations[(a.location - 1) as usize].area, true);
                loop {
                    let u = self.finder_next(&mut f);
                    if u.is_none() {
                        break;
                    }
                    if !self.trigger_players_pred(owner, a.group_n, self.units[u].owner) {
                        continue;
                    }
                    if !self.unit_is_at_elevation_flags(
                        u,
                        self.locations[(a.location - 1) as usize].elevation_flags,
                    ) {
                        continue;
                    }
                    let ut = self.units[u].unit_type;
                    if self.ut_building(ut) {
                        if self.units[u].order_type == OrderId::BuildingLand
                            || self.units[u].order_type == OrderId::BuildingLiftoff
                        {
                            continue;
                        }
                    }
                    if !self.u_can_move(u) {
                        continue;
                    }
                    if self.unit_is(ut, UnitTypeId::TerranNuclearMissile) {
                        continue;
                    }
                    if self.unit_is_fighter(ut) {
                        continue;
                    }
                    if self.unit_is_rescuable(u) {
                        continue;
                    }
                    let flags = self.ut(ut).group_flags;
                    let ok;
                    if a.extra_n == 229 {
                        ok = true;
                    } else if a.extra_n == 230 {
                        ok = (flags & group_flags::MEN) != 0;
                    } else if a.extra_n == 231 {
                        ok = (flags & group_flags::BUILDING) != 0;
                    } else if a.extra_n == 232 {
                        ok = (flags & group_flags::FACTORY) != 0;
                    } else {
                        ok = ut as i32 == a.extra_n;
                    }
                    if !ok {
                        continue;
                    }
                    let mut order = OrderId::Nothing;
                    if a.num_n == 0 {
                        order = OrderId::Move;
                    } else if a.num_n == 1 {
                        order = OrderId::Patrol;
                    } else if a.num_n == 2 {
                        order = OrderId::AttackMove;
                    }
                    let target_area = self.locations[(a.group2_n - 1) as usize].area;
                    let sum = target_area.from + target_area.to;
                    let target_pos = Xy::new(sum.x / 2, sum.y / 2);
                    if self.u_burrowed(u) {
                        self.unburrow_unit(u);
                        self.set_queued_order(
                            u,
                            false,
                            order,
                            OrderTarget {
                                position: target_pos,
                                unit: UnitId::NONE,
                                unit_type: None,
                            },
                        );
                    } else {
                        if !self.unit_can_receive_order(u, order, self.units[u].owner) {
                            continue;
                        }
                        self.set_unit_order_at(u, order, target_pos);
                    }
                }
                self.finder_end(f);
                true
            }
            52 => {
                let mut f = self.finder_begin(self.locations[(a.location - 1) as usize].area, true);
                loop {
                    let u = self.finder_next(&mut f);
                    if u.is_none() {
                        break;
                    }
                    if !self.trigger_players_pred(owner, a.group_n, self.units[u].owner) {
                        continue;
                    }
                    if !self.unit_is_at_elevation_flags(
                        u,
                        self.locations[(a.location - 1) as usize].elevation_flags,
                    ) {
                        continue;
                    }
                    self.set_unit_resources(u, a.group2_n);
                }
                self.finder_end(f);
                true
            }
            13 => {
                let i = a.group2_n as usize;
                match a.num_n {
                    4 => self.switches[i] = true,
                    5 => self.switches[i] = false,
                    6 => self.switches[i] = !self.switches[i],
                    11 => self.switches[i] = self.lcg_rand(28) & 1 != 0,
                    n => panic!("unknown switch action {n}"),
                }
                true
            }
            23 => {
                let uid = a.extra_n;
                let elevation_flags = self.locations[(a.location - 1) as usize].elevation_flags;
                for u in self.find_units_in(self.locations[(a.location - 1) as usize].area) {
                    let ut = self.units[u].unit_type;
                    if !self.unit_is_at_elevation_flags(u, elevation_flags)
                        || self.ut_turret(ut)
                        || self.unit_dying(u)
                        || !self.trigger_players_pred(owner, a.group_n, self.units[u].owner)
                    {
                        continue;
                    }
                    if self.ut_powerup(ut) {
                        panic!("trigger kill unit at location fixme: powerup");
                    }
                    let flags = self.ut(ut).group_flags;
                    let ok = match uid {
                        229 => true,
                        230 => flags & group_flags::MEN != 0,
                        231 => flags & group_flags::BUILDING != 0,
                        232 => flags & group_flags::FACTORY != 0,
                        _ => ut as i32 == uid,
                    };
                    if ok {
                        self.kill_unit(u);
                    }
                }
                true
            }
            45 => {
                let t = a.extra_n as usize;
                if t >= 228 {
                    panic!("a trigger writes game memory outside the counters (EUD), unit {t}");
                }
                for p in 0..12 {
                    if !self.trigger_players_pred(owner, a.group_n, p) {
                        continue;
                    }
                    let n = &mut self.unit_deaths[p as usize][t];
                    match a.num_n {
                        7 => *n = a.group2_n,
                        8 => *n = n.wrapping_add(a.group2_n),
                        9 => *n = if *n < a.group2_n { 0 } else { *n - a.group2_n },
                        m => panic!("unknown set deaths modifier {m}"),
                    }
                }
                true
            }
            57 => {
                let mut alliances = self.alliances[o];
                for p in 0..12 {
                    if p != owner && self.trigger_players_pred(owner, a.group_n, p) {
                        alliances[p as usize] = a.extra_n;
                    }
                }
                self.action_set_alliances(owner, alliances)
            }
            // These only show, play or point at something.
            8 | 9 | 10 | 12 | 17..=21 | 28..=37 | 40 | 47 => true,
            _ => panic!("unknown trigger action {}", a.kind),
        }
    }

    /// `t` is the index of the trigger in `self.triggers`. The caller has to lift `rt` out of
    /// `self.running_triggers` for this call and put it back afterwards.
    pub(crate) fn execute_trigger(
        &mut self,
        ets: &mut ExecuteTriggerStruct,
        owner: i32,
        rt: &mut RunningTrigger,
        t: usize,
    ) {
        rt.flags |= 1;
        let mut index = rt.current_action_index;
        while index != 64 {
            let a = self.triggers[t].actions[index];
            if a.flags & 2 == 0 {
                if a.kind == 0 {
                    index = 63;
                } else if !self.execute_trigger_action(ets, owner, rt, index, &a) {
                    break;
                }
            }
            index += 1;
        }
        rt.current_action_index = index;
        if index == 64 {
            if rt.flags & 4 != 0 {
                rt.current_action_index = 0;
                rt.flags &= !0x51;
            } else {
                rt.flags |= 8;
            }
        }
    }
}
