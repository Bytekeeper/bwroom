use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8};

impl Sim {
    pub(crate) fn unit_can_fire_from_bunker(&mut self, u: UnitId) -> bool {
        if self.unit_is_marine(self.units[u].unit_type) {
            return true;
        }
        if self.unit_is_firebat(self.units[u].unit_type) {
            return true;
        }
        if self.unit_is_ghost(self.units[u].unit_type) {
            return true;
        }
        false
    }

    pub(crate) fn create_bunker_fire_animation(&mut self, u: UnitId) {
        let sprite: SpriteTypeId;
        let index: usize = (self.direction_index(self.units[u].heading) + 16) / 32 & 7;
        let heading: Direction;
        if self.unit_is_firebat(self.units[u].unit_type) {
            sprite = SpriteTypeId::SPRITEID_FlameThrower;
            heading = self.direction_from_index(
                16 * ((self.direction_index(self.units[u].heading) + 8) / 16 & 15),
            );
        } else {
            sprite = SpriteTypeId::SPRITEID_Bunker_Overlay;
            heading = self.direction_from_index(16 * 2 * index);
        }
        let offset = self.get_image_lo_offset(
            self.sprites[self.units[self.units[u].connected_unit].sprite].main_image,
            0,
            index,
            false,
        );
        let pos = self.sprites[self.units[u].sprite].position + offset;
        let t = self.create_thingy(sprite, pos, 0);
        if t.is_some() {
            let t_sprite = self.thingies[t].sprite;
            let elevation_level = self.sprites[self.units[u].sprite].elevation_level + 1;
            self.sprites[t_sprite].elevation_level = elevation_level;
            if !self.us_hidden(ThingyRef::Thingy(t)) {
                let visibility = self.tile_visibility(self.sprites[t_sprite].position) as i32;
                self.set_sprite_visibility(t_sprite, visibility);
            }
            let mut it = self.sprites[t_sprite].images.first;
            while it.is_some() {
                let i = it;
                self.set_image_heading(i, heading);
                it = self.image_links[i].next;
            }
        }
    }

    pub(crate) fn order_EnterTransport(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none()
            || self.u_hallucination(target)
            || !self.unit_provides_space(target)
            || !self.unit_can_load_target(target, u)
        {
            self.order_done(u, OrderTarget::default());
            return;
        }
        if self.units[u].order_state == 0 {
            if self.units[target].order_type != OrderId::PickupTransport {
                if self.u_can_move(target) {
                    self.queue_order_front(
                        target,
                        OrderId::PickupTransport,
                        OrderTarget {
                            position: self.sprites[self.units[u].sprite].position,
                            unit: u,
                            ..Default::default()
                        },
                    );
                    self.activate_next_order(target);
                }
                self.units[u].order_state = 1;
            }
        }
        self.set_next_target_waypoint(
            FlingyId::Unit(u),
            self.sprites[self.units[target].sprite].position,
        );
        self.try_follow_unit(u, target);
        if self.unit_target_in_range(u, target, 1) {
            self.unit_load_target(target, u);
        }
    }

    pub(crate) fn order_Unload(&mut self, u: UnitId) {
        if self.u_grounded_building(u) {
            // The C++ range looks each slot up lazily, so a slot is read only after earlier unloads ran.
            for i in 0..8 {
                let n = self.get_unit(self.units[u].loaded_units[i]);
                if n.is_some() {
                    self.unit_unload(n);
                }
            }
            self.order_done(u, OrderTarget::default());
        } else {
            if self.units[u].main_order_timer == 0 {
                let mut first = 8;
                for i in 0..8 {
                    if self.get_unit(self.units[u].loaded_units[i]).is_some() {
                        first = i;
                        break;
                    }
                }
                if first == 8 {
                    self.order_done(u, OrderTarget::default());
                } else {
                    let mut is_last = true;
                    for i in first + 1..8 {
                        if self.get_unit(self.units[u].loaded_units[i]).is_some() {
                            is_last = false;
                            break;
                        }
                    }
                    let n = self.get_unit(self.units[u].loaded_units[first]);
                    if !self.unit_unload(n) || is_last {
                        self.order_done(u, OrderTarget::default());
                    }
                }
            }
        }
    }

    pub(crate) fn order_PickupIdle(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_some() {
            self.queue_order_front(
                u,
                OrderId::PickupTransport,
                OrderTarget {
                    position: self.sprites[self.units[target].sprite].position,
                    unit: target,
                    ..Default::default()
                },
            );
            self.activate_next_order(u);
        }
    }

    pub(crate) fn order_PickupTransport(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none() {
            self.order_done(u, OrderTarget::default());
            return;
        }
        if !self.unit_can_load_target(u, target) {
            self.order_done(u, OrderTarget::default());
            return;
        }
        if self.units[u].main_order_timer == 0 {
            self.units[u].main_order_timer = 7;
            if self.unit_target_in_range(u, target, 1) {
                self.stop_unit(u);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                if self.units[target].order_type != OrderId::EnterTransport
                    && self.units[target].order_type != OrderId::Pickup4
                {
                    self.set_unit_order_on_unit(target, OrderId::EnterTransport, u);
                }
                self.queue_order_front(
                    u,
                    OrderId::PickupIdle,
                    OrderTarget {
                        position: self.sprites[self.units[target].sprite].position,
                        unit: target,
                        ..Default::default()
                    },
                );
                self.activate_next_order(u);
            } else {
                self.move_to_target_reset(u, target);
            }
        }
    }

    pub(crate) fn order_MoveUnload(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            if self.units[u].order_target.unit.is_some() {
                self.units[u].order_target.pos =
                    self.sprites[self.units[self.units[u].order_target.unit].sprite].position;
                self.units[u].order_target.unit = UnitId::NONE;
                self.units[u].order_state = 1;
            }
        }
        if self
            .xy_fp8_length(
                self.to_xy_fp8(self.units[u].order_target.pos) - self.units[u].exact_position,
            )
            .integer_part()
            <= 16
        {
            self.queue_order_front(u, OrderId::Unload, OrderTarget::default());
            self.activate_next_order(u);
        } else {
            self.set_unit_move_target(u, self.units[u].order_target.pos);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
        }
    }

    pub(crate) fn order_PickupBunker(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_some() && self.unit_can_load_target(u, target) {
            self.set_unit_order_on_unit(target, OrderId::EnterTransport, u);
        }
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_BuildNydusExit(&mut self, u: UnitId) {
        if !self.can_place_building(
            u,
            self.units[u].owner,
            UnitTypeId::ZergNydusCanal,
            self.units[u].order_target.pos,
            true,
            false,
        ) {
            self.order_done(u, OrderTarget::default());
            return;
        }
        let exit = self.create_unit(
            UnitTypeId::ZergNydusCanal,
            self.units[u].order_target.pos,
            self.units[u].owner,
        );
        if exit.is_some() {
            self.set_construction_graphic(exit, true);
            self.units[exit].hp = self.ut(self.units[exit].unit_type).hitpoints.div_int(10);
            self.set_unit_order(exit, OrderId::IncompleteMorphing);
            self.add_creep_provider(exit);
            if self.unit_is_nydus(self.units[u].unit_type) {
                self.units[u].nydus_exit = exit;
            }
            if self.unit_is_nydus(self.units[exit].unit_type) {
                self.units[exit].nydus_exit = u;
            }
            self.order_done(u, OrderTarget::default());
        } else {
            self.display_last_error_for_player(self.units[u].owner);
            self.order_done(u, OrderTarget::default());
        }
    }

    pub(crate) fn order_EnterNydusCanal(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none() || !self.unit_can_enter_nydus(u, target) {
            self.order_done(u, OrderTarget::default());
            return;
        }
        let mut exit = if self.unit_is_nydus(self.units[target].unit_type) {
            self.units[target].nydus_exit
        } else {
            UnitId::NONE
        };
        if exit.is_none() {
            exit = target;
        }
        if self.units[u].order_state == 0 {
            self.move_to_target_reset(u, target);
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                if self.u_immovable(u) {
                    self.order_done(u, OrderTarget::default());
                } else {
                    self.units[u].order_state = 2;
                }
            }
        }
        if self.units[u].order_state == 2 {
            self.hide_unit(u, false);
            let prev_pos = self.sprites[self.units[u].sprite].position;
            self.move_unit(u, self.sprites[self.units[exit].sprite].position);
            let (res, pos) =
                self.find_unit_placement(u, self.sprites[self.units[exit].sprite].position, false);
            if res {
                self.play_sound(19, None, target, false);
                self.move_unit(u, pos);
                self.refresh_unit_position(u);
                self.order_done(u, OrderTarget::default());
                self.play_sound(19, None, exit, false);
            } else {
                self.move_unit(u, prev_pos);
                self.refresh_unit_position(u);
            }
        }
    }

    pub(crate) fn order_RechargeShieldsUnit(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none() || self.units[target].energy == Fp8(0) || self.unit_is_disabled(target)
        {
            self.order_done(u, OrderTarget::default());
            return;
        }
        if self.units[u].order_state == 0 {
            self.move_to_target_reset(u, target);
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                if self.u_immovable(u) {
                    self.order_done(u, OrderTarget::default());
                    return;
                }
                self.stop_unit(u);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                self.units[u].order_state = 2;
            } else if self.unit_target_in_range(u, target, 128) {
                self.stop_unit(u);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                self.units[u].order_state = 2;
            }
        }
        if self.units[u].order_state == 2 {
            self.set_secondary_order(target, OrderId::ShieldBattery);
            self.create_sized_image(
                u,
                ImageTypeId::IMAGEID_Recharge_Shields_Small,
                false,
                ImageOrder::Top,
            );
            self.queue_order_front(
                u,
                OrderId::RechargeShieldsUnitRemoveOverlay,
                OrderTarget::default(),
            );
            self.units[u].order_state = 3;
        }
        if self.units[u].order_state == 3 {
            if self.units[target].order_target.unit.is_none() {
                self.units[target].order_target.unit = u;
            }

            let mut shield_recharge = Fp8::integer(self.ut(self.units[u].unit_type).shield_points)
                - self.units[u].shield_points;
            if shield_recharge > Fp8::integer(5) {
                shield_recharge = Fp8::integer(5);
            }
            let mut energy_cost = shield_recharge.div_int(2);
            if energy_cost > self.units[target].energy {
                energy_cost = self.units[target].energy;
                shield_recharge = energy_cost.mul_int(2);
            }
            self.set_unit_shield_points(u, self.units[u].shield_points + shield_recharge);
            self.units[target].energy -= energy_cost;

            if self.units[u].shield_points
                >= Fp8::integer(self.ut(self.units[u].unit_type).shield_points)
                || self.units[target].energy == Fp8(0)
            {
                if self.units[target].order_target.unit == u {
                    self.units[target].order_target.unit = UnitId::NONE;
                }
                self.order_done(u, OrderTarget::default());
            }
        }
    }

    pub(crate) fn order_RechargeShieldsUnitRemoveOverlay(&mut self, u: UnitId) {
        self.destroy_unit_images_in_range(
            u,
            ImageTypeId::IMAGEID_Recharge_Shields_Small,
            ImageTypeId::IMAGEID_Recharge_Shields_Large,
        );
        if self.unit_order_queue[u.idx()].is_empty() {
            let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
            self.set_queued_order(u, false, return_to_idle, OrderTarget::default());
        }
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_RechargeShieldsBattery(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        self.set_secondary_order(u, OrderId::ShieldBattery);
        if target.is_some() && self.unit_can_use_shield_battery(target, u) {
            self.set_unit_order_on_unit(target, OrderId::Follow, u);
        } else {
            let mut f =
                self.finder_begin(self.square_at(self.units[u].order_target.pos, 128), false);
            loop {
                let n = self.finder_next(&mut f);
                if n.is_none() {
                    break;
                }
                if self.unit_can_use_shield_battery(n, u) {
                    self.set_unit_order_on_unit(n, OrderId::Follow, u);
                }
            }
            self.finder_end(f);
        }
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn unit_can_enter_nydus(&self, u: UnitId, target: UnitId) -> bool {
        if !self.unit_is_nydus(self.units[target].unit_type) {
            return false;
        }
        if !self.u_completed(target) {
            return false;
        }
        if self.units[target].nydus_exit.is_none()
            || !self.u_completed(self.units[target].nydus_exit)
        {
            return false;
        }
        if self.units[u].owner != self.units[target].owner {
            return false;
        }
        if self.u_flying(u) {
            return false;
        }
        if self.unit_race(self.units[u].unit_type) != RACE_ZERG {
            return false;
        }
        true
    }

    pub(crate) fn unit_can_use_shield_battery(&self, u: UnitId, target: UnitId) -> bool {
        if !self.unit_is(
            self.units[target].unit_type,
            UnitTypeId::ProtossShieldBattery,
        ) {
            return false;
        }
        if !self.u_completed(target) {
            return false;
        }
        if !self.ut(self.units[u].unit_type).has_shield {
            return false;
        }
        if !self.u_completed(u) {
            return false;
        }
        if !self.u_can_move(u) {
            return false;
        }
        if self.u_grounded_building(u) {
            return false;
        }
        if self.units[u].owner != self.units[target].owner {
            return false;
        }
        if self.unit_race(self.units[u].unit_type) != RACE_PROTOSS {
            return false;
        }
        if self.units[u].shield_points
            >= Fp8::integer(self.ut(self.units[u].unit_type).shield_points)
        {
            return false;
        }
        if self.units[target].energy == Fp8(0) {
            return false;
        }
        if self.unit_is_disabled(target) {
            return false;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossInterceptor)
            || self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossScarab)
        {
            return false;
        }
        true
    }

    pub(crate) fn unit_load_target(&mut self, u: UnitId, target: UnitId) {
        let mut index = usize::MAX;
        let space_provided = self.ut(self.units[u].unit_type).space_provided as usize;
        for i in 0..space_provided {
            let n = self.get_unit(self.units[u].loaded_units[i]);
            if n.is_none() {
                index = i;
                break;
            }
        }
        let race = self.unit_race(self.units[u].unit_type);
        self.play_sound(40 + race, None, u, false);
        self.units[u].loaded_units[index] = self.get_unit_id(target);
        self.units[target].connected_unit = u;
        self.u_set_status_flag(target, unit_status::LOADED);
        self.hide_unit(target, true);
        self.sprite_run_anim(self.units[target].sprite, Anim::WalkingToIdle);
        if self.u_grounded_building(u) {
            self.u_unset_status_flag(target, unit_status::CAN_MOVE);
            self.u_set_status_flag(target, unit_status::IN_BUNKER);
            self.reset_movement_state(target);
            let turret = self.unit_turret(target);
            let u_pos = self.sprites[self.units[u].sprite].position;
            if turret.is_some() {
                self.move_unit(turret, u_pos);
                self.u_unset_status_flag(turret, unit_status::CAN_MOVE);
                self.u_set_status_flag(turret, unit_status::IN_BUNKER);
                self.reset_movement_state(turret);
            } else {
                self.move_unit(target, u_pos);
            }
        }
    }

    pub(crate) fn unit_unload_impl(&mut self, u: UnitId, container_destroyed: bool) {
        if !self.u_loaded(u) {
            return;
        }
        let container = self.units[u].connected_unit;
        if container.is_some() {
            let uid = self.get_unit_id(u);
            let mut index = usize::MAX;
            let space_provided = self.ut(self.units[container].unit_type).space_provided as usize;
            for i in 0..space_provided {
                if self.units[container].loaded_units[i] == uid {
                    index = i;
                    break;
                }
            }
            self.units[container].loaded_units[index] = UnitRef::default();
            self.units[u].connected_unit = UnitId::NONE;
            self.u_unset_status_flag(u, unit_status::LOADED);

            if container_destroyed {
                let container_pos = self.sprites[self.units[container].sprite].position;
                self.move_unit(u, container_pos);
            } else {
                self.show_unit(u);
                let race = self.unit_race(self.units[container].unit_type);
                self.play_sound(43 + race, None, container, false);
            }
        }
        self.u_unset_status_flag(u, unit_status::IN_BUNKER);
        let can_move = self.ut_can_move(self.units[u].unit_type);
        self.u_set_status_flag_to(u, unit_status::CAN_MOVE, can_move);
        self.reset_movement_state(u);
        let turret = self.unit_turret(u);
        if turret.is_some() {
            self.u_unset_status_flag(turret, unit_status::IN_BUNKER);
            let can_move = self.ut_can_move(self.units[turret].unit_type);
            self.u_set_status_flag_to(turret, unit_status::CAN_MOVE, can_move);
            self.reset_movement_state(turret);
        }
    }

    pub(crate) fn unit_unload(&mut self, u: UnitId) -> bool {
        let container = self.units[u].connected_unit;
        if container.is_none() || self.unit_is_disabled(container) {
            return false;
        }
        if !self.u_grounded_building(container) && self.units[container].main_order_timer != 0 {
            return false;
        }
        let mut pos = self.sprites[self.units[container].sprite].position;
        self.move_unit(u, pos);
        let (r, placed_pos) = self.find_unit_placement(u, pos, false);
        pos = placed_pos;
        if !r {
            return false;
        }
        self.units[container].main_order_timer = 15;
        self.move_unit(u, pos);
        if self.units[u].subunit.is_some() {
            self.move_unit(self.units[u].subunit, pos);
        }
        self.iscript_run_to_idle(u);
        self.unit_unload_impl(u, false);
        let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
        self.set_unit_order(u, return_to_idle);
        if !self.u_grounded_building(container) {
            if self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossReaver) {
                self.units[u].main_order_timer = 30;
            } else {
                let ground_weapon = self.unit_ground_weapon(u);
                let air_weapon = self.unit_air_weapon(u);
                if let Some(ground_weapon) = ground_weapon {
                    self.units[u].ground_weapon_cooldown =
                        self.get_modified_weapon_cooldown(u, ground_weapon);
                }
                if let Some(air_weapon) = air_weapon {
                    self.units[u].air_weapon_cooldown =
                        self.get_modified_weapon_cooldown(u, air_weapon);
                }
                self.units[u].spell_cooldown = 30;
            }
        }
        true
    }

    /// Reads the slots now, while the original reads them lazily during a walk. This only matters
    /// if a loop body empties a later slot; the original's only slot writes are to the unit being unloaded.
    pub(crate) fn loaded_units(&self, u: UnitId) -> Vec<UnitId> {
        let mut r = Vec::new();
        for uid in self.units[u].loaded_units {
            let n = self.get_unit(uid);
            if n.is_some() {
                r.push(n);
            }
        }
        r
    }

    pub(crate) fn unit_space_occupied(&self, u: UnitId) -> usize {
        let mut r: usize = 0;
        for nu in self.loaded_units(u) {
            r = r.wrapping_add(self.ut(self.units[nu].unit_type).space_required as usize);
        }
        r
    }

    #[allow(clippy::never_loop, reason = "openbw's shape")]
    pub(crate) fn unit_first_loaded_unit(&self, u: UnitId) -> UnitId {
        for nu in self.loaded_units(u) {
            return nu;
        }
        UnitId::NONE
    }

    pub(crate) fn unit_provides_space(&self, u: UnitId) -> bool {
        if self.ut(self.units[u].unit_type).space_provided == 0 {
            return false;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergOverlord)
            && !self.player_has_upgrade(self.units[u].owner, UpgradeTypeId::VentralSacs)
        {
            return false;
        }
        if self.u_hallucination(u) {
            return false;
        }
        true
    }

    pub(crate) fn unit_space_left(&self, u: UnitId) -> usize {
        let mut r = self.ut(self.units[u].unit_type).space_provided as usize;
        for nu in self.loaded_units(u) {
            r = r.wrapping_sub(self.ut(self.units[nu].unit_type).space_required as usize);
        }
        r
    }

    pub(crate) fn unit_can_load_target(&self, u: UnitId, target: UnitId) -> bool {
        if !self.u_completed(u) {
            return false;
        }
        if self.unit_is_disabled(u) {
            return false;
        }
        if self.u_burrowed(target) {
            return false;
        }
        if self.units[u].owner != self.units[target].owner {
            return false;
        }
        if self.ut_building(self.units[u].unit_type) {
            if self.unit_race(self.units[target].unit_type) != RACE_TERRAN {
                return false;
            }
            if self.ut(self.units[target].unit_type).space_required > 1 {
                return false;
            }
        }
        self.unit_space_left(u) >= self.ut(self.units[target].unit_type).space_required as usize
    }
}
