use crate::arena::*;
use crate::state::*;
use crate::tables::*;
use bw_types::ids::*;
use bw_types::map::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Rect, Xy, XyFp8};

impl Sim {
    pub(crate) fn update_psionic_matrix(&mut self) {
        self.update_psionic_matrix = false;
        let mut it = self.visible_units.first;
        while it.is_some() {
            let u = it;
            'body: {
                if !self.u_grounded_building(u) {
                    break 'body;
                }
                if self.unit_race(self.units[u].unit_type) != RACE_PROTOSS {
                    break 'body;
                }
                if self.players[self.units[u].owner as usize].controller
                    == CONTROLLER_RESCUE_PASSIVE
                {
                    break 'body;
                }
                if !self.ut_requires_psionic_matrix(self.units[u].unit_type) {
                    break 'body;
                }
                let was_disabled = self.u_disabled(u);
                if self.is_in_psionic_matrix(
                    self.units[u].owner,
                    self.sprites[self.units[u].sprite].position,
                ) {
                    self.u_unset_status_flag(u, unit_status::DISABLED);
                    if self.u_completed(u) && was_disabled {
                        self.sprite_run_anim(self.units[u].sprite, Anim::Enable);
                        if self.unit_is_building_protoss_thing(u) || self.unit_is_upgrading(u) {
                            self.sprite_run_anim(self.units[u].sprite, Anim::IsWorking);
                        }
                    }
                } else {
                    self.u_set_status_flag(u, unit_status::DISABLED);
                    self.iscript_run_to_idle(u);
                    if self.u_completed(u) && !was_disabled {
                        self.sprite_run_anim(self.units[u].sprite, Anim::Disable);
                    }
                }
            }
            it = self.unit_links[u].next;
        }
    }

    pub(crate) fn unit_type_is_morphing_building(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::ZergHive) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergLair) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergGreaterSpire) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergSporeColony) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergSunkenColony) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_morphing_building(&self, u: UnitId) -> bool {
        if self.u_completed(u) {
            return false;
        }
        if self.units[u].build_queue.is_empty() {
            return false;
        }
        self.unit_type_is_morphing_building(self.units[u].build_queue[0])
    }

    pub(crate) fn resume_building_unit(&mut self, u: UnitId, place_when_completed: bool) -> bool {
        if self.cheat_operation_cwal {
            let hp = self.units[u].hp + self.units[u].hp_construction_rate.mul_int(16);
            self.set_unit_hp(u, hp);
            if self.units[u].remaining_build_time != 0 {
                if self.units[u].remaining_build_time > 16 {
                    self.units[u].remaining_build_time -= 16;
                } else {
                    self.units[u].remaining_build_time = 0;
                }
                return true;
            }
        } else {
            let hp = self.units[u].hp + self.units[u].hp_construction_rate;
            self.set_unit_hp(u, hp);
            if self.units[u].remaining_build_time != 0 {
                self.units[u].remaining_build_time -= 1;
                return true;
            }
        }
        self.finish_building_unit(u);
        if place_when_completed {
            if !self.place_completed_unit(u) {
                return false;
            }
        }
        self.complete_unit(u);
        if self.u_grounded_building(u) {
            if self.unit_race(self.units[u].unit_type) == RACE_TERRAN {
                self.find_and_connect_addon(u);
            }
        }
        true
    }

    pub(crate) fn order_BuildingLiftoff(&mut self, u: UnitId) {
        if !self.u_grounded_building(u) || !self.ut_flying_building(self.units[u].unit_type) {
            self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
            self.order_done(u, OrderTarget::default());
            return;
        }
        if self.units[u].building_addon.is_some() {
            self.building_abandon_addon(u);
        }
        if self.unit_is_factory(u) {
            self.units[u].building_rally.unit = u;
        }
        self.set_unit_tiles_unoccupied(
            self.units[u].unit_type,
            self.sprites[self.units[u].sprite].position,
        );
        self.u_unset_status_flag(u, unit_status::GROUNDED_BUILDING);
        self.u_set_status_flag(u, unit_status::CAN_TURN);
        self.u_set_status_flag_to(
            u,
            unit_status::CAN_MOVE,
            !self.ut_turret(self.units[u].unit_type),
        );
        self.u_set_status_flag(u, unit_status::FLYING);
        self.sprites[self.units[u].sprite].elevation_level = 12;
        self.reset_movement_state(u);
        self.check_unit_collision(u);
        self.unit_finder_remove(u);
        self.unit_finder_insert(u);
        let back = self.sprites[self.units[u].sprite].images.last;
        if self.images[back].modifier == 10 {
            self.images[back].frozen_y_value = self.get_image_map_position(back).y;
            self.images[back].flags |= image_flags::Y_FROZEN;
        }
        self.set_next_target_waypoint(
            FlingyId::Unit(u),
            self.sprites[self.units[u].sprite].position - Xy::new(0, 42),
        );
        if self.unit_is(
            self.units[u].unit_type,
            UnitTypeId::ZergInfestedCommandCenter,
        ) {
            self.remove_unit_creep_provider(u);
        }
        self.units[u].order_type = OrderId::LiftingOff;
    }

    pub(crate) fn order_LiftingOff(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 || self.units[u].order_state == 1 {
            if self.units[u].order_state == 0 {
                if self.units[u].position != self.units[u].next_target_waypoint
                    && self.units[u].next_velocity_direction
                        != self.xy_direction(
                            self.units[u].next_target_waypoint
                                - self.sprites[self.units[u].sprite].position,
                        )
                {
                    return;
                }
                self.units[u].order_state = 1;
            }
            let back = self.sprites[self.units[u].sprite].images.last;
            let pos = self.sprites[self.units[u].sprite].position
                + Xy::new(
                    0,
                    self.images[back].offset.y
                        - (if self.ut_worker(self.units[u].unit_type) {
                            7
                        } else {
                            42
                        }),
                );
            self.set_unit_move_target(u, pos);
            self.set_next_target_waypoint(FlingyId::Unit(u), pos);
            self.units[u].order_state = 2;
        } else if self.units[u].order_state == 2 || self.units[u].order_state == 3 {
            if self.units[u].order_state == 2 {
                self.sprite_run_anim(self.units[u].sprite, Anim::LiftOff);
                let main_image = self.sprites[self.units[u].sprite].main_image;
                if self
                    .imaget(self.images[main_image].image_type)
                    .lift_off_filename_index
                    != 0
                {
                    self.create_dust_sprite(
                        self.units[u].sprite,
                        SpriteTypeId::SPRITEID_Building_Landing_Dust_Type1,
                        4,
                        0,
                        8,
                        false,
                    );
                    self.create_dust_sprite(
                        self.units[u].sprite,
                        SpriteTypeId::SPRITEID_Building_Landing_Dust_Type1,
                        4,
                        16,
                        24,
                        true,
                    );
                }
                self.units[u].flingy_top_speed = Fp8::integer(1);
                self.set_next_speed(FlingyId::Unit(u), Fp8::integer(1));
                self.units[u].order_state = 3;
            }
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                if self.units[u].order_signal & 0x10 != 0 {
                    self.units[u].order_signal &= !0x10;
                    if !self.ut_building(self.units[u].unit_type) {
                        let speed = self.get_modified_unit_speed(
                            u,
                            self.flingyt(self.units[u].flingy_type).top_speed,
                        );
                        self.units[u].flingy_top_speed = speed;
                    }
                    let back = self.sprites[self.units[u].sprite].images.last;
                    if self.images[back].modifier == 10 {
                        self.images[back].offset.y = if self.ut_worker(self.units[u].unit_type) {
                            7
                        } else {
                            42
                        };
                        self.images[back].flags &= !image_flags::Y_FROZEN;
                    }
                    self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                    self.order_done(u, OrderTarget::default());
                }
            }
        }
    }

    pub(crate) fn order_PlaceAddon(&mut self, u: UnitId) {
        let Some(addon_type) = self.units[u].building_addon_build_type else {
            return;
        };
        if !self.ut_addon(addon_type) {
            return;
        }
        if self.units[u].order_state == 0 {
            if self.u_grounded_building(u) {
                if self
                    .xy_fp8_length(
                        self.to_xy_fp8(self.units[u].order_target.pos)
                            - self.units[u].exact_position,
                    )
                    .integer_part()
                    == 0
                {
                    self.set_unit_move_target(u, self.units[u].order_target.pos);
                    self.set_next_target_waypoint(
                        FlingyId::Unit(u),
                        self.units[u].order_target.pos,
                    );
                    self.units[u].order_state = 1;
                } else {
                    self.set_unit_order_at(
                        u,
                        OrderId::BuildingLiftoff,
                        self.units[u].order_target.pos,
                    );
                    self.set_queued_order(
                        u,
                        false,
                        OrderId::PlaceAddon,
                        OrderTarget {
                            position: self.units[u].order_target.pos,
                            ..Default::default()
                        },
                    );
                }
            } else {
                self.set_unit_order_at(u, OrderId::BuildingLand, self.units[u].order_target.pos);
                self.set_queued_order(
                    u,
                    false,
                    OrderId::PlaceAddon,
                    OrderTarget {
                        position: self.units[u].order_target.pos,
                        ..Default::default()
                    },
                );
            }
        }
        if self.units[u].order_state == 1 && self.unit_is_at_move_target(FlingyId::Unit(u)) {
            let size = self.ut(self.units[u].unit_type).placement_size;
            self.units[u].order_target.pos -= Xy::new(size.x / 2, size.y / 2);
            let addon_position = self.ut(addon_type).addon_position;
            self.units[u].order_target.pos += addon_position;
            let addon_size = self.ut(addon_type).placement_size;
            self.units[u].order_target.pos += Xy::new(addon_size.x / 2, addon_size.y / 2);
            if !self.player_has_supply_and_resources_for(self.units[u].owner, addon_type, true) {
                self.order_done(u, OrderTarget::default());
            } else if !self.can_place_building(
                u,
                self.units[u].owner,
                addon_type,
                self.units[u].order_target.pos,
                true,
                false,
            ) {
                self.order_done(u, OrderTarget::default());
            } else {
                let addon = self.create_unit(
                    addon_type,
                    self.units[u].order_target.pos,
                    self.units[u].owner,
                );
                if addon.is_none() {
                } else {
                    let owner = self.units[u].owner as usize;
                    let mineral_cost = self.ut(addon_type).mineral_cost;
                    let gas_cost = self.ut(addon_type).gas_cost;
                    self.current_minerals[owner] -= mineral_cost;
                    self.current_gas[owner] -= gas_cost;
                    self.set_unit_order(u, self.ut(self.units[u].unit_type).return_to_idle);
                    self.set_secondary_order(u, OrderId::BuildAddon);
                    self.units[u].current_build_unit = addon;
                    self.set_unit_order(addon, OrderId::IncompleteBuilding);
                    self.units[addon].connected_unit = u;
                }
            }
        }
    }

    pub(crate) fn order_BuildingLand(&mut self, u: UnitId) {
        if self.u_grounded_building(u) {
            self.set_unit_order_at(u, OrderId::BuildingLiftoff, self.units[u].order_target.pos);
            self.set_queued_order(
                u,
                false,
                OrderId::BuildingLand,
                OrderTarget {
                    position: self.units[u].order_target.pos,
                    ..Default::default()
                },
            );
        } else {
            if self.units[u].order_state == 0 {
                let back = self.sprites[self.units[u].sprite].images.last;
                let pos = self.units[u].order_target.pos - Xy::new(0, self.images[back].offset.y);
                self.set_unit_move_target(u, pos);
                self.set_next_target_waypoint(FlingyId::Unit(u), pos);
                self.units[u].order_state = 1;
            } else if self.units[u].order_state == 1 {
                if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                    if !self.can_place_building(
                        u,
                        self.units[u].owner,
                        self.units[u].unit_type,
                        self.units[u].order_target.pos,
                        true,
                        false,
                    ) {
                        if !self.unit_order_queue[u.idx()].is_empty()
                            && self.orders[self.unit_order_queue[u.idx()].first].order_type
                                == OrderId::PlaceAddon
                        {
                            self.remove_queued_order(u, self.unit_order_queue[u.idx()].first);
                        }
                        self.order_done(u, OrderTarget::default());
                    } else {
                        self.set_unit_tiles_occupied(
                            self.units[u].unit_type,
                            self.units[u].order_target.pos,
                        );
                        self.units[u].building_is_landing = true;
                        self.set_unit_move_target(u, self.units[u].order_target.pos);
                        self.set_next_target_waypoint(
                            FlingyId::Unit(u),
                            self.units[u].order_target.pos,
                        );
                        let back = self.sprites[self.units[u].sprite].images.last;
                        if self.images[back].modifier == 10 {
                            self.images[back].frozen_y_value = self.get_image_map_position(back).y;
                            self.images[back].flags |= image_flags::Y_FROZEN;
                        }
                        self.u_set_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                        self.units[u].flingy_top_speed = Fp8::integer(1);
                        self.set_next_speed(FlingyId::Unit(u), Fp8::integer(1));
                        self.units[u].order_state = 2;
                    }
                }
            } else if self.units[u].order_state == 2 {
                if self.units[u].position == self.units[u].next_target_waypoint
                    || self.units[u].next_velocity_direction
                        == self.xy_direction(
                            self.units[u].next_target_waypoint
                                - self.sprites[self.units[u].sprite].position,
                        )
                {
                    self.sprite_run_anim(self.units[u].sprite, Anim::Landing);
                    self.units[u].order_state = 3;
                }
            }
            if self.units[u].order_state == 3 {
                if self.units[u].order_signal & 0x10 != 0
                    && self.unit_is_at_move_target(FlingyId::Unit(u))
                {
                    self.units[u].order_signal &= !0x10;
                    self.unit_finder_remove(u);
                    if self.u_flying(u) {
                        self.decrement_repulse_field(u);
                    }
                    self.u_unset_status_flag(u, unit_status::FLYING);
                    self.u_unset_status_flag(u, unit_status::CAN_TURN);
                    self.u_unset_status_flag(u, unit_status::CAN_MOVE);
                    self.u_set_status_flag(u, unit_status::GROUNDED_BUILDING);
                    self.sprites[self.units[u].sprite].elevation_level = 4;
                    self.reset_movement_state(u);
                    self.move_unit(u, self.units[u].order_target.pos);
                    self.unit_finder_insert(u);
                    self.check_unit_collision(u);
                    let back = self.sprites[self.units[u].sprite].images.last;
                    self.images[back].offset.y = 0;
                    if self.images[back].modifier == 10 {
                        self.images[back].flags &= !image_flags::Y_FROZEN;
                    }
                    let main_image = self.sprites[self.units[u].sprite].main_image;
                    if self
                        .imaget(self.images[main_image].image_type)
                        .landing_dust_filename_index
                        != 0
                    {
                        self.create_dust_sprite(
                            self.units[u].sprite,
                            SpriteTypeId::SPRITEID_Building_Landing_Dust_Type1,
                            3,
                            0,
                            8,
                            false,
                        );
                        self.create_dust_sprite(
                            self.units[u].sprite,
                            SpriteTypeId::SPRITEID_Building_Landing_Dust_Type1,
                            3,
                            16,
                            24,
                            true,
                        );
                    }
                    self.units[u].building_is_landing = false;
                    let mut f = self.finder_begin(self.unit_sprite_inner_bounding_box(u), false);
                    loop {
                        let n = self.finder_next(&mut f);
                        if n.is_none() {
                            break;
                        }
                        if n == u {
                            continue;
                        }
                        if self.unit_target_is_enemy(n, u) {
                            continue;
                        }
                        if (!self.unit_can_move(n) && self.unit_can_attack(n)) || self.u_burrowed(n)
                        {
                            self.kill_unit(n);
                        }
                    }
                    self.finder_end(f);
                    if !self.unit_order_queue[u.idx()].is_empty() {
                        let o = self.unit_order_queue[u.idx()].first;
                        if self.orders[o].order_type == OrderId::Move
                            || self.orders[o].order_type == OrderId::Follow
                        {
                            self.queue_order_front(
                                u,
                                OrderId::BuildingLiftoff,
                                OrderTarget::default(),
                            );
                        } else {
                            while !self.unit_order_queue[u.idx()].is_empty()
                                && self.orders[self.unit_order_queue[u.idx()].last].order_type
                                    != OrderId::PlaceAddon
                            {
                                self.remove_queued_order(u, self.unit_order_queue[u.idx()].last);
                            }
                            if self.unit_order_queue[u.idx()].is_empty() {
                                self.set_unit_order(
                                    u,
                                    self.ut(self.units[u].unit_type).return_to_idle,
                                );
                            }
                        }
                    }
                    let mut f = self.finder_begin(self.unit_sprite_inner_bounding_box(u), false);
                    loop {
                        let n = self.finder_next(&mut f);
                        if n.is_none() {
                            break;
                        }
                        if n == u {
                            continue;
                        }
                        if self.u_grounded_building(n) || !self.unit_can_move(n) {
                            if self.unit_can_attack(n) && self.units[n].order_type != OrderId::Die {
                                self.set_unit_order(u, OrderId::BuildingLiftoff);
                                self.set_queued_order(
                                    u,
                                    false,
                                    self.ut(self.units[u].unit_type).return_to_idle,
                                    OrderTarget::default(),
                                );
                                break;
                            }
                        }
                    }
                    self.finder_end(f);
                    self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                    self.order_done(u, OrderTarget::default());
                    self.find_and_connect_addon(u);
                }
            }
        }
    }

    pub(crate) fn order_ResearchTech(&mut self, u: UnitId) {
        let tech = self.units[u].building_researching_type;
        fn done(sim: &mut Sim, u: UnitId, tech: Option<TechTypeId>) {
            sim.units[u].building_researching_type = None;
            if let Some(tech) = tech {
                sim.tech_researching[sim.units[u].owner as usize][tech as usize] = false;
            }
            sim.sprite_run_anim(sim.units[u].sprite, Anim::WorkingToIdle);
            sim.order_done(u, OrderTarget::default());
        }
        let Some(tech) = tech else {
            done(self, u, None);
            return;
        };
        let research_time = self.units[u].building_upgrade_research_time;
        self.units[u].building_upgrade_research_time -= 1;
        if research_time == 0
            || self.player_has_researched(self.units[u].owner, tech)
            || self.cheat_operation_cwal
        {
            self.tech_researched[self.units[u].owner as usize][tech as usize] = true;
            done(self, u, Some(tech));
        }
    }

    pub(crate) fn order_Upgrade(&mut self, u: UnitId) {
        let upgrade = self.units[u].building_upgrading_type;
        fn done(sim: &mut Sim, u: UnitId, upgrade: Option<UpgradeTypeId>) {
            sim.units[u].building_upgrading_type = None;
            sim.units[u].building_upgrading_level = 0;
            if let Some(upgrade) = upgrade {
                sim.upgrade_upgrading[sim.units[u].owner as usize][upgrade as usize] = false;
            }
            sim.sprite_run_anim(sim.units[u].sprite, Anim::WorkingToIdle);
            sim.order_done(u, OrderTarget::default());
        }
        let Some(upgrade_id) = upgrade.filter(|_| self.u_grounded_building(u)) else {
            done(self, u, upgrade);
            return;
        };
        let already_upgraded = self.player_upgrade_level(self.units[u].owner, upgrade_id)
            >= self.units[u].building_upgrading_level;
        let research_time = self.units[u].building_upgrade_research_time;
        self.units[u].building_upgrade_research_time -= 1;
        if research_time == 0 || already_upgraded || self.cheat_operation_cwal {
            if !already_upgraded
                && self.player_max_upgrade_level(self.units[u].owner, upgrade_id)
                    >= self.units[u].building_upgrading_level
            {
                self.upgrade_levels[self.units[u].owner as usize][upgrade_id as usize] =
                    self.units[u].building_upgrading_level;
                self.apply_upgrades_to_player_units(self.units[u].owner);
            }
            done(self, u, upgrade);
        }
    }

    pub(crate) fn order_Larva(&mut self, u: UnitId) {
        let hatchery = self.units[u].connected_unit;
        if hatchery.is_some() && !self.unit_target_in_range(u, hatchery, 10) {
            self.move_to_target(u, hatchery);
            self.set_next_target_waypoint(
                FlingyId::Unit(u),
                self.sprites[self.units[hatchery].sprite].position,
            );
        }
        let mt = self.units[u].move_target;
        if self.unit_is_at_move_target(FlingyId::Unit(u))
            || (mt.unit.is_some()
                && mt.pos != self.sprites[self.units[mt.unit].sprite].position
                && !self.tile_has_creep(mt.pos))
        {
            if (hatchery.is_none() || self.units[u].move_target.unit != hatchery)
                && !self.tile_has_creep(self.sprites[self.units[u].sprite].position)
            {
                self.kill_unit(u);
                return;
            }
            let rv = self.lcg_rand(20);
            let mut target_pos = self.sprites[self.units[u].sprite].position;
            if rv & 8 != 0 {
                target_pos.x += 10;
            } else {
                target_pos.x -= 10;
            }
            if rv & 0x80 != 0 {
                target_pos.y += 10;
            } else {
                target_pos.y -= 10;
            }
            if self.is_in_map_bounds(target_pos) && self.tile_has_creep(target_pos) {
                if hatchery.is_some() {
                    let bb = self.unit_sprite_inner_bounding_box(hatchery);
                    let order_state = self.units[u].order_state;
                    let is_on_correct_side = |pos: Xy| {
                        if order_state == 0 {
                            pos.x <= bb.from.x
                        } else if order_state == 1 {
                            pos.y <= bb.from.y
                        } else if order_state == 2 {
                            pos.x >= bb.to.x
                        } else {
                            pos.y >= bb.to.y
                        }
                    };
                    if !is_on_correct_side(target_pos) {
                        if is_on_correct_side(self.sprites[self.units[u].sprite].position) {
                            return;
                        }
                        let hatchery_pos = self.sprites[self.units[hatchery].sprite].position;
                        if order_state == 0 {
                            target_pos = Xy::new(bb.from.x - 10, hatchery_pos.y);
                        } else if order_state == 1 {
                            target_pos = Xy::new(hatchery_pos.x, bb.from.y - 10);
                        } else if order_state == 2 {
                            target_pos = Xy::new(bb.to.x + 10, hatchery_pos.y);
                        } else {
                            target_pos = Xy::new(hatchery_pos.x, bb.to.y + 10);
                        }
                    }
                }
                self.set_unit_move_target(u, target_pos);
                self.set_next_target_waypoint(FlingyId::Unit(u), target_pos);
            }
        }
    }

    pub(crate) fn order_InitCreepGrowth(&mut self, u: UnitId) {
        self.set_secondary_order(u, OrderId::SpreadCreep);
        self.set_unit_order(u, self.ut(self.units[u].unit_type).return_to_idle);
    }

    pub(crate) fn order_ZergUnitMorph(&mut self, u: UnitId) {
        if self.units[u].build_queue.is_empty() {
            panic!("order_ZergUnitMorph: empty build queue");
        }
        let unit_type = self.units[u].build_queue[0];
        if self.units[u].order_state == 0 {
            let mut egg_type = None;
            if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLarva) {
                egg_type = Some(UnitTypeId::ZergEgg);
            } else if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergHydralisk) {
                egg_type = Some(UnitTypeId::ZergLurkerEgg);
            } else if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergMutalisk) {
                egg_type = Some(UnitTypeId::ZergCocoon);
            }
            let Some(egg_type) = egg_type else {
                panic!("order_ZergUnitMorph: no egg type");
            };
            if !self.has_available_supply_for(self.units[u].owner, unit_type, true) {
                self.cancel_build_queue(u);
                self.set_unit_order(u, self.ut(self.units[u].unit_type).return_to_idle);
                return;
            }
            self.add_completed_unit(u, -1, false);
            self.u_unset_status_flag(u, unit_status::COMPLETED);
            self.morph_unit(u, egg_type);
            self.units[u].remaining_build_time = self.ut(unit_type).build_time;
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            if self.units[u].remaining_build_time != 0 {
                if self.cheat_operation_cwal {
                    if self.units[u].remaining_build_time > 16 {
                        self.units[u].remaining_build_time -= 16;
                    } else {
                        self.units[u].remaining_build_time = 0;
                    }
                } else {
                    self.units[u].remaining_build_time -= 1;
                }
            } else {
                self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
                self.units[u].order_state = 2;
            }
        } else if self.units[u].order_state == 2 {
            if self.units[u].order_signal & 4 != 0 {
                self.units[u].order_signal &= !4;
                self.morph_unit(u, unit_type);
                self.build_queue_clear_single(u);
                if self.ut(self.units[u].unit_type).construction_animation.0 != 0 {
                    self.set_construction_graphic(u, true);
                    self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
                    self.set_unit_order(u, OrderId::ZergBirth);
                } else {
                    self.finish_building_unit(u);
                    self.complete_unit(u);
                    if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergEgg)
                        && self.units[u].connected_unit.is_some()
                    {
                        self.rally_unit(u, self.units[u].connected_unit);
                    }
                }
            }
        }
    }

    pub(crate) fn building_abandon_addon(&mut self, u: UnitId) {
        let addon = self.units[u].building_addon;
        if addon.is_none() {
            return;
        }
        self.make_unit_neutral(addon);
        self.units[u].building_addon = UnitId::NONE;
        let old_iscript_unit = self.iscript_unit;
        self.iscript_unit = addon;
        let addon_sprite = self.units[addon].sprite;
        self.sprite_run_anim(addon_sprite, Anim::LiftOff);
        self.iscript_unit = old_iscript_unit;
    }

    pub(crate) fn create_dust_sprite(
        &mut self,
        sprite: SpriteId,
        sprite_id: SpriteTypeId,
        lo_index: usize,
        offset_from: usize,
        offset_to: usize,
        flipped: bool,
    ) {
        let mut sprite_id = sprite_id;
        let mut i = offset_from;
        while i != offset_to.wrapping_add(1) {
            let main_image = self.sprites[sprite].main_image;
            let offset = self.get_image_lo_offset(main_image, lo_index, i, false);
            if offset.x != 127 && offset.y != 127 {
                let position = self.sprites[sprite].position + offset;
                let t = self.create_thingy(sprite_id, position, 0);
                if t.is_some() {
                    let t_sprite = self.thingies[t].sprite;
                    self.sprites[t_sprite].elevation_level =
                        self.sprites[sprite].elevation_level + 1;
                    if !self.us_hidden(ThingyRef::Thingy(t)) {
                        let visibility =
                            self.tile_visibility(self.sprites[t_sprite].position) as i32;
                        self.set_sprite_visibility(t_sprite, visibility);
                    }
                    if flipped {
                        let mut it = self.sprites[t_sprite].images.first;
                        while it.is_some() {
                            let image = it;
                            let frame_index_offset = self.images[image].frame_index_offset;
                            self.set_image_frame_index_offset(image, frame_index_offset, true);
                            it = self.image_links[image].next;
                        }
                    }
                }
            }
            sprite_id = SpriteTypeId(sprite_id.0.wrapping_add(1));
            i = i.wrapping_add(1);
        }
    }

    pub(crate) fn unit_can_attach_addon(&self, u: UnitId, addon: UnitId) -> bool {
        let addon_type = self.units[addon].unit_type;
        let u_type = self.units[u].unit_type;
        if self.unit_is(addon_type, UnitTypeId::TerranComsatStation) {
            if self.unit_is(u_type, UnitTypeId::TerranCommandCenter) {
                return true;
            }
        } else if self.unit_is(addon_type, UnitTypeId::TerranNuclearSilo) {
            if self.unit_is(u_type, UnitTypeId::TerranCommandCenter) {
                return true;
            }
        } else if self.unit_is(addon_type, UnitTypeId::TerranControlTower) {
            if self.unit_is(u_type, UnitTypeId::TerranStarport) {
                return true;
            }
        } else if self.unit_is(addon_type, UnitTypeId::TerranCovertOps) {
            if self.unit_is(u_type, UnitTypeId::TerranScienceFacility) {
                return true;
            }
        } else if self.unit_is(addon_type, UnitTypeId::TerranPhysicsLab) {
            if self.unit_is(u_type, UnitTypeId::TerranScienceFacility) {
                return true;
            }
        } else if self.unit_is(addon_type, UnitTypeId::TerranMachineShop) {
            if self.unit_is(u_type, UnitTypeId::TerranFactory) {
                return true;
            }
        }
        false
    }

    pub(crate) fn find_connecting_addon(&self, u: UnitId) -> UnitId {
        let u_position = self.sprites[self.units[u].sprite].position;
        let placement_size = self.ut(self.units[u].unit_type).placement_size;
        let half_placement = Xy::new(placement_size.x / 2, placement_size.y / 2);
        let mut bb = Rect::default();
        bb.from = u_position - half_placement - Xy::new(32, 32);
        bb.to = bb.from + placement_size + Xy::new(64, 64);
        let pos = u_position - half_placement;
        self.find_unit_noexpand(bb, |n| {
            let n_type = self.units[n].unit_type;
            if !self.ut_addon(n_type) {
                return false;
            }
            if self.units[n].owner != 11 {
                return false;
            }
            if !self.unit_can_attach_addon(u, n) {
                return false;
            }
            let n_placement = self.ut(n_type).placement_size;
            let npos = self.sprites[self.units[n].sprite].position
                - Xy::new(n_placement.x / 2, n_placement.y / 2)
                - self.ut(n_type).addon_position;
            pos.x / 32 == npos.x / 32 && pos.y / 32 == npos.y / 32
        })
    }

    pub(crate) fn connect_addon(&mut self, u: UnitId, addon: UnitId) {
        self.units[u].building_addon = addon;
        let owner = self.units[u].owner;
        self.set_unit_owner(addon, owner, false);
        let owner = self.units[u].owner;
        self.set_sprite_owner(addon, owner);
        let old_iscript_unit = self.iscript_unit;
        self.iscript_unit = addon;
        let addon_sprite = self.units[addon].sprite;
        self.sprite_run_anim(addon_sprite, Anim::Landing);
        if self.unit_is(self.units[addon].unit_type, UnitTypeId::TerranNuclearSilo) {
            let nuke = self.units[addon].silo_nuke;
            if nuke.is_some() {
                let owner = self.units[u].owner;
                self.set_unit_owner(nuke, owner, false);
            }
        }
        self.iscript_unit = old_iscript_unit;
    }

    pub(crate) fn find_and_connect_addon(&mut self, u: UnitId) {
        let addon = self.find_connecting_addon(u);
        if addon.is_some() {
            self.connect_addon(u, addon);
        }
    }

    pub(crate) fn zerg_building_start_construction(&mut self, u: UnitId) {
        self.add_creep_provider(u);
        self.set_construction_graphic(u, true);
        self.units[u].hp = self.ut(self.units[u].unit_type).hitpoints.div_int(10);
        if !self.units[u].build_queue.is_empty() {
            self.build_queue_clear_single(u);
        }
        self.set_unit_order(u, OrderId::IncompleteMorphing);
    }

    pub(crate) fn order_PlaceBuilding(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            let order_target_unit = self.units[u].order_target.unit;
            if order_target_unit.is_some() {
                self.units[u].order_target.pos =
                    self.sprites[self.units[order_target_unit].sprite].position;
            }
            let order_pos = self.units[u].order_target.pos;
            self.set_unit_move_target(u, order_pos);
            let order_pos = self.units[u].order_target.pos;
            self.set_next_target_waypoint(FlingyId::Unit(u), order_pos);
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                if self.units[u].build_queue.is_empty() {
                    panic!("order_PlaceBuilding: empty build queue");
                }
                let unit_type = self.units[u].build_queue[0];
                let can_build = 'can_build: {
                    if self.u_immovable(u) {
                        break 'can_build false;
                    }
                    let order_pos = self.units[u].order_target.pos;
                    let difference =
                        XyFp8::new(Fp8::integer(order_pos.x), Fp8::integer(order_pos.y))
                            - self.units[u].exact_position;
                    if Fp8(self.xy_length(Xy::new(difference.x.0, difference.y.0))).integer_part()
                        > 128
                    {
                        break 'can_build false;
                    }
                    let owner = self.units[u].owner;
                    if !self.player_has_supply_and_resources_for(owner, unit_type, true) {
                        break 'can_build false;
                    }
                    let owner = self.units[u].owner;
                    let order_pos = self.units[u].order_target.pos;
                    if !self.can_place_building(u, owner, unit_type, order_pos, true, false) {
                        break 'can_build false;
                    }
                    true
                };
                if can_build {
                    let owner = self.units[u].owner as usize;
                    self.current_minerals[owner] -= self.ut(unit_type).mineral_cost;
                    self.current_gas[owner] -= self.ut(unit_type).gas_cost;
                    self.u_unset_status_flag(u, unit_status::GROUND_UNIT);
                    let sprite = self.units[u].sprite;
                    self.sprites[sprite].elevation_level =
                        self.ut(self.units[u].unit_type).elevation_level + 1;
                    if self.unit_order_queue[u.idx()].is_empty() {
                        self.queue_order_back(u, OrderId::ResetCollision, OrderTarget::default());
                        let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
                        self.queue_order_back(u, return_to_idle, OrderTarget::default());
                    } else {
                        self.queue_order_front(u, OrderId::ResetCollision, OrderTarget::default());
                    }
                    let build_unit;
                    if self.ut(unit_type).id == UnitTypeId::TerranRefinery {
                        build_unit = self.build_refinery(u, unit_type);
                    } else {
                        let order_pos = self.units[u].order_target.pos;
                        let owner = self.units[u].owner;
                        build_unit = self.create_unit(unit_type, order_pos, owner);
                    }
                    self.build_queue_clear_single(u);
                    if build_unit.is_some() {
                        self.units[build_unit].connected_unit = u;
                        self.units[u].order_type = OrderId::ConstructingBuilding;
                        self.units[u].order_state = 3;
                        self.units[u].order_target.unit = build_unit;
                        self.set_unit_order(build_unit, OrderId::IncompleteBuilding);
                    } else {
                        let owner = self.units[u].owner;
                        self.display_last_error_for_player(owner);
                        // C++ overload resolution sends `{}` to the unit pointer version.
                        let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
                        self.set_unit_order_on_unit(u, return_to_idle, UnitId::NONE);
                    }
                } else {
                    self.order_done(u, OrderTarget::default());
                }
            }
        }
    }

    pub(crate) fn order_IncompleteBuilding(&mut self, u: UnitId) {
        let hitpoints = self.ut(self.units[u].unit_type).hitpoints;
        if self.units[u].order_state == 0 {
            if self.units[u].hp > hitpoints.div_int(5) {
                self.units[u].order_state += 1;
            }
        } else if self.units[u].order_state == 1 {
            let sprite = self.units[u].sprite;
            self.sprite_run_anim(sprite, Anim::SpecialState1);
            self.units[u].order_state += 1;
        } else if self.units[u].order_state == 2 {
            if self.units[u].hp > hitpoints.mul_int(2).div_int(5) {
                self.units[u].order_state += 1;
            }
        } else if self.units[u].order_state == 3 {
            let sprite = self.units[u].sprite;
            self.sprite_run_anim(sprite, Anim::SpecialState2);
            self.units[u].order_state += 1;
        } else if self.units[u].order_state == 4 {
            if self.units[u].hp > hitpoints.mul_int(3).div_int(5) {
                self.units[u].order_state += 1;
            }
        } else if self.units[u].order_state == 5 {
            self.set_construction_graphic(u, false);
            let sprite = self.units[u].sprite;
            self.sprite_run_anim(sprite, Anim::AlmostBuilt);
            self.units[u].order_state += 1;
        } else if self.units[u].order_state == 6 {
            if self.units[u].hp > hitpoints.mul_int(4).div_int(5) {
                self.set_unit_order(u, OrderId::Nothing);
            }
        }
    }

    pub(crate) fn order_ConstructingBuilding(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        let done = |s: &mut Sim| {
            let sprite = s.units[u].sprite;
            s.sprite_run_anim(sprite, Anim::WalkingToIdle);
            if target.is_some() {
                s.units[target].connected_unit = UnitId::NONE;
                if s.unit_can_gather_gas(u, target) {
                    s.set_unit_order_on_unit(u, OrderId::Harvest1, target);
                } else {
                    s.order_done(u, OrderTarget::default());
                }
            } else {
                s.order_done(u, OrderTarget::default());
            }
        };
        if target.is_none() || self.u_completed(target) {
            done(&mut *self);
            return;
        }

        let build = self.units[u].order_state >= 4;

        if self.units[u].order_state == 0 || self.units[u].order_state == 2 {
            if self.units[u].order_state == 0 {
                self.move_to_target_reset(u, target);
                self.units[u].order_state = 2;
            }
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                    let connected = self.units[target].connected_unit;
                    if self.u_immovable(u)
                        || (connected.is_some()
                            && connected != u
                            && self.units[connected].order_target.unit == target)
                    {
                        self.order_done(u, OrderTarget::default());
                    } else {
                        self.units[target].connected_unit = u;
                        self.u_unset_status_flag(u, unit_status::GROUND_UNIT);
                        let sprite = self.units[u].sprite;
                        self.sprites[sprite].elevation_level =
                            self.ut(self.units[u].unit_type).elevation_level + 1;
                        self.set_queued_order(
                            u,
                            false,
                            OrderId::ResetCollision,
                            OrderTarget::default(),
                        );
                        let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
                        self.set_queued_order(u, false, return_to_idle, OrderTarget::default());
                        let target_position = self.sprites[self.units[target].sprite].position;
                        self.set_unit_move_target(u, target_position);
                        let target_position = self.sprites[self.units[target].sprite].position;
                        self.set_next_target_waypoint(FlingyId::Unit(u), target_position);
                        self.units[u].order_state = 3;
                    }
                }
            }
        } else if self.units[u].order_state == 3 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                self.units[u].order_state = 4;
            }
        } else if self.units[u].order_state == 4 {
            let target_sprite = self.units[target].sprite;
            let target_position = self.sprites[target_sprite].position;
            let width = self.sprites[target_sprite].width;
            let height = self.sprites[target_sprite].height;
            let mut sprite_rect = Rect::default();
            sprite_rect.from = target_position - Xy::new((width / 2) as i32, (height / 2) as i32);
            sprite_rect.to = sprite_rect.from + Xy::new(width as i32 - 1, height as i32 - 1);
            let placement_size = self.ut(self.units[target].unit_type).placement_size;
            let mut placement_rect = Rect::default();
            placement_rect.from =
                target_position - Xy::new(placement_size.x / 2, placement_size.y / 2);
            placement_rect.to = placement_rect.from + placement_size - Xy::new(1, 1);
            let dimensions = self.ut(self.units[u].unit_type).dimensions;
            let mut inside_rect = Rect::default();
            inside_rect.from = placement_rect.from + dimensions.from + Xy::new(1, 1);
            inside_rect.to = placement_rect.to - dimensions.to - Xy::new(1, 1);
            if inside_rect.from.x < sprite_rect.from.x {
                inside_rect.from.x = sprite_rect.from.x;
            }
            if inside_rect.from.y < sprite_rect.from.y {
                inside_rect.from.y = sprite_rect.from.y;
            }
            if inside_rect.to.x > sprite_rect.to.x {
                inside_rect.to.x = sprite_rect.to.x;
            }
            if inside_rect.to.y > sprite_rect.to.y {
                inside_rect.to.y = sprite_rect.to.y;
            }
            let mut pos = Xy::default();
            pos.x = self.lcg_rand_range(9, sprite_rect.from.x, sprite_rect.to.x);
            pos.y = self.lcg_rand_range(9, sprite_rect.from.y, sprite_rect.to.y);
            pos = self.restrict_move_target_to_valid_bounds(self.units[u].unit_type, pos);
            let movement = pos - self.sprites[self.units[u].sprite].position;
            if self.check_unit_offset_terrain_collision(u, movement) {
                pos.x = self.lcg_rand_range(9, inside_rect.from.x, inside_rect.to.x);
                pos.y = self.lcg_rand_range(9, inside_rect.from.y, inside_rect.to.y);
                pos = self.restrict_move_target_to_valid_bounds(self.units[u].unit_type, pos);
            }
            self.set_unit_move_target(u, pos);
            self.set_next_target_waypoint(FlingyId::Unit(u), pos);
            self.units[u].order_target.pos = pos;
            self.units[u].order_state = 5;
        } else if self.units[u].order_state == 5 {
            self.units[u].order_state = 6;
        } else if self.units[u].order_state == 6 {
            let order_pos = self.units[u].order_target.pos;
            let difference = XyFp8::new(Fp8::integer(order_pos.x), Fp8::integer(order_pos.y))
                - self.units[u].exact_position;
            if Fp8(self.xy_length(Xy::new(difference.x.0, difference.y.0))).integer_part() <= 20 {
                self.stop_unit(u);
                let target_position = self.sprites[self.units[target].sprite].position;
                self.set_next_target_waypoint(FlingyId::Unit(u), target_position);
                let u_position = self.sprites[self.units[u].sprite].position;
                let direction = self.xy_direction(self.units[u].next_target_waypoint - u_position);
                let direction_vec = DIRECTION_TABLE[self.direction_index(direction)];
                let offset = self.to_xy(XyFp8::new(
                    direction_vec.x.mul_int(20),
                    direction_vec.y.mul_int(20),
                ));
                self.units[u].order_target.pos = u_position + offset;
                self.units[u].order_state = 7;
            }
        } else if self.units[u].order_state == 7 {
            if self.is_at_next_target_waypoint_or_within_attack_angle(u) {
                self.units[u].main_order_timer = 30 + (self.lcg_rand(10) & 63);
                let sprite = self.units[u].sprite;
                self.sprite_run_anim(sprite, Anim::AlmostBuilt);
                self.units[u].order_state = 8;
            }
        } else if self.units[u].order_state == 8 {
            if self.units[u].main_order_timer == 0 {
                let sprite = self.units[u].sprite;
                self.sprite_run_anim(sprite, Anim::GndAttkToIdle);
                self.units[u].order_state = 4;
            }
        }

        if build {
            self.resume_building_unit(target, false);
            if self.u_completed(target) {
                done(&mut *self);
            }
        }
    }

    pub(crate) fn order_ZergBirth(&mut self, u: UnitId) {
        if !self.units[u].order_signal & 4 != 0 {
            return;
        }
        self.units[u].order_signal &= !4;
        let mut u2 = UnitId::NONE;
        if self.ut_two_units_in_one_egg(self.units[u].unit_type) {
            let s = self.units[u].sprite;
            let main_image = self.sprites[s].main_image;
            let mut a =
                self.sprites[s].position + self.get_image_lo_offset(main_image, 3, 0, false);
            let mut b =
                self.sprites[s].position + self.get_image_lo_offset(main_image, 3, 1, false);
            a = self.restrict_move_target_to_valid_bounds(self.units[u].unit_type, a);
            b = self.restrict_move_target_to_valid_bounds(self.units[u].unit_type, b);
            self.move_unit(u, a);
            u2 = self.create_unit(self.units[u].unit_type, b, self.units[u].owner);
            if u2.is_some() {
                if self.unit_is(self.units[u2].unit_type, UnitTypeId::ZergZergling) {
                    self.set_unit_heading(u2, Direction(144u8 as i8));
                } else if self.unit_is(self.units[u2].unit_type, UnitTypeId::ZergScourge) {
                    self.set_unit_heading(u2, Direction(16));
                } else {
                    // The C++ turns the first unit here, not the new one.
                    self.set_unit_heading(u, Direction(0));
                }
                self.finish_building_unit(u2);
                self.complete_unit(u2);
                self.copy_status_effects(u2, u);
            } else {
                self.display_last_error_for_player(self.units[u].owner);
            }
        }
        self.set_construction_graphic(u, false);
        self.finish_building_unit(u);
        self.complete_unit(u);
        let mut pos = self.sprites[self.units[u].sprite].position;
        if !self.ut_two_units_in_one_egg(self.units[u].unit_type)
            && self.units[u].previous_unit_type != Some(UnitTypeId::ZergCocoon)
        {
            if self.ut(self.units[u].unit_type).unknown1 == 0xc1 {
                pos.y -= 7;
            } else if self.u_flying(u) {
                pos.y -= 42;
            }
        }
        pos = self.restrict_move_target_to_valid_bounds(self.units[u].unit_type, pos);
        if pos != self.sprites[self.units[u].sprite].position {
            self.move_unit(u, pos);
        }
        if self.units[u].previous_unit_type != Some(UnitTypeId::ZergCocoon)
            && self.units[u].previous_unit_type != Some(UnitTypeId::ZergLurkerEgg)
        {
            if self.units[u].connected_unit.is_some() {
                self.rally_unit(u, self.units[u].connected_unit);
                if u2.is_some() {
                    self.rally_unit(u2, self.units[u].connected_unit);
                }
            }
        }
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_DroneStartBuild(&mut self, u: UnitId) {
        self.set_unit_order_at(u, OrderId::DroneLand, self.units[u].order_target.pos);
        self.queue_order_back(
            u,
            OrderId::DroneBuild,
            OrderTarget {
                position: self.units[u].order_target.pos,
                ..OrderTarget::default()
            },
        );
    }

    pub(crate) fn order_DroneLand(&mut self, u: UnitId) {
        if self.units[u].build_queue.is_empty() {
            panic!("order_DroneLand: empty build queue");
        }
        let build_type = self.units[u].build_queue[0];
        if self.units[u].order_state == 0 {
            let pos = self.units[u].order_target.pos - Xy::new(0, 7);
            self.set_unit_move_target(u, pos);
            self.set_next_target_waypoint(FlingyId::Unit(u), pos);
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                let mut success = false;
                if !self.u_immovable(u) {
                    success = self.can_place_building(
                        u,
                        self.units[u].owner,
                        build_type,
                        self.units[u].order_target.pos,
                        true,
                        true,
                    );
                    if success && self.unit_is(build_type, UnitTypeId::ZergExtractor) {
                        let gas = self.get_building_at_center_position(
                            self.units[u].order_target.pos,
                            UnitTypeId::ResourceVespeneGeyser,
                        );
                        if gas.is_some() && self.unit_target_in_range(u, gas, 32) {
                            self.u_unset_status_flag(u, unit_status::GROUND_UNIT);
                            let elevation_level =
                                self.ut(self.units[u].unit_type).elevation_level + 1;
                            let s = self.units[u].sprite;
                            self.sprites[s].elevation_level = elevation_level;
                            self.set_queued_order(
                                u,
                                false,
                                OrderId::ResetCollision,
                                OrderTarget::default(),
                            );
                            let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
                            self.set_queued_order(u, false, return_to_idle, OrderTarget::default());
                            self.set_unit_move_target(u, self.units[u].order_target.pos);
                            self.set_next_target_waypoint(
                                FlingyId::Unit(u),
                                self.units[u].order_target.pos,
                            );
                            self.u_set_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                            self.units[u].order_state = 2;
                            return;
                        }
                    }
                }
                if success {
                    if self
                        .xy_fp8_length(
                            self.to_xy_fp8(self.units[u].order_target.pos)
                                - self.units[u].exact_position,
                        )
                        .integer_part()
                        <= 128
                    {
                        let back = self.sprites[self.units[u].sprite].images.last;
                        if self.images[back].modifier == 10 {
                            self.images[back].frozen_y_value = self.get_image_map_position(back).y;
                            self.images[back].flags |= image_flags::Y_FROZEN;
                        }
                        self.set_unit_move_target(u, self.units[u].order_target.pos);
                        self.set_next_target_waypoint(
                            FlingyId::Unit(u),
                            self.units[u].order_target.pos,
                        );
                        self.u_set_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                        self.units[u].order_state = 2;
                    } else {
                        success = false;
                    }
                }
                if !success {
                    self.remove_one_order(u, OrderId::DroneBuild);
                    self.set_unit_order(u, self.ut(self.units[u].unit_type).return_to_idle);
                }
            }
        } else if self.units[u].order_state == 2 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                let back = self.sprites[self.units[u].sprite].images.last;
                if self.images[back].modifier == 10 {
                    self.images[back].offset.y = 0;
                    self.images[back].flags &= !image_flags::Y_FROZEN;
                }
                if !self.u_immovable(u) {
                    let queue = self.unit_order_queue[u.idx()];
                    if !queue.is_empty()
                        && self.orders[queue.first].order_type == OrderId::DroneBuild
                    {
                        self.move_unit(u, self.units[u].order_target.pos);
                    } else {
                        let back = self.sprites[self.units[u].sprite].images.last;
                        if self.images[back].modifier == 10 {
                            self.images[back].offset.y = 7;
                        }
                        self.queue_order_front(u, OrderId::ResetCollision, OrderTarget::default());
                    }
                } else {
                    self.remove_one_order(u, OrderId::DroneBuild);
                    let back = self.sprites[self.units[u].sprite].images.last;
                    if self.images[back].modifier == 10 {
                        self.images[back].offset.y = 7;
                    }
                    self.queue_order_front(u, OrderId::ResetCollision, OrderTarget::default());
                }
                self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.order_done(u, OrderTarget::default());
            }
        }
    }

    pub(crate) fn order_DroneBuild(&mut self, u: UnitId) {
        if self.units[u].build_queue.is_empty() {
            panic!("order_DroneBuild: empty build queue");
        }
        let build_type = self.units[u].build_queue[0];
        fn done(s: &mut Sim, u: UnitId) {
            let back = s.sprites[s.units[u].sprite].images.last;
            if s.images[back].modifier == 10 {
                s.images[back].offset.y = 7;
            }
            s.queue_order_front(u, OrderId::ResetCollision, OrderTarget::default());
            s.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
            s.order_done(u, OrderTarget::default());
        }
        if self.sprites[self.units[u].sprite].position != self.units[u].order_target.pos {
            done(self, u);
            return;
        }
        if !self.can_place_building(
            u,
            self.units[u].owner,
            build_type,
            self.sprites[self.units[u].sprite].position,
            true,
            true,
        ) {
            done(self, u);
            return;
        }
        if !self.has_available_supply_for(self.units[u].owner, build_type, true)
            || !self.has_resources_for_unit(self.units[u].owner, build_type, true)
        {
            done(self, u);
            return;
        }
        let owner = self.units[u].owner as usize;
        self.current_minerals[owner] -= self.ut(build_type).mineral_cost;
        self.current_gas[owner] -= self.ut(build_type).gas_cost;

        let powerup = if self.ut_worker(self.units[u].unit_type) {
            self.units[u].worker_powerup
        } else {
            UnitId::NONE
        };
        if powerup.is_some() {
            self.drop_carried_items(u);
        }
        if self.unit_is(build_type, UnitTypeId::ZergExtractor) {
            let build_unit = self.build_refinery(u, build_type);
            if build_unit.is_some() {
                self.units[u].user_action_flags |= 4;
                self.kill_unit(u);
                self.zerg_building_start_construction(build_unit);
                self.create_image(
                    ImageTypeId::IMAGEID_Vespene_Geyser2,
                    self.units[build_unit].sprite,
                    Xy::default(),
                    ImageOrder::Below,
                    ImageId::NONE,
                );
            } else {
                done(self, u);
            }
        } else {
            self.add_completed_unit(u, -1, false);
            self.u_unset_status_flag(u, unit_status::COMPLETED);
            self.morph_unit(u, build_type);
            self.zerg_building_start_construction(u);
        }
        if powerup.is_some() && self.ut_powerup(self.units[powerup].unit_type) {
            self.move_unit(powerup, self.units[powerup].powerup_origin);
        }
    }

    pub(crate) fn order_IncompleteMorphing(&mut self, u: UnitId) {
        let mut build_type = self.units[u].unit_type;
        if !self.units[u].build_queue.is_empty() {
            let queued_type = self.units[u].build_queue[0];
            if self.unit_type_is_morphing_building(queued_type) {
                build_type = queued_type;
            }
        }
        if self.units[u].order_state == 0 {
            if self.units[u].remaining_build_time < self.ut(build_type).build_time * 3 / 4 {
                self.units[u].order_state += 1;
            }
        } else if self.units[u].order_state == 1 {
            if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergExtractor) {
                self.destroy_unit_images_in_range(
                    u,
                    ImageTypeId::IMAGEID_Vespene_Geyser2,
                    ImageTypeId::IMAGEID_Vespene_Geyser2,
                );
            }
            self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
            self.units[u].order_state += 1;
        } else if self.units[u].order_state == 2 {
            if self.units[u].remaining_build_time < self.ut(build_type).build_time / 2 {
                self.units[u].order_state += 1;
            }
        } else if self.units[u].order_state == 3 {
            self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState2);
            self.units[u].order_state += 1;
        } else if self.units[u].order_state == 4 {
            if self.units[u].remaining_build_time == 0 {
                self.units[u].order_state += 1;
            }
        } else if self.units[u].order_state == 5 {
            self.sprite_run_anim(self.units[u].sprite, Anim::AlmostBuilt);
            self.units[u].order_state += 1;
        } else if self.units[u].order_state == 6 {
            if self.units[u].order_signal & 4 != 0 {
                self.units[u].order_signal &= !4;
                if self.unit_type_is_morphing_building(build_type) {
                    self.u_set_status_flag(u, unit_status::COMPLETED);
                    self.add_completed_unit(u, -1, false);
                    self.u_unset_status_flag(u, unit_status::COMPLETED);
                    let mut hp = self.units[u].hp;
                    self.morph_unit(u, build_type);
                    hp += self.ut(build_type).hitpoints;
                    if let Some(previous_unit_type) = self.units[u].previous_unit_type {
                        hp -= self.ut(previous_unit_type).hitpoints;
                    }
                    if hp < Fp8::integer(1) {
                        hp = Fp8::integer(1);
                    }
                    self.set_unit_hp(u, hp);
                    self.units[u].remaining_build_time = 0;
                }
                self.finish_building_unit(u);
                self.complete_unit(u);
                self.add_creep_provider(u);
                self.sprite_run_anim(self.units[u].sprite, Anim::AlmostBuilt);

                self.set_creep_building_tiles(
                    build_type,
                    self.sprites[self.units[u].sprite].position,
                );
            }
            return;
        }
        if self.units[u].remaining_build_time != 0 {
            if self.cheat_operation_cwal {
                if self.units[u].remaining_build_time > 16 {
                    self.units[u].remaining_build_time -= 16;
                } else {
                    self.units[u].remaining_build_time = 0;
                }
            } else {
                self.units[u].remaining_build_time -= 1;
            }
        }
        if !self.unit_type_is_morphing_building(build_type) {
            if self.cheat_operation_cwal {
                self.set_unit_hp(
                    u,
                    self.units[u].hp + self.units[u].hp_construction_rate.mul_int(16),
                );
            } else {
                self.set_unit_hp(u, self.units[u].hp + self.units[u].hp_construction_rate);
            }
        }
    }

    pub(crate) fn order_ZergBuildingMorph(&mut self, u: UnitId) {
        if self.units[u].build_queue.is_empty() {
            panic!("order_ZergBuildingMorph: empty build queue");
        }
        let build_type = self.units[u].build_queue[0];
        if !self.has_available_supply_for(self.units[u].owner, build_type, true)
            || !self.has_resources_for_unit(self.units[u].owner, build_type, true)
        {
            let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
            self.set_queued_order(u, false, return_to_idle, OrderTarget::default());
            return;
        }
        let owner = self.units[u].owner as usize;
        self.current_minerals[owner] -= self.ut(build_type).mineral_cost;
        self.current_gas[owner] -= self.ut(build_type).gas_cost;
        self.u_unset_status_flag(u, unit_status::COMPLETED);
        self.set_construction_graphic(u, true);
        self.units[u].remaining_build_time = self.ut(build_type).build_time;
        self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
        self.set_unit_order(u, OrderId::IncompleteMorphing);
    }

    pub(crate) fn order_PlaceProtossBuilding(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            self.set_unit_move_target(u, self.units[u].order_target.pos);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 || self.units[u].order_state == 2 {
            if self.units[u].build_queue.is_empty() {
                panic!("order_PlaceProtossBuilding: empty build queue");
            }
            let build_type = self.units[u].build_queue[0];
            if self.units[u].order_state == 2 && self.u_movement_flag(FlingyId::Unit(u), 2) {
                return;
            }
            let mut d = 70;
            if self.unit_is(build_type, UnitTypeId::ProtossAssimilator) {
                d += 18;
            }
            if self
                .xy_fp8_length(
                    self.to_xy_fp8(self.units[u].order_target.pos) - self.units[u].exact_position,
                )
                .integer_part()
                <= d
            {
                if self.units[u].order_state == 1 {
                    self.stop_unit(u);
                    self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                    self.units[u].order_state = 2;
                } else {
                    let can_build = self.player_has_supply_and_resources_for(
                        self.units[u].owner,
                        build_type,
                        true,
                    ) && self.can_place_building(
                        u,
                        self.units[u].owner,
                        build_type,
                        self.units[u].order_target.pos,
                        true,
                        false,
                    );
                    if can_build {
                        let owner = self.units[u].owner as usize;
                        self.current_minerals[owner] -= self.ut(build_type).mineral_cost;
                        self.current_gas[owner] -= self.ut(build_type).gas_cost;
                        let build_unit;
                        if self.ut(build_type).id == UnitTypeId::ProtossAssimilator {
                            build_unit = self.build_refinery(u, build_type);
                        } else {
                            build_unit = self.create_unit(
                                build_type,
                                self.units[u].order_target.pos,
                                self.units[u].owner,
                            );
                        }
                        self.build_queue_clear_single(u);
                        if build_unit.is_some() {
                            self.replace_sprite_images(
                                self.units[build_unit].sprite,
                                ImageTypeId::IMAGEID_Warp_Anchor,
                                Direction(0),
                            );
                            if self.unit_is(build_type, UnitTypeId::ProtossAssimilator) {
                                self.create_image(
                                    ImageTypeId::IMAGEID_Vespene_Geyser,
                                    self.units[build_unit].sprite,
                                    Xy::default(),
                                    ImageOrder::Below,
                                    ImageId::NONE,
                                );
                            }
                            self.set_unit_order(build_unit, OrderId::IncompleteWarping);
                            self.units[u].order_target.unit = build_unit;
                            self.units[u].order_state = 3;
                            self.play_sound(528, None, u, false);
                        } else {
                            self.display_last_error_for_player(self.units[u].owner);
                            self.order_done(u, OrderTarget::default());
                        }
                    } else {
                        self.order_done(u, OrderTarget::default());
                    }
                }
            } else {
                if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                    self.set_unit_move_target(u, self.units[u].order_target.pos);
                    self.set_next_target_waypoint(
                        FlingyId::Unit(u),
                        self.units[u].order_target.pos,
                    );
                }
            }
        } else if self.units[u].order_state == 3 {
            let order_target_unit = self.units[u].order_target.unit;
            if order_target_unit.is_some()
                && self.unit_is(
                    self.units[order_target_unit].unit_type,
                    UnitTypeId::ProtossAssimilator,
                )
                && self.unit_order_queue[u.idx()].is_empty()
            {
                self.set_unit_order_on_unit(u, OrderId::WaitForGas, order_target_unit);
            } else {
                self.order_done(u, OrderTarget::default());
            }
            self.sprite_run_anim(self.units[u].sprite, Anim::WalkingToIdle);
        }
    }

    pub(crate) fn order_IncompleteWarping(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            if self.units[u].remaining_build_time == 0 {
                self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
                self.play_sound(529, None, u, false);
                self.units[u].order_state = 1;
            }
        } else if self.units[u].order_state == 1 {
            if self.units[u].order_signal & 1 != 0 {
                self.units[u].order_signal &= !1;
                let image_type = self
                    .spritet(self.sprites[self.units[u].sprite].sprite_type)
                    .image;
                self.replace_sprite_images(self.units[u].sprite, image_type, Direction(0));

                self.iscript_set_script(self.sprites[self.units[u].sprite].main_image, 193);
                self.iscript_run_anim(self.sprites[self.units[u].sprite].main_image, Anim::Init);
                let main_image = self.sprites[self.units[u].sprite].main_image;
                self.iscript_set_script(
                    main_image,
                    self.imaget(self.images[main_image].image_type).iscript_id,
                );
                self.set_image_modifier(self.sprites[self.units[u].sprite].main_image, 12);
                let main_image = self.sprites[self.units[u].sprite].main_image;
                self.iscript_execute_own_state(main_image, false, None, false);

                self.units[u].order_state = 2;
            }
            return;
        } else if self.units[u].order_state == 2 {
            if self.units[u].order_signal & 1 != 0 {
                self.units[u].order_signal &= !1;
                let image_type = self
                    .spritet(self.sprites[self.units[u].sprite].sprite_type)
                    .image;
                self.replace_sprite_images(self.units[u].sprite, image_type, Direction(0));
                self.sprite_run_anim(self.units[u].sprite, Anim::WarpIn);
                self.units[u].order_state = 3;
            }
            return;
        } else if self.units[u].order_state == 3 {
            if !self.units[u].order_signal & 1 != 0 {
                return;
            }
            self.units[u].order_signal &= !1;
            self.finish_building_unit(u);
            self.complete_unit(u);
            self.check_unit_collision(u);
            if self.u_disabled(u) {
                self.sprite_run_anim(self.units[u].sprite, Anim::Disable);
            }
        }
        if self.cheat_operation_cwal {
            if self.units[u].remaining_build_time > 16 {
                self.units[u].remaining_build_time -= 16;
            } else {
                self.units[u].remaining_build_time = 0;
            }
            self.set_unit_hp(
                u,
                self.units[u].hp + self.units[u].hp_construction_rate.mul_int(16),
            );
            self.set_unit_shield_points(
                u,
                self.units[u].shield_points + self.units[u].shield_construction_rate.mul_int(16),
            );
        } else {
            if self.units[u].remaining_build_time != 0 {
                self.units[u].remaining_build_time -= 1;
            }
            self.set_unit_hp(u, self.units[u].hp + self.units[u].hp_construction_rate);
            self.set_unit_shield_points(
                u,
                self.units[u].shield_points + self.units[u].shield_construction_rate,
            );
        }
    }

    pub(crate) fn order_InitializePsiProvider(&mut self, u: UnitId) {
        if !self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossPylon) {
            panic!("order_InitializePsiProvider: unit is not a pylon");
        }
        // C++ tests link.first, which a sentinel keeps non-null for every list member. Here the list's first unit has no previous link, so it needs its own test.
        if !(self.psionic_matrix_links[u].prev.is_some() || self.psionic_matrix_units.first == u) {
            self.psionic_matrix_units
                .push_front(&mut self.psionic_matrix_links, u);
            let s = self.create_sprite(
                SpriteTypeId::SPRITEID_Psi_Field_Right_Upper,
                self.sprites[self.units[u].sprite].position,
                0,
            );
            self.units[u].pylon_psi_field_sprite = s;
            if s.is_some() {
                self.sprites[s].flags |= sprite_flags::HIDDEN;
                self.set_sprite_visibility(s, 0);
            }
            self.update_psionic_matrix = true;
        }
        self.set_unit_order(u, self.ut(self.units[u].unit_type).return_to_idle);
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_InitializeArbiter(&mut self, u: UnitId) {
        if self.unit_order_queue[u.idx()].is_empty() {
            self.set_unit_order(u, self.ut(UnitTypeId::ProtossArbiter).return_to_idle);
        }
        if !self.u_hallucination(u) {
            self.set_secondary_order(u, OrderId::CloakNearbyUnits);
        }
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_ArchonWarp(&mut self, u: UnitId) {
        let is_dark_archon = self.units[u].order_type == OrderId::DarkArchonMeld;
        let target = self.units[u].order_target.unit;
        if target.is_none()
            || self.units[target].owner != self.units[u].owner
            || self.units[target].order_type != self.units[u].order_type
            || self.units[target].order_target.unit != u
        {
            self.stop_unit(u);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
            self.order_done(u, OrderTarget::default());
            return;
        }
        if self.u_ground_unit(u) {
            if self.unit_target_in_range(
                u,
                target,
                self.units[u].next_speed.mul_int(2).integer_part(),
            ) {
                self.u_unset_status_flag(u, unit_status::GROUND_UNIT);
                self.queue_order_front(u, OrderId::ResetCollision, OrderTarget::default());
            }
        }
        let d = self.xy_length(
            self.sprites[self.units[u].sprite].position
                - self.sprites[self.units[target].sprite].position,
        );
        if d <= (if is_dark_archon { 20 } else { 2 }) {
            self.merge_status_effects(u, target);
            self.morph_unit(
                u,
                if is_dark_archon {
                    UnitTypeId::ProtossDarkArchon
                } else {
                    UnitTypeId::ProtossArchon
                },
            );
            if is_dark_archon {
                self.decloak_unit(u);
            }
            let s = self.units[u].sprite;
            self.sprites[s].flags &= !sprite_flags::ISCRIPT_NOBRK;
            self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
            let target_kill_count = self.units[target].kill_count;
            self.units[u].kill_count += target_kill_count;
            if is_dark_archon {
                self.units[u].energy = Fp8::integer(50);
            }
            self.units[target].user_action_flags |= 4;
            self.kill_unit(target);
            self.u_unset_status_flag(u, unit_status::CAN_MOVE);
            self.reset_movement_state(u);
            self.set_unit_order(u, OrderId::CompletingArchonSummon);
        } else {
            if self.units[u].order_state != 0
                && self.unit_is_at_move_target(FlingyId::Unit(u))
                && self.u_immovable(u)
            {
                self.stop_unit(u);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                self.order_done(u, OrderTarget::default());
            } else {
                self.units[u].order_state = 1;
                if self.units[u].move_target_timer == 0 {
                    if d <= (if is_dark_archon { 19 } else { 10 }) {
                        let a = self.sprites[self.units[u].sprite].position;
                        let b = self.sprites[self.units[target].sprite].position;
                        let sum = a + b;
                        self.set_unit_move_target(u, Xy::new(sum.x / 2, sum.y / 2));
                    } else {
                        self.set_unit_move_target(
                            u,
                            self.sprites[self.units[target].sprite].position,
                        );
                    }
                }
            }
        }
    }

    pub(crate) fn order_CompletingArchonSummon(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            if self.units[u].remaining_build_time != 0 {
                if self.cheat_operation_cwal {
                    if self.units[u].remaining_build_time > 16 {
                        self.units[u].remaining_build_time -= 16;
                    } else {
                        self.units[u].remaining_build_time = 0;
                    }
                } else {
                    self.units[u].remaining_build_time -= 1;
                }
            } else {
                let s = self.units[u].sprite;
                self.sprites[s].flags &= !sprite_flags::ISCRIPT_NOBRK;
                self.sprite_run_anim(self.units[u].sprite, Anim::Init);
                self.units[u].order_state = 1;
            }
        } else if self.units[u].order_state == 1 {
            if self.units[u].order_signal & 4 != 0 {
                self.units[u].order_signal &= !4;
                self.u_set_status_flag(u, unit_status::CAN_MOVE);
                self.reset_movement_state(u);
                let human_ai_idle = self.ut(self.units[u].unit_type).human_ai_idle;
                self.set_queued_order(u, false, human_ai_idle, OrderTarget::default());
                self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.order_done(u, OrderTarget::default());
            }
        }
    }

    pub(crate) fn order_DarkArchonMeld(&mut self, u: UnitId) {
        self.order_ArchonWarp(u);
    }

    pub(crate) fn place_building(
        &mut self,
        u: UnitId,
        order_type: OrderId,
        unit_type: UnitTypeId,
        position: Xy,
    ) {
        if self.ordert(order_type).id == OrderId::BuildingLand {
            self.set_unit_order_at(u, order_type, position);
            return;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergDrone) {
            if self.units[u].order_type == OrderId::DroneBuild {
                return;
            }
            if self.units[u].order_type == OrderId::DroneLand
                && (self.u_order_not_interruptible(u) || self.u_iscript_nobrk(u))
            {
                return;
            }
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergNydusCanal)
            && self.ordert(order_type).id == OrderId::BuildNydusExit
        {
            self.set_unit_order_at(u, order_type, position);
            return;
        }
        if self.ordert(order_type).id == OrderId::CTFCOP2 {
            self.set_unit_order_at(u, order_type, position);
            return;
        }
        if !self.has_available_supply_for(self.units[u].owner, unit_type, true) {
            return;
        }
        if !self.has_resources_for_unit(self.units[u].owner, unit_type, true) {
            return;
        }
        self.set_unit_order_at(u, order_type, position);
        if !self.units[u].build_queue.is_empty() {
            for i in (0..5).rev() {
                self.cancel_build_queue_entry(u, i);
            }
        }
        if self.ut_building(self.units[u].unit_type) && self.ut_building(unit_type) {
            self.units[u].building_addon_build_type = Some(unit_type);
        } else {
            self.build_queue_push(u, unit_type);
        }
    }

    pub(crate) fn get_building_at_center_position(&self, pos: Xy, unit_type: UnitTypeId) -> UnitId {
        let area = Rect {
            from: pos,
            to: pos + Xy::new(self.max_unit_width, self.max_unit_height),
        };
        let mut f = self.finder_begin(area, false);
        loop {
            let n = self.finder_next(&mut f);
            if n.is_none() {
                break;
            }
            let n_pos = self.sprites[self.units[n].sprite].position;
            if self.units[n].unit_type == unit_type
                && n_pos.x / 32 == pos.x / 32
                && n_pos.y / 32 == pos.y / 32
            {
                self.finder_end(f);
                return n;
            }
        }
        self.finder_end(f);
        UnitId::NONE
    }

    pub(crate) fn is_in_psionic_matrix_range(&self, rel: Xy) -> bool {
        let mut x = rel.x.wrapping_abs() as u32;
        let mut y = rel.y.wrapping_abs() as u32;
        if x >= 256 {
            return false;
        }
        if y >= 160 {
            return false;
        }
        if rel.x < 0 {
            x -= 1;
        }
        if rel.y < 0 {
            y -= 1;
        }
        PSI_FIELD_MASK[(y / 32) as usize][(x / 32) as usize]
    }

    pub(crate) fn is_in_psionic_matrix(&self, owner: i32, pos: Xy) -> bool {
        let mut it = self.psionic_matrix_units.first;
        while it.is_some() {
            let u = it;
            'body: {
                if self.units[u].owner != owner {
                    break 'body;
                }
                if self
                    .is_in_psionic_matrix_range(pos - self.sprites[self.units[u].sprite].position)
                {
                    return true;
                }
            }
            it = self.psionic_matrix_links[u].next;
        }
        false
    }

    pub(crate) fn can_place_building(
        &self,
        u: UnitId,
        owner: i32,
        unit_type: UnitTypeId,
        pos: Xy,
        check_undetected_units: bool,
        check_invisible_tiles: bool,
    ) -> bool {
        let placement_size = self.ut(unit_type).placement_size;
        // Dividing by 32u in the C++ makes these 32-bit unsigned before they widen to size_t.
        let mut tile_pos = Xyu::default();
        tile_pos.x = (pos.x.wrapping_sub(placement_size.x / 2) as u32 / 32) as usize;
        tile_pos.y = (pos.y.wrapping_sub(placement_size.y / 2) as u32 / 32) as usize;
        let mut tile_size = Xyu::default();
        tile_size.x = (placement_size.x as u32 / 32) as usize;
        tile_size.y = (placement_size.y as u32 / 32) as usize;
        if tile_pos.x >= self.map_tile_width {
            return false;
        }
        if tile_pos.y >= self.map_tile_height {
            return false;
        }
        if tile_pos.x + tile_size.x > self.map_tile_width {
            return false;
        }
        if tile_pos.y + tile_size.y > self.map_tile_height {
            return false;
        }
        if u.is_some()
            && !self.u_flying(u)
            && !self.u_grounded_building(u)
            && !self.unit_can_reach(
                u,
                Xy::new((tile_pos.x * 32) as i32, (tile_pos.y * 32) as i32),
            )
        {
            return false;
        }

        let visibility_mask: i32 = 1 << owner;

        if self.unit_is_refinery(unit_type) {
            let gas_placement_size = self.ut(UnitTypeId::ResourceVespeneGeyser).placement_size;
            tile_size.x = (gas_placement_size.x as u32 / 32) as usize;
            tile_size.y = (gas_placement_size.y as u32 / 32) as usize;

            let mut any_visible = false;
            let mut y = tile_pos.y;
            while y != tile_pos.y + tile_size.y {
                let mut x = tile_pos.x;
                while x != tile_pos.x + tile_size.x {
                    let tile = self.tiles[y * self.map_tile_width + x];
                    if tile.explored as i32 & visibility_mask != 0 {
                        return false;
                    }
                    if !any_visible && (tile.visible as i32 & visibility_mask) == 0 {
                        any_visible = true;
                    }
                    x += 1;
                }
                y += 1;
            }
            if !any_visible {
                return true;
            }

            let mut gas_pos = Xy::new((tile_pos.x * 32) as i32, (tile_pos.y * 32) as i32);
            gas_pos += Xy::new(gas_placement_size.x / 2, gas_placement_size.y / 2);
            return self
                .get_building_at_center_position(gas_pos, UnitTypeId::ResourceVespeneGeyser)
                .is_some();
        }
        if self.ut_requires_psionic_matrix(unit_type) {
            if !self.is_in_psionic_matrix(owner, pos) {
                return false;
            }
        }
        let is_nydus_exit = u.is_some() && self.unit_is_nydus(self.units[u].unit_type);
        if self.ut_requires_creep(unit_type) || is_nydus_exit {
            let require_visibility = check_invisible_tiles || is_nydus_exit;
            let mut y = tile_pos.y;
            while y != tile_pos.y + tile_size.y {
                let mut x = tile_pos.x;
                while x != tile_pos.x + tile_size.x {
                    let tile = self.tiles[y * self.map_tile_width + x];
                    if tile.explored as i32 & visibility_mask != 0 {
                        return false;
                    }
                    // `visible` widens to int before the negation, so high owners see set bits here.
                    if require_visibility || !(tile.visible as i32) & visibility_mask != 0 {
                        if !tile.flags & tile_flags::HAS_CREEP != 0 {
                            return false;
                        }
                    }
                    x += 1;
                }
                y += 1;
            }
        } else {
            let check_unk4 = !self.unit_is_non_flag_beacon(unit_type);
            let is_resource_depot = self.ut_resource_depot(unit_type);
            let mut flags_mask = (tile_flags::PARTIALLY_WALKABLE | tile_flags::UNBUILDABLE) as i32;
            if self.unit_race(unit_type) != RACE_ZERG {
                flags_mask |= tile_flags::HAS_CREEP as i32;
            }

            let mut y = tile_pos.y;
            while y != tile_pos.y + tile_size.y {
                let mut x = tile_pos.x;
                while x != tile_pos.x + tile_size.x {
                    let tile = self.tiles[y * self.map_tile_width + x];
                    if tile.explored as i32 & visibility_mask != 0 {
                        return false;
                    }
                    if tile.visible as i32 & visibility_mask != 0
                        || (tile.flags as i32 & flags_mask) == 0
                        || (check_unk4 && tile.flags & tile_flags::UNK4 != 0)
                    {
                        if is_resource_depot {
                            let bb = Rect {
                                from: Xy::new(32 * (x as i32 - 3), 32 * (y as i32 - 3)),
                                to: Xy::new(32 * (x as i32 + 4), 32 * (y as i32 + 4)),
                            };
                            let mut f = self.finder_begin(bb, false);
                            loop {
                                let n = self.finder_next(&mut f);
                                if n.is_none() {
                                    break;
                                }
                                if self.ut_resource(self.units[n].unit_type) {
                                    self.finder_end(f);
                                    return false;
                                }
                            }
                            self.finder_end(f);
                        }
                    } else {
                        return false;
                    }
                    x += 1;
                }
                y += 1;
            }
        }

        let mut y = tile_pos.y;
        while y != tile_pos.y + tile_size.y {
            let mut x = tile_pos.x;
            while x != tile_pos.x + tile_size.x {
                let tile = self.tiles[y * self.map_tile_width + x];
                if check_invisible_tiles || (tile.visible as i32 & visibility_mask) == 0 {
                    if tile.flags & tile_flags::OCCUPIED != 0 {
                        if u.is_none() {
                            return false;
                        }
                        if !self.u_grounded_building(u) {
                            return false;
                        }
                        if self.unit_is_nydus(self.units[u].unit_type) {
                            return false;
                        }
                        if self.us_hidden(ThingyRef::Unit(u)) {
                            return false;
                        }
                        let bb = self.units[u].unit_finder_bounding_box;
                        if bb.from.x >= (x * 32 + 32) as i32 {
                            return false;
                        }
                        if bb.to.x <= (x * 32) as i32 {
                            return false;
                        }
                        if bb.from.y >= (y * 32 + 32) as i32 {
                            return false;
                        }
                        if bb.to.y <= (y * 32) as i32 {
                            return false;
                        }
                    }
                }
                x += 1;
            }
            y += 1;
        }

        let is_addon = self.ut_addon(unit_type);

        let search_origin = Xy::new((tile_pos.x * 32) as i32, (tile_pos.y * 32) as i32)
            + Xy::new(placement_size.x / 2, placement_size.y / 2);
        let search_bb = self.unit_type_inner_bounding_box_at(unit_type, search_origin);
        let mut f = self.finder_begin(search_bb, false);
        loop {
            let n = self.finder_next(&mut f);
            if n.is_none() {
                break;
            }
            if n == u {
                continue;
            }
            if is_addon && self.u_can_move(n) {
                continue;
            }
            if self.u_flying(n) {
                continue;
            }
            if self.u_grounded_building(n) {
                continue;
            }
            if self.unit_is(self.units[n].unit_type, UnitTypeId::SpellDarkSwarm) {
                continue;
            }
            if self.unit_is(self.units[n].unit_type, UnitTypeId::SpellDisruptionWeb) {
                continue;
            }
            if u.is_some() && !check_undetected_units && self.unit_target_is_undetected(u, n) {
                continue;
            }

            let mut y = tile_pos.y;
            while y != tile_pos.y + tile_size.y {
                let mut x = tile_pos.x;
                while x != tile_pos.x + tile_size.x {
                    let tile = self.tiles[y * self.map_tile_width + x];
                    'body: {
                        if check_invisible_tiles || (tile.visible as i32 & visibility_mask) == 0 {
                            let bb = self.units[n].unit_finder_bounding_box;
                            if bb.from.x >= (x * 32 + 32) as i32 {
                                break 'body;
                            }
                            if bb.to.x <= (x * 32) as i32 {
                                break 'body;
                            }
                            if bb.from.y >= (y * 32 + 32) as i32 {
                                break 'body;
                            }
                            if bb.to.y <= (y * 32) as i32 {
                                break 'body;
                            }
                            self.finder_end(f);
                            return false;
                        }
                    }
                    x += 1;
                }
                y += 1;
            }
        }
        self.finder_end(f);

        true
    }

    pub(crate) fn build_refinery(&mut self, u: UnitId, unit_type: UnitTypeId) -> UnitId {
        let mut target = self.units[u].order_target.unit;
        if target.is_none()
            || !self.unit_is(
                self.units[target].unit_type,
                UnitTypeId::ResourceVespeneGeyser,
            )
        {
            target = self.get_building_at_center_position(
                self.units[u].order_target.pos,
                UnitTypeId::ResourceVespeneGeyser,
            );
            if target.is_none() {
                return UnitId::NONE;
            }
        }
        self.add_completed_unit(target, -1, true);
        self.u_unset_status_flag(target, unit_status::COMPLETED);
        self.set_unit_owner(target, self.units[u].owner, false);
        self.set_sprite_owner(target, self.units[u].owner);
        self.morph_unit(target, unit_type);
        let sprite = self.units[target].sprite;
        self.create_image(
            ImageTypeId::IMAGEID_Vespene_Geyser2,
            sprite,
            Xy::default(),
            ImageOrder::Below,
            ImageId::NONE,
        );
        self.units[target].hp = self.ut(unit_type).hitpoints.div_int(10);
        target
    }

    pub(crate) fn get_spawn_larva_position(&mut self, u: UnitId) -> Xy {
        if !self.unit_is_hatchery(self.units[u].unit_type) {
            panic!("get_spawn_larva_position: unit is not a hatchery");
        }
        let mut best_score = 101;
        let mut best_pos = Xy::new(-1, -1);
        fn test(
            sim: &Sim,
            u: UnitId,
            best_score: &mut i32,
            best_pos: &mut Xy,
            index: usize,
            pos: Xy,
            neighbor_offset: Xy,
        ) -> bool {
            let val = sim.units[u].hatchery_larva_spawn_side_values[index];
            if val >= *best_score {
                return false;
            }
            if sim.restrict_move_target_to_valid_bounds(UnitTypeId::ZergLarva, pos) != pos {
                return false;
            }
            if !sim.tiles[sim.tile_index(pos)].flags & tile_flags::HAS_CREEP != 0 {
                return false;
            }
            let op = pos + neighbor_offset;
            if sim.restrict_move_target_to_valid_bounds(UnitTypeId::ZergLarva, op) != op {
                return false;
            }
            let flags = sim.tiles[sim.tile_index(op)].flags;
            if flags & tile_flags::OCCUPIED != 0 {
                return false;
            }
            if (flags & (tile_flags::WALKABLE | tile_flags::HAS_CREEP)) == 0 {
                return false;
            }
            *best_score = val;
            *best_pos = pos;
            true
        }
        let bb = self.unit_sprite_inner_bounding_box(u);
        let p = self.sprites[self.units[u].sprite].position;
        let s = &*self;
        test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            3,
            Xy::new(p.x, bb.to.y + 10),
            Xy::new(0, 22),
        );
        test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            0,
            Xy::new(bb.from.x - 10, p.y),
            Xy::new(-22, 0),
        );
        test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            2,
            Xy::new(bb.to.x + 10, p.y),
            Xy::new(22, 0),
        );
        test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            1,
            Xy::new(p.x, bb.from.y - 10),
            Xy::new(0, -22),
        );
        if best_pos != Xy::new(-1, -1) {
            return best_pos;
        }
        let dimensions = s.ut(s.units[u].unit_type).dimensions;
        let w = (dimensions.from.x + dimensions.to.x + 1) / 2;
        let h = (dimensions.from.y + dimensions.to.y + 1) / 2;
        best_score = 0x10000;
        if !test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            3,
            Xy::new(p.x - w, bb.to.y + 10),
            Xy::new(0, 22),
        ) && !test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            3,
            Xy::new(p.x + w, bb.to.y + 10),
            Xy::new(0, 22),
        ) {
            best_score = 101;
        }
        let _ = test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            0,
            Xy::new(bb.from.x - 10, p.y - h),
            Xy::new(-22, 0),
        ) || test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            0,
            Xy::new(bb.from.x - 10, p.y + h),
            Xy::new(-22, 0),
        );
        let _ = test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            2,
            Xy::new(bb.to.x + 10, p.y - h),
            Xy::new(22, 0),
        ) || test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            2,
            Xy::new(bb.to.x + 10, p.y + h),
            Xy::new(22, 0),
        );
        let _ = test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            1,
            Xy::new(p.x - w, bb.from.y - 10),
            Xy::new(0, -22),
        ) || test(
            s,
            u,
            &mut best_score,
            &mut best_pos,
            1,
            Xy::new(p.x + w, bb.from.y - 10),
            Xy::new(0, -22),
        );
        best_pos
    }

    pub(crate) fn spawn_larva(&mut self, u: UnitId) -> UnitId {
        let pos = self.get_spawn_larva_position(u);
        if pos == Xy::new(-1, -1) {
            return UnitId::NONE;
        }
        let larva = self.create_unit(UnitTypeId::ZergLarva, pos, self.units[u].owner);
        if larva.is_some() {
            self.finish_building_unit(larva);
            self.complete_unit(larva);
            self.units[larva].connected_unit = u;
            let larva_pos = self.sprites[self.units[larva].sprite].position;
            let u_pos = self.sprites[self.units[u].sprite].position;
            let dimensions = self.ut(self.units[u].unit_type).dimensions;
            if larva_pos.x < u_pos.x - dimensions.from.x {
                self.units[larva].order_state = 0;
            } else if larva_pos.y < u_pos.y - dimensions.from.y {
                self.units[larva].order_state = 1;
            } else if larva_pos.x > u_pos.x + dimensions.to.x {
                self.units[larva].order_state = 2;
            } else {
                self.units[larva].order_state = 3;
            }
        }
        larva
    }
}
