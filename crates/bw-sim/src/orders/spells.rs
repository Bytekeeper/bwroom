use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Xy};

impl Sim {
    pub(crate) fn unit_tech_target_valid(
        &self,
        u: UnitId,
        tech: TechTypeId,
        target: UnitId,
    ) -> bool {
        if self.units[target].stasis_timer != 0 {
            return false;
        }
        let target_type = self.units[target].unit_type;
        match self.techt(tech).id {
            TechTypeId::Feedback => {
                if self.ut_building(target_type) {
                    return false;
                }
                if !self.ut_has_energy(target_type) {
                    return false;
                }
                if self.u_hallucination(target) {
                    return false;
                }
                true
            }
            TechTypeId::MindControl => {
                if self.units[target].owner == self.units[u].owner {
                    return false;
                }
                if self.ut_building(target_type) {
                    return false;
                }
                if self.unit_is(target_type, UnitTypeId::TerranVultureSpiderMine) {
                    return false;
                }
                if self.unit_is(target_type, UnitTypeId::ZergLarva) {
                    return false;
                }
                if self.unit_is_egg(target_type) {
                    return false;
                }
                if self.unit_is(target_type, UnitTypeId::ProtossInterceptor) {
                    return false;
                }
                if self.unit_is(target_type, UnitTypeId::ProtossScarab) {
                    return false;
                }
                true
            }
            TechTypeId::Hallucination => {
                if self.ut_building(target_type) {
                    return false;
                }
                if self.unit_is(target_type, UnitTypeId::ProtossInterceptor) {
                    return false;
                }
                true
            }
            TechTypeId::DefensiveMatrix
            | TechTypeId::Irradiate
            | TechTypeId::Restoration
            | TechTypeId::OpticalFlare => {
                if self.ut_building(target_type) {
                    return false;
                }
                true
            }
            TechTypeId::Consume => {
                if self.ut_building(target_type) {
                    return false;
                }
                if self.units[target].owner != self.units[u].owner {
                    return false;
                }
                if self.unit_race(target_type) == RACE_TERRAN {
                    return false;
                }
                if self.unit_is(target_type, UnitTypeId::ZergLarva) {
                    return false;
                }
                true
            }
            _ => false,
        }
    }

    pub(crate) fn spell_order_valid(&self, u: UnitId) -> bool {
        let order_type = self.ordert(self.units[u].order_type);
        if order_type.targets_enemies {
            // The original reads the script's unit here, not u.
            let weapon = self.ordert(self.units[self.iscript_unit].order_type).weapon;
            let Some(weapon) = weapon else {
                return false;
            };
            return self.weapon_can_target_unit_from(weapon, self.units[u].order_target.unit, u);
        }
        match order_type.tech_type {
            None => true,
            Some(TechTypeId::SpiderMines) => {
                (self.tiles[self.tile_index(self.units[u].order_target.pos)].flags
                    & (tile_flags::WALKABLE | tile_flags::HAS_CREEP))
                    != 0
            }
            Some(
                TechTypeId::EMPShockwave
                | TechTypeId::ScannerSweep
                | TechTypeId::DarkSwarm
                | TechTypeId::Plague
                | TechTypeId::Ensnare
                | TechTypeId::PsionicStorm
                | TechTypeId::Recall
                | TechTypeId::StasisField
                | TechTypeId::DisruptionWeb
                | TechTypeId::Maelstrom,
            ) => true,
            Some(tech) => {
                let target = self.units[u].order_target.unit;
                if target.is_none() || self.u_invincible(target) {
                    return false;
                }
                self.unit_tech_target_valid(u, tech, target)
            }
        }
    }

    pub(crate) fn is_spell(&mut self, weapon_type: WeaponTypeId) -> bool {
        let id = self.wt(weapon_type).id;
        if id == WeaponTypeId::SpiderMines {
            return true;
        }
        if id == WeaponTypeId::Lockdown {
            return true;
        }
        if id == WeaponTypeId::EMPShockwave {
            return true;
        }
        if id == WeaponTypeId::Irradiate {
            return true;
        }
        if id == WeaponTypeId::Unk50 {
            return true;
        }
        if id == WeaponTypeId::Unk51 {
            return true;
        }
        if id == WeaponTypeId::SuicideInfestedTerran {
            return true;
        }
        if id == WeaponTypeId::Parasite {
            return true;
        }
        if id == WeaponTypeId::SpawnBroodlings {
            return true;
        }
        if id == WeaponTypeId::Ensnare {
            return true;
        }
        if id == WeaponTypeId::DarkSwarm {
            return true;
        }
        if id == WeaponTypeId::Plague {
            return true;
        }
        if id == WeaponTypeId::Consume {
            return true;
        }
        if id == WeaponTypeId::Unk68 {
            return true;
        }
        if id == WeaponTypeId::PsiAssault {
            return true;
        }
        if id == WeaponTypeId::Scarab {
            return true;
        }
        if id == WeaponTypeId::StasisField {
            return true;
        }
        if id == WeaponTypeId::PsionicStorm {
            return true;
        }
        if id == WeaponTypeId::Restoration {
            return true;
        }
        if id == WeaponTypeId::MindControl {
            return true;
        }
        if id == WeaponTypeId::Feedback {
            return true;
        }
        if id == WeaponTypeId::OpticalFlare {
            return true;
        }
        if id == WeaponTypeId::Maelstrom {
            return true;
        }
        false
    }

    pub(crate) fn order_CastScannerSweep(&mut self, u: UnitId) {
        let energy_cost = Fp8::integer(self.techt(TechTypeId::ScannerSweep).energy_cost);
        if self.units[u].energy < energy_cost {
            self.order_done(u, OrderTarget::default());
            return;
        }
        let scan_type = UnitTypeId::SpellScannerSweep;
        let pos =
            self.restrict_move_target_to_valid_bounds(scan_type, self.units[u].order_target.pos);
        let scan = self.create_unit(scan_type, pos, self.units[u].owner);
        if scan.is_some() {
            self.finish_building_unit(scan);
            self.complete_unit(scan);
            self.order_done(u, OrderTarget::default());
            self.units[u].energy -= energy_cost;
            self.play_sound(388, None, u, false);
        } else {
            self.display_last_error_for_player(self.units[u].owner);
            self.order_done(u, OrderTarget::default());
        }
    }

    pub(crate) fn order_Scanner(&mut self, u: UnitId) {
        if self.units[u].order_signal & 4 != 0 {
            self.units[u].order_signal &= !4;
            self.kill_unit(u);
        }
    }

    pub(crate) fn order_CastDefensiveMatrix(&mut self, u: UnitId) {
        let tech = TechTypeId::DefensiveMatrix;
        let range = self.unit_sight_range(u, true);
        if self.spell_cast_target_movement(u, tech, range) {
            let cost = Fp8::integer(self.techt(tech).energy_cost);
            self.units[u].energy -= cost;
            let target = self.units[u].order_target.unit;
            self.units[target].defensive_matrix_hp = Fp8::integer(250);
            self.units[target].defensive_matrix_timer = 168;
            self.create_defensive_matrix_image(target);
            self.play_sound(349, None, u, false);
            self.create_image(
                ImageTypeId::IMAGEID_Science_Vessel_Overlay_Part2,
                self.units[u].sprite,
                Xy::default(),
                ImageOrder::Above,
                ImageId::NONE,
            );
            self.order_done(u, OrderTarget::default());
        }
    }

    pub(crate) fn order_Spell(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if self.units[u].order_state == 2 {
            if self.units[u].order_signal & 2 != 0 {
                self.units[u].order_signal &= !2;
                self.order_done(u, OrderTarget::default());
            } else {
                if target.is_some() {
                    self.units[u].order_target.pos =
                        self.sprites[self.units[target].sprite].position;
                    self.set_next_target_waypoint(
                        FlingyId::Unit(u),
                        self.sprites[self.units[target].sprite].position,
                    );
                }
            }
            return;
        }
        if !self.spell_order_valid(u) {
            self.stop_unit(u);
            self.order_done(u, OrderTarget::default());
            return;
        }
        let tech = self.ordert(self.units[u].order_type).tech_type;
        if let Some(tech) = tech
            && self.units[u].energy < Fp8::integer(self.techt(tech).energy_cost)
        {
            self.order_done(u, OrderTarget::default());
            return;
        }
        let weapon = self.ordert(self.units[u].order_type).weapon.unwrap();
        if target.is_some() {
            self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
        }
        self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
        let is_in_range = if !self.unit_can_see_order_target(u) {
            false
        } else if target.is_some() {
            let mut range = self.weapon_max_range(u, weapon);
            range += self.unit_target_movement_range(FlingyId::Unit(u), FlingyId::Unit(target));
            self.unit_target_in_range(u, target, range)
        } else {
            let mut range = self.weapon_max_range(u, weapon);
            range += self.unit_halt_distance(FlingyId::Unit(u)).integer_part();
            self.xy_fp8_length(
                self.to_xy_fp8(self.units[u].order_target.pos) - self.units[u].exact_position,
            )
            .integer_part()
                <= range
        };
        if is_in_range {
            if !self.u_movement_flag(FlingyId::Unit(u), 4) {
                self.stop_unit(u);
            }
            if self.units[u].spell_cooldown == 0
                && self.unit_can_fire_weapon(u, weapon)
                && !self.u_movement_flag(FlingyId::Unit(u), 2)
                && self.unit_is_at_move_target(FlingyId::Unit(u))
            {
                if let Some(tech) = tech {
                    let cost = Fp8::integer(self.techt(tech).energy_cost);
                    self.units[u].energy -= cost;
                }
                let cooldown = self.get_modified_weapon_cooldown(u, weapon);
                let r = self.lcg_rand(49);
                self.units[u].spell_cooldown = cooldown + (r & 3) - 1;
                self.u_set_movement_flag(FlingyId::Unit(u), 8);
                self.units[u].order_signal &= !2;
                let animation = self.ordert(self.units[u].order_type).animation;
                let anim = Anim::from_raw(animation)
                    .unwrap_or_else(|| panic!("order has no animation {animation}"));
                self.sprite_run_anim(self.units[u].sprite, anim);
                self.units[u].order_state = 2;
            }
        } else {
            if target.is_some() {
                if self.units[u].order_state == 0 {
                    self.move_to_target(u, target);
                } else {
                    self.try_follow_unit(u, target);
                }
            } else {
                if self.units[u].move_target_timer == 0 {
                    self.set_unit_move_target(u, self.units[u].order_target.pos);
                }
            }
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            if self.unit_is_at_move_target(FlingyId::Unit(u)) && self.u_immovable(u) {
                self.order_done(u, OrderTarget::default());
                return;
            }
        }
        if self.units[u].order_state == 0 {
            self.units[u].order_state = 1;
        }
    }

    pub(crate) fn order_HealMove(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_some() {
            if self.medic_can_heal_target(u, target) {
                self.set_unit_order_on_unit(u, OrderId::MedicHeal, target);
                self.move_to_target(u, target);
                return;
            }
            self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
        }
        if self.units[u].move_target_timer == 0 {
            self.set_unit_move_target(u, self.units[u].order_target.pos);
        }
        if self.unit_is_at_move_target(FlingyId::Unit(u)) {
            self.order_done(u, OrderTarget::default());
            return;
        }
        if self.units[u].main_order_timer == 0 {
            self.units[u].main_order_timer = 15;
            let heal_target = self.find_medic_target(u);
            if heal_target.is_some() {
                let prev_target_pos = self.units[u].order_target.pos;
                self.set_unit_order_on_unit(u, OrderId::MedicHeal, heal_target);
                self.move_to_target(u, heal_target);
                if target.is_some() {
                    self.queue_order_back(
                        u,
                        OrderId::HealMove,
                        OrderTarget {
                            position: self.sprites[self.units[target].sprite].position,
                            unit: target,
                            ..Default::default()
                        },
                    );
                } else {
                    self.queue_order_back(
                        u,
                        OrderId::HealMove,
                        OrderTarget {
                            position: prev_target_pos,
                            ..Default::default()
                        },
                    );
                }
            }
        }
    }

    pub(crate) fn order_MedicHeal(&mut self, u: UnitId) {
        let r = self.medic_try_heal(u);
        if r == 0 {
            self.stop_unit(u);
            self.order_done(u, OrderTarget::default());
            return;
        }
        let target = self.units[u].order_target.unit;
        if self.units[u].order_state == 0 {
            if target.is_some()
                && self.try_follow_unit(u, target)
                && (!self.unit_is_at_move_target(FlingyId::Unit(u)) || !self.u_immovable(u))
            {
                if self.unit_target_in_range(u, target, 30) {
                    self.stop_unit(u);
                    self.units[u].order_state = 1;
                }
            } else {
                self.order_done(u, OrderTarget::default());
            }
        } else {
            if r == 1 {
                if (!self.units[u].order_signal & 1) != 0 {
                    self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
                    if self.unit_order_queue[u.idx()].is_empty()
                        || self.orders[self.unit_order_queue[u.idx()].first].order_type
                            != OrderId::MedicHealToIdle
                    {
                        self.queue_order_front(u, OrderId::MedicHealToIdle, OrderTarget::default());
                    }
                }
                self.set_next_target_waypoint(
                    FlingyId::Unit(u),
                    self.sprites[self.units[target].sprite].position,
                );
            } else {
                self.units[u].order_state = 0;
            }
        }
    }

    pub(crate) fn order_MedicHealToIdle(&mut self, u: UnitId) {
        if (!self.units[u].movement_flags & 2) != 0 {
            self.sprite_run_anim(self.units[u].sprite, Anim::WalkingToIdle);
        }
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_MedicIdle(&mut self, u: UnitId) {
        let target = self.find_medic_target(u);
        if target.is_some() {
            self.set_unit_order_on_unit(u, OrderId::MedicHeal, target);
            self.move_to_target(u, target);
        }
    }

    pub(crate) fn order_MedicHoldPosition(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            self.stop_unit(u);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
            self.u_set_status_flag(u, unit_status::READY_TO_ATTACK);
            if self.units[u].subunit.is_some() {
                self.u_set_status_flag(self.units[u].subunit, unit_status::READY_TO_ATTACK);
            }
            self.units[u].order_state = 1;
            self.sprite_run_anim(self.units[u].sprite, Anim::WalkingToIdle);
        }
        let r = self.medic_try_heal(u);
        if r == 1 {
            if (!self.units[u].order_signal & 1) != 0 {
                self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
                if self.unit_order_queue[u.idx()].is_empty()
                    || self.orders[self.unit_order_queue[u.idx()].first].order_type
                        != OrderId::MedicHealToIdle
                {
                    self.queue_order_front(u, OrderId::MedicHealToIdle, OrderTarget::default());
                }
            }
            self.set_next_target_waypoint(
                FlingyId::Unit(u),
                self.sprites[self.units[self.units[u].order_target.unit].sprite].position,
            );
        } else {
            if r == 3 {
                self.units[u].order_target.unit = UnitId::NONE;
            }
            self.sprite_run_anim(self.units[u].sprite, Anim::WalkingToIdle);
            if self.units[u].main_order_timer == 0 {
                self.units[u].main_order_timer = 15;
                let target = self.find_medic_target(u);
                self.units[u].order_target.unit = target;
                if target.is_some() {
                    self.units[u].order_target.pos =
                        self.sprites[self.units[target].sprite].position;
                }
            }
        }
    }

    pub(crate) fn order_NukeTrain(&mut self, u: UnitId) {
        if !self.unit_is(self.units[u].unit_type, UnitTypeId::TerranNuclearSilo) {
            panic!("order_NukeTrain: unit is not a nuclear silo");
        }
        if self.units[u].order_state == 0 {
            if self.units[u].current_build_unit.is_some() {
                self.units[u].silo_nuke = self.units[u].current_build_unit;
                let build_unit = self.units[u].current_build_unit;
                self.units[build_unit].connected_unit = u;
                self.units[u].order_state = 1;
            }
        } else {
            if self.units[u].silo_nuke.is_some() {
                if self.u_completed(self.units[u].silo_nuke) {
                    self.units[u].silo_ready = true;
                    self.units[u].order_state = 0;
                }
            } else {
                self.units[u].order_state = 0;
            }
        }
    }

    pub(crate) fn order_NukePaint(&mut self, u: UnitId) {
        if self.units[u].order_target.unit.is_some() {
            self.set_unit_order_on_unit(u, OrderId::NukeUnit, u);
        } else {
            self.set_unit_order_at(
                u,
                OrderId::CastNuclearStrike,
                self.units[u].order_target.pos,
            );
        }
    }

    pub(crate) fn order_NukeUnit(&mut self, u: UnitId) {
        if self.units[u].order_target.unit.is_none() {
            self.stop_unit(u);
            self.order_done(u, OrderTarget::default());
            return;
        }
        self.units[u].order_target.pos =
            self.sprites[self.units[self.units[u].order_target.unit].sprite].position;
        self.order_CastNuclearStrike(u);
    }

    pub(crate) fn order_CastNuclearStrike(&mut self, u: UnitId) {
        self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
        if self
            .xy_fp8_length(
                self.units[u].exact_position - self.to_xy_fp8(self.units[u].order_target.pos),
            )
            .integer_part()
            > self.unit_sight_range(u, false)
        {
            if self.units[u].move_target_timer == 0 {
                self.set_unit_move_target(u, self.units[u].order_target.pos);
            }
            return;
        }
        self.stop_unit(u);
        if !self.is_facing_next_target_waypoint(u, Fp8(1)) {
            return;
        }
        let mut silo = UnitId::NONE;
        let mut it = self.player_units[self.units[u].owner as usize].first;
        while it.is_some() {
            let n = it;
            if self.unit_is(self.units[n].unit_type, UnitTypeId::TerranNuclearSilo)
                && self.units[n].silo_nuke.is_some()
                && self.units[n].silo_ready
            {
                silo = n;
                break;
            }
            it = self.player_unit_links[n].next;
        }
        if silo.is_none() {
            self.order_done(u, OrderTarget::default());
            return;
        }
        self.play_sound(239, None, u, false);
        let nuke = self.units[silo].silo_nuke;
        self.units[silo].silo_nuke = UnitId::NONE;
        self.units[silo].silo_ready = false;
        self.set_unit_order_at(nuke, OrderId::NukeLaunch, self.units[u].order_target.pos);
        self.units[nuke].connected_unit = u;
        self.set_sprite_images_heading_by_index(self.units[nuke].sprite, 0);
        self.show_unit(nuke);
        self.units[u].connected_unit = nuke;
        self.set_unit_order_at(
            u,
            OrderId::NukeTrack,
            self.sprites[self.units[u].sprite].position,
        );
    }

    pub(crate) fn order_NukeLaunch(&mut self, u: UnitId) {
        if self.units[u].connected_unit.is_none() && self.units[u].order_state < 5 {
            self.kill_unit(u);
            return;
        }
        if self.units[u].order_state == 0 {
            self.play_sound(84, None, u, false);
            let target_pos = Xy::new(
                self.sprites[self.units[u].sprite].position.x,
                self.ut(self.units[u].unit_type).dimensions.from.y,
            );
            self.set_unit_move_target(u, target_pos);
            self.set_next_target_waypoint(FlingyId::Unit(u), target_pos);
            self.units[u].main_order_timer = 90;
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            if self.units[u].main_order_timer <= 45
                || self.unit_is_at_move_target(FlingyId::Unit(u))
            {
                self.play_sound(127, None, UnitId::NONE, true);
                self.units[u].order_state = 2;
            }
        } else if self.units[u].order_state == 2 {
            if self.units[u].main_order_timer == 0 || self.unit_is_at_move_target(FlingyId::Unit(u))
            {
                self.hide_unit(u, true);
                let connected = self.units[u].connected_unit;
                self.units[connected].connected_unit = u;
                self.stop_unit(u);
                self.units[u].order_state = 3;
            }
        } else if self.units[u].order_state == 3 {
            if (!self.units[u].movement_flags & 2) != 0 {
                self.sprite_run_anim(self.units[u].sprite, Anim::WarpIn);
                self.units[u].order_state = 4;
            }
        } else if self.units[u].order_state == 4 {
            if self.units[u].order_signal & 2 != 0 {
                self.units[u].order_signal &= !2;
                let dimensions = self.ut(self.units[u].unit_type).dimensions;
                let mut appear_at_pos = Xy::default();
                appear_at_pos.x =
                    std::cmp::max(dimensions.from.x, self.units[u].order_target.pos.x);
                appear_at_pos.y =
                    std::cmp::max(dimensions.from.y, self.units[u].order_target.pos.y - 320);
                self.move_unit(u, appear_at_pos);
                self.set_unit_heading(u, Direction(-128));
                self.set_unit_move_target(u, self.units[u].order_target.pos);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
                self.show_unit(u);
                self.units[u].order_state = 5;
            }
        } else if self.units[u].order_state == 5 {
            if self
                .xy_fp8_length(
                    self.units[u].exact_position - self.to_xy_fp8(self.units[u].move_target.pos),
                )
                .integer_part()
                <= 10
            {
                self.units[u].order_target.unit = u;
                self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
                self.units[u].order_state = 6;
            }
        } else if self.units[u].order_state == 6 {
            if self.units[u].order_signal & 1 != 0 {
                self.units[u].order_signal &= !1;
                self.units[u].user_action_flags |= 4;
                self.kill_unit(u);
            }
        }
    }

    pub(crate) fn order_NukeTrack(&mut self, u: UnitId) {
        if !self.unit_is_ghost(self.units[u].unit_type) {
            panic!("order_NukeTrack: unit is not a ghost");
        }
        if self.units[u].order_state == 0 {
            self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
            let mut pos = Xy::default();
            if self.units[u].connected_unit.is_some() {
                pos = self.units[self.units[u].connected_unit].order_target.pos;
            }
            let t = self.create_thingy(
                SpriteTypeId::SPRITEID_Nuke_Target_Dot,
                pos,
                self.units[u].owner,
            );
            self.units[u].ghost_nuke_dot = t;
            if t.is_some() {
                let t_sprite = self.thingies[t].sprite;
                self.sprites[t_sprite].elevation_level =
                    self.sprites[self.units[u].sprite].elevation_level + 1;
                if !self.us_hidden(ThingyRef::Thingy(t)) {
                    let visibility = self.tile_visibility(self.sprites[t_sprite].position) as i32;
                    self.set_sprite_visibility(t_sprite, visibility);
                }
            }
            self.units[u].order_state = 6;
        } else if self.units[u].order_state == 6 {
            if self.units[u].connected_unit.is_none()
                || self.units[self.units[u].connected_unit].order_state == 5
            {
                if self.unit_order_queue[u.idx()].is_empty() {
                    self.set_queued_order(
                        u,
                        false,
                        self.ut(self.units[u].unit_type).return_to_idle,
                        OrderTarget::default(),
                    );
                }
                self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.order_done(u, OrderTarget::default());
                self.sprite_run_anim(self.units[u].sprite, Anim::WalkingToIdle);
                if self.units[u].ghost_nuke_dot.is_some() {
                    self.sprite_run_anim(
                        self.thingies[self.units[u].ghost_nuke_dot].sprite,
                        Anim::Death,
                    );
                    self.units[u].ghost_nuke_dot = ThingyId::NONE;
                }
            }
        }
    }

    pub(crate) fn spell_cast_target_movement(
        &mut self,
        u: UnitId,
        tech: TechTypeId,
        range: i32,
    ) -> bool {
        let mut range = range;
        let target = self.units[u].order_target.unit;
        if target.is_none() || !self.spell_order_valid(u) {
            self.order_done(u, OrderTarget::default());
            return false;
        }
        if self.units[u].energy < Fp8::integer(self.techt(tech).energy_cost) {
            self.order_done(u, OrderTarget::default());
            return false;
        }
        let target_position = self.sprites[self.units[target].sprite].position;
        self.units[u].order_target.pos = target_position;
        self.set_next_target_waypoint(FlingyId::Unit(u), target_position);
        if self.unit_can_see_target(u, target) {
            if self.u_movement_flag(FlingyId::Unit(u), 2) {
                let direction_difference = self.units[target].next_velocity_direction
                    - self.units[u].next_velocity_direction;
                if !self.u_movement_flag(FlingyId::Unit(target), 2)
                    || Fp8(direction_difference.0 as i32).abs() > Fp8(32)
                {
                    range += self.unit_halt_distance(FlingyId::Unit(u)).integer_part();
                }
            }
            if self.unit_target_in_range(u, target, range) {
                self.stop_unit(u);
                return self.is_facing_next_target_waypoint(u, Fp8(5));
            }
        }
        if self.unit_is_at_move_target(FlingyId::Unit(u)) && self.u_immovable(u) {
            self.stop_unit(u);
            self.order_done(u, OrderTarget::default());
            return false;
        }
        self.try_follow_unit(u, target);
        false
    }

    pub(crate) fn make_unit_hallucination(&mut self, u: UnitId) {
        self.increment_unit_counts(u, -1);
        if self.u_completed(u) {
            self.add_completed_unit(u, -1, true);
        }
        self.u_set_status_flag(u, unit_status::HALLUCINATION);
        self.u_set_status_flag(u, unit_status::COMPLETED);
        self.increment_unit_counts(u, 1);
        self.add_completed_unit(u, 1, true);
        if !self.ut_turret(self.units[u].unit_type) {
            self.set_default_remove_timer(u);
            self.units[u].air_strength = self.get_unit_strength(u, false);
            self.units[u].ground_strength = self.get_unit_strength(u, true);
            self.set_secondary_order(u, OrderId::Hallucination2);
            let subunit = self.units[u].subunit;
            if subunit.is_some() {
                self.increment_unit_counts(subunit, -1);
                self.add_completed_unit(subunit, -1, true);
                self.u_set_status_flag(subunit, unit_status::HALLUCINATION);
                self.increment_unit_counts(subunit, 1);
                self.add_completed_unit(subunit, 1, true);
            }
            if self.unit_is_carrier(self.units[u].unit_type) {
                self.kill_interceptors(u);
            } else if self.unit_is_reaver(self.units[u].unit_type) {
                let mut it = self.carrier_inside_units[u.idx()].first;
                while it.is_some() {
                    let n = it;
                    self.make_unit_hallucination(n);
                    it = self.fighter_links[n].next;
                }
            }
        }
    }

    pub(crate) fn medic_can_heal_target(&self, u: UnitId, target: UnitId) -> bool {
        if target.is_none() || target == u {
            return false;
        }
        let target_type = self.units[target].unit_type;
        if !self.ut_organic(target_type) || self.ut_building(target_type) {
            return false;
        }
        if self.u_flying(target) || self.u_hallucination(target) {
            return false;
        }
        if self.units[target].hp >= self.ut(target_type).hitpoints {
            return false;
        }
        if self.unit_target_is_enemy(u, target) {
            return false;
        }
        if self.units[u].owner >= 8 || self.units[target].owner >= 8 {
            return false;
        }
        if self.unit_is_disabled(target) {
            return false;
        }
        true
    }

    pub(crate) fn find_medic_target(&self, u: UnitId) -> UnitId {
        if !self.unit_can_use_tech(u, TechTypeId::Healing) {
            return UnitId::NONE;
        }
        let area = self.square_at(self.sprites[self.units[u].sprite].position, 160);
        self.find_nearest_unit_to_unit(u, area, |target| {
            if self.units[target].is_being_healed {
                return false;
            }
            self.medic_can_heal_target(u, target)
        })
    }

    pub(crate) fn medic_try_heal(&mut self, u: UnitId) -> i32 {
        if !self.unit_can_use_tech(u, TechTypeId::Healing) {
            return 0;
        }
        let mut target = self.units[u].order_target.unit;
        if target.is_none() || !self.medic_can_heal_target(u, target) {
            return 0;
        }
        if self.units[target].is_being_healed {
            target = self.find_medic_target(u);
            if target.is_none() {
                return 0;
            }
            self.units[u].order_target.unit = target;
            self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
            self.move_to_target(u, target);
        }
        if !self.unit_target_in_range(u, target, 30) {
            return 3;
        }
        let mut heal_amount =
            self.ut(self.units[target].unit_type).hitpoints - self.units[target].hp;
        if heal_amount > Fp8(200) {
            heal_amount = Fp8(200);
        }
        let energy_required = heal_amount.div_int(2);
        if self.units[u].energy < energy_required {
            return 2;
        }
        self.units[u].energy -= energy_required;
        let new_hp = self.units[target].hp + heal_amount;
        self.set_unit_hp(target, new_hp);
        self.units[target].is_being_healed = true;
        1
    }

    pub(crate) fn create_hallucination(&mut self, source_unit: UnitId, owner: i32) -> UnitId {
        let source_type = self.units[source_unit].unit_type;
        let source_position = self.sprites[self.units[source_unit].sprite].position;
        let u = self.create_unit(source_type, source_position, owner);
        if u.is_none() {
            self.display_last_error_for_player(owner);
            return UnitId::NONE;
        }
        self.units[u].hp = self.ut(self.units[u].unit_type).hitpoints;
        self.make_unit_hallucination(u);
        let human_ai_idle = self.ut(self.units[u].unit_type).human_ai_idle;
        self.set_unit_order(u, human_ai_idle);
        if self.unit_is_reaver(self.units[source_unit].unit_type)
            && self.unit_is_reaver(self.units[u].unit_type)
        {
            let mut it = self.carrier_inside_units[source_unit.idx()].first;
            while it.is_some() {
                let source_n = it;
                let n = self.create_hallucination(source_n, owner);
                if n.is_some() {
                    self.hide_unit(n, true);
                    if self.unit_is_fighter(self.units[n].unit_type) {
                        self.units[n].fighter_parent = u;
                        self.units[n].fighter_is_outside = false;
                        self.carrier_inside_units[u.idx()].push_front(&mut self.fighter_links, n);
                        self.units[u].carrier_inside_count += 1;
                    }
                }
                it = self.fighter_links[source_n].next;
            }
            let mut it = self.carrier_outside_units[source_unit.idx()].first;
            while it.is_some() {
                let source_n = it;
                let n = self.create_hallucination(source_n, owner);
                if n.is_some() {
                    self.hide_unit(n, true);
                    if self.unit_is_fighter(self.units[n].unit_type) {
                        self.units[n].fighter_parent = u;
                        self.units[n].fighter_is_outside = false;
                        self.carrier_inside_units[u.idx()].push_front(&mut self.fighter_links, n);
                        self.units[u].carrier_inside_count += 1;
                    }
                }
                it = self.fighter_links[source_n].next;
            }
        }
        u
    }

    pub(crate) fn order_CastInfestation(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if self.units[u].order_state == 0 {
            if target.is_none() {
                self.order_done(u, OrderTarget::default());
                return;
            }
            if !self.unit_can_be_infested(target) {
                self.order_done(u, OrderTarget::default());
                return;
            }
            self.move_to_target_reset(u, target);
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                if target.is_some() && self.unit_can_be_infested(target) && !self.u_immovable(u) {
                    self.set_unit_order_on_unit(u, OrderId::InfestingCommandCenter, target);
                } else {
                    self.order_done(u, OrderTarget::default());
                }
            } else if target.is_some() {
                self.try_follow_unit(u, target);
            }
        }
    }

    pub(crate) fn order_InfestingCommandCenter(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if self.units[u].order_state == 0 {
            if target.is_some()
                && self.unit_can_be_infested(target)
                && self.units[target].order_type != OrderId::InfestedCommandCenter
            {
                self.hide_unit(u, true);
                self.set_unit_order_on_unit(target, OrderId::InfestedCommandCenter, u);
                self.units[u].remaining_build_time = 60;
                self.units[u].order_state = 3;
            } else {
                self.stop_unit(u);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                if self.unit_order_queue[u.idx()].is_empty() {
                    let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
                    self.set_queued_order(u, false, return_to_idle, OrderTarget::default());
                }
                self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.order_done(u, OrderTarget::default());
            }
        } else if self.units[u].order_state == 3 {
            if self.units[u].remaining_build_time != 0 {
                self.units[u].remaining_build_time -= 1;
                return;
            }
            let (res, pos) =
                self.find_unit_placement(u, self.sprites[self.units[u].sprite].position, false);
            if res {
                self.move_unit(u, pos);
                self.stop_unit(u);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                self.show_unit(u);
                if self.unit_order_queue[u.idx()].is_empty() {
                    let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
                    self.set_queued_order(u, false, return_to_idle, OrderTarget::default());
                }
                self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.order_done(u, OrderTarget::default());
            }
        }
    }

    pub(crate) fn order_InfestedCommandCenter(&mut self, u: UnitId) {
        let queen = self.units[u].order_target.unit;
        if queen.is_none() || !self.unit_can_be_infested(u) {
            self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
            self.order_done(u, OrderTarget::default());
            return;
        }
        if self.units[u].order_state == 0 {
            self.units[u].remaining_build_time = 3;
            self.units[u].order_state = 2;
            return;
        }
        if self.units[u].remaining_build_time != 0 {
            self.units[u].remaining_build_time -= 1;
            return;
        }
        self.units[u].remaining_build_time = 0xffff;
        if self.unit_addon(u).is_some() {
            self.building_abandon_addon(u);
        }
        if self.unit_is_factory(u) {
            self.units[u].building_rally.unit = u;
        }
        let new_type = self.ut(self.units[u].unit_type).infestation_unit.unwrap();
        if !self.units_share_unions(self.units[u].unit_type, new_type) {
            panic!("order_InfestedCommandCenter: can't change unit type due to unions mismatch");
        }
        self.increment_unit_counts(u, -1);
        if self.u_completed(u) {
            self.add_completed_unit(u, -1, false);
        }
        self.units[u].unit_type = new_type;
        self.increment_unit_counts(u, 1);
        if self.u_completed(u) {
            self.add_completed_unit(u, 1, false);
        }
        self.set_unit_owner(u, self.units[queen].owner, true);
        self.set_sprite_owner(u, self.units[queen].owner);
        self.units[u].secondary_order_type = None;
        self.set_secondary_order(u, OrderId::Nothing);
        self.cancel_build_queue(u);
        while !self.unit_order_queue[u.idx()].is_empty() {
            self.remove_queued_order(u, self.unit_order_queue[u.idx()].first);
        }
        if self.u_grounded_building(u) {
            self.sprite_run_anim(self.units[u].sprite, Anim::WorkingToIdle);
        }
        let construction_animation = self.ut(self.units[u].unit_type).construction_animation;
        if construction_animation != ImageTypeId::None {
            self.create_image(
                construction_animation,
                self.units[u].sprite,
                Xy::default(),
                ImageOrder::Above,
                ImageId::NONE,
            );
        }
        self.set_unit_hp(u, self.ut(self.units[u].unit_type).hitpoints);
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_CastRecall(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            let energy_cost = self.techt(TechTypeId::Recall).energy_cost;
            if self.units[u].energy < Fp8::integer(energy_cost) {
                self.order_done(u, OrderTarget::default());
                return;
            }
            self.units[u].energy -= Fp8::integer(energy_cost);
            if self.units[u].order_target.unit.is_some() {
                self.units[u].order_target.pos =
                    self.sprites[self.units[self.units[u].order_target.unit].sprite].position;
            }
            let t = self.create_thingy(
                SpriteTypeId::SPRITEID_Recall_Field,
                self.units[u].order_target.pos,
                0,
            );
            if t.is_some() {
                let t_sprite = self.thingies[t].sprite;
                self.sprites[t_sprite].elevation_level =
                    self.sprites[self.units[u].sprite].elevation_level + 1;
                if !self.us_hidden(ThingyRef::Thingy(t)) {
                    let t_sprite = self.thingies[t].sprite;
                    self.set_sprite_visibility(
                        t_sprite,
                        self.tile_visibility(self.sprites[t_sprite].position) as i32,
                    );
                }
            }
            let id = 550 + self.lcg_rand(17) % 2;
            let position = self.units[u].order_target.pos;
            self.play_sound(id, Some(position), UnitId::NONE, false);
            self.units[u].main_order_timer = 22;
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 && self.units[u].main_order_timer == 0 {
            let mut n_recalled = 0;
            let mut targets: Vec<UnitId> = Vec::new();
            let mut f =
                self.finder_begin(self.square_at(self.units[u].order_target.pos, 64), false);
            loop {
                let target = self.finder_next(&mut f);
                if target.is_none() {
                    break;
                }
                if target == u {
                    continue;
                }
                if self.units[target].owner != self.units[u].owner {
                    continue;
                }
                if self.us_hidden(ThingyRef::Unit(target)) {
                    continue;
                }
                if self.ut_building(self.units[target].unit_type) {
                    continue;
                }
                if self.u_invincible(target) {
                    continue;
                }
                if self.u_hallucination(target) {
                    continue;
                }
                if self.u_burrowed(target) {
                    continue;
                }
                if self.unit_is(self.units[target].unit_type, UnitTypeId::ZergLarva) {
                    continue;
                }
                if self.unit_is(self.units[target].unit_type, UnitTypeId::ZergEgg) {
                    continue;
                }
                if self.unit_is(self.units[target].unit_type, UnitTypeId::ZergLurkerEgg) {
                    continue;
                }

                targets.push(target);
            }
            self.finder_end(f);
            for target in targets {
                let target_pos = self.sprites[self.units[target].sprite].position;
                self.move_unit(target, self.sprites[self.units[u].sprite].position);
                let r = self.find_unit_placement(
                    target,
                    self.sprites[self.units[u].sprite].position,
                    false,
                );
                if !r.0 {
                    self.move_unit(target, target_pos);
                    continue;
                }

                let mut it = self.visible_units.first;
                while it.is_some() {
                    let n = it;
                    self.remove_unit_target_references(n, target);
                    it = self.unit_links[n].next;
                }
                let mut it = self.active_bullets.first;
                while it.is_some() {
                    let n = it;
                    self.remove_bullet_target_references(n, target);
                    it = self.bullet_links[n].next;
                }
                self.unit_finder_remove(target);
                if self.u_grounded_building(target) {
                    self.set_unit_tiles_unoccupied(
                        self.units[target].unit_type,
                        self.sprites[self.units[target].sprite].position,
                    );
                }
                if self.u_flying(target) {
                    self.decrement_repulse_field(target);
                }
                self.reset_movement_state(target);

                self.move_unit(target, r.1);
                self.refresh_unit_position(target);
                if !self.unit_is(self.units[target].unit_type, UnitTypeId::ZergCocoon) {
                    self.set_unit_order(
                        target,
                        self.ut(self.units[target].unit_type).return_to_idle,
                    );
                }
                let t = self.create_thingy(SpriteTypeId::SPRITEID_Recall_Field, r.1, 0);
                if t.is_some() {
                    let t_sprite = self.thingies[t].sprite;
                    self.sprites[t_sprite].elevation_level =
                        self.sprites[self.units[target].sprite].elevation_level + 1;
                    if !self.us_hidden(ThingyRef::Thingy(t)) {
                        let t_sprite = self.thingies[t].sprite;
                        self.set_sprite_visibility(
                            t_sprite,
                            self.tile_visibility(self.sprites[t_sprite].position) as i32,
                        );
                    }
                }
                let connected = self.units[target].connected_unit;
                if self.unit_is_ghost(self.units[target].unit_type)
                    && connected.is_some()
                    && self.unit_is(
                        self.units[connected].unit_type,
                        UnitTypeId::TerranNuclearMissile,
                    )
                {
                    self.units[connected].connected_unit = UnitId::NONE;
                    self.units[target].connected_unit = UnitId::NONE;
                }
                n_recalled += 1;
            }
            if n_recalled != 0 {
                let id = 552 + self.lcg_rand(18) % 2;
                self.play_sound(id, None, u, false);
            }
            self.order_done(u, OrderTarget::default());
        }
    }

    pub(crate) fn order_CastMindControl(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none() || self.units[target].owner == self.units[u].owner {
            self.order_done(u, OrderTarget::default());
            return;
        }
        let tech = TechTypeId::MindControl;
        if self.spell_cast_target_movement(u, tech, self.unit_sight_range(u, true)) {
            if self.u_hallucination(target) {
                self.kill_unit(target);
            } else {
                self.create_sized_image(
                    target,
                    ImageTypeId::IMAGEID_Mind_Control_Hit_Small,
                    true,
                    ImageOrder::Top,
                );
                self.trigger_give_unit_to(target, self.units[u].owner);
                if self.unit_is(self.units[target].unit_type, UnitTypeId::ProtossDarkArchon) {
                    self.units[target].energy = Fp8(0);
                }
                self.order_done(target, OrderTarget::default());
            }
            let energy_cost = Fp8::integer(self.techt(tech).energy_cost);
            self.units[u].energy -= energy_cost;
            self.units[u].shield_points = Fp8(0);
            self.order_done(u, OrderTarget::default());
            self.play_sound(1062, None, target, false);
        }
    }

    pub(crate) fn order_Feedback(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none()
            || !self.ut_has_energy(self.units[target].unit_type)
            || self.u_hallucination(target)
        {
            self.order_done(u, OrderTarget::default());
            return;
        }
        let tech = TechTypeId::Feedback;
        if self.spell_cast_target_movement(u, tech, self.unit_sight_range(u, true)) {
            if self.units[target].energy != Fp8(0) {
                self.weapon_deal_damage(
                    WeaponTypeId::Feedback,
                    self.units[target].energy,
                    1,
                    target,
                    Direction(1),
                    u,
                    self.units[u].owner,
                );
                self.units[target].energy = Fp8(0);
                let energy_cost = Fp8::integer(self.techt(tech).energy_cost);
                self.units[u].energy -= energy_cost;
                self.play_sound(1061, None, target, false);
                if self.unit_dying(target) {
                    let sprite_id = SpriteTypeId(
                        (SpriteTypeId::SPRITEID_Feedback_Hit_Small.0 as i32
                            + self.unit_sprite_size(self.units[target].unit_type))
                            as u16,
                    );
                    let t = self.create_thingy(
                        sprite_id,
                        self.sprites[self.units[u].sprite].position,
                        0,
                    );
                    if t.is_some() {
                        let t_sprite = self.thingies[t].sprite;
                        self.sprites[t_sprite].elevation_level =
                            self.sprites[self.units[u].sprite].elevation_level + 1;
                        if !self.us_hidden(ThingyRef::Thingy(t)) {
                            let t_sprite = self.thingies[t].sprite;
                            self.set_sprite_visibility(
                                t_sprite,
                                self.tile_visibility(self.sprites[t_sprite].position) as i32,
                            );
                        }
                    }
                } else {
                    self.create_sized_image(
                        u,
                        ImageTypeId::IMAGEID_Feedback_Small,
                        true,
                        ImageOrder::Top,
                    );
                }
            }
            self.order_done(u, OrderTarget::default());
        }
    }

    pub(crate) fn order_CastHallucination(&mut self, u: UnitId) {
        let tech = TechTypeId::Hallucination;
        if self.spell_cast_target_movement(u, tech, self.unit_sight_range(u, true)) {
            let target = self.units[u].order_target.unit;
            for _i in 0..2 {
                let n = self.create_hallucination(target, self.units[u].owner);
                if n.is_none() {
                    break;
                }
                let r =
                    self.find_unit_placement(n, self.sprites[self.units[n].sprite].position, false);
                if !r.0 {
                    self.destroy_unit(n);
                    break;
                }
                self.move_unit(n, r.1);
                if self.u_can_turn(n) {
                    let index = self.lcg_rand_range(32, 0, 32) as usize;
                    self.set_sprite_images_heading_by_index(self.units[n].sprite, index);
                    self.set_unit_heading(n, self.direction_from_index(8 * index));
                }
                self.show_unit(n);
            }
            let energy_cost = Fp8::integer(self.techt(tech).energy_cost);
            self.units[u].energy -= energy_cost;
            self.play_sound(618, None, self.units[u].order_target.unit, false);
            let image_unit = if self.units[target].subunit.is_some() {
                self.units[target].subunit
            } else {
                target
            };
            self.create_image(
                ImageTypeId::IMAGEID_Hallucination_Hit,
                self.units[image_unit].sprite,
                Xy::default(),
                ImageOrder::Top,
                ImageId::NONE,
            );
            self.order_done(u, OrderTarget::default());
        }
    }

    pub(crate) fn unit_can_be_infested(&self, u: UnitId) -> bool {
        if !self.unit_is(self.units[u].unit_type, UnitTypeId::TerranCommandCenter) {
            return false;
        }
        if !self.u_completed(u) {
            return false;
        }
        self.unit_hp_percent(u) < 50
    }
}
