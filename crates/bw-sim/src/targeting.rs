use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::map::*;
use bw_types::{Fp8, Rect, Xy};

impl Sim {
    pub(crate) fn remove_unit_target_references(&mut self, u: UnitId, target: UnitId) {
        let unit = &mut self.units[u];
        if unit.current_build_unit == target {
            unit.current_build_unit = UnitId::NONE;
        }
        if unit.order_target.unit == target {
            unit.order_target.unit = UnitId::NONE;
        }
        if unit.move_target.unit == target {
            unit.move_target.unit = UnitId::NONE;
        }
        if unit.auto_target_unit == target {
            unit.auto_target_unit = UnitId::NONE;
        }
        if unit.connected_unit == target {
            unit.connected_unit = UnitId::NONE;
        }
        if unit.irradiated_by == target {
            unit.irradiated_by = UnitId::NONE;
        }
        if self.ut_worker(self.units[u].unit_type) {
            let unit = &mut self.units[u];
            if unit.worker_target_resource_unit == target {
                unit.worker_target_resource_unit = UnitId::NONE;
            }
            if unit.worker_is_gathering && unit.worker_gather_target == target {
                unit.worker_gather_target = UnitId::NONE;
                unit.worker_is_gathering = false;
            }
        }
        if self.u_grounded_building(u) {
            if self.units[u].building_addon == target {
                self.units[u].building_addon = UnitId::NONE;
            }
        }
        if self.unit_is_factory(u) {
            if self.units[u].building_rally.unit == target {
                let position = self.sprites[self.units[target].sprite].position;
                self.units[u].building_rally.pos = position;
            }
            if self.units[u].building_rally.unit == target {
                self.units[u].building_rally.unit = UnitId::NONE;
            }
        }
        if self.unit_turret(u).is_some() {
            self.remove_unit_target_references(self.unit_turret(u), target);
        }
        let mut i = self.unit_order_queue[u.idx()].first;
        while i.is_some() {
            let o = i;
            i = self.order_links[o].next;
            if self.orders[o].target.unit == target {
                self.remove_queued_order(u, o);
            }
        }
    }

    pub(crate) fn remove_bullet_target_references(&mut self, b: BulletId, target: UnitId) {
        if self.bullets[b].bullet_target == target {
            self.bullets[b].bullet_target = UnitId::NONE;
            self.bullets[b].bullet_target_pos = self.sprites[self.units[target].sprite].position;
        }
        if self.bullets[b].bullet_owner_unit == target {
            self.bullets[b].bullet_owner_unit = UnitId::NONE;
        }
    }

    pub(crate) fn weapon_can_target_unit(&self, weapon: WeaponTypeId, target: UnitId) -> bool {
        let target_flags = self.wt(weapon).target_flags;
        if target.is_none() {
            return (target_flags & 0x40) != 0;
        }
        if self.u_invincible(target) {
            return false;
        }
        if !target_flags & (if self.u_flying(target) { 1 } else { 2 }) != 0 {
            return false;
        }
        let unit_type = self.units[target].unit_type;
        if target_flags & 4 != 0 && !self.ut_mechanical(unit_type) {
            return false;
        }
        if target_flags & 8 != 0 && !self.ut_organic(unit_type) {
            return false;
        }
        if target_flags & 0x10 != 0 && self.ut_building(unit_type) {
            return false;
        }
        if target_flags & 0x20 != 0 && self.ut_robotic(unit_type) {
            return false;
        }
        if target_flags & 0x80 != 0 && !self.ut_mechanical(unit_type) && !self.ut_organic(unit_type)
        {
            return false;
        }
        true
    }

    pub(crate) fn weapon_can_target_unit_from(
        &self,
        weapon: WeaponTypeId,
        target: UnitId,
        source_unit: UnitId,
    ) -> bool {
        if !self.weapon_can_target_unit(weapon, target) {
            return false;
        }
        if target.is_some()
            && self.wt(weapon).target_flags & 0x100 != 0
            && self.units[target].owner != self.units[source_unit].owner
        {
            return false;
        }
        true
    }

    pub(crate) fn unit_target_acquisition_range(&self, u: UnitId) -> i32 {
        let ut = self.units[u].unit_type;
        let owner = self.units[u].owner;
        if (self.u_cloaked(u) || self.u_requires_detector(u))
            && self.ordert(self.units[u].order_type).id != OrderId::HoldPosition
        {
            if self.unit_is_ghost(ut) {
                return 0;
            }
        }
        let mut bonus = 0;
        if self.unit_is(ut, UnitTypeId::TerranMarine)
            && self.player_has_upgrade(owner, UpgradeTypeId::U238Shells)
        {
            bonus = 1;
        }
        if self.unit_is(ut, UnitTypeId::ZergHydralisk)
            && self.player_has_upgrade(owner, UpgradeTypeId::GroovedSpines)
        {
            bonus = 1;
        }
        if self.unit_is(ut, UnitTypeId::ProtossDragoon)
            && self.player_has_upgrade(owner, UpgradeTypeId::SingularityCharge)
        {
            bonus = 2;
        }
        if self.unit_is(ut, UnitTypeId::HeroFenixDragoon) {
            bonus = 2;
        }
        if self.unit_is(ut, UnitTypeId::TerranGoliath)
            && self.player_has_upgrade(owner, UpgradeTypeId::CharonBoosters)
        {
            bonus = 3;
        }
        if self.unit_is(ut, UnitTypeId::TerranGoliathTurret)
            && self.player_has_upgrade(owner, UpgradeTypeId::CharonBoosters)
        {
            bonus = 3;
        }
        if self.unit_is(ut, UnitTypeId::HeroAlanSchezar) {
            bonus = 3;
        }
        if self.unit_is(ut, UnitTypeId::HeroAlanSchezarTurret) {
            bonus = 3;
        }
        self.ut(ut).target_acquisition_range + bonus
    }

    pub(crate) fn unit_target_is_enemy(&self, u: UnitId, target: UnitId) -> bool {
        let mut n_owner = self.units[target].owner;
        if n_owner == 11 {
            n_owner = self.sprites[self.units[target].sprite].owner;
        }
        self.alliances[self.units[u].owner as usize][n_owner as usize] == 0
    }

    pub(crate) fn unit_can_attack(&self, u: UnitId) -> bool {
        if self.unit_or_subunit_ground_weapon(u).is_some()
            || self.unit_or_subunit_air_weapon(u).is_some()
        {
            return true;
        }
        if self.unit_interceptor_count(u) != 0 {
            return true;
        }
        if self.unit_scarab_count(u) != 0 {
            return true;
        }
        false
    }

    pub(crate) fn unit_target_attack_priority(&self, u: UnitId, target: UnitId) -> i32 {
        let mut target = target;
        let mut is_loaded_unit = false;
        if self.unit_is(self.units[target].unit_type, UnitTypeId::TerranBunker) {
            let loaded_unit = self.unit_first_loaded_unit(target);
            if loaded_unit.is_some() {
                target = loaded_unit;
                is_loaded_unit = true;
            }
        }
        if self.unit_is(self.units[target].unit_type, UnitTypeId::ZergLarva) {
            return 5;
        }
        if self.unit_is_egg(self.units[target].unit_type) {
            return 5;
        }
        let mut r = 0;
        if self.ut_worker(self.units[target].unit_type) {
            r += 2;
        } else if !self.unit_can_attack_target(target, u) {
            if self.unit_can_attack(target) {
                r += 2;
            } else if self.u_can_move(target) {
                r += 3;
            } else {
                r += 4;
            }
        }
        if is_loaded_unit || !self.u_completed(target) {
            r += 1;
        }
        if r == 0 && self.u_cannot_attack(target) {
            r += 1;
        }
        r
    }

    pub(crate) fn unit_target_in_range(&self, u: UnitId, target: UnitId, range: i32) -> bool {
        self.units_distance(self.unit_main_unit(u), target) <= range
    }

    pub(crate) fn get_default_priority_targets(
        &self,
        u: UnitId,
        min_distance: i32,
        max_distance: i32,
    ) -> [Vec<UnitId>; 6] {
        let pos = self.sprites[self.units[u].sprite].position;
        let bounds = Rect {
            from: Xy::new(pos.x - max_distance - 64, pos.y - max_distance - 64),
            to: Xy::new(pos.x + max_distance + 64, pos.y + max_distance + 64),
        };
        let main_unit = self.unit_main_unit(u);
        let attacking_unit = self.unit_attacking_unit(u);
        let can_turn = self.u_can_turn(attacking_unit);
        let mut targets: [Vec<UnitId>; 6] = Default::default();
        let mut f = self.finder_begin(bounds, false);
        loop {
            let target = self.finder_next(&mut f);
            if target.is_none() {
                break;
            }
            if target == u {
                continue;
            }
            if !self.unit_target_is_enemy(u, target) {
                continue;
            }
            if !self.unit_target_is_visible(u, target) {
                continue;
            }
            if !self.unit_can_attack_target(u, target) {
                continue;
            }
            let distance = self.units_distance(main_unit, target);
            if distance > max_distance {
                continue;
            }
            if min_distance != 0 && distance <= min_distance {
                continue;
            }
            if !can_turn {
                let Some(ground_weapon) =
                    self.ut(self.units[attacking_unit].unit_type).ground_weapon
                else {
                    panic!("get_default_priority_targets: null ground weapon");
                };
                if !self.unit_target_in_attack_angle(
                    attacking_unit,
                    self.sprites[self.units[target].sprite].position,
                    ground_weapon,
                ) {
                    continue;
                }
            }
            let prio = self.unit_target_attack_priority(u, target) as usize;
            if targets[prio].len() < 0x10 {
                targets[prio].push(target);
            }
        }
        self.finder_end(f);
        targets
    }

    pub(crate) fn find_acquire_target(&self, u: UnitId) -> UnitId {
        let mut acq_range = self.unit_target_acquisition_range(u);
        if self.u_in_bunker(u) {
            acq_range += 2;
        }

        let mut min_distance = 0;
        let max_distance = acq_range * 32;

        let ground_weapon = self.unit_or_subunit_ground_weapon(u);
        let air_weapon = self.unit_or_subunit_air_weapon(u);
        if let Some(ground_weapon) = ground_weapon {
            if let Some(air_weapon) = air_weapon {
                min_distance = std::cmp::min(
                    self.wt(ground_weapon).min_range,
                    self.wt(air_weapon).min_range,
                );
            } else {
                min_distance = self.wt(ground_weapon).min_range;
            }
        } else {
            if let Some(air_weapon) = air_weapon {
                min_distance = self.wt(air_weapon).min_range;
            }
        }
        let targets = self.get_default_priority_targets(u, min_distance, max_distance);
        let u_pos = self.sprites[self.units[u].sprite].position;
        for v in targets.iter() {
            if v.is_empty() {
                continue;
            }
            let mut best = v[0];
            let mut best_score =
                self.xy_length(self.sprites[self.units[best].sprite].position - u_pos);
            for &target in &v[1..] {
                let s = self.xy_length(self.sprites[self.units[target].sprite].position - u_pos);
                if s < best_score {
                    best = target;
                    best_score = s;
                }
            }
            return best;
        }
        UnitId::NONE
    }

    pub(crate) fn find_acquire_random_target(&mut self, u: UnitId) -> UnitId {
        let mut acq_range = self.unit_target_acquisition_range(u);
        if self.u_in_bunker(u) {
            acq_range += 2;
        }

        let min_distance = 0;
        let max_distance = acq_range * 32;

        let targets = self.get_default_priority_targets(u, min_distance, max_distance);
        for v in targets.iter() {
            if v.is_empty() {
                continue;
            }
            if v.len() == 1 {
                return v[0];
            }
            let index = self.lcg_rand(19) as usize % v.len();
            return v[index];
        }
        UnitId::NONE
    }

    pub(crate) fn unit_is_rescuable(&self, u: UnitId) -> bool {
        if self.players[self.units[u].owner as usize].controller == CONTROLLER_RESCUE_PASSIVE {
            return true;
        }
        if self.players[self.units[u].owner as usize].controller == CONTROLLER_UNUSED_RESCUE_ACTIVE
        {
            return true;
        }
        false
    }

    pub(crate) fn get_unit_strength(&self, u: UnitId, ground: bool) -> i32 {
        let unit_type = self.units[u].unit_type;
        if self.unit_is(unit_type, UnitTypeId::ZergLarva) {
            return 0;
        }
        if self.unit_is_egg(unit_type) {
            return 0;
        }
        let vis_hp_shields = self.visible_hp_plus_shields(u);
        let max_vis_hp_shields = self.max_visible_hp_plus_shields(u);
        if self.u_hallucination(u) {
            if vis_hp_shields < max_vis_hp_shields {
                return 0;
            }
        }

        let mut r = if ground {
            self.unit_ground_strength[unit_type as usize]
        } else {
            self.unit_air_strength[unit_type as usize]
        };
        if self.unit_is(unit_type, UnitTypeId::TerranBunker) {
            let marine = UnitTypeId::TerranMarine as usize;
            r = if ground {
                self.unit_ground_strength[marine]
            } else {
                self.unit_air_strength[marine]
            };
            r = r.wrapping_mul(self.unit_space_occupied(u) as i32);
        }
        if self.ut_has_energy(unit_type) && !self.u_hallucination(u) {
            r += self.units[u].energy.integer_part() / 2;
        }
        r.wrapping_mul(vis_hp_shields) / max_vis_hp_shields
    }

    pub(crate) fn unit_turret(&self, u: UnitId) -> UnitId {
        let subunit = self.units[u].subunit;
        if subunit.is_none() {
            return UnitId::NONE;
        }
        if !self.ut_turret(self.units[subunit].unit_type) {
            return UnitId::NONE;
        }
        subunit
    }

    pub fn unit_main_unit(&self, u: UnitId) -> UnitId {
        if self.ut_turret(self.units[u].unit_type) {
            self.units[u].subunit
        } else {
            u
        }
    }

    pub(crate) fn unit_attacking_unit(&self, u: UnitId) -> UnitId {
        let subunit = self.units[u].subunit;
        if subunit.is_some() && self.ut_turret(self.units[subunit].unit_type) {
            subunit
        } else {
            u
        }
    }

    pub(crate) fn unit_ground_weapon(&self, u: UnitId) -> Option<WeaponTypeId> {
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker) && !self.u_burrowed(u) {
            return None;
        }
        self.ut(self.units[u].unit_type).ground_weapon
    }

    pub(crate) fn unit_air_weapon(&self, u: UnitId) -> Option<WeaponTypeId> {
        self.ut(self.units[u].unit_type).air_weapon
    }

    pub(crate) fn unit_or_subunit_ground_weapon(&self, u: UnitId) -> Option<WeaponTypeId> {
        let w = self.unit_ground_weapon(u);
        if w.is_some() || self.units[u].subunit.is_none() {
            return w;
        }
        self.unit_ground_weapon(self.units[u].subunit)
    }

    pub(crate) fn unit_or_subunit_air_weapon(&self, u: UnitId) -> Option<WeaponTypeId> {
        let w = self.unit_air_weapon(u);
        if w.is_some() || self.units[u].subunit.is_none() {
            return w;
        }
        self.unit_air_weapon(self.units[u].subunit)
    }

    pub(crate) fn unit_target_weapon(&self, u: UnitId, target: UnitId) -> Option<WeaponTypeId> {
        if self.u_flying(target) {
            self.unit_air_weapon(self.unit_attacking_unit(u))
        } else {
            self.unit_ground_weapon(self.unit_attacking_unit(u))
        }
    }

    pub(crate) fn unit_order_can_target_self(&self, u: UnitId, order: OrderId) -> bool {
        if self.u_grounded_building(u) {
            if order == OrderId::RallyPointUnit {
                return true;
            }
            if order == OrderId::RallyPointTile {
                return true;
            }
        }
        if self.unit_is_defiler(self.units[u].unit_type) {
            if order == OrderId::CastDarkSwarm {
                return true;
            }
        }
        if self.unit_provides_space(u) {
            if order == OrderId::MoveUnload {
                return true;
            }
        }
        false
    }

    pub(crate) fn unit_can_attack_target(&self, u: UnitId, target: UnitId) -> bool {
        if target.is_none() {
            return false;
        }
        if self.unit_is_disabled(u) {
            return false;
        }
        if self.u_invincible(target) {
            return false;
        }
        if self.us_hidden(ThingyRef::Unit(target)) {
            return false;
        }
        if self.unit_target_is_undetected(u, target) {
            return false;
        }
        if self.unit_is_carrier(self.units[u].unit_type) {
            return true;
        }
        if self.unit_is_reaver(self.units[u].unit_type) {
            if self.u_flying(target) {
                return false;
            }
            return self.is_reachable(
                self.sprites[self.units[u].sprite].position,
                self.sprites[self.units[target].sprite].position,
            );
        }
        if self.unit_is_queen(self.units[u].unit_type) {
            return self.unit_can_be_infested(target);
        }
        self.unit_target_weapon(u, target).is_some()
    }

    pub(crate) fn unit_autoattack(&mut self, u: UnitId) -> bool {
        if self.units[u].auto_target_unit.is_none() {
            return false;
        }
        let auto_target_unit = self.units[u].auto_target_unit;
        if self.unit_target_is_enemy(u, auto_target_unit)
            && self.unit_can_attack_target(u, auto_target_unit)
        {
            self.auto_attack_target(u, auto_target_unit);
            self.u_set_status_flag(u, unit_status::FLAG_8);
            true
        } else {
            self.units[u].auto_target_unit = UnitId::NONE;
            false
        }
    }

    pub(crate) fn unit_target_in_attack_angle(
        &self,
        u: UnitId,
        target_pos: Xy,
        weapon: WeaponTypeId,
    ) -> bool {
        let dir = self.xy_direction(target_pos - self.sprites[self.units[u].sprite].position);
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker) {
            panic!("unit_target_in_attack_angle lurker: unreachable?");
        }
        Fp8((dir - self.units[u].heading).0 as i32).abs() <= self.wt(weapon).attack_angle
    }

    pub(crate) fn weapon_max_range(&self, u: UnitId, w: WeaponTypeId) -> i32 {
        let mut r = self.wt(w).max_range;
        if self.u_in_bunker(u) {
            r += 64;
        }
        let owner = self.units[u].owner;
        r += match self.units[u].unit_type {
            UnitTypeId::TerranMarine => {
                if self.player_has_upgrade(owner, UpgradeTypeId::U238Shells) {
                    32
                } else {
                    0
                }
            }
            UnitTypeId::ZergHydralisk => {
                if self.player_has_upgrade(owner, UpgradeTypeId::GroovedSpines) {
                    32
                } else {
                    0
                }
            }
            UnitTypeId::ProtossDragoon => {
                if self.player_has_upgrade(owner, UpgradeTypeId::SingularityCharge) {
                    64
                } else {
                    0
                }
            }
            UnitTypeId::HeroFenixDragoon => 64,
            UnitTypeId::TerranGoliath | UnitTypeId::TerranGoliathTurret => {
                if w == WeaponTypeId::HellfireMissilePack
                    && self.player_has_upgrade(owner, UpgradeTypeId::CharonBoosters)
                {
                    96
                } else {
                    0
                }
            }
            UnitTypeId::HeroAlanSchezar | UnitTypeId::HeroAlanSchezarTurret => {
                if w == WeaponTypeId::HellfireMissilePackAlanSchezar {
                    96
                } else {
                    0
                }
            }
            _ => 0,
        };
        r
    }

    pub(crate) fn unit_target_movement_range(&self, u: FlingyId, target: FlingyId) -> i32 {
        if !self.u_movement_flag(u, 2) {
            return 0;
        }
        if self.u_movement_flag(target, 2) {
            if Fp8(
                (self.fl(target).next_velocity_direction - self.fl(u).next_velocity_direction).0
                    as i32,
            )
            .abs()
                <= Fp8(32)
            {
                return 0;
            }
        }
        self.unit_halt_distance(u).integer_part()
    }

    pub(crate) fn unit_target_in_weapon_movement_range(&self, u: UnitId, target: UnitId) -> bool {
        let mut target = target;
        if target.is_none() {
            target = self.units[u].order_target.unit;
        }
        if target.is_none() {
            return true;
        }
        if !self.unit_can_see_target(u, target) {
            return false;
        }
        let w = self.unit_target_weapon(u, target);
        let Some(w) = w else {
            return false;
        };
        let d = self.units_distance(self.unit_main_unit(u), target);
        if self.wt(w).min_range != 0 && d <= self.wt(w).min_range {
            return false;
        }
        let mut max_range = self.weapon_max_range(u, w);
        max_range += self.unit_target_movement_range(FlingyId::Unit(u), FlingyId::Unit(target));
        d <= max_range
    }

    pub(crate) fn unit_target_out_of_max_range(&self, u: UnitId, target: UnitId) -> bool {
        if !self.unit_can_see_target(u, target) {
            return true;
        }
        let w = self.unit_target_weapon(u, target);
        let Some(w) = w else {
            return false;
        };
        let d = self.units_distance(u, target);
        let mut max_range = self.weapon_max_range(u, w);
        max_range += self.unit_target_movement_range(FlingyId::Unit(u), FlingyId::Unit(target));
        d > max_range
    }
}
