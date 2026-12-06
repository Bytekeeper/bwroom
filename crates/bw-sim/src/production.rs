use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8};

impl Sim {
    pub(crate) fn get_modified_weapon_cooldown(&self, u: UnitId, weapon: WeaponTypeId) -> i32 {
        let mut cooldown = self.wt(weapon).cooldown;
        if self.units[u].acid_spore_count != 0 {
            cooldown += std::cmp::max(cooldown / 8, 3) * self.units[u].acid_spore_count;
        }
        let mut m = 0;
        if self.units[u].stim_timer != 0 {
            m += 1;
        }
        if self.u_cooldown_upgrade(u) {
            m += 1;
        }
        if self.units[u].ensnare_timer != 0 {
            m -= 1;
        }
        if m > 0 {
            cooldown /= 2;
        }
        if m < 0 {
            cooldown += cooldown / 4;
        }
        cooldown.clamp(5, 250)
    }

    pub(crate) fn cancel_research(&mut self, u: UnitId, unit_destroyed: bool) {
        let Some(tech_type) = self.units[u].building_researching_type else {
            return;
        };
        self.units[u].building_researching_type = None;
        self.units[u].building_upgrade_research_time = 0;
        let owner = self.units[u].owner as usize;
        let tech_id = self.techt(tech_type).id as usize;
        self.tech_researching[owner][tech_id] = false;
        let mineral_cost = self.techt(tech_type).mineral_cost;
        let gas_cost = self.techt(tech_type).gas_cost;
        if unit_destroyed {
            self.current_minerals[owner] += mineral_cost * 3 / 4;
            self.current_gas[owner] += gas_cost * 3 / 4;
        } else {
            self.current_minerals[owner] += mineral_cost;
            self.current_gas[owner] += gas_cost;
            let sprite = self.units[u].sprite;
            self.sprite_run_anim(sprite, Anim::WorkingToIdle);
        }
    }

    pub(crate) fn cancel_upgrade(&mut self, u: UnitId, unit_destroyed: bool) {
        let Some(upgrade_type) = self.units[u].building_upgrading_type else {
            return;
        };
        self.units[u].building_upgrading_type = None;
        self.units[u].building_upgrade_research_time = 0;
        self.units[u].building_upgrading_level = 0;
        let owner = self.units[u].owner;
        let o = owner as usize;
        let upgrade_id = self.upgt(upgrade_type).id as usize;
        self.upgrade_upgrading[o][upgrade_id] = false;
        if unit_destroyed {
            let minerals = self.upgrade_mineral_cost(owner, upgrade_type) * 3 / 4;
            self.current_minerals[o] += minerals;
            let gas = self.upgrade_gas_cost(owner, upgrade_type) * 3 / 4;
            self.current_gas[o] += gas;
        } else {
            let minerals = self.upgrade_mineral_cost(owner, upgrade_type);
            self.current_minerals[o] += minerals;
            let gas = self.upgrade_gas_cost(owner, upgrade_type);
            self.current_gas[o] += gas;
            let sprite = self.units[u].sprite;
            self.sprite_run_anim(sprite, Anim::WorkingToIdle);
        }
    }

    pub(crate) fn apply_upgrades_to_player_units(&mut self, owner: i32) {
        let mut it = self.player_units[owner as usize].first;
        while it.is_some() {
            let u = it;
            self.update_unit_speed_upgrades(u);
            it = self.player_unit_links[u].next;
        }
    }

    pub(crate) fn upgrade_mineral_cost(&self, owner: i32, upgrade_type: UpgradeTypeId) -> i32 {
        self.upgt(upgrade_type).mineral_cost_base
            + self.upgt(upgrade_type).mineral_cost_factor
                * self.player_upgrade_level(owner, self.upgt(upgrade_type).id)
    }

    pub(crate) fn upgrade_gas_cost(&self, owner: i32, upgrade_type: UpgradeTypeId) -> i32 {
        self.upgt(upgrade_type).gas_cost_base
            + self.upgt(upgrade_type).gas_cost_factor
                * self.player_upgrade_level(owner, self.upgt(upgrade_type).id)
    }

    pub(crate) fn upgrade_time_cost(&self, owner: i32, upgrade_type: UpgradeTypeId) -> i32 {
        self.upgt(upgrade_type).time_cost_base
            + self.upgt(upgrade_type).time_cost_factor
                * self.player_upgrade_level(owner, self.upgt(upgrade_type).id)
    }

    pub(crate) fn build_queue_push(&mut self, u: UnitId, unit_type: UnitTypeId) -> bool {
        if self.units[u].build_queue.len() >= 5 {
            return false;
        }
        if self.units[u].build_queue.is_empty()
            && !self.has_available_supply_for(self.units[u].owner, unit_type, true)
        {
            return false;
        }
        if !self.has_resources_for_unit(self.units[u].owner, unit_type, true) {
            return false;
        }
        self.units[u].build_queue.push(unit_type);
        let limbo = std::mem::take(&mut self.units[u].build_queue_limbo);
        self.units[u].build_queue.extend(limbo);
        if !self.ut_building(unit_type) {
            let owner = self.units[u].owner as usize;
            self.current_minerals[owner] -= self.ut(unit_type).mineral_cost;
            self.current_gas[owner] -= self.ut(unit_type).gas_cost;
        }
        true
    }

    pub(crate) fn refund_unit_costs(&mut self, owner: i32, unit_type: UnitTypeId) {
        self.current_minerals[owner as usize] += self.ut(unit_type).mineral_cost;
        self.current_gas[owner as usize] += self.ut(unit_type).gas_cost;
    }

    pub(crate) fn partially_refund_unit_costs(&mut self, owner: i32, unit_type: UnitTypeId) {
        self.current_minerals[owner as usize] += self.ut(unit_type).mineral_cost * 3 / 4;
        self.current_gas[owner as usize] += self.ut(unit_type).gas_cost * 3 / 4;
    }

    pub(crate) fn cancel_morphing_building(&mut self, u: UnitId) {
        if self.unit_is_morphing_building(u) {
            if self.units[u].build_queue.is_empty() {
                panic!("cancel_morphing_building: build queue is empty");
            }
            let build_type = self.units[u].build_queue[0];
            self.build_queue_clear_single(u);
            self.partially_refund_unit_costs(self.units[u].owner, build_type);
            self.u_set_status_flag(u, unit_status::COMPLETED);
            self.add_completed_unit(u, -1, false);
            self.u_unset_status_flag(u, unit_status::COMPLETED);
            let hp = self.units[u].hp;
            let building_score = self.building_score;
            self.finish_building_unit(u);
            self.complete_unit(u);
            // Going back to the colony earns nothing: it already scored when it was first built.
            self.building_score = building_score;
            self.set_unit_hp(u, hp);
            self.sprite_run_anim(self.units[u].sprite, Anim::AlmostBuilt);
            self.play_sound(4, None, u, false);
        } else {
            self.partially_refund_unit_costs(self.units[u].owner, self.units[u].unit_type);
            let owner = self.units[u].owner as usize;
            // The drone comes back and scores again, which must not add up to a gain.
            self.unit_score[owner] -= self.ut(UnitTypeId::ZergDrone).build_score;
            self.total_non_buildings_ever_completed[owner] -= 1;
            let prev_hp = Fp8::integer(self.units[u].previous_hp);
            if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergExtractor) {
                let drone = self.create_unit(
                    UnitTypeId::ZergDrone,
                    self.sprites[self.units[u].sprite].position,
                    self.units[u].owner,
                );
                if drone.is_some() {
                    self.finish_building_unit(drone);
                    self.complete_unit(drone);
                    self.set_unit_hp(drone, prev_hp);
                } else {
                    self.display_last_error_for_player(self.units[u].owner);
                }
                self.kill_unit(u);
            } else {
                let t = self.create_thingy(
                    SpriteTypeId::SPRITEID_Zerg_Building_Spawn_Small,
                    self.sprites[self.units[u].sprite].position,
                    0,
                );
                if t.is_some() {
                    let elevation_level = self.sprites[self.units[u].sprite].elevation_level + 1;
                    let t_sprite = self.thingies[t].sprite;
                    self.sprites[t_sprite].elevation_level = elevation_level;
                    if !self.us_hidden(ThingyRef::Thingy(t)) {
                        let visibility =
                            self.tile_visibility(self.sprites[t_sprite].position) as i32;
                        self.set_sprite_visibility(t_sprite, visibility);
                    }
                }
                let build_type = self.units[u].unit_type;
                self.morph_unit(u, UnitTypeId::ZergDrone);
                self.finish_building_unit(u);
                self.complete_unit(u);
                let sprite = self.units[u].sprite;
                let back_image = self.sprites[sprite].images.last;
                if self.images[back_image].modifier == 10 {
                    self.images[back_image].offset.y = 7;
                }
                self.set_unit_order(u, OrderId::ResetCollision);
                let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
                self.set_queued_order(u, false, return_to_idle, OrderTarget::default());
                self.set_unit_hp(u, prev_hp);
                let pos = self.sprites[self.units[u].sprite].position;
                self.remove_creep_provider(build_type, pos, false);
                self.play_sound(4, None, u, false);
            }
        }
    }

    pub(crate) fn cancel_building_unit(&mut self, u: UnitId) -> bool {
        if self.unit_dying(u) {
            return false;
        }
        if self.u_completed(u) {
            return false;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergGuardian) {
            return false;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker) {
            return false;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergDevourer) {
            return false;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergMutalisk) {
            return false;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergHydralisk) {
            return false;
        }
        if self.unit_is_nydus(self.units[u].unit_type) && self.units[u].nydus_exit.is_none() {
            return false;
        }
        if self.u_grounded_building(u) {
            if self.unit_race(self.units[u].unit_type) == RACE_ZERG {
                self.cancel_morphing_building(u);
                return true;
            }
            self.partially_refund_unit_costs(self.units[u].owner, self.units[u].unit_type);
        } else {
            let mut refund_type = self.units[u].unit_type;
            if self.unit_is_egg(self.units[u].unit_type) && !self.units[u].build_queue.is_empty() {
                refund_type = self.units[u].build_queue[0];
            }
            self.refund_unit_costs(self.units[u].owner, refund_type);
        }
        let mut morph_to = None;
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergCocoon) {
            morph_to = Some(UnitTypeId::ZergMutalisk);
        } else if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurkerEgg) {
            morph_to = Some(UnitTypeId::ZergHydralisk);
        }
        if let Some(morph_to) = morph_to {
            self.morph_unit(u, morph_to);
            if !self.units[u].build_queue.is_empty() {
                self.build_queue_clear_single(u);
            }
            self.units[u].remaining_build_time = 0;
            let Some(previous_unit_type) = self.units[u].previous_unit_type else {
                panic!("cancel_building_unit: previous_unit_type is null");
            };
            let image = self
                .spritet(self.flingyt(self.ut(previous_unit_type).flingy).sprite)
                .image;
            self.replace_sprite_images(self.units[u].sprite, image, Direction(0));
            self.units[u].order_signal &= !4;
            self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState2);
            self.set_unit_order(u, OrderId::ZergBirth);
        } else {
            if self.unit_is(self.units[u].unit_type, UnitTypeId::TerranNuclearMissile)
                && self.units[u].connected_unit.is_some()
            {
                let connected = self.units[u].connected_unit;
                if self.unit_is_ghost(self.units[connected].unit_type) {
                    self.units[connected].ghost_nuke_dot = ThingyId::NONE;
                }
                self.units[connected].order_state = 0;
            }
            self.kill_unit(u);
        }
        true
    }

    /// Removes the front entry. Later entries are kept out of the queue until the next push, as
    /// the original's ring of slots does when the front one is done.
    pub(crate) fn build_queue_clear_single(&mut self, u: UnitId) {
        if self.units[u].build_queue.is_empty() {
            return;
        }
        self.units[u].build_queue.remove(0);
        self.units[u].build_queue_limbo = std::mem::take(&mut self.units[u].build_queue);
    }

    pub(crate) fn cancel_build_queue_entry(&mut self, u: UnitId, index: usize) {
        if index >= self.units[u].build_queue.len() {
            return;
        }
        let unit_type = self.units[u].build_queue[index];
        self.units[u].build_queue.remove(index);
        if index != 0 || self.units[u].current_build_unit.is_none() {
            if !self.ut_building(unit_type) {
                self.refund_unit_costs(self.units[u].owner, unit_type);
            }
        } else {
            self.cancel_building_unit(self.units[u].current_build_unit);
        }
    }

    pub(crate) fn cancel_build_queue(&mut self, u: UnitId) {
        while !self.units[u].build_queue.is_empty() {
            self.cancel_build_queue_entry(u, self.units[u].build_queue.len() - 1);
        }
    }

    pub(crate) fn unit_addon(&self, u: UnitId) -> UnitId {
        if self.ut_building(self.units[u].unit_type) {
            self.units[u].building_addon
        } else {
            UnitId::NONE
        }
    }

    pub(crate) fn unit_has_addon(&self, u: UnitId, unit_type_id: UnitTypeId) -> bool {
        self.ut_building(self.units[u].unit_type)
            && self.units[u].building_addon.is_some()
            && self.unit_is(
                self.units[self.units[u].building_addon].unit_type,
                unit_type_id,
            )
    }

    pub(crate) fn unit_is_building_addon(&self, u: UnitId) -> bool {
        if self.units[u].secondary_order_type == Some(OrderId::BuildAddon) {
            if self.u_grounded_building(u)
                && self.units[u].current_build_unit.is_some()
                && !self.u_completed(self.units[u].current_build_unit)
            {
                return true;
            }
        }
        false
    }

    pub(crate) fn unit_is_building_protoss_thing(&self, u: UnitId) -> bool {
        if self.units[u].secondary_order_type == Some(OrderId::PlaceProtossBuilding) {
            if self.u_grounded_building(u)
                && self.units[u].order_target.unit.is_some()
                && !self.u_completed(self.units[u].order_target.unit)
            {
                return true;
            }
        }
        false
    }

    pub(crate) fn unit_is_constructing(&self, u: UnitId) -> bool {
        if !self.units[u].build_queue.is_empty() {
            return true;
        }
        if self.unit_is_building_addon(u) {
            return true;
        }
        if self.unit_is_building_protoss_thing(u) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_researching(&self, u: UnitId) -> bool {
        self.units[u].building_researching_type.is_some()
    }

    pub(crate) fn unit_is_upgrading(&self, u: UnitId) -> bool {
        self.units[u].building_upgrading_type.is_some()
    }
}
