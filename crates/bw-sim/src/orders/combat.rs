use crate::arena::*;
use crate::state::*;
use crate::tables::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Xy, XyFp8};

impl Sim {
    pub(crate) fn turn_turret(&mut self, u: UnitId, turn: Direction) {
        if self.units[u].order_target.unit.is_some() {
            self.u_unset_status_flag(u, 0x2000000);
        } else if self.units[u].heading == self.units[self.units[u].subunit].heading {
            self.u_set_status_flag(u, 0x2000000);
        }
        if self.u_status_flag(u, 0x2000000) {
            let heading = self.units[self.units[u].subunit].heading;
            self.set_unit_heading(u, heading);
        } else {
            let next_velocity_direction = self.units[u].next_velocity_direction + turn;
            self.units[u].next_velocity_direction = next_velocity_direction;
            self.units[u].heading = next_velocity_direction;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::TerranGoliathTurret)
            || self.unit_is(self.units[u].unit_type, UnitTypeId::HeroAlanSchezarTurret)
        {
            let subunit_heading = self.units[self.units[u].subunit].heading;
            let diff = subunit_heading - self.units[u].heading;
            if diff > Direction(32) {
                self.units[u].heading = subunit_heading - Direction(32);
            } else if diff < Direction(-32) {
                self.units[u].heading = subunit_heading + Direction(32);
            }
        }
    }

    pub(crate) fn try_attack_something(&mut self, u: UnitId) -> bool {
        if self.units[u].order_target.unit.is_some() {
            self.attack_unit_reacquire_target(u);
        }
        if self.units[u].order_target.unit.is_none() {
            return false;
        }
        if !self.unit_can_see_target(u, self.units[u].order_target.unit) {
            return false;
        }
        let target = self.units[u].order_target.unit;
        if !self.unit_can_attack_target(u, target) {
            return false;
        }
        let target_position = self.sprites[self.units[target].sprite].position;
        self.units[u].order_target.pos = target_position;
        if self.unit_turret(u).is_some() {
            return true;
        }

        let weapon: Option<WeaponTypeId>;
        let mut cooldown: i32;
        let anim: Anim;
        if target.is_some() && self.u_flying(target) {
            weapon = self.unit_air_weapon(u);
            cooldown = self.units[u].air_weapon_cooldown;
            anim = Anim::AirAttkRpt;
        } else {
            weapon = self.unit_ground_weapon(u);
            cooldown = self.units[u].ground_weapon_cooldown;
            anim = Anim::GndAttkRpt;
        }
        let Some(weapon) = weapon else {
            return false;
        };
        if cooldown != 0 {
            if self.units[u].order_process_timer > cooldown - 1 {
                self.units[u].order_process_timer = cooldown - 1;
            }
            return true;
        }

        if self.u_movement_flag(FlingyId::Unit(u), 8) {
            return true;
        }
        let distance = self.units_distance(self.unit_main_unit(u), target);
        let min_range = self.wt(weapon).min_range;
        if min_range != 0 && distance < min_range {
            return false;
        }
        if distance > self.weapon_max_range(u, weapon) {
            return false;
        }

        let direction = self.xy_direction(
            self.sprites[self.units[target].sprite].position
                - self.sprites[self.units[u].sprite].position,
        );
        let heading_error = Fp8((self.units[u].heading - direction).0 as i32).abs();
        if heading_error > self.wt(weapon).attack_angle {
            if self.u_can_turn(u) {
                self.units[u].order_process_timer = 0;
                return true;
            }
            return false;
        }

        if self.u_cannot_attack(u) {
            return false;
        }
        if self.u_in_bunker(u) {
            self.create_bunker_fire_animation(u);
        }

        self.prev_bullet_source_unit = UnitId::NONE;
        self.u_set_movement_flag(FlingyId::Unit(u), 8);
        let modified_cooldown = self.get_modified_weapon_cooldown(u, weapon);
        cooldown = modified_cooldown + (self.lcg_rand(12) & 3) - 1;
        self.units[u].ground_weapon_cooldown = cooldown;
        self.units[u].air_weapon_cooldown = cooldown;
        self.sprite_run_anim(self.units[u].sprite, anim);
        true
    }

    pub(crate) fn unburrow_unit(&mut self, u: UnitId) {
        if self.units[u].order_type != OrderId::Burrowing
            && self.units[u].order_type != OrderId::Burrowed
            && !self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker)
        {
            return;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker) {
            self.u_set_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        }
        self.set_unit_order(u, OrderId::Unburrowing);
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn return_interceptors(&mut self, u: UnitId) {
        if !self.unit_is_carrier(self.units[u].unit_type) {
            return;
        }
        let mut it = self.carrier_outside_units[u.idx()].first;
        while it.is_some() {
            let n = it;
            self.set_unit_order(n, OrderId::InterceptorReturn);
            it = self.fighter_links[n].next;
        }
    }

    pub(crate) fn order_StayInRange(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none() {
            self.stop_unit(u);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
            self.order_done(u, OrderTarget::default());
            return;
        }
        self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
        if !self.unit_can_attack_target(u, target) {
            if !self.u_ready_to_attack(u) {
                self.queue_order_front(
                    u,
                    OrderId::Move,
                    OrderTarget {
                        position: self.units[u].order_target.pos,
                        ..Default::default()
                    },
                );
            }
            self.order_done(u, OrderTarget::default());
            return;
        }
        if self.units[u].order_state == 0 {
            if !self.unit_target_in_weapon_movement_range(u, target) {
                self.move_to_target(u, target);
            }
            self.units[u].order_state = 1;
        } else {
            if !self.unit_target_in_weapon_movement_range(u, target) {
                if !self.try_follow_unit(u, target) {
                    return;
                }
            } else {
                self.stop_unit(u);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
            }
        }
        if self.unit_is_goliath(self.units[u].unit_type)
            && !self.u_movement_flag(FlingyId::Unit(u), 2)
        {
            let heading_diff = self.xy_direction(
                self.units[u].order_target.pos - self.sprites[self.units[u].sprite].position,
            ) - self.units[u].heading;
            let heading_error = Fp8(heading_diff.0 as i32).abs();
            if heading_error >= Fp8(32) {
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            }
        }
    }

    pub(crate) fn order_TurretAttack(&mut self, u: UnitId) {
        self.attack_unit_reacquire_target(u);
        let target = self.units[u].order_target.unit;
        if target.is_some() {
            self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
        }
        if !self.unit_can_attack_target(u, target) || !self.unit_can_see_target(u, target) {
            self.set_unit_order(u, OrderId::TurretGuard);
            return;
        }
        let mut attack = false;
        if self.unit_can_see_target(u, target) {
            if self.unit_target_in_weapon_movement_range(u, target) {
                attack = true;
            }
        }
        let subunit = self.units[u].subunit;
        if !attack
            && (self.units[subunit].order_type
                != self.ut(self.units[subunit].unit_type).attack_unit
                || self.unit_is_immovable_attacker(subunit))
        {
            self.set_unit_order(u, OrderId::TurretGuard);
        } else {
            attack = true;
        }
        if attack {
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            if !self.u_movement_flag(FlingyId::Unit(self.units[u].subunit), 2) {
                self.attack_unit_fire_weapon(u);
            }
        }
    }

    pub(crate) fn order_Sieging(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            if !self.unit_is_unsieged_tank(self.units[u].unit_type) {
                self.order_done(u, OrderTarget::default());
                return;
            }
            if self.u_movement_flag(FlingyId::Unit(u), 2) {
                self.stop_unit(u);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
            }
            self.units[u].order_state = 1;
        }
        let turret = self.unit_turret(u);
        if turret.is_none() {
            panic!("order_Sieging: null turret");
        }
        if self.units[u].order_state == 1 {
            if !self.u_movement_flag(FlingyId::Unit(u), 2)
                && !self.u_movement_flag(FlingyId::Unit(turret), 2)
                && !self.u_iscript_nobrk(turret)
            {
                let dir = Direction(
                    8i32.wrapping_mul(self.ut(self.units[u].unit_type).unit_direction) as i8,
                );
                let pos = self.to_xy(self.units[u].exact_position + self.direction_xy_int(dir, 16));
                self.set_next_target_waypoint(FlingyId::Unit(u), pos);
                let dir = Direction(
                    8i32.wrapping_mul(self.ut(self.units[turret].unit_type).unit_direction) as i8,
                );
                let pos =
                    self.to_xy(self.units[turret].exact_position + self.direction_xy_int(dir, 16));
                self.set_next_target_waypoint(FlingyId::Unit(turret), pos);
                self.set_unit_order_on_unit(turret, OrderId::NothingWait, u);
                let prev_iscript_unit = self.iscript_unit;
                self.iscript_unit = turret;
                self.sprite_run_anim(self.units[turret].sprite, Anim::SpecialState1);
                self.units[u].order_state = 2;
                let mut f = self.finder_begin(self.unit_sprite_inner_bounding_box(u), true);
                loop {
                    let n = self.finder_next(&mut f);
                    if n.is_none() {
                        break;
                    }
                    if n == u {
                        continue;
                    }
                    if !self.u_grounded_building(n) {
                        continue;
                    }
                    if self.u_no_collide(n) {
                        continue;
                    }
                    self.kill_unit(u);
                    self.finder_end(f);
                    self.iscript_unit = prev_iscript_unit;
                    return;
                }
                self.finder_end(f);
                self.iscript_unit = prev_iscript_unit;
            }
        }
        if self.units[u].order_state == 2 {
            if self.is_facing_next_target_waypoint(u, Fp8(0))
                && self.is_facing_next_target_waypoint(turret, Fp8(0))
            {
                if self.unit_is(self.units[u].unit_type, UnitTypeId::TerranSiegeTankTankMode) {
                    self.morph_unit(u, UnitTypeId::TerranSiegeTankSiegeMode);
                } else if self.unit_is(self.units[u].unit_type, UnitTypeId::HeroEdmundDukeTankMode)
                {
                    self.morph_unit(u, UnitTypeId::HeroEdmundDukeSiegeMode);
                }
                self.units[u].order_state = 3;
            }
        }
        if self.units[u].order_state == 3 {
            if self.units[u].order_signal & 1 != 0 {
                self.units[u].order_signal &= !1;
                if !self.unit_order_queue[u.idx()].is_empty()
                    && self.orders[self.unit_order_queue[u.idx()].first].order_type
                        != OrderId::WatchTarget
                {
                    self.set_unit_order(u, self.ut(self.units[u].unit_type).return_to_idle);
                }
                self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.order_done(u, OrderTarget::default());
                self.u_unset_status_flag(turret, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.order_done(turret, OrderTarget::default());
            }
        }
    }

    pub(crate) fn order_Unsieging(&mut self, u: UnitId) {
        let turret = self.unit_turret(u);
        if turret.is_none() {
            panic!("order_Unsieging: null turret");
        }
        if self.units[u].order_state == 0 {
            if !self.unit_is_sieged_tank(self.units[u].unit_type) {
                self.order_done(u, OrderTarget::default());
                return;
            }
            if !self.u_iscript_nobrk(turret) {
                self.set_unit_order_on_unit(turret, OrderId::NothingWait, u);
                let dir = Direction(
                    8i32.wrapping_mul(self.ut(self.units[turret].unit_type).unit_direction) as i8,
                );
                let pos =
                    self.to_xy(self.units[turret].exact_position + self.direction_xy_int(dir, 16));
                self.set_next_target_waypoint(FlingyId::Unit(turret), pos);
                let prev_iscript_unit = self.iscript_unit;
                self.iscript_unit = turret;
                self.sprite_run_anim(self.units[turret].sprite, Anim::SpecialState1);
                self.units[u].order_state = 2;
                self.iscript_unit = prev_iscript_unit;
            }
        }
        if self.units[u].order_state == 2 {
            if self.is_facing_next_target_waypoint(turret, Fp8(0)) {
                self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState2);
                let prev_iscript_unit = self.iscript_unit;
                self.iscript_unit = turret;
                self.sprite_run_anim(self.units[turret].sprite, Anim::SpecialState2);
                self.units[u].order_signal &= !1;
                self.units[u].order_state = 3;
                self.iscript_unit = prev_iscript_unit;
            }
        }
        if self.units[u].order_state == 3 {
            if self.units[u].order_signal & 1 != 0 {
                self.units[u].order_signal &= !1;
                if self.unit_is(
                    self.units[u].unit_type,
                    UnitTypeId::TerranSiegeTankSiegeMode,
                ) {
                    self.morph_unit(u, UnitTypeId::TerranSiegeTankTankMode);
                } else if self.unit_is(self.units[u].unit_type, UnitTypeId::HeroEdmundDukeSiegeMode)
                {
                    self.morph_unit(u, UnitTypeId::HeroEdmundDukeTankMode);
                }
                self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.order_done(u, OrderTarget::default());
                self.u_unset_status_flag(turret, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.order_done(turret, OrderTarget::default());
            }
        }
    }

    pub(crate) fn order_WatchTarget(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if !self.unit_can_attack_target(u, target) {
            self.order_done(
                u,
                OrderTarget {
                    position: self.units[u].order_target.pos,
                    ..Default::default()
                },
            );
            return;
        }
        if !self.unit_can_see_target(u, target)
            || !self.unit_target_in_weapon_movement_range(u, target)
        {
            if self.unit_is_immovable_attacker(u) {
                self.order_done(
                    u,
                    OrderTarget {
                        position: self.units[u].order_target.pos,
                        ..Default::default()
                    },
                );
                return;
            }
        }
    }

    pub(crate) fn order_PlaceMine(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            let target = self.units[u].order_target.unit;
            if target.is_some() {
                self.move_to_target(u, target);
                self.set_next_target_waypoint(
                    FlingyId::Unit(u),
                    self.sprites[self.units[target].sprite].position,
                );
                self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
            } else {
                self.set_unit_move_target(u, self.units[u].order_target.pos);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            }
            self.units[u].order_state = 1;
        } else {
            if !self.unit_can_use_tech(u, TechTypeId::SpiderMines)
                || (self.unit_is_at_move_target(FlingyId::Unit(u)) && self.u_immovable(u))
            {
                self.order_done(u, OrderTarget::default());
                return;
            }
            if self
                .xy_fp8_length(
                    self.to_xy_fp8(self.units[u].order_target.pos) - self.units[u].exact_position,
                )
                .integer_part()
                <= 20
            {
                self.stop_unit(u);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                let pos = self.restrict_move_target_to_valid_bounds(
                    UnitTypeId::TerranVultureSpiderMine,
                    self.units[u].order_target.pos,
                );
                let mine = self.create_unit(
                    UnitTypeId::TerranVultureSpiderMine,
                    pos,
                    self.units[u].owner,
                );
                if mine.is_some() {
                    self.finish_building_unit(mine);
                    self.complete_unit(mine);
                    self.set_unit_heading(mine, self.units[u].heading);
                    self.units[u].vulture_spider_mine_count =
                        self.units[u].vulture_spider_mine_count.wrapping_sub(1);
                } else {
                    self.display_last_error_for_player(self.units[u].owner);
                }
                self.order_done(u, OrderTarget::default());
            }
        }
    }

    pub(crate) fn order_SpiderMine(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            self.units[u].ground_weapon_cooldown = 60;
            self.units[u].order_state = 1;
        }
        if self.units[u].order_state == 1 {
            if self.units[u].ground_weapon_cooldown == 0 {
                self.sprite_run_anim(self.units[u].sprite, Anim::Burrow);
                self.u_set_status_flag(u, unit_status::NO_COLLIDE);
                self.units[u].order_state = 2;
            }
        }
        if self.units[u].order_state == 2 {
            if self.units[u].order_signal & 4 != 0 {
                self.units[u].order_signal &= !4;
                if !self.u_hallucination(u) {
                    self.set_unit_burrowed(u);
                    self.set_unit_cloaked(u);
                    self.set_sprite_cloak_modifier(self.units[u].sprite, true, true, true, 0, 0);
                    self.u_set_status_flag(u, unit_status::CLOAKED);
                    self.u_set_status_flag(u, unit_status::REQUIRES_DETECTOR);
                    self.units[u].detected_flags = 0x80000000;
                    self.units[u].secondary_order_timer = 0;
                    self.set_secondary_order(u, OrderId::Cloak);
                }
                self.units[u].order_state = 3;
            }
        }
        if self.units[u].order_state == 3 {
            if !self.u_cannot_attack(u) {
                let range = 32 * self.unit_target_acquisition_range(u);
                let area = self.square_at(self.sprites[self.units[u].sprite].position, range);
                let target = self.find_nearest_unit_to_unit(u, area, |target: UnitId| {
                    if target == u {
                        return false;
                    }
                    if !self.unit_target_is_enemy(u, target) {
                        return false;
                    }
                    if self.u_invincible(target) {
                        return false;
                    }
                    if self.u_grounded_building(target) {
                        return false;
                    }
                    if self.u_flying(target) {
                        return false;
                    }
                    if self.ut(self.units[target].unit_type).unknown1 == 0xc1 {
                        return false;
                    }
                    true
                });
                if target.is_some() {
                    self.units[u].order_target.unit = target;
                    self.sprite_run_anim(self.units[u].sprite, Anim::UnBurrow);
                    self.sprites[self.units[u].sprite].flags &= !0x40;
                    self.set_secondary_order(u, OrderId::Nothing);
                    self.units[u].order_state = 4;
                }
            }
        }
        let target = self.units[u].order_target.unit;
        if self.units[u].order_state == 4 {
            if self.units[u].order_signal & 4 != 0 {
                self.units[u].order_signal &= !4;
                self.sprites[self.units[u].sprite].elevation_level =
                    self.ut(self.units[u].unit_type).elevation_level;
                self.u_unset_status_flag(u, unit_status::NO_COLLIDE);
                if target.is_some() {
                    self.crappy_move_to_target(u, target);
                    self.units[u].order_state = 5;
                } else {
                    self.units[u].order_state = 1;
                }
            }
        } else if self.units[u].order_state == 5 {
            self.reset_movement_state(u);
            self.u_unset_status_flag(u, unit_status::PASSIVELY_CLOAKED);
            self.u_unset_status_flag(u, unit_status::BURROWED);
            self.sprites[self.units[u].sprite].sprite_type =
                self.flingyt(self.ut(self.units[u].unit_type).flingy).sprite;
            if target.is_some() && self.unit_target_in_range(u, target, 576) {
                self.crappy_move_to_target(u, target);
                if self.unit_target_in_range(u, target, 30) {
                    self.units[u].order_target.pos = self.sprites[self.units[u].sprite].position;
                    self.units[u].order_target.unit = UnitId::NONE;
                    self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
                    self.units[u].order_state = 6;
                } else if self.unit_is_at_move_target(FlingyId::Unit(u)) && self.u_immovable(u) {
                    self.stop_unit(u);
                    self.units[u].order_state = 1;
                }
            } else {
                self.stop_unit(u);
                self.units[u].order_state = 1;
            }
        }
        if self.units[u].order_state == 6 {
            if self.units[u].order_signal & 1 != 0 {
                self.kill_unit(u);
            }
        }
    }

    pub(crate) fn order_HoldPosition(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            self.stop_unit(u);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
            self.u_set_status_flag(u, unit_status::READY_TO_ATTACK);
            if self.units[u].subunit.is_some() {
                self.u_set_status_flag(self.units[u].subunit, unit_status::READY_TO_ATTACK);
            }
            self.units[u].order_state = 1;
        }
        if self.try_attack_something(u) {
            let turret = self.unit_turret(u);
            if turret.is_none() || self.unit_is_goliath(self.units[u].unit_type) {
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            }
        } else {
            if self.units[u].main_order_timer == 0 {
                self.units[u].main_order_timer = 15;
                let target = self.find_acquire_random_target(u);
                self.units[u].order_target.unit = target;
                if target.is_some() {
                    self.units[u].order_process_timer = 0;
                }
            }
        }
    }

    pub(crate) fn order_TowerGuard(&mut self, u: UnitId) {
        if self.unit_is_disabled(u) {
            return;
        }
        if self.units[u].main_order_timer == 0 {
            self.units[u].main_order_timer = 15;
            let target = self.find_acquire_random_target(u);
            self.units[u].order_target.unit = target;
            if target.is_some() {
                self.set_unit_order_on_unit(u, OrderId::TowerAttack, target);
                self.u_set_status_flag(u, unit_status::READY_TO_ATTACK);
                if self.units[u].subunit.is_some() {
                    self.u_set_status_flag(self.units[u].subunit, unit_status::READY_TO_ATTACK);
                }
            }
        }
    }

    pub(crate) fn order_TowerAttack(&mut self, u: UnitId) {
        if self.unit_is_disabled(u) || !self.try_attack_something(u) {
            self.order_done(u, OrderTarget::default());
        } else {
            self.set_unit_move_target(u, self.sprites[self.units[u].sprite].position);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
        }
    }

    pub(crate) fn set_unit_burrowed(&mut self, u: UnitId) {
        self.reset_movement_state(u);
        self.u_set_status_flag(u, unit_status::BURROWED);
        self.u_set_status_flag(u, unit_status::PASSIVELY_CLOAKED);
        let sprite = self.units[u].sprite;
        self.sprites[sprite].flags |= sprite_flags::BURROWED;
        self.sprites[sprite].elevation_level = 1;
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker) {
            self.sprites[sprite].sprite_type = SpriteTypeId::SPRITEID_White_Circle2;
        } else {
            self.sprites[sprite].sprite_type = SpriteTypeId::SPRITEID_White_Circle_Invisible;
        }
    }

    pub(crate) fn interceptors_attack(&mut self, u: UnitId) {
        if !self.unit_is_carrier(self.units[u].unit_type) {
            return;
        }
        let mut it = self.carrier_outside_units[u.idx()].first;
        while it.is_some() {
            let n = it;
            let n_sprite = self.units[n].sprite;
            self.sprites[n_sprite].elevation_level =
                self.sprites[self.units[u].sprite].elevation_level - 1;
            let attack_unit = self.ut(self.units[n].unit_type).attack_unit;
            let target = self.units[u].order_target.unit;
            self.set_unit_order_on_unit(n, attack_unit, target);
            it = self.fighter_links[n].next;
        }
    }

    pub(crate) fn carrier_reaver_attack(
        &mut self,
        u: UnitId,
        acquire_range: i32,
        max_ground_distance: i32,
    ) -> bool {
        let can_move = self.units[u].order_type != OrderId::CarrierHoldPosition
            && self.units[u].order_type != OrderId::ReaverHoldPosition;
        if !can_move && self.u_movement_flag(FlingyId::Unit(u), 2) {
            self.stop_unit(u);
        }
        let mut target = self.units[u].order_target.unit;
        let can_attack_target = |s: &Sim, target: UnitId| -> bool {
            if s.unit_can_see_target(u, target)
                && s.unit_target_in_range(
                    u,
                    target,
                    acquire_range
                        + s.unit_target_movement_range(FlingyId::Unit(u), FlingyId::Unit(target)),
                )
            {
                if max_ground_distance == 0
                    || s.unit_long_path_distance(
                        u,
                        s.sprites[s.units[u].sprite].position,
                        s.units[u].order_target.pos,
                    ) < max_ground_distance
                {
                    return true;
                }
            }
            false
        };
        if target.is_some() {
            if self.u_invincible(target) || !self.unit_can_attack_target(u, target) {
                if self.units[u].auto_target_unit == target {
                    self.units[u].auto_target_unit = UnitId::NONE;
                }
                self.units[u].order_target.unit = UnitId::NONE;
            } else {
                self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
                if can_attack_target(&*self, target) {
                    self.stop_unit(u);
                } else {
                    if !can_move || self.u_ready_to_attack(u) {
                        if self.units[u].auto_target_unit == target {
                            self.units[u].auto_target_unit = UnitId::NONE;
                        }
                        self.units[u].order_target.unit = UnitId::NONE;
                        return false;
                    }
                    let order_pos = self.units[u].order_target.pos;
                    self.set_unit_move_target(u, order_pos);
                    let order_pos = self.units[u].order_target.pos;
                    self.set_next_target_waypoint(FlingyId::Unit(u), order_pos);
                }
            }
        }
        if self.unit_interceptor_count(u) == 0
            && (!self.unit_is_reaver(self.units[u].unit_type)
                || self.units[u]
                    .carrier_inside_count
                    .wrapping_add(self.units[u].carrier_outside_count)
                    == 0)
        {
            self.stop_unit(u);
            self.order_done(u, OrderTarget::default());
            return false;
        }
        if self.units[u].main_order_timer != 0 {
            return false;
        }
        target = self.units[u].order_target.unit;
        if target.is_none() {
            if !self.unit_order_queue[u.idx()].is_empty() {
                self.activate_next_order(u);
                return false;
            }
        }
        if target.is_none() || self.u_ready_to_attack(u) {
            self.attack_unit_reacquire_target(u);
            if self.unit_is_carrier(self.units[u].unit_type)
                && self.units[u].order_target.unit != target
            {
                self.interceptors_attack(u);
            }
            target = self.units[u].order_target.unit;
        }
        if target.is_some() {
            if can_move {
                if self.unit_is_reaver(self.units[u].unit_type) {
                    self.units[u].order_type = OrderId::ReaverFight;
                } else {
                    self.units[u].order_type = OrderId::CarrierFight;
                }
            }
            can_attack_target(&*self, target)
        } else {
            let new_target = self.find_acquire_random_target(u);
            if new_target.is_none() {
                if can_move && self.units[u].order_type != OrderId::CarrierIgnore2 {
                    if self.unit_is_reaver(self.units[u].unit_type) {
                        self.units[u].order_type = OrderId::Reaver;
                    } else {
                        self.units[u].order_type = OrderId::Carrier;
                    }
                }
                return false;
            }
            if can_move {
                if self.unit_is_reaver(self.units[u].unit_type) {
                    self.units[u].order_type = OrderId::ReaverFight;
                } else {
                    self.units[u].order_type = OrderId::CarrierFight;
                }
            }
            self.units[u].order_target.pos = self.sprites[self.units[new_target].sprite].position;
            self.u_set_status_flag(u, unit_status::READY_TO_ATTACK);
            let subunit = self.units[u].subunit;
            if subunit.is_some() {
                self.u_set_status_flag(subunit, unit_status::READY_TO_ATTACK);
            }
            if max_ground_distance != 0
                && self.unit_long_path_distance(
                    u,
                    self.sprites[self.units[u].sprite].position,
                    self.units[u].order_target.pos,
                ) >= max_ground_distance
            {
                return false;
            }
            self.units[u].order_target.unit = new_target;
            true
        }
    }

    pub(crate) fn release_fighter(&mut self, u: UnitId) -> UnitId {
        if !self.unit_is_carrier(self.units[u].unit_type)
            && !self.unit_is_reaver(self.units[u].unit_type)
        {
            return UnitId::NONE;
        }
        let mut r = UnitId::NONE;
        let mut best_hp = Fp8::default();
        let mut it = self.carrier_inside_units[u.idx()].first;
        while it.is_some() {
            let n = it;
            'body: {
                if !self.u_completed(n) {
                    break 'body;
                }
                if r.is_none() || self.units[n].hp > best_hp {
                    // best_hp only ever holds the first candidate's hp; the original does the same.
                    if r.is_none() {
                        best_hp = self.units[n].hp;
                    }
                    r = n;
                }
            }
            it = self.fighter_links[n].next;
        }
        if r.is_none() {
            return UnitId::NONE;
        }
        if self.unit_is(self.units[r].unit_type, UnitTypeId::ProtossInterceptor)
            && self.units[r].hp < self.ut(self.units[r].unit_type).hitpoints.div_int(2)
        {
            return UnitId::NONE;
        }
        let mut pos = self.units[u].position;
        if self.unit_is(self.units[r].unit_type, UnitTypeId::ProtossScarab) {
            let heading = self.units[u].heading;
            let direction_vec = DIRECTION_TABLE[self.direction_index(heading)];
            pos += self.to_xy(XyFp8::new(
                direction_vec.x.mul_int(25),
                direction_vec.y.mul_int(25),
            ));
            self.set_unit_heading(r, heading);
        }
        self.carrier_inside_units[u.idx()].remove(&mut self.fighter_links, r);
        // A reaver's and a carrier's fighter fields are the same in this port, so both branches of the original are one.
        self.units[u].carrier_inside_count = self.units[u].carrier_inside_count.wrapping_sub(1);
        self.carrier_outside_units[u.idx()].push_front(&mut self.fighter_links, r);
        self.units[u].carrier_outside_count += 1;
        self.move_unit(r, pos);
        self.show_unit(r);
        self.units[r].fighter_is_outside = true;
        r
    }

    pub(crate) fn order_Guard(&mut self, u: UnitId) {
        self.units[u].main_order_timer = self.lcg_rand_range(29, 0, 15);
        self.units[u].order_type = OrderId::PlayerGuard;
    }

    pub(crate) fn order_PlayerGuard(&mut self, u: UnitId) {
        if !self.unit_autoattack(u) {
            if self.units[u].main_order_timer == 0 {
                self.units[u].main_order_timer = 15;
                if self.ut_turret(self.units[u].unit_type) {
                    let waypoint = self.units[self.units[u].subunit].next_target_waypoint;
                    self.set_next_target_waypoint(FlingyId::Unit(u), waypoint);
                }
                if self.unit_target_acquisition_range(u) != 0 {
                    let target = self.find_acquire_target(u);
                    if target.is_some() {
                        self.auto_attack_target(u, target);
                    }
                }
            }
        }
    }

    pub(crate) fn order_TurretGuard(&mut self, u: UnitId) {
        let waypoint = self.units[self.units[u].subunit].next_target_waypoint;
        self.set_next_target_waypoint(FlingyId::Unit(u), waypoint);
        self.order_PlayerGuard(u);
    }

    pub(crate) fn order_AttackMove(&mut self, u: UnitId) {
        if self.attack_move_movement(u, true) {
            if self.units[u].main_order_timer == 0 {
                self.units[u].main_order_timer = 15;
                if !self.unit_is_at_move_target(FlingyId::Unit(u)) {
                    self.attack_move_acquire_target(u, true);
                } else {
                    self.order_done(u, OrderTarget::default());
                }
            }
        }
    }

    pub(crate) fn order_AttackUnit(&mut self, u: UnitId) {
        self.attack_unit_reacquire_target(u);
        if self.attack_unit_move_in_range(u) {
            self.attack_unit_fire_weapon(u);
        }
    }

    pub(crate) fn order_Burrowing(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            self.stop_unit(u);
            self.units[u].order_state = 1;
        }
        if self.units[u].order_state == 1 {
            if self.u_movement_flag(FlingyId::Unit(u), 2) {
                if self.units[u].next_speed == Fp8(0) {
                    self.set_unit_immovable(u);
                }
            } else {
                self.sprite_run_anim(self.units[u].sprite, Anim::WalkingToIdle);
                let mut dir = 12;
                if self.unit_is_defiler(self.units[u].unit_type) {
                    dir = 11;
                }
                if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergDrone) {
                    dir = 13;
                }
                let table_entry = DIRECTION_TABLE[self.direction_index(Direction((8 * dir) as i8))];
                let offset = XyFp8::new(table_entry.x.mul_int(16), table_entry.y.mul_int(16));
                let waypoint = self.to_xy(self.units[u].exact_position + offset);
                self.set_next_target_waypoint(FlingyId::Unit(u), waypoint);
                self.units[u].order_state = 2;
            }
        }
        if self.units[u].order_state == 2 {
            if self.is_facing_next_target_waypoint(u, Fp8(0)) {
                self.sprite_run_anim(self.units[u].sprite, Anim::Burrow);
                self.units[u].order_state = 3;
                self.play_sound(16, None, u, false);
            }
        }
        if self.units[u].order_state == 3 {
            if self.units[u].order_signal & 4 != 0 {
                self.units[u].order_signal &= !4;
                let mut it = self.sprites[self.units[u].sprite].images.first;
                while it.is_some() {
                    let image = it;
                    'body: {
                        if self.imaget(self.images[image].image_type).always_visible {
                            break 'body;
                        }
                        self.hide_image(image);
                    }
                    it = self.image_links[image].next;
                }
                let mut carry_image = self.find_sprite_image_in_range(
                    self.units[u].sprite,
                    ImageTypeId::IMAGEID_Flag,
                    ImageTypeId::IMAGEID_Terran_Gas_Tank_Type2,
                );
                if carry_image.is_none() {
                    carry_image = self.find_sprite_image_in_range(
                        self.units[u].sprite,
                        ImageTypeId::IMAGEID_Uraj,
                        ImageTypeId::IMAGEID_Khalis,
                    );
                }
                if carry_image.is_some() {
                    self.hide_image(carry_image);
                }
                self.u_set_status_flag(u, unit_status::NO_COLLIDE);
                self.set_unit_burrowed(u);
                self.set_secondary_order(u, OrderId::Cloak);
                self.units[u].detected_flags = 0x80000000;
                if self.units[u].defensive_matrix_hp != Fp8(0) {
                    let hp = self.units[u].defensive_matrix_hp;
                    let time = self.units[u].defensive_matrix_timer;
                    self.deal_defensive_matrix_damage(u, hp);
                    self.units[u].defensive_matrix_hp = hp;
                    self.units[u].defensive_matrix_timer = time;
                }
                if self.units[u].irradiate_timer != 0 {
                    self.destroy_unit_images_in_range(
                        u,
                        ImageTypeId::IMAGEID_Irradiate_Small,
                        ImageTypeId::IMAGEID_Irradiate_Large,
                    );
                }
                if self.units[u].ensnare_timer != 0 {
                    self.destroy_unit_images_in_range(
                        u,
                        ImageTypeId::IMAGEID_Ensnare_Overlay_Small,
                        ImageTypeId::IMAGEID_Ensnare_Overlay_Large,
                    );
                }
                if self.units[u].plague_timer != 0 {
                    self.destroy_unit_images_in_range(
                        u,
                        ImageTypeId::IMAGEID_Plague_Overlay_Small,
                        ImageTypeId::IMAGEID_Plague_Overlay_Large,
                    );
                }
                self.set_unit_order(u, OrderId::Burrowed);
                self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.order_done(u, OrderTarget::default());
            }
        }
    }

    pub(crate) fn order_Burrowed(&mut self, u: UnitId) {
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker) {
            self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
            self.order_done(u, OrderTarget::default());
        } else if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergHydralisk)
            && !self.unit_order_queue[u.idx()].is_empty()
            && self.orders[self.unit_order_queue[u.idx()].first].order_type
                == OrderId::ZergUnitMorph
        {
            self.set_unit_order(u, OrderId::Unburrowing);
            let pos = self.order_links[self.unit_order_queue[u.idx()].first].next;
            self.queue_order(pos, u, OrderId::ZergUnitMorph, OrderTarget::default());
            self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
            self.order_done(u, OrderTarget::default());
        }
    }

    pub(crate) fn order_AttackFixedRange(&mut self, u: UnitId) {
        self.attack_unit_reacquire_target(u);
        let target = self.units[u].order_target.unit;
        if target.is_some() {
            self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
        }
        if !self.unit_can_attack_target(u, target)
            || !self.unit_target_in_weapon_movement_range(u, target)
        {
            self.order_done(u, OrderTarget::default());
            return;
        }
        self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
        self.attack_unit_fire_weapon(u);
    }

    pub(crate) fn order_Unburrowing(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            let elevation_level = self.ut(self.units[u].unit_type).elevation_level;
            let s = self.units[u].sprite;
            self.sprites[s].elevation_level = elevation_level;
            self.u_unset_status_flag(u, unit_status::NO_COLLIDE);
            self.check_unit_collision(u);
            // The C++ keeps only the hidden bit here, clearing all other flags.
            let s = self.units[u].sprite;
            self.sprites[s].flags &= sprite_flags::HIDDEN;
            self.set_secondary_order(u, OrderId::Nothing);
            self.sprite_run_anim(self.units[u].sprite, Anim::UnBurrow);
            self.play_sound(17, None, u, false);
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            self.units[u].detected_flags = 0x80000000;
            self.units[u].secondary_order_timer = 0;
            self.units[u].order_state = 2;
        }
        if self.units[u].order_state == 2 {
            if self.units[u].order_signal & 4 != 0 {
                self.units[u].order_signal &= !4;
                self.reset_movement_state(u);
                self.u_unset_status_flag(u, unit_status::PASSIVELY_CLOAKED);
                self.u_unset_status_flag(u, unit_status::BURROWED);
                let sprite_type = self.flingyt(self.ut(self.units[u].unit_type).flingy).sprite;
                let s = self.units[u].sprite;
                self.sprites[s].sprite_type = sprite_type;
                self.apply_unit_effects(u);
                let mut carry_image = self.find_sprite_image_in_range(
                    self.units[u].sprite,
                    ImageTypeId::IMAGEID_Flag,
                    ImageTypeId::IMAGEID_Terran_Gas_Tank_Type2,
                );
                if carry_image.is_none() {
                    carry_image = self.find_sprite_image_in_range(
                        self.units[u].sprite,
                        ImageTypeId::IMAGEID_Uraj,
                        ImageTypeId::IMAGEID_Khalis,
                    );
                }
                if carry_image.is_some() {
                    self.show_image(carry_image);
                }
                let mut it = self.sprites[self.units[u].sprite].images.first;
                while it.is_some() {
                    let image = it;
                    self.set_image_heading(image, self.units[u].heading);
                    it = self.image_links[image].next;
                }
                self.units[u].order_state = 3;
            }
        } else if self.units[u].order_state == 3 {
            if self.unit_order_queue[u.idx()].is_empty() {
                let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
                self.set_queued_order(u, false, return_to_idle, OrderTarget::default());
            }
            self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
            self.order_done(u, OrderTarget::default());
        }
    }

    pub(crate) fn order_SuicideUnit(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none() {
            self.order_done(u, OrderTarget::default());
            return;
        }
        if !self.unit_can_attack_target(u, target) {
            self.set_unit_order_at(
                u,
                OrderId::Move,
                self.sprites[self.units[target].sprite].position,
            );
            return;
        }
        if self.units[u].order_state == 0 {
            self.move_to_target(u, target);
            self.units[u].order_state = 1;
        }
        if self.units[u].order_state == 1 {
            if (self.unit_is_at_move_target(FlingyId::Unit(u)) && self.u_immovable(u))
                || self.unit_target_in_range(u, target, 4)
            {
                self.stop_unit(u);
                if !self.unit_target_in_range(
                    u,
                    target,
                    self.wt(WeaponTypeId::SuicideInfestedTerran)
                        .outer_splash_radius,
                ) {
                    self.order_done(u, OrderTarget::default());
                    return;
                }
                self.units[u].order_target.unit = u;
                self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
                self.u_set_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.units[u].order_state = 2;
            } else {
                if self.unit_target_in_range(u, target, 256)
                    && self.u_movement_flag(FlingyId::Unit(target), 2)
                {
                    self.crappy_move_to_target(u, target);
                } else {
                    self.try_follow_unit(u, target);
                }
            }
        }
        if self.units[u].order_state == 2 {
            if self.units[u].order_signal & 1 != 0 {
                self.u_set_status_flag(u, unit_status::LIFETIME_EXPIRED);
                self.kill_unit(u);
            }
        }
    }

    pub(crate) fn order_SuicideLocation(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            self.set_unit_move_target(u, self.units[u].order_target.pos);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            self.units[u].order_state = 1;
        }
        if self.units[u].order_state == 1 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                if self.u_immovable(u)
                    && self
                        .xy_fp8_length(
                            self.to_xy_fp8(self.units[u].order_target.pos)
                                - self.units[u].exact_position,
                        )
                        .integer_part()
                        > self
                            .wt(WeaponTypeId::SuicideInfestedTerran)
                            .outer_splash_radius
                {
                    self.order_done(u, OrderTarget::default());
                    return;
                }
                self.units[u].order_target.unit = u;
                self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
                self.u_set_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                self.units[u].order_state = 2;
            }
        }
        if self.units[u].order_state == 2 {
            if self.units[u].order_signal & 1 != 0 {
                self.u_set_status_flag(u, unit_status::LIFETIME_EXPIRED);
                self.kill_unit(u);
            }
        }
    }

    pub(crate) fn order_SuicideHoldPosition(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            self.stop_unit(u);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
            self.units[u].order_state = 1;
        }
        if !self.unit_order_queue[u.idx()].is_empty() {
            self.activate_next_order(u);
        }
    }

    pub(crate) fn order_QueenHoldPosition(&mut self, u: UnitId) {
        self.order_SuicideHoldPosition(u);
    }

    pub(crate) fn order_Carrier(&mut self, u: UnitId) {
        if self.carrier_reaver_attack(u, 32 * self.unit_target_acquisition_range(u), 0) {
            let fighter = self.release_fighter(u);
            if fighter.is_some() {
                self.units[fighter].shield_points =
                    Fp8::integer(self.ut(self.units[fighter].unit_type).shield_points);
                let s = self.units[fighter].sprite;
                self.sprites[s].elevation_level =
                    self.sprites[self.units[u].sprite].elevation_level - 1;
                self.set_unit_order_on_unit(
                    fighter,
                    self.ut(self.units[fighter].unit_type).attack_unit,
                    self.units[u].order_target.unit,
                );
                self.units[u].main_order_timer = 7;
            }
        }
    }

    pub(crate) fn order_CarrierStop(&mut self, u: UnitId) {
        self.stop_unit(u);
        self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
        self.return_interceptors(u);
        self.set_unit_order_on_unit(u, OrderId::Carrier, self.units[u].order_target.unit);
    }

    pub(crate) fn order_CarrierAttack(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none() {
            self.order_done(u, OrderTarget::default());
            return;
        }
        if !self.unit_can_attack_target(u, target) {
            self.set_unit_order_at(u, OrderId::Move, self.units[u].order_target.pos);
            return;
        }
        let ready_to_attack = self.u_ready_to_attack(u);
        let flag_8 = self.u_status_flag(u, unit_status::FLAG_8);
        self.interceptors_attack(u);
        self.queue_order_front(
            u,
            OrderId::CarrierFight,
            OrderTarget {
                unit: target,
                ..OrderTarget::default()
            },
        );
        self.activate_next_order(u);
        self.u_set_status_flag_to(u, unit_status::READY_TO_ATTACK, ready_to_attack);
        self.u_set_status_flag_to(u, unit_status::FLAG_8, flag_8);
    }

    pub(crate) fn order_InterceptorAttack(&mut self, u: UnitId) {
        if !self.unit_is_fighter(self.units[u].unit_type) {
            panic!("order_InterceptorAttack: unit is not a fighter");
        }
        let parent = self.units[u].fighter_parent;
        if parent.is_some()
            && self.units[u].shield_points
                < Fp8::integer(self.ut(self.units[u].unit_type).shield_points).div_int(4)
        {
            self.set_unit_order(u, OrderId::InterceptorReturn);
            return;
        }
        let mut target = self.units[u].order_target.unit;
        if target.is_none() || self.u_invincible(target) {
            if !self.unit_autoattack(u) {
                self.set_unit_order(u, OrderId::InterceptorReturn);
                return;
            }
            target = self.units[u].order_target.unit;
        }
        self.units[u].order_target.pos = self.sprites[self.units[target].sprite].position;
        if parent.is_some() {
            let range = 32 * (self.unit_target_acquisition_range(parent) + 2);
            if !self.unit_target_in_range(
                parent,
                target,
                range
                    + self
                        .unit_target_movement_range(FlingyId::Unit(parent), FlingyId::Unit(target)),
            ) {
                self.set_unit_order(u, OrderId::InterceptorReturn);
                return;
            }
        }

        fn set_interceptor_move_target(s: &mut Sim, u: UnitId, mult: i32) {
            let x = s.lcg_rand_range(11, -127, 128) * mult;
            let y = s.lcg_rand_range(11, -127, 128) * mult;
            let mut pos = s.units[u].order_target.pos + Xy::new(x, y);
            let dims = s.ut(s.units[u].unit_type).dimensions;
            if pos.x < dims.from.x || pos.x >= s.map_width as i32 - dims.to.x {
                pos.x = s.units[u].order_target.pos.x - x;
            }
            if pos.y < dims.from.y || pos.y >= s.map_height as i32 - dims.to.y {
                pos.y = s.units[u].order_target.pos.y - y;
            }
            pos = s.restrict_move_target_to_valid_bounds(s.units[u].unit_type, pos);
            s.set_unit_move_target(u, pos);
            s.set_next_target_waypoint(FlingyId::Unit(u), pos);
        }

        if self.units[u].order_state == 0 {
            if parent.is_none() {
                self.kill_unit(u);
                return;
            }
            self.play_sound(616, None, u, false);
            set_interceptor_move_target(self, u, 3);
            self.units[u].main_order_timer = 15;
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            if self.units[u].main_order_timer == 0 {
                let s = self.units[u].sprite;
                self.sprites[s].elevation_level += 2;
                self.units[u].order_state = 3;
            }
        }
        if self.units[u].order_state == 3 {
            if self.unit_target_in_weapon_movement_range(u, target) {
                self.attack_unit_fire_weapon(u);
            }
            if self.unit_target_in_range(
                u,
                target,
                50 + self.unit_target_movement_range(FlingyId::Unit(u), FlingyId::Unit(target)),
            ) {
                set_interceptor_move_target(self, u, 1);
                self.units[u].order_state = 4;
            } else {
                self.set_unit_move_target(u, self.units[u].order_target.pos);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            }
        } else if self.units[u].order_state == 4 {
            if self
                .xy_fp8_length(
                    self.to_xy_fp8(self.units[u].move_target.pos) - self.units[u].exact_position,
                )
                .integer_part()
                <= 50
            {
                set_interceptor_move_target(self, u, 2);
                self.units[u].order_state = 5;
            }
        } else if self.units[u].order_state == 5 {
            if self
                .xy_fp8_length(
                    self.to_xy_fp8(self.units[u].move_target.pos) - self.units[u].exact_position,
                )
                .integer_part()
                <= 50
            {
                self.set_unit_move_target(u, self.units[u].order_target.pos);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
                self.units[u].order_state = 3;
            }
        }
    }

    pub(crate) fn order_InterceptorReturn(&mut self, u: UnitId) {
        if !self.unit_is_fighter(self.units[u].unit_type) {
            panic!("order_InterceptorReturn: unit is not a fighter");
        }
        let parent = self.units[u].fighter_parent;
        if parent.is_none() {
            self.kill_unit(u);
            return;
        }
        if self.units[u].order_state == 0 {
            if self
                .xy_fp8_length(
                    self.to_xy_fp8(self.sprites[self.units[parent].sprite].position)
                        - self.units[u].exact_position,
                )
                .integer_part()
                <= 60
            {
                self.units[u].order_state = 1;
                if self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossInterceptor) {
                    let s = self.units[u].sprite;
                    self.sprites[s].elevation_level =
                        self.sprites[self.units[parent].sprite].elevation_level - 2;
                }
            }
        }
        if self
            .xy_fp8_length(
                self.to_xy_fp8(self.sprites[self.units[parent].sprite].position)
                    - self.units[u].exact_position,
            )
            .integer_part()
            <= 10
        {
            if self.unit_is_carrier(self.units[parent].unit_type) {
                self.carrier_outside_units[parent.idx()].remove(&mut self.fighter_links, u);
                self.units[parent].carrier_outside_count -= 1;
                self.carrier_inside_units[parent.idx()].push_front(&mut self.fighter_links, u);
                self.units[parent].carrier_inside_count += 1;
            } else if self.unit_is_reaver(self.units[parent].unit_type) {
                self.carrier_outside_units[parent.idx()].remove(&mut self.fighter_links, u);
                self.units[parent].carrier_outside_count -= 1;
                self.carrier_inside_units[parent.idx()].push_front(&mut self.fighter_links, u);
                self.units[parent].carrier_inside_count += 1;
            }
            self.units[u].fighter_is_outside = false;
            self.hide_unit(u, true);
            self.set_unit_order(u, OrderId::Nothing);
        } else {
            self.set_unit_move_target(u, self.sprites[self.units[parent].sprite].position);
            self.set_next_target_waypoint(
                FlingyId::Unit(u),
                self.sprites[self.units[parent].sprite].position,
            );
        }
    }

    pub(crate) fn order_Reaver(&mut self, u: UnitId) {
        if !self.unit_is_reaver(self.units[u].unit_type) {
            panic!("order_Reaver: unit is not a reaver");
        }
        let range = 32 * self.unit_target_acquisition_range(u);
        if self.carrier_reaver_attack(u, range, range * 2) {
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            // direction_index returns size_t in C++, so this difference wraps instead of going negative.
            let waypoint_direction = self.xy_direction(
                self.units[u].next_target_waypoint - self.sprites[self.units[u].sprite].position,
            );
            if self
                .direction_index(self.units[u].heading)
                .wrapping_sub(self.direction_index(waypoint_direction))
                <= 1
            {
                if !self.u_cannot_attack(u) && self.units[u].carrier_outside_count == 0 {
                    let fighter = self.release_fighter(u);
                    if fighter.is_some() {
                        self.set_unit_order_on_unit(
                            fighter,
                            self.ut(self.units[fighter].unit_type).attack_unit,
                            self.units[u].order_target.unit,
                        );
                        self.units[u].main_order_timer = 60;
                    }
                }
            } else {
                self.units[u].order_process_timer = 0;
            }
        }
    }

    pub(crate) fn order_ReaverAttack(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none() {
            self.order_done(u, OrderTarget::default());
            return;
        }
        if !self.unit_can_attack_target(u, target) {
            self.set_unit_order_at(u, OrderId::Move, self.units[u].order_target.pos);
            return;
        }
        let ready_to_attack = self.u_ready_to_attack(u);
        let flag_8 = self.u_status_flag(u, unit_status::FLAG_8);
        self.queue_order_front(
            u,
            OrderId::ReaverFight,
            OrderTarget {
                unit: target,
                ..OrderTarget::default()
            },
        );
        self.activate_next_order(u);
        self.u_set_status_flag_to(u, unit_status::READY_TO_ATTACK, ready_to_attack);
        self.u_set_status_flag_to(u, unit_status::FLAG_8, flag_8);
    }

    pub(crate) fn order_ScarabAttack(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if self.units[u].order_state == 0 {
            self.set_remove_timer(u, 90);
            self.u_set_status_flag(u, unit_status::NO_COLLIDE);
            self.units[u].main_order_timer = 7;
            if target.is_some() {
                self.move_to_target(u, target);
            } else {
                self.set_unit_move_target(u, self.units[u].order_target.pos);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            }
            self.units[u].order_state = 2;
        } else if self.units[u].order_state == 2 || self.units[u].order_state == 3 {
            if self.units[u].order_state == 2 {
                if self.units[u].main_order_timer == 0 {
                    self.u_unset_status_flag(u, unit_status::NO_COLLIDE);
                    self.units[u].order_state = 3;
                }
            }
            let is_at_target;
            if target.is_some() {
                if self.unit_target_in_range(u, target, 256)
                    && self.u_movement_flag(FlingyId::Unit(target), 2)
                {
                    self.crappy_move_to_target(u, target);
                } else {
                    self.try_follow_unit(u, target);
                }
                let Some(w) = self.ut(self.units[u].unit_type).ground_weapon else {
                    panic!("order_ScarabAttack: no ground weapon");
                };
                is_at_target =
                    self.unit_target_in_range(u, target, self.wt(w).inner_splash_radius / 2);
            } else {
                is_at_target = self.unit_is_at_move_target(FlingyId::Unit(u));
            }
            if is_at_target {
                self.units[u].order_target.pos = self.sprites[self.units[u].sprite].position;
                self.sprite_run_anim(self.units[u].sprite, Anim::SpecialState1);
                self.units[u].order_state = 6;
            }
        } else if self.units[u].order_state == 6 {
            if self.units[u].order_signal & 1 != 0 {
                self.u_set_status_flag(u, unit_status::LIFETIME_EXPIRED);
                self.kill_unit(u);
            }
        }
    }

    pub(crate) fn order_ReaverStop(&mut self, u: UnitId) {
        if !self.unit_is_reaver(self.units[u].unit_type) {
            panic!("order_ReaverStop: unit is not a reaver");
        }
        self.stop_unit(u);
        self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
        let mut it = self.carrier_outside_units[u.idx()].first;
        while it.is_some() {
            let n = it;
            self.set_unit_order(n, OrderId::SelfDestructing);
            it = self.fighter_links[n].next;
        }
        self.set_unit_order_on_unit(u, OrderId::Reaver, self.units[u].order_target.unit);
    }

    pub(crate) fn unit_spider_mine_count(&self, u: UnitId) -> usize {
        if !self.unit_is_vulture(self.units[u].unit_type) {
            return 0;
        }
        self.units[u].vulture_spider_mine_count
    }

    pub(crate) fn auto_attack_target(&mut self, u: UnitId, target: UnitId) {
        let mut target = target;
        if self.unit_is(self.units[target].unit_type, UnitTypeId::ProtossInterceptor) {
            if self.units[target].fighter_parent.is_some() {
                target = self.units[target].fighter_parent;
            }
        }
        let attack_unit = self.ut(self.units[u].unit_type).attack_unit;
        self.set_unit_order_on_unit(u, attack_unit, target);
        self.u_set_status_flag(u, unit_status::READY_TO_ATTACK);
        let subunit = self.units[u].subunit;
        if subunit.is_some() {
            if self.ut_turret(self.units[subunit].unit_type) {
                let subunit_attack_unit = self.ut(self.units[subunit].unit_type).attack_unit;
                self.set_unit_order_on_unit(subunit, subunit_attack_unit, target);
            }
            self.u_set_status_flag(subunit, unit_status::READY_TO_ATTACK);
        }
    }

    pub(crate) fn attack_move_movement(&mut self, u: UnitId, stop_before_attacking: bool) -> bool {
        if self.units[u].order_state == 0 {
            let pos = self.units[u].order_target.pos;
            self.set_unit_move_target(u, pos);
            let pos = self.units[u].order_target.pos;
            self.set_next_target_waypoint(FlingyId::Unit(u), pos);
            self.units[u].order_state = 1;
        }
        let target = self.units[u].auto_target_unit;
        if target.is_some()
            && self.unit_target_is_enemy(u, target)
            && !self.us_hidden(ThingyRef::Unit(target))
            && !self.u_invincible(target)
            && !self.unit_target_is_undetected(u, target)
        {
            self.units[u].auto_target_unit = UnitId::NONE;
            if stop_before_attacking {
                self.stop_unit(u);
            }
            let order_type = self.units[u].order_type;
            let order_target = OrderTarget {
                position: self.units[u].order_target.pos,
                unit: self.units[u].order_target.unit,
                unit_type: None,
            };
            self.queue_order_front(u, order_type, order_target);
            let attack_unit = self.ut(self.units[u].unit_type).attack_unit;
            let attack_target = OrderTarget {
                position: self.sprites[self.units[target].sprite].position,
                unit: target,
                unit_type: None,
            };
            self.queue_order_front(u, attack_unit, attack_target);
            self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
            self.order_done(u, OrderTarget::default());
            self.u_set_status_flag(u, unit_status::READY_TO_ATTACK);
            if self.units[u].subunit.is_some() {
                self.u_set_status_flag(self.units[u].subunit, unit_status::READY_TO_ATTACK);
            }
            return false;
        }
        true
    }

    pub(crate) fn attack_move_acquire_target(&mut self, u: UnitId, stop_before_attacking: bool) {
        if self.unit_target_acquisition_range(u) == 0 {
            return;
        }
        let target = self.find_acquire_target(u);
        if target.is_some() {
            if stop_before_attacking {
                self.stop_unit(u);
            }
            let order_type = self.units[u].order_type;
            let order_target = OrderTarget {
                position: self.units[u].order_target.pos,
                unit: self.units[u].order_target.unit,
                unit_type: None,
            };
            self.queue_order_front(u, order_type, order_target);
            let attack_unit = self.ut(self.units[u].unit_type).attack_unit;
            let attack_target = OrderTarget {
                position: self.sprites[self.units[target].sprite].position,
                unit: target,
                unit_type: None,
            };
            self.queue_order_front(u, attack_unit, attack_target);
            self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
            self.order_done(u, OrderTarget::default());
            self.u_set_status_flag(u, unit_status::READY_TO_ATTACK);
            if self.units[u].subunit.is_some() {
                self.u_set_status_flag(self.units[u].subunit, unit_status::READY_TO_ATTACK);
            }
        }
    }

    pub(crate) fn attack_unit_reacquire_target(&mut self, u: UnitId) {
        if !self.u_ready_to_attack(u) {
            return;
        }
        let mut target = self.units[u].order_target.unit;
        let mut target_priority = i32::MAX;
        if target.is_some() {
            if self.unit_can_attack_target(u, target) {
                target_priority = self.unit_target_attack_priority(u, target);
                if target_priority == 0 {
                    if self.unit_target_in_weapon_movement_range(u, target) {
                        return;
                    }
                    target_priority = 1;
                }
            } else {
                target = UnitId::NONE;
            }
        }
        let auto_target = self.units[u].auto_target_unit;
        if auto_target.is_some() {
            if self.unit_can_attack_target(u, auto_target)
                && self.unit_target_is_enemy(u, auto_target)
            {
                let mut auto_target_priority = self.unit_target_attack_priority(u, auto_target);
                if auto_target_priority == 0 {
                    if !self.unit_target_in_weapon_movement_range(u, auto_target) {
                        auto_target_priority = 1;
                    }
                }
                if auto_target_priority < target_priority {
                    target_priority = auto_target_priority;
                    target = auto_target;
                }
            } else {
                self.units[u].auto_target_unit = UnitId::NONE;
            }
        }
        if target.is_none() || target_priority != 0 {
            let new_target = self.find_acquire_target(u);
            if new_target.is_some()
                && self.unit_target_attack_priority(u, new_target) < target_priority
            {
                target = new_target;
            }
        }
        if target.is_none() || self.unit_can_attack_target(u, target) {
            self.units[u].order_target.unit = target;
            let subunit = self.units[u].subunit;
            if subunit.is_some() {
                if self.units[subunit].order_type
                    == self.ut(self.units[subunit].unit_type).attack_unit
                    || self.units[subunit].order_type == OrderId::HoldPosition
                {
                    self.units[subunit].order_target.unit = target;
                }
            }
        }
    }

    pub(crate) fn attack_unit_move_in_range(&mut self, u: UnitId) -> bool {
        let target = self.units[u].order_target.unit;
        if !self.unit_can_attack_target(u, target) {
            if target.is_none() || self.u_ready_to_attack(u) {
                self.stop_unit(u);
                self.order_done(u, OrderTarget::default());
            } else {
                let move_order = OrderTarget {
                    position: self.sprites[self.units[target].sprite].position,
                    unit: UnitId::NONE,
                    unit_type: None,
                };
                self.queue_order_front(u, OrderId::Move, move_order);
                self.order_done(u, OrderTarget::default());
            }
            return false;
        }
        let target_pos = self.sprites[self.units[target].sprite].position;
        self.units[u].order_target.pos = target_pos;
        self.set_next_target_waypoint(FlingyId::Unit(u), target_pos);
        if self.units[u].order_state == 0 {
            if target.is_some() && !self.unit_target_in_weapon_movement_range(u, target) {
                self.move_to_target(u, target);
            }
            self.units[u].order_state = 1;
            true
        } else {
            if self.unit_target_out_of_max_range(u, target) {
                if (self.unit_is_at_move_target(FlingyId::Unit(u)) && self.u_immovable(u))
                    || (self.u_ready_to_attack(u)
                        && !self.u_status_flag(u, unit_status::FLAG_8)
                        && !self.u_flying(u)
                        && self.u_flying(self.units[u].order_target.unit))
                {
                    self.stop_unit(u);
                    let move_target_pos = self.units[u].move_target.pos;
                    self.set_next_target_waypoint(FlingyId::Unit(u), move_target_pos);
                    self.order_done(u, OrderTarget::default());
                    return false;
                }
                let ground_weapon = self.ut(self.units[u].unit_type).ground_weapon;
                if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergScourge)
                    || ground_weapon.is_some_and(|w| self.wt(w).flingy == FlingyTypeId(0))
                {
                    self.follow_ahead_of_unit(u, target);
                } else {
                    self.try_follow_unit(u, target);
                }
                false
            } else {
                if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergScourge) {
                    self.follow_ahead_of_unit(u, target);
                } else {
                    self.stop_unit(u);
                }
                true
            }
        }
    }

    pub(crate) fn unit_can_fire_weapon(&mut self, u: UnitId, weapon: WeaponTypeId) -> bool {
        if self.u_movement_flag(FlingyId::Unit(u), 8) {
            return false;
        }
        let target = self.units[u].order_target.unit;
        let distance;
        if target.is_some() {
            distance = self.units_distance(self.unit_main_unit(u), target);
        } else {
            distance =
                self.unit_distance_to(self.unit_main_unit(u), self.units[u].order_target.pos);
        }
        if self.wt(weapon).min_range != 0 && distance < self.wt(weapon).min_range {
            return false;
        }
        if distance > self.weapon_max_range(u, weapon) {
            return false;
        }
        if self.units[u].pathing_flags & 2 != 0 {
            return false;
        }
        if self.units[u].position != self.units[u].next_target_waypoint {
            let dir = self.xy_direction(
                self.units[u].next_target_waypoint - self.sprites[self.units[u].sprite].position,
            );
            if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker) {
                self.units[u].heading = dir;
            } else if Fp8((dir - self.units[u].heading).0 as i32).abs()
                > self.wt(weapon).attack_angle
            {
                self.units[u].order_process_timer = 0;
                return false;
            }
        }
        true
    }

    pub(crate) fn attack_unit_fire_weapon(&mut self, u: UnitId) {
        self.prev_bullet_source_unit = UnitId::NONE;
        if self.u_cannot_attack(u) {
            return;
        }
        let target = self.units[u].order_target.unit;
        let weapon;
        let mut cooldown;
        let anim;
        if target.is_some() && self.u_flying(target) {
            weapon = self.unit_air_weapon(u);
            cooldown = self.units[u].air_weapon_cooldown;
            anim = Anim::AirAttkRpt;
        } else {
            weapon = self.unit_ground_weapon(u);
            cooldown = self.units[u].ground_weapon_cooldown;
            anim = Anim::GndAttkRpt;
        }
        let Some(weapon) = weapon else {
            return;
        };
        if cooldown != 0 {
            if self.units[u].order_process_timer > cooldown - 1 {
                self.units[u].order_process_timer = cooldown - 1;
            }
            return;
        }
        if !self.unit_can_fire_weapon(u, weapon) {
            return;
        }
        self.u_set_movement_flag(FlingyId::Unit(u), 8);
        cooldown = self.get_modified_weapon_cooldown(u, weapon) + (self.lcg_rand(12) & 3) - 1;
        self.units[u].ground_weapon_cooldown = cooldown;
        self.units[u].air_weapon_cooldown = cooldown;
        self.sprite_run_anim(self.units[u].sprite, anim);
    }

    pub(crate) fn kill_interceptors(&mut self, u: UnitId) {
        if !self.unit_is_carrier(self.units[u].unit_type) {
            return;
        }
        let mut it = self.carrier_inside_units[u.idx()].first;
        while it.is_some() {
            let n = it;
            it = self.fighter_links[n].next;
            self.kill_unit(n);
        }
        let mut it = self.carrier_outside_units[u.idx()].first;
        while it.is_some() {
            let n = it;
            it = self.fighter_links[n].next;
            self.units[n].fighter_parent = UnitId::NONE;
            let timer = self.lcg_rand_range(39, 15, 45);
            self.set_remove_timer(n, timer);
            self.carrier_outside_units[u.idx()].remove(&mut self.fighter_links, n);
            self.units[u].carrier_outside_count =
                self.units[u].carrier_outside_count.wrapping_sub(1);
            self.fighter_links[n] = Link::default();
        }
    }

    pub(crate) fn unit_interceptor_count(&self, u: UnitId) -> usize {
        if !self.unit_is_carrier(self.units[u].unit_type) {
            return 0;
        }
        self.units[u].carrier_inside_count + self.units[u].carrier_outside_count
    }

    pub(crate) fn unit_scarab_count(&self, u: UnitId) -> usize {
        if !self.unit_is_reaver(self.units[u].unit_type) {
            return 0;
        }
        self.units[u].carrier_inside_count
    }

    pub(crate) fn unit_max_interceptor_count(&self, u: UnitId) -> usize {
        if !self.unit_is_carrier(self.units[u].unit_type) {
            return 0;
        }
        if self.ut_hero(self.units[u].unit_type) {
            return 8;
        }
        if self.player_has_upgrade(self.units[u].owner, UpgradeTypeId::CarrierCapacity) {
            8
        } else {
            4
        }
    }

    pub(crate) fn unit_max_scarab_count(&self, u: UnitId) -> usize {
        if !self.unit_is_reaver(self.units[u].unit_type) {
            return 0;
        }
        if self.ut_hero(self.units[u].unit_type) {
            return 10;
        }
        if self.player_has_upgrade(self.units[u].owner, UpgradeTypeId::ReaverCapacity) {
            10
        } else {
            5
        }
    }

    pub(crate) fn unit_queued_fighter_units(&self, u: UnitId) -> usize {
        let mut r: usize = 0;
        for ut in self.units[u].build_queue.iter() {
            if self.unit_is_fighter(*ut) {
                r += 1;
            }
        }
        r
    }
}
