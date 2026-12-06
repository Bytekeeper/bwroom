use crate::arena::*;
use crate::state::*;
use crate::tables::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Rect, Xy, XyFp8};

#[derive(Clone, Copy, Debug, Default)]
pub struct ExecuteMovementStruct {
    pub refresh_vision: bool,
    pub starting_movement: bool,
    pub stopping_movement: bool,
    pub speed: Fp8,
    pub position: Xy,
    pub exact_position: XyFp8,
    pub pre_movement_flags: i32,
    pub post_movement_flags: i32,
}

impl Sim {
    pub(crate) fn update_unit_movement(&mut self, u: UnitId) {
        let prev_velocity_direction = self.units[u].next_velocity_direction;
        let refresh_vision = self.execute_movement(u);
        if refresh_vision {
            self.refresh_unit_vision(u);
        }

        if self.u_completed(u)
            && self.units[u].subunit.is_some()
            && !self.ut_turret(self.units[u].unit_type)
        {
            let turn = self.units[u].next_velocity_direction - prev_velocity_direction;
            self.turn_turret(self.units[u].subunit, turn);
            let sub = self.units[u].subunit;
            let exact_position = self.units[u].exact_position;
            self.units[sub].exact_position = exact_position;
            let position = self.to_xy(exact_position);
            self.units[sub].position = position;
            self.move_sprite(self.units[sub].sprite, position);
            let offset = self.get_image_lo_offset(
                self.sprites[self.units[u].sprite].main_image,
                2,
                0,
                false,
            );
            let sub_main_image = self.sprites[self.units[sub].sprite].main_image;
            self.set_image_offset(sub_main_image, offset);
            let prev_iscript_unit = self.iscript_unit;
            self.iscript_unit = self.units[u].subunit;
            if !self.u_movement_flag(FlingyId::Unit(u), 2) {
                let sub = self.units[u].subunit;
                if self.u_status_flag(sub, unit_status::TURRET_WALKING) {
                    self.u_unset_status_flag(sub, unit_status::TURRET_WALKING);
                    if self.u_can_move(u) && !self.u_movement_flag(FlingyId::Unit(sub), 8) {
                        self.sprite_run_anim(self.units[sub].sprite, Anim::WalkingToIdle);
                    }
                }
            } else {
                let sub = self.units[u].subunit;
                if !self.u_status_flag(sub, unit_status::TURRET_WALKING) {
                    self.u_set_status_flag(sub, unit_status::TURRET_WALKING);
                    if self.u_can_move(u) && !self.u_movement_flag(FlingyId::Unit(sub), 8) {
                        self.sprite_run_anim(self.units[sub].sprite, Anim::Walking);
                    }
                }
            }
            self.update_unit_movement(self.units[u].subunit);
            self.iscript_unit = prev_iscript_unit;
        }
    }

    // `ufp8` keeps its raw value in 64 bits in the x86-64 build, so the arithmetic below uses u64
    // and only narrows to 32 bits when it turns signed again.
    pub(crate) fn get_modified_unit_speed(&self, u: UnitId, base_speed: Fp8) -> Fp8 {
        let mut speed = base_speed.0 as i64 as u64;
        let mut m = 0;
        if self.units[u].stim_timer != 0 {
            m += 1;
        }
        if self.u_speed_upgrade(u) {
            m += 1;
        }
        if self.units[u].ensnare_timer != 0 {
            m -= 1;
        }
        if m < 0 {
            speed /= 2;
        }
        if m > 0 {
            if self.unit_is_scout(self.units[u].unit_type) {
                speed = (6u64 << 8) + ((1u64 << 8) - (1u64 << 8) / 3);
            } else {
                speed = speed.wrapping_add(speed / 2);
                let min_speed: u64 = (3u64 << 8) + (1u64 << 8) / 3;
                if speed < min_speed {
                    speed = min_speed;
                }
            }
        }
        Fp8(speed as i32)
    }

    pub(crate) fn get_modified_unit_acceleration(&self, u: UnitId, base_acceleration: Fp8) -> Fp8 {
        let mut acceleration = base_acceleration.0 as i64 as u64;
        let mut m = 0;
        if self.units[u].stim_timer != 0 {
            m += 1;
        }
        if self.u_speed_upgrade(u) {
            m += 1;
        }
        if self.units[u].ensnare_timer != 0 {
            m -= 1;
        }
        if m < 0 {
            acceleration = acceleration.wrapping_sub(acceleration / 4);
        }
        if m > 0 {
            acceleration = acceleration.wrapping_mul(2);
        }
        Fp8(acceleration as i32)
    }

    pub(crate) fn get_modified_unit_turn_rate(&self, u: UnitId, base_turn_rate: Fp8) -> Fp8 {
        let mut turn_rate = base_turn_rate.0 as i64 as u64;
        let mut m = 0;
        if self.units[u].stim_timer != 0 {
            m += 1;
        }
        if self.u_speed_upgrade(u) {
            m += 1;
        }
        if self.units[u].ensnare_timer != 0 {
            m -= 1;
        }
        if m < 0 {
            turn_rate = turn_rate.wrapping_sub(turn_rate / 4);
        }
        if m > 0 {
            turn_rate = turn_rate.wrapping_mul(2);
        }
        Fp8(turn_rate as i32)
    }

    pub(crate) fn unit_halt_distance(&self, u: FlingyId) -> Fp8 {
        let fl = self.fl(u);
        let speed = fl.next_speed.0 as i64 as u64;
        if speed == 0 {
            return Fp8(0);
        }
        if fl.flingy_movement_type != 0 {
            return Fp8(0);
        }
        let flingy_type = self.flingyt(fl.flingy_type);
        if speed == flingy_type.top_speed.0 as i64 as u64
            && fl.flingy_acceleration == flingy_type.acceleration
        {
            flingy_type.halt_distance
        } else {
            let acceleration = fl.flingy_acceleration.0 as i64 as u64;
            Fp8((speed.wrapping_mul(speed) / acceleration / 2) as i32)
        }
    }

    pub(crate) fn set_unit_immovable(&mut self, u: UnitId) {
        let f = FlingyId::Unit(u);
        self.set_next_speed(f, Fp8(0));
        self.stop_unit(u);
        let pos = self.sprites[self.units[u].sprite].position;
        self.set_unit_move_target(u, pos);
        self.u_set_status_flag(u, unit_status::IMMOVABLE);
        self.units[u].user_action_flags &= !2;
    }

    pub(crate) fn update_unit_pathing_collision(&mut self, u: UnitId) {
        if !self.units[u].movement_flags & 2 != 0 {
            return;
        }
        if self.units[u].pathing_collision_counter <= 2 {
            return;
        }
        if self.u_order_not_interruptible(u) {
            return;
        }
        if self.u_iscript_nobrk(u) {
            return;
        }
        self.units[u].movement_flags &= !2;
        let sprite = self.units[u].sprite;
        self.sprite_run_anim(sprite, Anim::WalkingToIdle);
    }

    pub(crate) fn set_flingy_move_target(
        &mut self,
        u: FlingyId,
        target_pos: Xy,
        target_unit: UnitId,
    ) {
        if self.fl(u).move_target.pos == target_pos
            && (target_unit.is_none() || self.fl(u).move_target.unit == target_unit)
        {
            return;
        }
        self.fl_mut(u).move_target.pos = target_pos;
        self.fl_mut(u).move_target.unit = target_unit;
        self.fl_mut(u).next_movement_waypoint = target_pos;
        self.u_unset_movement_flag(u, 4);
        self.u_set_movement_flag(u, 1);
    }

    pub(crate) fn set_unit_move_target(&mut self, u: UnitId, mut move_target: Xy) {
        if self.units[u].move_target.pos == move_target {
            return;
        }
        let path = self.units[u].path;
        if path.is_some() {
            self.paths[path].state_flags |= 1;
        }
        move_target =
            self.restrict_move_target_to_valid_bounds(self.units[u].unit_type, move_target);
        self.set_flingy_move_target(FlingyId::Unit(u), move_target, UnitId::NONE);
        if self.u_immovable(u) {
            self.u_unset_status_flag(u, unit_status::IMMOVABLE);
        }
        self.units[u].move_target_timer = 15;
        let queue = self.unit_order_queue[u.idx()];
        if !queue.is_empty() && !self.ordert(self.orders[queue.first].order_type).unk7 {
            self.u_set_movement_flag(FlingyId::Unit(u), 0x20);
        } else {
            self.u_unset_movement_flag(FlingyId::Unit(u), 0x20);
        }
    }

    pub(crate) fn set_unit_move_target_unit(&mut self, u: UnitId, target: UnitId) {
        let target_pos = self.sprites[self.units[target].sprite].position;
        if self.units[u].move_target.pos == target_pos && self.units[u].move_target.unit == target {
            return;
        }
        let path = self.units[u].path;
        if path.is_some() {
            self.paths[path].state_flags |= 1;
        }
        self.set_flingy_move_target(FlingyId::Unit(u), target_pos, target);
        if self.u_immovable(u) {
            self.u_unset_status_flag(u, unit_status::IMMOVABLE);
        }
        self.units[u].move_target_timer = 15;
        let queue = self.unit_order_queue[u.idx()];
        if !queue.is_empty() && !self.ordert(self.orders[queue.first].order_type).unk7 {
            self.u_set_movement_flag(FlingyId::Unit(u), 0x20);
        } else {
            self.u_unset_movement_flag(FlingyId::Unit(u), 0x20);
        }
    }

    pub(crate) fn set_current_velocity_direction(
        &mut self,
        u: FlingyId,
        current_velocity_direction: Direction,
    ) {
        if self.fl(u).current_velocity_direction == current_velocity_direction {
            return;
        }
        self.fl_mut(u).current_velocity_direction = current_velocity_direction;
        let d = DIRECTION_TABLE[self.direction_index(current_velocity_direction)];
        let length = self.fl(u).current_speed;
        self.fl_mut(u).velocity = XyFp8::new(d.x.mul(length), d.y.mul(length));
    }

    pub(crate) fn set_current_speed(&mut self, u: FlingyId, current_speed: Fp8) {
        if self.fl(u).current_speed == current_speed {
            return;
        }
        self.fl_mut(u).current_speed = current_speed;
        let d = DIRECTION_TABLE[self.direction_index(self.fl(u).current_velocity_direction)];
        let length = self.fl(u).current_speed;
        self.fl_mut(u).velocity = XyFp8::new(d.x.mul(length), d.y.mul(length));
    }

    pub(crate) fn set_next_speed(&mut self, u: FlingyId, next_speed: Fp8) {
        self.fl_mut(u).next_speed = next_speed;
        self.set_current_speed(u, next_speed);
    }

    pub(crate) fn unit_turn_rate(&self, u: FlingyId, desired_turn: Direction) -> Direction {
        let mut uturn_rate = self.fl(u).flingy_turn_rate.0 as u32;
        if self.fl(u).flingy_movement_type != 2 {
            uturn_rate /= 2;
        }
        let turn_rate = Fp8(uturn_rate as i32);
        let mut turn = Fp8(desired_turn.0 as i32);
        if turn > turn_rate {
            turn = turn_rate;
        } else if turn < -turn_rate {
            turn = -turn_rate;
        }
        Direction(turn.0 as i8)
    }

    pub(crate) fn set_desired_velocity_direction(
        &mut self,
        u: FlingyId,
        desired_velocity_direction: Direction,
    ) {
        self.fl_mut(u).desired_velocity_direction = desired_velocity_direction;
        let next_velocity_direction = self.fl(u).next_velocity_direction;
        if next_velocity_direction != desired_velocity_direction {
            let turn = self.unit_turn_rate(u, desired_velocity_direction - next_velocity_direction);
            self.set_current_velocity_direction(u, next_velocity_direction + turn);
        } else {
            self.set_current_velocity_direction(u, desired_velocity_direction);
        }
    }

    pub(crate) fn update_current_velocity_direction_towards_waypoint(&mut self, u: FlingyId) {
        let position = self.fl(u).position;
        let next_movement_waypoint = self.fl(u).next_movement_waypoint;
        let next_target_waypoint = self.fl(u).next_target_waypoint;
        if position != next_movement_waypoint {
            let d = self.xy_direction(next_movement_waypoint - position);
            self.set_desired_velocity_direction(u, d);
        } else {
            if position != next_target_waypoint {
                let d = self.xy_direction(next_target_waypoint - position);
                self.set_desired_velocity_direction(u, d);
            } else {
                let heading = self.fl(u).heading;
                self.set_desired_velocity_direction(u, heading);
            }
        }
    }

    pub(crate) fn update_unit_heading(&mut self, u: FlingyId, velocity_direction: Direction) {
        self.fl_mut(u).next_velocity_direction = velocity_direction;
        if !self.u_movement_flag(u, 2) || self.u_movement_flag(u, 1) {
            let mut turn = self.fl(u).desired_velocity_direction - self.fl(u).heading;
            let turn_rate = self.fl(u).flingy_turn_rate;
            if turn > Direction(turn_rate.0 as i8) {
                turn = Direction(turn_rate.0 as i8);
            } else if turn < Direction((-turn_rate).0 as i8) {
                turn = -Direction(turn_rate.0 as i8);
            }
            let new_heading = self.fl(u).heading + turn;
            self.fl_mut(u).heading = new_heading;
            let flingy_type = self.fl(u).flingy_type;
            if flingy_type >= FlingyTypeId(0x8d) && flingy_type <= FlingyTypeId(0xab) {
                self.fl_mut(u).flingy_turn_rate += Fp8(1);
            } else if flingy_type >= FlingyTypeId(0xc9) && flingy_type <= FlingyTypeId(0xce) {
                self.fl_mut(u).flingy_turn_rate += Fp8(1);
            }
            if velocity_direction == self.fl(u).desired_velocity_direction {
                if self.fl(u).heading == self.fl(u).desired_velocity_direction {
                    self.u_unset_movement_flag(u, 1);
                }
            }
        }
        let heading = self.fl(u).heading;
        let mut it = self.sprites[self.fl(u).sprite].images.first;
        while it.is_some() {
            let image = it;
            self.set_image_heading(image, heading);
            it = self.image_links[image].next;
        }
    }

    pub(crate) fn update_current_speed_towards_waypoint(&mut self, u: FlingyId) {
        if self.fl(u).flingy_movement_type == 0 {
            if self.unit_is_at_move_target(u) {
                if self.fl(u).next_speed < Fp8(192) {
                    if !self.u_movement_flag(u, 0x20) && !self.u_movement_flag(u, 0x10) {
                        self.u_unset_movement_flag(u, 4);
                        self.set_current_speed(u, Fp8(0));
                        return;
                    }
                }
            }
        } else if self.fl(u).flingy_movement_type == 1 {
            if self.unit_is_at_move_target(u) {
                self.u_unset_movement_flag(u, 4);
                self.set_current_speed(u, Fp8(0));
                return;
            }
        } else if self.fl(u).flingy_movement_type == 2 {
            if self.unit_is_at_move_target(u) {
                self.u_unset_movement_flag(u, 4);
                self.set_current_speed(u, Fp8(0));
            } else {
                if !self.u_movement_flag(u, 1) {
                    let next_speed = self.fl(u).next_speed;
                    self.set_current_speed(u, next_speed);
                } else {
                    let heading_error =
                        Fp8((self.fl(u).heading - self.fl(u).desired_velocity_direction).0 as i32)
                            .abs();
                    if heading_error >= Fp8(32) {
                        if self.u_movement_flag(u, 2) {
                            self.u_unset_movement_flag(u, 2);
                            self.u_unset_movement_flag(u, 4);
                            self.set_current_speed(u, Fp8(0));
                        }
                    } else {
                        let next_speed = self.fl(u).next_speed;
                        self.set_current_speed(u, next_speed);
                    }
                }
            }
            return;
        }
        let next_speed = self.fl(u).next_speed;
        self.set_current_speed(u, next_speed);
        let d = self.xy_length(self.fl(u).next_movement_waypoint - self.fl(u).position);
        let mut accelerate = false;
        if self.fl(u).current_velocity_direction == self.fl(u).desired_velocity_direction {
            accelerate = true;
        } else if d >= 32 {
            accelerate = true;
        } else {
            let turn_rate = self.fl(u).flingy_turn_rate;
            let diff = Fp8((self.fl(u).desired_velocity_direction
                - self.fl(u).current_velocity_direction)
                .0 as i32)
            .abs();

            let val = Fp8::divide_multiply(
                diff.mul_int(2) + turn_rate - Fp8(1),
                turn_rate,
                self.fl(u).next_speed,
            )
            .integer_part() as u32;
            if val.wrapping_mul(3) / 2 <= d as u32 {
                accelerate = true;
            }
        }
        if accelerate {
            if self.fl(u).flingy_movement_type == 0 {
                if !self.u_movement_flag(u, 0x20)
                    || self.fl(u).next_movement_waypoint != self.fl(u).move_target.pos
                {
                    if !self.u_movement_flag(u, 0x10) || self.u_movement_flag(u, 0x40) {
                        let v = self.to_xy_fp8(self.fl(u).next_movement_waypoint)
                            - self.fl(u).exact_position;
                        let remaining_d = Fp8(self.xy_length(Xy::new(v.x.0, v.y.0)));
                        if self.unit_halt_distance(u) >= remaining_d {
                            accelerate = false;
                        }
                    }
                }
            }
        }
        let mut speed = self.fl(u).current_speed;
        if accelerate {
            speed += self.fl(u).flingy_acceleration;
        } else {
            speed -= self.fl(u).flingy_acceleration;
        }
        if speed < Fp8(0) {
            speed = Fp8(0);
        } else if speed > self.fl(u).flingy_top_speed {
            speed = self.fl(u).flingy_top_speed;
        }
        self.set_current_speed(u, speed);
    }

    pub(crate) fn set_movement_flags(&mut self, u: FlingyId, ems: &mut ExecuteMovementStruct) {
        ems.starting_movement = false;
        ems.stopping_movement = false;
        if !self.unit_is_at_move_target(u) {
            if !self.u_movement_flag(u, 2) {
                if self.fl(u).flingy_movement_type != 2 || !self.u_movement_flag(u, 8) {
                    self.u_set_movement_flag(u, 2);
                }
                if !self.u_movement_flag(u, 8) {
                    ems.starting_movement = true;
                }
            }
        } else {
            if self.u_movement_flag(u, 2) {
                self.u_unset_movement_flag(u, 2);
                if !self.u_movement_flag(u, 8) {
                    ems.stopping_movement = true;
                }
            }
        }
    }

    pub(crate) fn set_movement_values(&mut self, u: FlingyId, ems: &mut ExecuteMovementStruct) {
        ems.speed = self.fl(u).current_speed;
        if !self.u_movement_flag(u, 2) || self.fl(u).current_speed == Fp8(0) {
            ems.position = self.fl(u).position;
            ems.exact_position = self.fl(u).exact_position;
        } else {
            let v = self.to_xy_fp8(self.fl(u).next_movement_waypoint) - self.fl(u).exact_position;
            let remaining_d = Fp8(self.xy_length(Xy::new(v.x.0, v.y.0)));
            if self.fl(u).current_speed >= remaining_d {
                ems.position = self.fl(u).next_movement_waypoint;
                ems.exact_position = self.to_xy_fp8(ems.position);
                ems.speed = remaining_d;
            } else {
                ems.exact_position = self.fl(u).exact_position + self.fl(u).velocity;
                ems.position = self.to_xy(ems.exact_position);
            }
            if self.fl(u).flingy_movement_type == 2 {
                self.set_current_speed(u, Fp8(0));
            }
        }
    }

    pub(crate) fn update_unit_movement_values(
        &mut self,
        u: FlingyId,
        ems: &mut ExecuteMovementStruct,
    ) {
        ems.pre_movement_flags = self.fl(u).movement_flags;
        self.update_current_velocity_direction_towards_waypoint(u);
        self.update_current_speed_towards_waypoint(u);
        self.set_movement_flags(u, ems);
        self.set_movement_values(u, ems);
        ems.post_movement_flags = self.fl(u).movement_flags;
        self.fl_mut(u).movement_flags = ems.pre_movement_flags;
    }

    pub(crate) fn check_unit_offset_terrain_collision(&mut self, u: UnitId, movement: Xy) -> bool {
        let new_pos = self.sprites[self.units[u].sprite].position + movement;
        let nc = self.units[u].terrain_no_collision_bounds;
        if new_pos.x >= nc.from.x && new_pos.y >= nc.from.y {
            if new_pos.x <= nc.to.x && new_pos.y <= nc.to.y {
                return false;
            }
        }
        let pos = self.sprites[self.units[u].sprite].position;
        let mut bounds = Rect {
            from: pos - Xy::new(128, 128),
            to: pos + Xy::new(128, 128),
        };

        let dimensions = self.ut(self.units[u].unit_type).dimensions;
        let mut inner = [0i32; 4];
        inner[0] = dimensions.from.y;
        inner[1] = -dimensions.to.x;
        inner[2] = -dimensions.to.y;
        inner[3] = dimensions.from.x;

        let c0 = &self.regions.contours[0];
        let c1 = &self.regions.contours[1];
        let c2 = &self.regions.contours[2];
        let c3 = &self.regions.contours[3];

        let v0 = pos.y - inner[0];
        let v1 = pos.x - inner[1];
        let v2 = pos.y - inner[2];
        let v3 = pos.x - inner[3];
        let mut i0 = c0.partition_point(|c| c.v[0] <= v0);
        let mut i1 = c1.partition_point(|c| c.v[0] < v1);
        let mut i2 = c2.partition_point(|c| c.v[0] < v2);
        let mut i3 = c3.partition_point(|c| c.v[0] <= v3);

        let expand = |mut c: Contour| -> Contour {
            c.v[0] += inner[c.dir];
            c.v[1] += inner[(c.flags & 3) as usize];
            c.v[2] += inner[((c.flags >> 2) & 3) as usize];
            c
        };

        loop {
            let mut done = true;
            if i0 != 0 {
                done = false;
                i0 -= 1;
                let c = expand(c0[i0]);
                if c.v[0] >= bounds.from.y {
                    if c.v[2] >= bounds.from.x && c.v[1] <= bounds.to.x {
                        if pos.x < c.v[1] && pos.y - c.v[0] < c.v[1] - pos.x {
                            bounds.to.x = c.v[1] - 1;
                        } else if pos.x > c.v[2] && pos.y - c.v[0] < pos.x - c.v[2] {
                            bounds.from.x = c.v[2] + 1;
                        } else {
                            bounds.from.y = c.v[0] + 1;
                        }
                    }
                } else {
                    i0 = 0;
                }
            }
            if i1 != c1.len() {
                done = false;
                let c = expand(c1[i1]);
                i1 += 1;
                if c.v[0] <= bounds.to.x {
                    if c.v[2] >= bounds.from.y && c.v[1] <= bounds.to.y {
                        if pos.y < c.v[1] && c.v[0] - pos.x < c.v[1] - pos.y {
                            bounds.to.y = c.v[1] - 1;
                        } else if pos.y > c.v[2] && c.v[0] - pos.x < pos.y - c.v[2] {
                            bounds.from.y = c.v[2] + 1;
                        } else {
                            bounds.to.x = c.v[0] - 1;
                        }
                    }
                } else {
                    i1 = c1.len();
                }
            }
            if i2 != c2.len() {
                done = false;
                let c = expand(c2[i2]);
                i2 += 1;
                if c.v[0] <= bounds.to.y {
                    if c.v[2] >= bounds.from.x && c.v[1] <= bounds.to.x {
                        if pos.x < c.v[1] && c.v[0] - pos.y < c.v[1] - pos.x {
                            bounds.to.x = c.v[1] - 1;
                        } else if pos.x > c.v[2] && c.v[0] - pos.y < pos.x - c.v[2] {
                            bounds.from.x = c.v[2] + 1;
                        } else {
                            bounds.to.y = c.v[0] - 1;
                        }
                    }
                } else {
                    i2 = c2.len();
                }
            }
            if i3 != 0 {
                done = false;
                i3 -= 1;
                let c = expand(c3[i3]);
                if c.v[0] >= bounds.from.x {
                    if c.v[2] >= bounds.from.y && c.v[1] <= bounds.to.y {
                        if pos.y < c.v[1] && pos.x - c.v[0] < c.v[1] - pos.y {
                            bounds.to.y = c.v[1] - 1;
                        } else if pos.y > c.v[2] && pos.x - c.v[0] < pos.y - c.v[2] {
                            bounds.from.y = c.v[2] + 1;
                        } else {
                            bounds.from.x = c.v[0] + 1;
                        }
                    }
                } else {
                    i3 = 0;
                }
            }
            if done {
                break;
            }
        }

        self.units[u].terrain_no_collision_bounds = bounds;
        if new_pos.x >= bounds.from.x && new_pos.y >= bounds.from.y {
            if new_pos.x <= bounds.to.x && new_pos.y <= bounds.to.y {
                return false;
            }
        }

        let mut min_pos = pos;
        let mut max_pos = new_pos;
        if max_pos.x < min_pos.x {
            std::mem::swap(&mut min_pos.x, &mut max_pos.x);
        }
        if max_pos.y < min_pos.y {
            std::mem::swap(&mut min_pos.y, &mut max_pos.y);
        }

        if new_pos.y < pos.y {
            let mut i = c0.partition_point(|c| c.v[0] <= v0);
            while i != 0 {
                i -= 1;
                let c = expand(c0[i]);
                if c.v[0] < new_pos.y {
                    break;
                }
                if c.v[1] <= max_pos.x && c.v[2] >= min_pos.x {
                    if (!c.flags & 0x30) != 0 {
                        return true;
                    }
                    if c.v[1] <= min_pos.x {
                        return true;
                    }
                    if c.v[2] >= max_pos.x {
                        return true;
                    }
                    if crosses_span(pos.y, new_pos.y, pos.x, new_pos.x, c) {
                        return true;
                    }
                }
            }
        }
        if new_pos.x > pos.x {
            let mut i = c1.partition_point(|c| c.v[0] < v1);
            while i != c1.len() {
                let c = expand(c1[i]);
                if c.v[0] > new_pos.x {
                    break;
                }
                if c.v[1] <= max_pos.y && c.v[2] >= min_pos.y {
                    if (!c.flags & 0x30) != 0 {
                        return true;
                    }
                    if c.v[1] <= min_pos.y {
                        return true;
                    }
                    if c.v[2] >= max_pos.y {
                        return true;
                    }
                    if crosses_span(pos.x, new_pos.x, pos.y, new_pos.y, c) {
                        return true;
                    }
                }
                i += 1;
            }
        }
        if new_pos.y > pos.y {
            let mut i = c2.partition_point(|c| c.v[0] < v2);
            while i != c2.len() {
                let c = expand(c2[i]);
                if c.v[0] > new_pos.y {
                    break;
                }
                if c.v[1] <= max_pos.x && c.v[2] >= min_pos.x {
                    if (!c.flags & 0x30) != 0 {
                        return true;
                    }
                    if c.v[1] <= min_pos.x {
                        return true;
                    }
                    if c.v[2] >= max_pos.x {
                        return true;
                    }
                    if crosses_span(pos.y, new_pos.y, pos.x, new_pos.x, c) {
                        return true;
                    }
                }
                i += 1;
            }
        }
        if new_pos.x < pos.x {
            let mut i = c3.partition_point(|c| c.v[0] <= v3);
            while i != 0 {
                i -= 1;
                let c = expand(c3[i]);
                if c.v[0] < new_pos.x {
                    break;
                }
                if c.v[1] <= max_pos.y && c.v[2] >= min_pos.y {
                    if (!c.flags & 0x30) != 0 {
                        return true;
                    }
                    if c.v[1] <= min_pos.y {
                        return true;
                    }
                    if c.v[2] >= max_pos.y {
                        return true;
                    }
                    if crosses_span(pos.x, new_pos.x, pos.y, new_pos.y, c) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub(crate) fn check_unit_movement_terrain_collision(
        &mut self,
        u: UnitId,
        ems: &ExecuteMovementStruct,
    ) -> bool {
        if self.u_ground_unit(u) {
            let movement = ems.position - self.sprites[self.units[u].sprite].position;
            self.check_unit_offset_terrain_collision(u, movement)
        } else {
            !self.rect_is_in_map_bounds(self.unit_bounding_box(u, ems.position))
        }
    }

    pub(crate) fn check_unit_movement_unit_collision(
        &mut self,
        u: UnitId,
        ems: &ExecuteMovementStruct,
    ) -> UnitId {
        if self.us_hidden(ThingyRef::Unit(u)) {
            return UnitId::NONE;
        }
        let movement = ems.position - self.sprites[self.units[u].sprite].position;

        let bb = self.units[u].unit_finder_bounding_box;
        let mut new_bb = bb;
        new_bb.from += movement;
        new_bb.to += movement;

        if movement.x < 0 {
            let arr = &self.unit_finder_x;
            let mut i = arr.partition_point(|e| e.value <= bb.from.x);
            while i != 0 {
                i -= 1;
                if arr[i].value < new_bb.from.x {
                    break;
                }
                let n = arr[i].u;
                if self.units[n].unit_finder_bounding_box.from.y <= new_bb.to.y
                    && self.units[n].unit_finder_bounding_box.to.y >= new_bb.from.y
                {
                    if self.unit_can_collide_with(u, n) && self.u_ground_unit(n) {
                        return n;
                    }
                }
            }
        } else if movement.x > 0 {
            let arr = &self.unit_finder_x;
            let mut i = arr.partition_point(|e| e.value < bb.to.x);
            while i != arr.len() {
                if arr[i].value > new_bb.to.x {
                    break;
                }
                let n = arr[i].u;
                if self.units[n].unit_finder_bounding_box.from.y <= new_bb.to.y
                    && self.units[n].unit_finder_bounding_box.to.y >= new_bb.from.y
                {
                    if self.unit_can_collide_with(u, n) && self.u_ground_unit(n) {
                        return n;
                    }
                }
                i += 1;
            }
        }
        if movement.y < 0 {
            let arr = &self.unit_finder_y;
            let mut i = arr.partition_point(|e| e.value <= bb.from.y);
            while i != 0 {
                i -= 1;
                if arr[i].value < new_bb.from.y {
                    break;
                }
                let n = arr[i].u;
                if self.units[n].unit_finder_bounding_box.from.x <= new_bb.to.x
                    && self.units[n].unit_finder_bounding_box.to.x >= new_bb.from.x
                {
                    if self.unit_can_collide_with(u, n) && self.u_ground_unit(n) {
                        return n;
                    }
                }
            }
        } else if movement.y > 0 {
            let arr = &self.unit_finder_y;
            let mut i = arr.partition_point(|e| e.value < bb.to.y);
            while i != arr.len() {
                if arr[i].value > new_bb.to.y {
                    break;
                }
                let n = arr[i].u;
                if self.units[n].unit_finder_bounding_box.from.x <= new_bb.to.x
                    && self.units[n].unit_finder_bounding_box.to.x >= new_bb.from.x
                {
                    if self.unit_can_collide_with(u, n) && self.u_ground_unit(n) {
                        return n;
                    }
                }
                i += 1;
            }
        }
        UnitId::NONE
    }

    pub(crate) fn check_ground_unit_movement_unit_collision(
        &mut self,
        u: UnitId,
        ems: &ExecuteMovementStruct,
    ) -> UnitId {
        if self.u_ground_unit(u) {
            self.check_unit_movement_unit_collision(u, ems)
        } else {
            UnitId::NONE
        }
    }

    pub(crate) fn update_repulse_direction(&mut self, u: UnitId) {
        let mut repulse_dir = self.units[u].repulse_direction;
        if !self.unit_is_at_move_target(FlingyId::Unit(u)) {
            let target_dir =
                self.xy_direction(self.units[u].move_target.pos - self.units[u].position);
            let index = self.direction_index(repulse_dir - target_dir);
            let offset = if index < 128 {
                32usize
            } else {
                (-64i32) as usize
            };
            repulse_dir = target_dir + self.direction_from_index((index % 32).wrapping_add(offset));
        }
        let bb = self.unit_sprite_bounding_box(u);
        if bb.from.x < 32 {
            if repulse_dir < Direction(0) {
                repulse_dir = -repulse_dir;
            }
            self.units[u].repulse_flags &= 0xf;
        } else if bb.to.x as usize > self.map_width.wrapping_sub(32) {
            if repulse_dir > Direction(0) {
                repulse_dir = -repulse_dir;
            }
            self.units[u].repulse_flags &= 0xf;
        }
        if bb.from.y < 32 {
            if repulse_dir + Direction(64) >= Direction(0) {
                repulse_dir = -repulse_dir - Direction(-128);
            }
            self.units[u].repulse_flags &= 0xf;
        } else if bb.to.y as usize > self.map_height.wrapping_sub(32) {
            if repulse_dir + Direction(64) < Direction(0) {
                repulse_dir = -repulse_dir - Direction(-128);
            }
            self.units[u].repulse_flags &= 0xf;
        }
        self.units[u].repulse_direction = repulse_dir;
    }

    pub(crate) fn apply_repulse_field(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        if !self.u_can_move(u) {
            return false;
        }
        if self.ut_building(self.units[u].unit_type) {
            return false;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossInterceptor) {
            return false;
        }
        if self.u_order_not_interruptible(u) {
            return false;
        }
        if self.u_iscript_nobrk(u) {
            return false;
        }
        let strength = self.repulse_field[self.units[u].repulse_index] as i32;
        if strength <= 1 {
            self.units[u].repulse_flags &= !7;
            return false;
        }
        if self.units[u].repulse_flags & 7 != 0 {
            self.units[u].repulse_flags -= 1;
        } else {
            self.units[u].repulse_flags |= 7;
            self.update_repulse_direction(u);
        }
        let d = DIRECTION_TABLE[self.direction_index(self.units[u].repulse_direction)];
        let mut repulse = XyFp8::new(d.x.div_int(2), d.y.div_int(2));
        if self.unit_is_at_move_target(FlingyId::Unit(u)) {
            let m = strength / 4 + 1;
            repulse = XyFp8::new(repulse.x.mul_int(m), repulse.y.mul_int(m));
            repulse = XyFp8::new(repulse.x.div_int(2), repulse.y.div_int(2));
        }
        let index = (self.units[u].repulse_flags >> 4) as usize;
        let adjust = XyFp8::new(
            Fp8(REPULSE_ADJUST_TABLE[index * 2]),
            Fp8(REPULSE_ADJUST_TABLE[index * 2 + 1]),
        );
        if repulse.x > adjust.x.mul_int(4) {
            repulse.x -= adjust.x;
        } else if repulse.x > Fp8(0) {
            repulse.x += adjust.x;
        } else if repulse.x < (-adjust.x).mul_int(4) {
            repulse.x += adjust.x;
        } else if repulse.x < Fp8(0) {
            repulse.x -= adjust.x;
        }
        if repulse.y > adjust.y.mul_int(4) {
            repulse.y -= adjust.y;
        } else if repulse.y > Fp8(0) {
            repulse.y += adjust.y;
        } else if repulse.y < (-adjust.y).mul_int(4) {
            repulse.y += adjust.y;
        } else if repulse.y < Fp8(0) {
            repulse.y -= adjust.y;
        }
        ems.exact_position += repulse;
        ems.position = self.to_xy(ems.exact_position);
        true
    }

    pub(crate) fn finish_flingy_movement(
        &mut self,
        u: FlingyId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let moved = self.fl(u).position != ems.position;
        self.fl_mut(u).movement_flags = ems.post_movement_flags;
        self.fl_mut(u).next_speed = self.fl(u).current_speed;
        self.fl_mut(u).position = ems.position;
        self.fl_mut(u).exact_position = ems.exact_position;
        self.move_sprite(self.fl(u).sprite, self.fl(u).position);
        self.update_unit_heading(u, self.fl(u).current_velocity_direction);
        if ems.stopping_movement {
            if !self.s_flag(self.fl(u).sprite, sprite_flags::ISCRIPT_NOBRK) {
                self.sprite_run_anim(self.fl(u).sprite, Anim::WalkingToIdle);
            }
        } else if ems.starting_movement {
            self.sprite_run_anim(self.fl(u).sprite, Anim::Walking);
        }
        moved
    }

    pub(crate) fn finish_unit_movement(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let prev_pos = self.units[u].position;
        if !self.finish_flingy_movement(FlingyId::Unit(u), ems) {
            return false;
        }
        if self.tile_index(prev_pos) != self.tile_index(self.units[u].position) {
            ems.refresh_vision = true;
        }
        self.unit_finder_reinsert(u);
        true
    }

    pub(crate) fn is_moving_along_path(&self, u: UnitId) -> bool {
        let path = self.units[u].path;
        if path.is_none() {
            return false;
        }
        let sprite_pos = self.sprites[self.units[u].sprite].position;
        if self.paths[path].next == sprite_pos {
            return false;
        }
        if self.paths[path].next == self.units[u].move_target.pos {
            return true;
        }
        if self.units[u].flingy_movement_type != 0 {
            return true;
        }
        let remaining_distance = self.xy_length(self.paths[path].next - sprite_pos);
        if remaining_distance > 16 {
            return true;
        }
        let remaining_turn = Fp8((self.units[u].desired_velocity_direction
            - self.units[u].next_velocity_direction)
            .0 as i32)
        .abs();
        if remaining_turn.0 <= remaining_distance * 2 {
            return true;
        }
        if self.paths[path].current_short_path_index
            >= self.paths[path].short_path.len().wrapping_sub(1)
        {
            // The index can sit one past the end; openbw then reads a leftover entry, which
            // practically never is the unit's region.
            if Some(self.get_region_at(sprite_pos))
                != self.paths[path]
                    .long_path
                    .get(self.paths[path].current_long_path_index)
                    .copied()
            {
                return true;
            }
        }
        false
    }

    pub(crate) fn initialize_flingy(
        &mut self,
        f: FlingyId,
        flingy_type: FlingyTypeId,
        pos: Xy,
        owner: i32,
        heading: Direction,
    ) -> bool {
        let ft = self.flingyt(flingy_type).clone();
        self.fl_mut(f).flingy_type = flingy_type;
        self.fl_mut(f).movement_flags = 0;
        self.fl_mut(f).next_speed = Fp8(0);
        self.fl_mut(f).flingy_top_speed = ft.top_speed;
        self.fl_mut(f).flingy_acceleration = ft.acceleration;
        self.fl_mut(f).flingy_turn_rate = ft.turn_rate;
        self.fl_mut(f).flingy_movement_type = ft.movement_type;

        self.fl_mut(f).position = pos;
        self.fl_mut(f).exact_position = self.to_xy_fp8(pos);

        self.set_flingy_move_target(f, pos, UnitId::NONE);
        self.set_next_target_waypoint(f, pos);
        self.fl_mut(f).heading = heading;
        self.fl_mut(f).next_velocity_direction = heading;
        self.fl_mut(f).hp = Fp8(1);

        let sprite = self.create_sprite(ft.sprite, pos, owner);
        self.fl_mut(f).sprite = sprite;
        if sprite.is_none() {
            return false;
        }
        let dir = self.fl(f).heading;
        let mut it = self.sprites[sprite].images.first;
        while it.is_some() {
            let i = it;
            self.set_image_heading(i, dir);
            it = self.image_links[i].next;
        }

        true
    }

    pub(crate) fn update_unit_speed_upgrades(&mut self, u: UnitId) {
        let ut = self.units[u].unit_type;
        let owner = self.units[u].owner;
        let speed_upgrade = || -> Option<UpgradeTypeId> {
            if ut == UnitTypeId::TerranVulture || ut == UnitTypeId::HeroJimRaynorVulture {
                Some(UpgradeTypeId::IonThrusters)
            } else if ut == UnitTypeId::ZergOverlord {
                Some(UpgradeTypeId::PneumatizedCarapace)
            } else if ut == UnitTypeId::ZergZergling {
                Some(UpgradeTypeId::MetabolicBoost)
            } else if ut == UnitTypeId::ZergHydralisk {
                Some(UpgradeTypeId::MuscularAugments)
            } else if ut == UnitTypeId::ProtossZealot {
                Some(UpgradeTypeId::LegEnhancements)
            } else if ut == UnitTypeId::ProtossScout {
                Some(UpgradeTypeId::GraviticThrusters)
            } else if ut == UnitTypeId::ProtossShuttle {
                Some(UpgradeTypeId::GraviticDrive)
            } else if ut == UnitTypeId::ProtossObserver {
                Some(UpgradeTypeId::GraviticBoosters)
            } else if ut == UnitTypeId::ZergUltralisk {
                Some(UpgradeTypeId::AnabolicSynthesis)
            } else {
                None
            }
        };
        let mut cooldown = false;
        if self.unit_is(ut, UnitTypeId::HeroDevouringOne) {
            cooldown = true;
        }
        if self.unit_is(ut, UnitTypeId::ZergZergling)
            && self.player_has_upgrade(owner, UpgradeTypeId::AdrenalGlands)
        {
            cooldown = true;
        }
        let mut speed = false;
        let speed_upg = speed_upgrade();
        if let Some(speed_upg) = speed_upg
            && self.player_has_upgrade(owner, speed_upg)
        {
            speed = true;
        }
        if self.unit_is(ut, UnitTypeId::HeroHunterKiller) {
            speed = true;
        }
        if self.unit_is(ut, UnitTypeId::HeroYggdrasill) {
            speed = true;
        }
        if self.unit_is(ut, UnitTypeId::HeroFenixZealot) {
            speed = true;
        }
        if self.unit_is(ut, UnitTypeId::HeroMojo) {
            speed = true;
        }
        if self.unit_is(ut, UnitTypeId::HeroArtanis) {
            speed = true;
        }
        if self.unit_is(ut, UnitTypeId::ZergLurker) {
            speed = true;
        }
        if cooldown != self.u_cooldown_upgrade(u) || speed != self.u_speed_upgrade(u) {
            if cooldown {
                self.units[u].status_flags |= unit_status::COOLDOWN_UPGRADE;
            }
            if speed {
                self.units[u].status_flags |= unit_status::SPEED_UPGRADE;
            }
            self.update_unit_speed(u);
        }
    }

    pub(crate) fn update_unit_speed(&mut self, u: UnitId) {
        if self.units[u].flingy_movement_type == 2 {
            let image = self.sprites[self.units[u].sprite].main_image;
            if image.is_none() {
                panic!("null image");
            }
            let script = self.images[image].iscript_state.current_script;
            let anim = Anim::Walking;
            let anims_pc = &self.data.iscript.scripts[&script];
            if (anim as usize) < anims_pc.len() && anims_pc[anim as usize] != 0 {
                let pc = anims_pc[anim as usize] as usize;
                let prev_iscript_unit = self.iscript_unit;
                self.iscript_unit = u;
                let mut st = IscriptState::default();
                st.current_script = script;
                st.animation = anim;
                st.program_counter = pc;
                st.return_address = 0;
                st.wait = 0;
                let mut total_distance_moved = Fp8::default();
                for _i in 0..32 {
                    let mut distance_moved = Fp8::default();
                    if !self.iscript_execute(image, &mut st, true, Some(&mut distance_moved), false)
                    {
                        panic!("update_unit_speed: image destroyed");
                    }
                    // Using the acceleration modifier here makes the stored top speed wrong, but the original game does it.
                    total_distance_moved += self.get_modified_unit_acceleration(u, distance_moved);
                }
                let avg_distance_moved = total_distance_moved.div_int(32);
                self.units[u].flingy_top_speed = avg_distance_moved;
                self.iscript_unit = prev_iscript_unit;
            }
        } else {
            let ft = self.flingyt(self.units[u].flingy_type).clone();
            self.units[u].flingy_top_speed = self.get_modified_unit_speed(u, ft.top_speed);
            self.units[u].flingy_acceleration =
                self.get_modified_unit_acceleration(u, ft.acceleration);
            self.units[u].flingy_turn_rate = self.get_modified_unit_turn_rate(u, ft.turn_rate);
        }
    }

    pub(crate) fn set_unit_heading(&mut self, u: UnitId, heading: Direction) {
        self.units[u].next_velocity_direction = heading;
        self.units[u].heading = heading;
        self.units[u].current_velocity_direction = heading;
        let current_speed = self.units[u].current_speed;
        self.units[u].velocity = self.direction_xy_fp8(heading, current_speed);
        let sprite = self.units[u].sprite;
        let position = self.sprites[sprite].position;
        self.set_next_target_waypoint(FlingyId::Unit(u), position);
        let mut it = self.sprites[sprite].images.first;
        while it.is_some() {
            let img = it;
            self.set_image_heading(img, heading);
            it = self.image_links[img].next;
        }
    }

    pub(crate) fn repulse_index(&mut self, pos: Xy) -> usize {
        let mut ux = pos.x as usize;
        let mut uy = pos.y as usize;
        ux /= 48;
        uy /= 48;
        uy.wrapping_mul(self.repulse_field_width).wrapping_add(ux)
    }

    pub(crate) fn increment_repulse_field(&mut self, u: UnitId) {
        if !self.u_can_move(u) {
            return;
        }
        if self.ut_building(self.units[u].unit_type) {
            return;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossInterceptor) {
            return;
        }
        if (self.units[u].repulse_flags & 0xf0) == 0 {
            let mut v = self.lcg_rand(37) as u32;
            let direction = self.direction_from_index((v & 0xff) as usize);
            self.units[u].repulse_direction = direction;
            v = (v >> 8) & 0xf0;
            if v == 0 {
                v = 0xf0;
            }
            self.units[u].repulse_flags = v as i32;
        }
        self.units[u].repulse_flags &= !7;
        let pos = self.sprites[self.units[u].sprite].position;
        let index = self.repulse_index(pos);
        self.units[u].repulse_index = index;
        let v = &mut self.repulse_field[index];
        *v = v.saturating_add(1);
    }

    pub(crate) fn decrement_repulse_field(&mut self, u: UnitId) {
        if !self.u_can_move(u) {
            return;
        }
        if self.ut_building(self.units[u].unit_type) {
            return;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossInterceptor) {
            return;
        }
        let index = self.units[u].repulse_index;
        let v = &mut self.repulse_field[index];
        if *v > 0 {
            *v -= 1;
        }
    }
}

/// Whether a straight move crosses a contour whose whole span lies inside the move's bounding box.
/// `a` is the axis the contour is fixed on, `b` the axis it spans.
fn crosses_span(a_from: i32, a_to: i32, b_from: i32, b_to: i32, c: Contour) -> bool {
    let b_at = b_from + (c.v[0] - a_from) * (b_to - b_from) / (a_to - a_from);
    b_at >= c.v[1] && b_at <= c.v[2]
}
