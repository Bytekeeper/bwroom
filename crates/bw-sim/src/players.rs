use crate::arena::*;
use crate::state::*;
use bw_types::Fp1;
use bw_types::ids::*;
use bw_types::map::*;

impl Sim {
    pub(crate) fn active_players(&self) -> Vec<i32> {
        (0..12).filter(|&n| self.player_slot_active(n)).collect()
    }

    pub(crate) fn player_left(&mut self, owner: i32) {
        self.running_triggers[owner as usize].clear();
        if self.players[owner as usize].victory_state != 0 {
            return;
        }
        self.players[owner as usize].victory_state = 2;
        self.remove_player(owner);
    }

    pub(crate) fn player_dropped(&mut self, owner: i32) {
        self.running_triggers[owner as usize].clear();
        if self.players[owner as usize].victory_state != 0 {
            return;
        }
        self.players[owner as usize].victory_state = 1;
        self.remove_player(owner);
    }

    pub(crate) fn remove_player(&mut self, owner: i32) {
        let p = &mut self.players[owner as usize];
        if p.controller == CONTROLLER_OCCUPIED {
            p.controller = CONTROLLER_USER_LEFT;
        } else if p.controller == CONTROLLER_COMPUTER {
            p.controller = CONTROLLER_COMPUTER_DEFEATED;
        }
        let mut i = self.player_units[owner as usize].first;
        while i.is_some() {
            let u = i;
            i = self.player_unit_links[u].next;
            self.make_unit_neutral(u);
        }
    }

    pub(crate) fn local_unit_status_error(&mut self, _u: UnitId, _err: i32) {}

    pub(crate) fn has_available_supply_for(
        &self,
        owner: i32,
        unit_type: UnitTypeId,
        _show_error: bool,
    ) -> bool {
        if self.ut_flag(unit_type, 0x1000000) {
            return true;
        }
        let mut supply_required = self.ut(unit_type).supply_required;
        if self.ut_two_units_in_one_egg(unit_type) {
            supply_required = Fp1(supply_required.0.wrapping_mul(2));
        }
        if supply_required == Fp1(0) {
            return true;
        }
        if self.ut(unit_type).id == UnitTypeId::ZergLurker {
            supply_required = supply_required - self.ut(UnitTypeId::ZergHydralisk).supply_required;
        }
        let race = self.unit_race(unit_type);
        if race == RACE_NONE {
            return false;
        }
        let index = race as usize;
        // 200 whole supply, in the 1-fractional-bit raw form.
        if self.supply_used[owner as usize][index] + supply_required > Fp1(200 << 1) {
            return false;
        }
        if self.supply_used[owner as usize][index] + supply_required
            > self.supply_available[owner as usize][index]
        {
            return false;
        }
        true
    }

    pub(crate) fn has_resources_for_unit(
        &self,
        owner: i32,
        unit_type: UnitTypeId,
        _show_error: bool,
    ) -> bool {
        if self.current_minerals[owner as usize] < self.ut(unit_type).mineral_cost {
            return false;
        }
        if self.current_gas[owner as usize] < self.ut(unit_type).gas_cost {
            return false;
        }
        true
    }

    pub(crate) fn has_resources_for_tech(
        &self,
        owner: i32,
        tech_type: TechTypeId,
        _show_error: bool,
    ) -> bool {
        if self.current_minerals[owner as usize] < self.techt(tech_type).mineral_cost {
            return false;
        }
        if self.current_gas[owner as usize] < self.techt(tech_type).gas_cost {
            return false;
        }
        true
    }

    pub(crate) fn has_resources_for_upgrade(
        &self,
        owner: i32,
        upgrade_type: UpgradeTypeId,
        _show_error: bool,
    ) -> bool {
        if self.current_minerals[owner as usize] < self.upgrade_mineral_cost(owner, upgrade_type) {
            return false;
        }
        if self.current_gas[owner as usize] < self.upgrade_gas_cost(owner, upgrade_type) {
            return false;
        }
        true
    }

    pub(crate) fn player_has_supply_and_resources_for(
        &mut self,
        owner: i32,
        unit_type: UnitTypeId,
        show_error: bool,
    ) -> bool {
        if !self.has_available_supply_for(owner, unit_type, show_error) {
            return false;
        }
        if !self.has_resources_for_unit(owner, unit_type, show_error) {
            return false;
        }
        true
    }

    pub fn player_won(&self, owner: i32) -> bool {
        self.players[owner as usize].victory_state >= 3
    }

    pub fn player_defeated(&self, owner: i32) -> bool {
        let s = self.players[owner as usize].victory_state;
        s != 0 && !self.player_won(owner)
    }

    pub fn player_slot_active(&self, n: i32) -> bool {
        if n >= 8 {
            return false;
        }
        let c = self.players[n as usize].controller;
        if c == CONTROLLER_OCCUPIED {
            return !self.player_defeated(n);
        }
        if c == CONTROLLER_COMPUTER_GAME {
            return !self.player_defeated(n);
        }
        if c == CONTROLLER_NEUTRAL {
            return true;
        }
        if c == CONTROLLER_RESCUE_PASSIVE {
            return true;
        }
        if c == CONTROLLER_UNUSED_RESCUE_ACTIVE {
            return true;
        }
        false
    }

    pub(crate) fn display_last_error_for_player(&mut self, _player: i32) {}

    pub(crate) fn player_has_unit(&self, owner: i32, unit_type_id: UnitTypeId) -> bool {
        self.unit_counts[owner as usize][unit_type_id as usize] != 0
    }

    pub(crate) fn player_has_completed_unit(&self, owner: i32, unit_type_id: UnitTypeId) -> bool {
        self.completed_unit_counts[owner as usize][unit_type_id as usize] != 0
    }

    pub fn player_tech_available(&self, owner: i32, tech_id: TechTypeId) -> bool {
        self.tech_available[owner as usize][tech_id as usize]
    }

    pub fn player_has_researched(&self, owner: i32, tech_id: TechTypeId) -> bool {
        self.tech_researched[owner as usize][tech_id as usize]
    }

    pub fn player_is_researching(&self, owner: i32, tech_id: TechTypeId) -> bool {
        self.tech_researching[owner as usize][tech_id as usize]
    }

    pub fn player_max_upgrade_level(&self, owner: i32, upgrade_id: UpgradeTypeId) -> i32 {
        self.max_upgrade_levels[owner as usize][upgrade_id as usize]
    }

    pub(crate) fn player_has_upgrade(&self, owner: i32, upgrade_id: UpgradeTypeId) -> bool {
        self.upgrade_levels[owner as usize][upgrade_id as usize] != 0
    }

    pub fn player_is_upgrading(&self, owner: i32, upgrade_id: UpgradeTypeId) -> bool {
        self.upgrade_upgrading[owner as usize][upgrade_id as usize]
    }

    pub fn player_upgrade_level(&self, owner: i32, upgrade_id: UpgradeTypeId) -> i32 {
        self.upgrade_levels[owner as usize][upgrade_id as usize]
    }
}
