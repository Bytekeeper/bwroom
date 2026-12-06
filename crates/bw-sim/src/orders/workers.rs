use crate::arena::*;
use crate::pathfinder::Pathfinder;
use crate::state::*;
use crate::tables::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Rect, Xy, XyFp8};

impl Sim {
    pub(crate) fn order_MoveToGas(&mut self, u: UnitId) {
        if self.units[u].carrying_flags != 0 && (self.units[u].carrying_flags & 3) == 0 {
            self.stop_unit(u);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
            self.order_done(u, OrderTarget::default());
            return;
        }
        self.set_unit_gathering(u);
        let target = self.units[u].order_target.unit;
        if self.units[u].order_state == 0 {
            if target.is_none() {
                self.stop_unit(u);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                self.order_done(u, OrderTarget::default());
            } else if self.unit_is_mineral_field(self.units[target].unit_type) {
                self.queue_order_front(
                    u,
                    OrderId::MoveToMinerals,
                    OrderTarget {
                        position: self.units[u].order_target.pos,
                        unit: target,
                        ..Default::default()
                    },
                );
                self.order_done(u, OrderTarget::default());
            } else {
                self.move_to_target_reset(u, target);
                self.units[u].worker_target_resource_position = self.units[u].order_target.pos;
                self.units[u].worker_target_resource_unit = target;
                self.units[u].order_state = 3;
            }
        } else if self.units[u].order_state == 3 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                if target.is_none() || !self.unit_can_gather_gas(u, target) {
                    self.stop_unit(u);
                    self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                    self.order_done(u, OrderTarget::default());
                } else {
                    if self.u_immovable(u) {
                        self.units[u].order_state = 0;
                    } else if self.units[u].carrying_flags & 1 != 0 {
                        self.set_unit_order(u, OrderId::ReturnGas);
                    } else {
                        self.queue_order_front(
                            u,
                            OrderId::WaitForGas,
                            OrderTarget {
                                position: self.sprites[self.units[target].sprite].position,
                                unit: target,
                                ..Default::default()
                            },
                        );
                        self.order_done(u, OrderTarget::default());
                    }
                }
            }
        }
    }

    pub(crate) fn order_WaitForGas(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_some()
            && self.unit_can_gather_gas(u, target)
            && (self.units[u].carrying_flags == 0 || self.units[u].carrying_flags & 3 != 0)
        {
            if self.units[u].order_state == 0 {
                self.wait_for_resource(u, target);
            }
        } else {
            self.stop_unit(u);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
            self.order_done(u, OrderTarget::default());
            return;
        }
    }

    pub(crate) fn order_HarvestGas(&mut self, u: UnitId) {
        if !self.ut_worker(self.units[u].unit_type) {
            panic!("order_HarvestGas: unit is not a worker");
        }
        let target = self.units[u].order_target.unit;
        if self.us_hidden(ThingyRef::Unit(u))
            || (target.is_some()
                && self.unit_can_gather_gas(u, target)
                && (self.units[u].carrying_flags == 0 || self.units[u].carrying_flags & 3 != 0))
        {
            self.set_unit_gathering(u);
            if self.units[u].order_state == 0 {
                self.hide_unit(u, false);
                self.units[u].order_state = 5;
                self.units[u].main_order_timer = 37;
            } else if self.units[u].order_state == 5 {
                if self.units[u].main_order_timer == 0 {
                    let mut pos = Xy::default();
                    let mut heading = self.units[u].heading;
                    if self.find_gas_exit_position(u, target, &mut pos, &mut heading) {
                        self.set_unit_heading(u, heading);
                        self.move_unit(u, pos);
                        self.show_unit(u);
                        if target.is_some() {
                            self.unit_gather_resources_from(u, target);
                        }
                        if self.units[u].worker_gather_target.is_some() {
                            self.gather_queue_next(u, self.units[u].worker_gather_target);
                        }
                        self.remove_one_order(u, OrderId::ResetHarvestCollision);
                        if self.unit_order_queue[u.idx()].is_empty() {
                            if self.units[u].carrying_flags & 1 != 0 {
                                self.set_queued_order(
                                    u,
                                    false,
                                    OrderId::ReturnGas,
                                    OrderTarget::default(),
                                );
                            } else {
                                self.set_queued_order(
                                    u,
                                    false,
                                    self.ut(self.units[u].unit_type).return_to_idle,
                                    OrderTarget::default(),
                                );
                            }
                        }
                        self.queue_order_front(
                            u,
                            OrderId::ResetHarvestCollision,
                            OrderTarget::default(),
                        );
                        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                        self.order_done(u, OrderTarget::default());
                    } else {
                        self.units[u].main_order_timer = 18;
                    }
                }
            }
        } else {
            self.stop_unit(u);
            self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
            self.order_done(u, OrderTarget::default());
            if self.units[u].worker_gather_target.is_some() {
                self.gather_queue_next(u, self.units[u].worker_gather_target);
            }
        }
    }

    pub(crate) fn order_Repair(&mut self, u: UnitId) {
        if !self.ut_worker(self.units[u].unit_type) {
            panic!("order_Repair: unit is not a worker");
        }
        let target = self.units[u].order_target.unit;
        if target.is_none()
            || self.units[target].hp >= self.ut(self.units[target].unit_type).hitpoints
            || self.units[target].stasis_timer != 0
            || self.u_loaded(target)
            || !self.ut_mechanical(self.units[target].unit_type)
            || !self.u_completed(target)
        {
            self.sprite_run_anim(self.units[u].sprite, Anim::WalkingToIdle);
            self.order_done(u, OrderTarget::default());
            if target.is_some() && !self.u_loaded(target) {
                self.units[target].connected_unit = UnitId::NONE;
            }
            return;
        }
        if self.unit_race(self.units[target].unit_type) != RACE_TERRAN {
            self.sprite_run_anim(self.units[u].sprite, Anim::WalkingToIdle);
            self.order_done(u, OrderTarget::default());
            return;
        }

        fn calc_repair_costs(sim: &Sim, target: UnitId) -> (i32, i32, i32) {
            let target_mineral_cost = sim.ut(sim.units[target].unit_type).mineral_cost;
            let target_gas_cost = sim.ut(sim.units[target].unit_type).gas_cost;
            let lowest_cost = if target_gas_cost == 0 {
                target_mineral_cost
            } else {
                std::cmp::min(target_mineral_cost, target_gas_cost)
            };
            let mineral_cost;
            let gas_cost;
            let mut time_cost;
            if lowest_cost != 0 {
                let target_max_hp = sim.ut(sim.units[target].unit_type).hitpoints;
                let mut hp_construction_rate = sim.units[target].hp_construction_rate;
                if sim.cheat_operation_cwal {
                    hp_construction_rate = hp_construction_rate.mul_int(16);
                }
                time_cost = target_max_hp.0 * 3 / (lowest_cost * hp_construction_rate.0);
                if time_cost != 0 {
                    if lowest_cost == target_mineral_cost {
                        mineral_cost = 1;
                        gas_cost = target_gas_cost / target_mineral_cost;
                    } else {
                        mineral_cost = target_mineral_cost / target_gas_cost;
                        gas_cost = 1;
                    }
                } else {
                    if target_mineral_cost != 0 {
                        let c =
                            target_mineral_cost * hp_construction_rate.0 / (target_max_hp.0 * 3);
                        mineral_cost = if c == 0 { 1 } else { c };
                    } else {
                        mineral_cost = 0;
                    }
                    if target_gas_cost != 0 {
                        let c = target_gas_cost * hp_construction_rate.0 / (target_max_hp.0 * 3);
                        gas_cost = if c == 0 { 1 } else { c };
                    } else {
                        gas_cost = 0;
                    }
                    time_cost = 1;
                }
            } else {
                mineral_cost = 0;
                gas_cost = 0;
                time_cost = 0xffff;
            }
            (mineral_cost, gas_cost, time_cost)
        }
        fn repair(sim: &mut Sim, u: UnitId, target: UnitId) {
            if sim.units[u].worker_repair_timer == 0 {
                let (mineral_cost, gas_cost, time_cost) = calc_repair_costs(sim, target);
                let owner = sim.units[u].owner as usize;
                if sim.current_minerals[owner] >= mineral_cost && sim.current_gas[owner] >= gas_cost
                {
                    sim.units[u].worker_repair_timer = time_cost;
                    sim.current_minerals[owner] -= mineral_cost;
                    sim.current_gas[owner] -= gas_cost;
                } else {
                    sim.sprite_run_anim(sim.units[u].sprite, Anim::WalkingToIdle);
                    sim.order_done(u, OrderTarget::default());
                    return;
                }
            } else {
                sim.units[u].worker_repair_timer -= 1;
            }
            if sim.cheat_operation_cwal {
                let hp = sim.units[target].hp + sim.units[target].hp_construction_rate.mul_int(16);
                sim.set_unit_hp(target, hp);
            } else {
                let hp = sim.units[target].hp + sim.units[target].hp_construction_rate;
                sim.set_unit_hp(target, hp);
            }
            if sim.units[target].hp >= sim.ut(sim.units[target].unit_type).hitpoints {
                sim.sprite_run_anim(sim.units[u].sprite, Anim::WalkingToIdle);
                sim.order_done(u, OrderTarget::default());
                if target.is_some() && !sim.u_loaded(target) {
                    sim.units[target].connected_unit = UnitId::NONE;
                }
            }
        }

        if self.units[u].order_state == 0 || self.units[u].order_state == 1 {
            if self.units[u].order_state == 0 {
                self.units[u].worker_repair_timer = 0;
                self.units[u].order_state = 1;
            }
            if self.u_completed(target) {
                self.move_to_target_reset(u, target);
                self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
                self.units[u].order_state = 6;
            } else {
                self.set_unit_order_on_unit(u, OrderId::ConstructingBuilding, target);
            }
        } else if self.units[u].order_state == 6 {
            if !self.unit_is_at_move_target(FlingyId::Unit(u)) {
                self.try_follow_unit(u, target);
            } else {
                if self.unit_target_in_range(u, target, 5) {
                    self.set_next_target_waypoint(
                        FlingyId::Unit(u),
                        self.sprites[self.units[target].sprite].position,
                    );
                    self.units[u].order_target.pos =
                        self.sprites[self.units[target].sprite].position;
                    self.units[u].order_state = 7;
                    repair(self, u, target);
                } else {
                    self.units[u].order_state = 1;
                }
            }
        } else if self.units[u].order_state == 7 {
            if self.unit_target_in_range(u, target, 5) {
                self.set_next_target_waypoint(
                    FlingyId::Unit(u),
                    self.sprites[self.units[target].sprite].position,
                );
                self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
                if self.is_at_next_target_waypoint_or_within_attack_angle(u) {
                    self.sprite_run_anim(self.units[u].sprite, Anim::AlmostBuilt);
                    self.units[u].order_state = 8;
                }
                repair(self, u, target);
            } else {
                self.units[u].order_state = 1;
            }
        } else if self.units[u].order_state == 8 {
            self.set_next_target_waypoint(
                FlingyId::Unit(u),
                self.sprites[self.units[target].sprite].position,
            );
            self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
            if !self.unit_target_in_range(u, target, 5)
                || self.units[target].order_type == OrderId::LiftingOff
            {
                self.sprite_run_anim(self.units[u].sprite, Anim::GndAttkToIdle);
                self.units[u].order_state = 1;
            }
            repair(self, u, target);
        } else {
            repair(self, u, target);
        }
    }

    pub(crate) fn get_default_gather_order(&self, u: UnitId, target: UnitId) -> Option<OrderId> {
        let target_type = self.units[target].unit_type;
        if self.ut_flag(target_type, 0x800) {
            return Some(OrderId::Move);
        }
        if self.unit_is_mineral_field(target_type) {
            if (self.units[u].carrying_flags & !3) == 0 {
                Some(OrderId::MoveToMinerals)
            } else {
                Some(OrderId::Move)
            }
        } else if self.unit_can_gather_gas(u, target)
            || self.unit_is(target_type, UnitTypeId::ResourceVespeneGeyser)
        {
            if (self.units[u].carrying_flags & !3) == 0 {
                Some(OrderId::MoveToGas)
            } else {
                Some(OrderId::Move)
            }
        } else if self.unit_is_active_resource_depot(target)
            && self.units[target].owner == self.units[u].owner
        {
            if self.units[u].carrying_flags & 2 != 0 {
                Some(OrderId::ReturnMinerals)
            } else if self.units[u].carrying_flags & 1 != 0 {
                Some(OrderId::ReturnGas)
            } else {
                None
            }
        } else {
            None
        }
    }

    pub(crate) fn order_MoveToMinerals(&mut self, u: UnitId) {
        if self.units[u].carrying_flags != 0 && (self.units[u].carrying_flags & 3) == 0 {
            self.stop_unit(u);
            let move_target_pos = self.units[u].move_target.pos;
            self.set_next_target_waypoint(FlingyId::Unit(u), move_target_pos);
            self.order_done(u, OrderTarget::default());
            return;
        }
        self.set_unit_gathering(u);

        let find_mineral_field =
            |s: &Sim, pos: Xy, range: i32, require_not_being_gathered: bool| -> UnitId {
                let area = Rect {
                    from: pos - Xy::new(range, range),
                    to: pos + Xy::new(range, range),
                };
                let ground_height = s.get_ground_height_at(pos);
                s.find_nearest_unit(pos, area, |target| {
                    let target_position = s.sprites[s.units[target].sprite].position;
                    let u_position = s.sprites[s.units[u].sprite].position;
                    if !s.unit_is_mineral_field(s.units[target].unit_type) {
                        return false;
                    }
                    if !s.any_neighbor_tile_unoccupied(target) {
                        return false;
                    }
                    if !s.is_reachable(u_position, target_position) {
                        return false;
                    }
                    if s.get_ground_height_at(target_position) != ground_height {
                        return false;
                    }
                    if !s.unit_position_is_explored(u, target_position) {
                        return false;
                    }
                    if s.unit_long_path_distance(target, target_position, u_position) > 2 * range {
                        return false;
                    }
                    if require_not_being_gathered && s.units[target].resource_is_being_gathered {
                        return false;
                    }
                    true
                })
            };

        let mut target = self.units[u].order_target.unit;
        if target.is_none() || !self.unit_is_mineral_field(self.units[target].unit_type) {
            let mut search_pos = self.sprites[self.units[u].sprite].position;
            if self.units[u].worker_target_resource_position != Xy::default() {
                search_pos = self.units[u].worker_target_resource_position;
                self.units[u].worker_target_resource_position = Xy::default();
            }
            target = find_mineral_field(&*self, search_pos, 32 * 12, false);
            if target.is_none() {
                self.stop_unit(u);
                let move_target_pos = self.units[u].move_target.pos;
                self.set_next_target_waypoint(FlingyId::Unit(u), move_target_pos);
                self.order_done(u, OrderTarget::default());
                return;
            }
            self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
            self.units[u].order_target.unit = target;
            self.units[u].order_state = 0;
        }
        if !self.ut_resource(self.units[target].unit_type) {
            panic!("MoveToMinerals: target is not a resource");
        }
        if self.units[u].order_state == 0 {
            let order_target_unit = self.units[u].order_target.unit;
            self.move_to_target_reset(u, order_target_unit);
            self.units[u].worker_target_resource_position = self.units[u].order_target.pos;
            self.units[u].worker_target_resource_unit = self.units[u].order_target.unit;
            self.units[u].order_state = 1;
        } else {
            if self.units[u].order_state == 1 {
                if !self.unit_target_in_range(u, target, 10)
                    && !self.unit_is_at_move_target(FlingyId::Unit(u))
                {
                    return;
                }
                if self.units[target].resource_is_being_gathered {
                    let u_position = self.sprites[self.units[u].sprite].position;
                    let new_target = find_mineral_field(&*self, u_position, 32 * 8, true);
                    if new_target.is_some() {
                        self.move_to_target_reset(u, new_target);
                        self.units[u].worker_target_resource_position =
                            self.sprites[self.units[new_target].sprite].position;
                        self.units[u].worker_target_resource_unit = new_target;
                        self.units[u].order_target.unit = new_target;
                        self.units[u].order_target.pos =
                            self.sprites[self.units[new_target].sprite].position;
                        return;
                    }
                }
                self.units[u].order_state = 3;
            }
            if self.units[u].order_state == 3 {
                if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                    if self.u_immovable(u) {
                        let u_position = self.sprites[self.units[u].sprite].position;
                        target = find_mineral_field(&*self, u_position, 32 * 12, false);
                        if target.is_some() {
                            self.move_to_target_reset(u, target);
                            self.units[u].worker_target_resource_position =
                                self.sprites[self.units[target].sprite].position;
                            self.units[u].worker_target_resource_unit = target;
                            self.units[u].order_target.unit = target;
                            self.units[u].order_target.pos =
                                self.sprites[self.units[target].sprite].position;
                        } else {
                            self.order_done(u, OrderTarget::default());
                        }
                    } else {
                        if self.units[u].carrying_flags & 2 != 0 {
                            self.set_unit_order(u, OrderId::ReturnMinerals);
                        } else {
                            let order_pos = self.units[u].order_target.pos;
                            self.set_next_target_waypoint(FlingyId::Unit(u), order_pos);
                            let mut order_target = OrderTarget::default();
                            order_target.position =
                                self.sprites[self.units[target].sprite].position;
                            order_target.unit = target;
                            self.queue_order_front(u, OrderId::WaitForMinerals, order_target);
                            self.order_done(u, OrderTarget::default());
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn order_WaitForMinerals(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_some() && self.unit_is_mineral_field(self.units[target].unit_type) {
            if self.units[u].order_state == 0 {
                self.wait_for_resource(u, target);
            }
        } else {
            self.set_unit_order(u, OrderId::MoveToMinerals);
        }
    }

    pub(crate) fn order_MiningMinerals(&mut self, u: UnitId) {
        if !self.ut_worker(self.units[u].unit_type) {
            panic!("order_MiningMinerals: unit is not a worker");
        }
        let target = self.units[u].order_target.unit;
        if target.is_some() && self.unit_is_mineral_field(self.units[target].unit_type) {
            self.set_unit_gathering(u);
            if self.units[u].order_state == 0 {
                if self.is_facing_next_target_waypoint(u, Fp8(0)) {
                    let length = Fp8::integer(20);
                    let direction_vec =
                        DIRECTION_TABLE[self.direction_index(self.units[u].heading)];
                    let offset = self.to_xy(XyFp8::new(
                        direction_vec.x.mul(length),
                        direction_vec.y.mul(length),
                    ));
                    self.units[u].order_target.pos =
                        self.sprites[self.units[u].sprite].position + offset;
                    let sprite = self.units[u].sprite;
                    self.sprite_run_anim(sprite, Anim::AlmostBuilt);
                    self.units[u].main_order_timer = 75;
                    self.units[u].order_state = 5;
                }
            } else if self.units[u].order_state == 5 {
                if self.units[u].main_order_timer == 0 {
                    let sprite = self.units[u].sprite;
                    self.sprite_run_anim(sprite, Anim::GndAttkToIdle);
                    self.unit_gather_resources_from(u, target);
                    self.gather_queue_next(u, target);
                    self.remove_one_order(u, OrderId::GatheringInterrupted);
                    if self.units[u].carrying_flags & 2 != 0 {
                        self.set_unit_order(u, OrderId::ReturnMinerals);
                    } else {
                        self.set_unit_order(u, OrderId::MoveToMinerals);
                    }
                }
            }
        } else {
            if self.units[u].worker_is_gathering {
                let gather_target = self.units[u].worker_gather_target;
                self.gather_queue_next(u, gather_target);
            }
            self.remove_one_order(u, OrderId::GatheringInterrupted);
            self.set_unit_order(u, OrderId::MoveToMinerals);
        }
    }

    pub(crate) fn order_ResetHarvestCollision(&mut self, u: UnitId) {
        if !self.unit_order_queue[u.idx()].is_empty() {
            let next_order = self.unit_order_queue[u.idx()].first;
            let nid = self.orders[next_order].order_type;
            match nid {
                OrderId::Harvest1
                | OrderId::MoveToGas
                | OrderId::WaitForGas
                | OrderId::HarvestGas
                | OrderId::MoveToMinerals
                | OrderId::WaitForMinerals
                | OrderId::MiningMinerals
                | OrderId::GatheringInterrupted
                | OrderId::GatherWaitInterrupted => {
                    while self.orders[self.unit_order_queue[u.idx()].last].order_type
                        == OrderId::ResetHarvestCollision
                    {
                        let back = self.unit_order_queue[u.idx()].last;
                        self.remove_queued_order(u, back);
                    }
                    self.queue_order_back(
                        u,
                        OrderId::ResetHarvestCollision,
                        OrderTarget::default(),
                    );
                    self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                    self.order_done(u, OrderTarget::default());
                    return;
                }
                _ => {}
            }
        }
        self.u_unset_status_flag(u, unit_status::GATHERING);
        self.u_unset_status_flag(u, unit_status::NO_COLLIDE);
        self.check_unit_collision(u);
        if self.unit_order_queue[u.idx()].is_empty() {
            let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
            self.set_queued_order(u, false, return_to_idle, OrderTarget::default());
        }
        self.reset_movement_state(u);
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_ReturnGas(&mut self, u: UnitId) {
        self.order_ReturnMinerals(u);
    }

    pub(crate) fn order_ReturnMinerals(&mut self, u: UnitId) {
        if (self.units[u].carrying_flags & 3) == 0 {
            self.stop_unit(u);
            let move_target_pos = self.units[u].move_target.pos;
            self.set_next_target_waypoint(FlingyId::Unit(u), move_target_pos);
            self.order_done(u, OrderTarget::default());
            return;
        }
        self.set_unit_gathering(u);
        let mut target = self.units[u].order_target.unit;
        if target.is_none() || !self.unit_is_active_resource_depot(target) {
            target = UnitId::NONE;
            self.units[u].order_state = 0;
        }
        if self.units[u].order_state == 0 {
            if target.is_none() {
                target = self.find_nearest_active_resource_depot(u);
            }
            if target.is_some() {
                self.units[u].order_target.unit = target;
                self.move_to_target_reset(u, target);
                self.units[u].order_state = 1;
            } else {
                self.units[u].order_process_timer = 75;
            }
        } else if self.units[u].order_state == 1 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                if self.u_immovable(u) {
                    self.units[u].order_target.unit = UnitId::NONE;
                    self.units[u].order_state = 0;
                } else {
                    let next_order_type = if self.units[u].carrying_flags & 1 != 0 {
                        OrderId::MoveToGas
                    } else {
                        OrderId::MoveToMinerals
                    };
                    if self.units[u].worker_target_resource_unit.is_some() {
                        // The C++ implicit conversion from a unit sets only the unit and leaves the position at zero.
                        let order_target = OrderTarget {
                            unit: self.units[u].worker_target_resource_unit,
                            ..OrderTarget::default()
                        };
                        self.queue_order_front(u, next_order_type, order_target);
                    } else {
                        self.queue_order_front(u, next_order_type, OrderTarget::default());
                    }
                    self.order_done(u, OrderTarget::default());
                    self.destroy_carrying_images(u);
                    let owner = self.units[u].owner as usize;
                    let resources_carried = self.units[u].worker_resources_carried;
                    if self.units[u].carrying_flags & 2 != 0 {
                        self.current_minerals[owner] += resources_carried;
                        self.total_minerals_gathered[owner] += resources_carried;
                    } else if self.units[u].carrying_flags & 1 != 0 {
                        self.current_gas[owner] += resources_carried;
                        self.total_gas_gathered[owner] += resources_carried;
                    }
                    self.units[u].carrying_flags = 0;
                    self.units[u].worker_resources_carried = 0;

                    if self.unit_is_hatchery(self.units[target].unit_type) {
                        for v in self.units[target]
                            .hatchery_larva_spawn_side_values
                            .iter_mut()
                        {
                            if *v != 0 {
                                *v -= 1;
                            }
                        }
                        let bb = self.unit_sprite_inner_bounding_box(target);
                        let u_position = self.sprites[self.units[u].sprite].position;
                        let val_index = if u_position.y < bb.from.y {
                            1
                        } else if u_position.y > bb.to.y {
                            3
                        } else if u_position.x < bb.from.x {
                            0
                        } else {
                            2
                        };
                        if self.units[target].hatchery_larva_spawn_side_values[val_index] < 100 {
                            self.units[target].hatchery_larva_spawn_side_values[val_index] += 25;
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn order_GatherWaitInterrupted(&mut self, u: UnitId) {
        let gather_target = self.units[u].worker_gather_target;
        if gather_target.is_some() {
            self.resource_gather_queue[gather_target.idx()].remove(&mut self.gather_links, u);
            self.units[u].worker_gather_target = UnitId::NONE;
        }
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_GatheringInterrupted(&mut self, u: UnitId) {
        if self.units[u].worker_is_gathering {
            let gather_target = self.units[u].worker_gather_target;
            self.gather_queue_next(u, gather_target);
        }
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn set_unit_gathering(&mut self, u: UnitId) {
        if self.u_gathering(u) {
            return;
        }
        self.u_set_status_flag(u, unit_status::GATHERING);
        self.queue_order_front(u, OrderId::ResetHarvestCollision, OrderTarget::default());
    }

    pub(crate) fn any_neighbor_tile_unoccupied(&self, u: UnitId) -> bool {
        let unit_bb = self.unit_sprite_inner_bounding_box(u);
        // The C++ divides by 32u, so these are 32-bit unsigned values that wrap at 32 bits before widening.
        let mut tile_bb = Rectu::default();
        tile_bb.from.x = (unit_bb.from.x as u32 / 32).wrapping_sub(1) as usize;
        tile_bb.from.y = (unit_bb.from.y as u32 / 32).wrapping_sub(1) as usize;
        tile_bb.to.x = (unit_bb.to.x as u32 / 32).wrapping_add(1) as usize;
        tile_bb.to.y = (unit_bb.to.y as u32 / 32).wrapping_add(1) as usize;
        if tile_bb.from.x >= self.map_tile_width {
            tile_bb.from.x = 0;
        }
        if tile_bb.from.y >= self.map_tile_height {
            tile_bb.from.y = 0;
        }
        if tile_bb.to.x >= self.map_tile_width {
            tile_bb.to.x = self.map_tile_width - 1;
        }
        if tile_bb.to.y >= self.map_tile_height {
            tile_bb.to.y = self.map_tile_height - 1;
        }
        let dimensions = self.ut(self.units[u].unit_type).dimensions;
        let tile_width = ((dimensions.from.x + dimensions.to.x + 1) as u32 / 32) as usize;
        let tile_height = ((dimensions.from.y + dimensions.to.y + 1) as u32 / 32) as usize;
        let mut top_index = tile_bb.from.y * self.map_tile_width + (tile_bb.from.x + 1);
        let mut bottom_index = tile_bb.to.y * self.map_tile_width + (tile_bb.from.x + 1);
        for _ in 0..tile_width {
            if !self.tiles[top_index].flags & tile_flags::OCCUPIED != 0 {
                return true;
            }
            if !self.tiles[bottom_index].flags & tile_flags::OCCUPIED != 0 {
                return true;
            }
            top_index += 1;
            bottom_index += 1;
        }
        let mut left_index = (tile_bb.from.y + 1) * self.map_tile_width + tile_bb.from.x;
        let mut right_index = (tile_bb.from.y + 1) * self.map_tile_width + tile_bb.to.x;
        for _ in 0..tile_height {
            if !self.tiles[left_index].flags & tile_flags::OCCUPIED != 0 {
                return true;
            }
            if !self.tiles[right_index].flags & tile_flags::OCCUPIED != 0 {
                return true;
            }
            left_index += self.map_tile_width;
            right_index += self.map_tile_width;
        }
        false
    }

    pub(crate) fn unit_pos_is_bordering_target(
        &mut self,
        u: UnitId,
        pos: Xy,
        target: UnitId,
    ) -> bool {
        let mut bb = self.unit_sprite_inner_bounding_box(target);
        let dimensions = self.ut(self.units[u].unit_type).dimensions;
        bb.from -= dimensions.to + Xy::new(1, 1);
        bb.to.x += dimensions.from.x + 1;
        // An original bug that the game state depends on: x grows twice and y not at all.
        bb.to.x += dimensions.from.y + 1;
        if pos.x == bb.from.x || pos.x == bb.to.x {
            if pos.y >= bb.from.y && pos.y <= bb.to.y {
                return true;
            }
        } else if pos.y == bb.from.y || pos.y == bb.to.y {
            if pos.x >= bb.from.x && pos.x <= bb.to.x {
                return true;
            }
        }
        false
    }

    pub(crate) fn try_gather_resource(&mut self, u: UnitId, target: UnitId) -> bool {
        if self.units[target].resource_is_being_gathered {
            return false;
        }
        self.units[target].resource_is_being_gathered = true;
        self.units[u].worker_gather_target = target;
        self.units[u].worker_is_gathering = true;
        let target_pos = self.sprites[self.units[target].sprite].position;
        if self.units[u].order_type == OrderId::WaitForGas {
            self.queue_order_front(
                u,
                OrderId::HarvestGas,
                OrderTarget {
                    position: target_pos,
                    unit: target,
                    unit_type: None,
                },
            );
        } else {
            self.queue_order_front(u, OrderId::GatheringInterrupted, OrderTarget::default());
            self.queue_order_front(
                u,
                OrderId::MiningMinerals,
                OrderTarget {
                    position: target_pos,
                    unit: target,
                    unit_type: None,
                },
            );
        }
        self.order_done(u, OrderTarget::default());
        true
    }

    pub(crate) fn wait_for_resource(&mut self, u: UnitId, target: UnitId) {
        self.units[u].order_process_timer = 0;
        self.units[u].order_state = 2;
        if !self.try_gather_resource(u, target) {
            if self.units[u].worker_gather_target.is_none() {
                self.units[u].worker_gather_target = target;
                self.resource_gather_queue[target.idx()].push_front(&mut self.gather_links, u);
            }
            self.queue_order_front(u, OrderId::GatherWaitInterrupted, OrderTarget::default());
        }
    }

    pub(crate) fn long_path_distance(&self, from: Xy, to: Xy) -> i32 {
        if !self.is_reachable(from, to) {
            return 0x7fff;
        }
        let mut pf = Pathfinder::default();
        if !self.pathfinder_find_long_path_between(&mut pf, from, to) {
            return 0x7ffe;
        }
        if pf.long_path.len() <= 2 {
            return self.xy_length(to - from);
        }
        let mut pos = self.to_xy(self.regions.regions[pf.long_path[0].idx()].center);
        let mut r = 0;
        for i in 1..pf.long_path.len() {
            let next_pos = self.to_xy(self.regions.regions[pf.long_path[i].idx()].center);
            r += self.xy_length(next_pos - pos);
            pos = next_pos;
        }
        r
    }

    pub(crate) fn unit_long_path_distance(&self, u: UnitId, from: Xy, to: Xy) -> i32 {
        if !self.units[u].pathing_flags & 1 != 0 {
            return self.xy_length(to - from);
        }
        self.long_path_distance(from, to)
    }

    pub(crate) fn destroy_carrying_images(&mut self, u: UnitId) {
        let sprite = self.units[u].sprite;
        self.destroy_sprite_images_in_range(
            sprite,
            ImageTypeId::IMAGEID_Mineral_Chunk_Shadow,
            ImageTypeId::IMAGEID_Psi_Emitter_Shadow_Carried,
        );
        self.destroy_sprite_images_in_range(
            sprite,
            ImageTypeId::IMAGEID_Flag,
            ImageTypeId::IMAGEID_Terran_Gas_Tank_Type2,
        );
        self.destroy_sprite_images_in_range(
            sprite,
            ImageTypeId::IMAGEID_Uraj,
            ImageTypeId::IMAGEID_Khalis,
        );
    }

    pub(crate) fn unit_gather_resources_from(&mut self, u: UnitId, resource: UnitId) {
        let mut image_type = ImageTypeId::None;
        let mut is_minerals = false;
        match self.ut(self.units[resource].unit_type).id {
            UnitTypeId::TerranRefinery => {
                image_type = ImageTypeId::IMAGEID_Terran_Gas_Tank_Type1;
            }
            UnitTypeId::ProtossAssimilator => {
                image_type = ImageTypeId::IMAGEID_Protoss_Gas_Orb_Type1;
            }
            UnitTypeId::ZergExtractor => {
                image_type = ImageTypeId::IMAGEID_Zerg_Gas_Sac_Type1;
            }
            UnitTypeId::ResourceMineralField
            | UnitTypeId::ResourceMineralFieldType2
            | UnitTypeId::ResourceMineralFieldType3 => {
                image_type = ImageTypeId::IMAGEID_Mineral_Chunk_Type1;
                is_minerals = true;
            }
            _ => {}
        }
        if image_type == ImageTypeId::None {
            return;
        }
        let gathered;
        if self.units[resource].resource_count < 8 {
            image_type = ImageTypeId(image_type.0 + 1);
            if is_minerals {
                gathered = self.units[resource].resource_count;
                self.kill_unit(resource);
            } else {
                self.units[resource].resource_count = 0;
                gathered = 2;
            }
        } else {
            let resources = self.units[resource].resource_count - 8;
            self.set_unit_resources(resource, resources);
            gathered = 8;
            if is_minerals {
                if self.units[resource].resource_count == 0 {
                    self.kill_unit(resource);
                }
            }
        }
        if gathered != 0 {
            if self.units[u].carrying_flags & 3 != 0 {
                self.destroy_carrying_images(u);
                self.units[u].carrying_flags = 0;
            }
            if self.units[u].carrying_flags == 0 {
                if is_minerals {
                    self.units[u].carrying_flags = 2;
                } else {
                    self.units[u].carrying_flags = 1;
                }
                self.units[u].worker_resources_carried = gathered;
                let sprite = self.units[u].sprite;
                let image = self.create_image(
                    image_type,
                    sprite,
                    Xy::default(),
                    ImageOrder::Above,
                    ImageId::NONE,
                );
                if image.is_some() {
                    if !self.i_flag(image, image_flags::USES_SPECIAL_OFFSET) {
                        self.i_set_flag(image, image_flags::USES_SPECIAL_OFFSET);
                        self.update_image_special_offset(image);
                    }
                }
            }
        }
    }

    pub(crate) fn gather_queue_next(&mut self, u: UnitId, resource: UnitId) {
        self.units[u].worker_is_gathering = false;
        self.units[u].worker_gather_target = UnitId::NONE;
        if resource.is_some() {
            self.units[resource].resource_is_being_gathered = false;
            let mut next_unit = UnitId::NONE;
            let mut base = UnitId::NONE;
            loop {
                let queued_unit = if base.is_none() {
                    self.resource_gather_queue[resource.idx()].last
                } else {
                    self.gather_links[base].prev
                };
                if queued_unit.is_none() {
                    break;
                }
                if !self.unit_is_disabled(queued_unit) {
                    if self.units[queued_unit].order_type == OrderId::WaitForGas
                        || self.units[queued_unit].order_type == OrderId::WaitForMinerals
                    {
                        next_unit = queued_unit;
                        break;
                    }
                }
                base = queued_unit;
            }
            if next_unit.is_some() {
                self.units[next_unit].worker_gather_target = UnitId::NONE;
                self.resource_gather_queue[resource.idx()]
                    .remove(&mut self.gather_links, next_unit);
                self.remove_one_order(next_unit, OrderId::GatherWaitInterrupted);
                self.try_gather_resource(next_unit, resource);
            }
        }
    }

    pub(crate) fn unit_is_active_resource_depot(&self, u: UnitId) -> bool {
        if !self.u_grounded_building(u) {
            return false;
        }
        if !self.ut_resource_depot(self.units[u].unit_type) {
            return false;
        }

        if self.u_completed(u) {
            return true;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergHive) {
            return true;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLair) {
            return true;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergHatchery)
            && self.unit_is_morphing_building(u)
        {
            return true;
        }
        false
    }

    pub(crate) fn find_nearest_active_resource_depot(&self, u: UnitId) -> UnitId {
        self.find_nearest_unit_to_unit(u, self.map_bounds(), |target: UnitId| {
            if target == u {
                return false;
            }
            if !self.unit_is_active_resource_depot(target) {
                return false;
            }
            if self.units[target].owner != self.units[u].owner {
                return false;
            }
            if !self.units[u].pathing_flags & 1 != 0
                || !self.is_reachable(
                    self.sprites[self.units[u].sprite].position,
                    self.sprites[self.units[target].sprite].position,
                )
            {
                return false;
            }
            true
        })
    }

    pub(crate) fn drop_carried_items(&mut self, u: UnitId) {
        if (self.units[u].carrying_flags & !3) == 0 {
            return;
        }
        panic!("drop_carried_items: fixme");
    }

    pub(crate) fn unit_can_gather_gas(&self, u: UnitId, target: UnitId) -> bool {
        if !self.ut_worker(self.units[u].unit_type) {
            return false;
        }
        if !self.unit_is_refinery(self.units[target].unit_type) {
            return false;
        }
        if !self.u_completed(target) {
            return false;
        }
        if self.units[target].owner != self.units[u].owner {
            return false;
        }
        true
    }

    pub(crate) fn find_gas_exit_position(
        &mut self,
        u: UnitId,
        gas: UnitId,
        pos: &mut Xy,
        heading: &mut Direction,
    ) -> bool {
        let resource_depot = self.find_nearest_active_resource_depot(u);
        if resource_depot.is_none() || gas.is_none() {
            let r = self.find_unit_placement(u, self.sprites[self.units[u].sprite].position, true);
            *pos = r.1;
            *heading = self.units[u].heading;
            return r.0;
        }
        let depot_pos = self.sprites[self.units[resource_depot].sprite].position;
        let gas_pos = self.sprites[self.units[gas].sprite].position;
        *heading = self.xy_direction(depot_pos - gas_pos);
        let offset = self.to_xy(self.direction_xy_int(*heading - Direction(64), 32));
        let mut from_pos = gas_pos + offset;
        let mut to_pos = depot_pos + offset;

        let mut bb = self.unit_sprite_inner_bounding_box(gas);
        let dimensions = self.ut(self.units[u].unit_type).dimensions;
        bb.from -= dimensions.to + Xy::new(1, 1);
        bb.to += dimensions.from + Xy::new(1, 1);
        self.get_unique_sided_positions_within_bounds(&mut from_pos, &mut to_pos, bb);
        let mut r = self.find_unit_placement_in_bounds(u, to_pos, bb, true);
        if !r.0 {
            r = self.find_unit_placement(u, to_pos, true);
        }
        *pos = r.1;
        r.0
    }
}
