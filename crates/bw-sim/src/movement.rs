use crate::arena::*;
use crate::flingy::ExecuteMovementStruct;
use crate::state::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Rect, Xy, XyFp8};

impl Sim {
    pub(crate) fn create_single_step_path(&mut self, source: Xy, destination: Xy) -> PathId {
        let path = self.new_path();
        if path.is_none() {
            return PathId::NONE;
        }
        self.paths[path].delay = 0;
        self.paths[path].state_flags = 0;

        // A reused path still holds its old contents, and they decide long_path[0] here.
        if self.paths[path].short_path.len() <= 1 {
            self.paths[path].long_path.resize(1, RegionId::NONE);
        } else {
            let index = self.paths[path].short_path[1].x as usize;
            self.paths[path].long_path.clear();
            if index < self.regions.regions.len() {
                self.paths[path].long_path.push_back(RegionId::new(index));
            } else {
                self.paths[path].long_path.push_back(RegionId::NONE);
            }
        }

        self.paths[path].full_long_path_size = 1;
        self.paths[path].current_long_path_index = 0;
        self.paths[path].short_path.clear();
        self.paths[path].short_path.push_back(destination);
        self.paths[path].current_short_path_index = 0;

        self.paths[path].source = source;
        self.paths[path].destination = destination;
        self.paths[path].next = destination;

        path
    }

    pub(crate) fn unit_path_to(
        &mut self,
        u: UnitId,
        to: Xy,
        consider_collision_with_unit: UnitId,
        consider_collision_with_moving_units: bool,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.is_moving_along_path(u) {
            return true;
        }
        if !self.u_ground_unit(u) {
            self.set_unit_move_target(u, to);
            self.free_unit_path(u);
            let pos = self.sprites[self.units[u].sprite].position;
            let p = self.create_single_step_path(pos, to);
            self.units[u].path = p;
            if self.units[u].path.is_none() {
                return false;
            }
            return true;
        }
        if !self.path_progress(
            u,
            to,
            consider_collision_with_unit,
            consider_collision_with_moving_units,
        ) {
            return false;
        }
        let next = self.paths[self.units[u].path].next;
        self.set_next_target_waypoint(f, next);
        let next = self.paths[self.units[u].path].next;
        if self.units[u].next_movement_waypoint != next {
            self.units[u].next_movement_waypoint = next;
            self.u_set_movement_flag(f, 1);
        }
        true
    }

    pub(crate) fn unit_update_path_movement_state(
        &mut self,
        u: UnitId,
        allow_new_path: bool,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.unit_is_at_move_target(f) || self.u_movement_flag(f, 4) {
            self.units[u].movement_state = MovementState::AtMoveTarget;
            return true;
        }
        if self.u_collision(u) && self.u_ground_unit(u) {
            if self.units[u].path.is_some() {
                let p = self.units[u].path;
                self.free_path(p);
                self.units[u].path = PathId::NONE;
            }
            self.units[u].movement_state = MovementState::CheckIllegal;
            return true;
        }
        let mut next_movement_state = MovementState::AnotherPath;
        if !allow_new_path || self.units[u].path.is_some() {
            if self.units[u].path.is_none() || !self.paths[self.units[u].path].state_flags & 1 != 0
            {
                return false;
            }
            next_movement_state = MovementState::NewMoveTarget;
        }
        if self.units[u].movement_state >= MovementState::FixCollision
            && self.units[u].movement_state <= MovementState::TerrainSlide
        {
            next_movement_state = MovementState::TurnAndStart;
        }
        self.units[u].movement_state = next_movement_state;
        true
    }

    pub(crate) fn collision_get_slide_free_direction(
        &self,
        u: UnitId,
        collision_unit: UnitId,
        slide_free_direction: &mut Direction,
    ) -> bool {
        *slide_free_direction = Direction(-1);
        if self.us_hidden(ThingyRef::Unit(collision_unit)) {
            return false;
        }
        let target_dir = self.xy_direction(
            self.units[u].next_movement_waypoint - self.sprites[self.units[u].sprite].position,
        );
        let target_dir_quadrant = self.direction_index(target_dir) / 64;
        let dir_err = Fp8((target_dir - self.units[u].current_velocity_direction).0 as i32).abs();
        if dir_err >= Fp8(80) {
            return false;
        }
        let dims = self.ut(self.units[u].unit_type).dimensions;
        let cbb = self.units[collision_unit].unit_finder_bounding_box;
        let left_x = cbb.from.x - dims.to.x - 1;
        let right_x = cbb.to.x + dims.from.x + 1;
        let up_y = cbb.from.y - dims.to.y - 1;
        let down_y = cbb.to.y + dims.from.y + 1;
        let mut target_pos = Xy::default();
        match self.cardinal_direction_from_to(u, collision_unit) {
            0 => {
                target_pos.y = down_y;
                if target_dir_quadrant == 3 {
                    *slide_free_direction = Direction(-64);
                } else if target_dir_quadrant == 0 {
                    *slide_free_direction = Direction(64);
                }
            }
            1 => {
                target_pos.x = left_x;
                if target_dir_quadrant == 0 {
                    *slide_free_direction = Direction(0);
                } else if target_dir_quadrant == 1 {
                    *slide_free_direction = Direction(-128);
                }
            }
            2 => {
                target_pos.y = up_y;
                if target_dir_quadrant == 1 {
                    *slide_free_direction = Direction(64);
                } else if target_dir_quadrant == 2 {
                    *slide_free_direction = Direction(-64);
                }
            }
            3 => {
                target_pos.x = right_x;
                if target_dir_quadrant == 2 {
                    *slide_free_direction = Direction(-128);
                } else if target_dir_quadrant == 3 {
                    *slide_free_direction = Direction(0);
                }
            }
            _ => {}
        }
        for _i in 0..2 {
            if *slide_free_direction == Direction(0) {
                target_pos.y = up_y;
                if !self.is_blocked(u, target_pos).0 {
                    return true;
                }
                *slide_free_direction = Direction(-128);
            } else if *slide_free_direction == Direction(-128) {
                target_pos.y = down_y;
                if !self.is_blocked(u, target_pos).0 {
                    return true;
                }
                *slide_free_direction = Direction(0);
            } else if *slide_free_direction == Direction(64) {
                target_pos.x = right_x;
                if !self.is_blocked(u, target_pos).0 {
                    return true;
                }
                *slide_free_direction = Direction(-64);
            } else if *slide_free_direction == Direction(-64) {
                target_pos.x = left_x;
                if !self.is_blocked(u, target_pos).0 {
                    return true;
                }
                *slide_free_direction = Direction(64);
            }
        }

        false
    }

    pub(crate) fn reset_movement_state(&mut self, u: UnitId) {
        self.free_unit_path(u);
        self.units[u].movement_state = MovementState::Init;
        if self.sprites[self.units[u].sprite].elevation_level < 12 {
            self.units[u].pathing_flags |= 1;
        } else {
            self.units[u].pathing_flags &= !1;
        }
    }

    pub(crate) fn movement_UM_Init(&mut self, u: UnitId, ems: &mut ExecuteMovementStruct) -> bool {
        let f = FlingyId::Unit(u);
        self.units[u].pathing_flags &= !(1 | 2);
        if self.sprites[self.units[u].sprite].elevation_level < 12 {
            self.units[u].pathing_flags |= 1;
        }
        self.units[u].terrain_no_collision_bounds = Rect::default();
        let mut next_state = MovementState::Lump;
        if !self.ut_turret(self.units[u].unit_type) && self.u_iscript_nobrk(u) {
            next_state = MovementState::InitSeq;
        } else if self.units[u].sprite.is_none() || self.unit_dead(u) {
            next_state = MovementState::Lump;
        } else if self.u_in_bunker(u) {
            next_state = MovementState::Bunker;
        } else if self.us_hidden(ThingyRef::Unit(u)) {
            if self.u_movement_flag(f, 2) || !self.unit_is_at_move_target(f) {
                self.set_unit_immovable(u);
                self.update_unit_movement_values(f, ems);
                self.finish_unit_movement(u, ems);
            }
            next_state = MovementState::Hidden;
        } else if self.u_burrowed(u) {
            next_state = MovementState::Lump;
        } else if self.u_can_move(u) {
            next_state = if self.units[u].pathing_flags & 1 != 0 {
                MovementState::AtRest
            } else {
                MovementState::Flyer
            };
        } else if self.u_can_turn(u) {
            next_state = if self.ut_turret(self.units[u].unit_type) {
                MovementState::Turret
            } else {
                MovementState::BldgTurret
            };
        } else if self.units[u].pathing_flags & 1 != 0
            && (self.u_movement_flag(f, 2) || !self.unit_is_at_move_target(f))
        {
            next_state = MovementState::LumpWannabe;
        }
        self.units[u].movement_state = next_state;
        true
    }

    pub(crate) fn movement_UM_AtRest(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if !self.unit_is_at_move_target(f) {
            if self.units[u].pathing_collision_counter != 0 {
                if self.units[u].pathing_collision_counter > 2 {
                    self.units[u].pathing_collision_counter = 2;
                } else {
                    self.units[u].pathing_collision_counter -= 1;
                }
            }
        } else {
            self.units[u].pathing_collision_counter = 0;
        }
        let go_to_next_waypoint = 'go: {
            if self.u_movement_flag(f, 4) {
                break 'go true;
            }
            if self.unit_is_at_move_target(f) {
                if self.u_movement_flag(f, 2) {
                    break 'go true;
                }
                if self.units[u].position != self.units[u].next_target_waypoint {
                    let dir = self
                        .xy_direction(self.units[u].next_target_waypoint - self.units[u].position);
                    if self.units[u].heading != dir {
                        break 'go true;
                    }
                    if self.units[u].next_velocity_direction != dir {
                        break 'go true;
                    }
                }
            }
            false
        };
        let mut going_to_next_waypoint = false;
        if go_to_next_waypoint {
            going_to_next_waypoint = true;
            self.update_unit_movement_values(f, ems);
            if self
                .check_ground_unit_movement_unit_collision(u, ems)
                .is_some()
                || self.check_unit_movement_terrain_collision(u, ems)
            {
                self.set_next_speed(f, Fp8(0));
                self.units[u].movement_flags = ems.post_movement_flags;
                let dir = self.units[u].current_velocity_direction;
                self.update_unit_heading(f, dir);
                let sprite = self.units[u].sprite;
                if ems.stopping_movement {
                    if !self.s_flag(sprite, sprite_flags::ISCRIPT_NOBRK) {
                        self.sprite_run_anim(sprite, Anim::WalkingToIdle);
                    }
                } else if ems.starting_movement {
                    self.sprite_run_anim(sprite, Anim::Walking);
                }

                let pos = self.sprites[self.units[u].sprite].position;
                self.set_flingy_move_target(f, pos, UnitId::NONE);
                self.stop_unit(u);
            } else {
                self.finish_unit_movement(u, ems);
            }
        }
        if self.u_collision(u) && self.u_ground_unit(u) {
            self.units[u].movement_state = MovementState::CheckIllegal;
            return false;
        }
        if !self.unit_is_at_move_target(f) && !self.u_movement_flag(f, 4) {
            self.units[u].movement_state = MovementState::StartPath;
            return true;
        }
        if !going_to_next_waypoint {
            self.units[u].next_speed = Fp8(0);
            if self.units[u].current_speed != Fp8(0) {
                self.units[u].current_speed = Fp8(0);
                self.units[u].velocity = XyFp8::default();
            }
            let pos = self.sprites[self.units[u].sprite].position;
            self.set_next_target_waypoint(f, pos);
            self.units[u].movement_state = MovementState::Dormant;
        }
        false
    }

    pub(crate) fn movement_UM_CheckIllegal(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        self.u_unset_status_flag(u, unit_status::COLLISION);
        let check_illegal = 'check: {
            if !self.u_ground_unit(u) {
                break 'check false;
            }
            let (blocked, blocking_unit) =
                self.is_blocked(u, self.sprites[self.units[u].sprite].position);
            if !blocked {
                break 'check false;
            }
            if self.u_order_not_interruptible(u)
                || self.u_iscript_nobrk(u)
                || self.u_movement_flag(f, 8)
            {
                self.u_set_status_flag(u, unit_status::COLLISION);
                break 'check false;
            }
            let sprite_pos = self.sprites[self.units[u].sprite].position;
            let mut move_to = sprite_pos;

            if self.unit_type_can_fit_at(self.units[u].unit_type, move_to) {
                if blocking_unit.is_some() {
                    self.check_unit_offset_terrain_collision(u, Xy::default());
                    let sprite_pos = self.sprites[self.units[u].sprite].position;
                    'find_move_to: {
                        let mut other_unit_is_moving = false;
                        if self.u_can_move(blocking_unit)
                            && (!self.unit_is_at_move_target(FlingyId::Unit(blocking_unit))
                                || self.units[blocking_unit].movement_state
                                    == MovementState::CheckIllegal
                                || self.units[blocking_unit].movement_state
                                    == MovementState::MoveToLegal)
                        {
                            other_unit_is_moving = true;
                            if self.lcg_rand_range(50, 0, 31) < 24 {
                                break 'find_move_to;
                            }
                        } else {
                            fn super_bb(sim: &Sim, a: UnitId, b: UnitId) -> Rect {
                                let mut r = sim.unit_sprite_inner_bounding_box(a);
                                let dims = sim.ut(sim.units[b].unit_type).dimensions;
                                r.from.x -= dims.to.x + 1;
                                r.from.y -= dims.to.y + 1;
                                r.to.x += dims.from.x + 1;
                                r.to.y += dims.from.y + 1;
                                r
                            }

                            let initial_rect = super_bb(self, blocking_unit, u);
                            let mut initial_rects = [initial_rect; 4];
                            initial_rects[0].to.y = initial_rect.from.y;
                            initial_rects[1].from.x = initial_rect.to.x;
                            initial_rects[2].from.y = initial_rect.to.y;
                            initial_rects[3].to.x = initial_rect.from.x;

                            let find_rects = |rects: &[Rect], bounds: Rect| -> Vec<Rect> {
                                let mut r = Vec::with_capacity(4);
                                for v in rects {
                                    let mut v = *v;
                                    if self.get_unique_sided_positions_within_bounds(
                                        &mut v.from,
                                        &mut v.to,
                                        bounds,
                                    ) {
                                        r.push(Rect {
                                            from: v.from,
                                            to: v.to,
                                        });
                                    }
                                }
                                r
                            };

                            let mut vec = find_rects(
                                &initial_rects,
                                self.units[u].terrain_no_collision_bounds,
                            );

                            let dims = self.ut(self.units[u].unit_type).dimensions;
                            let mut find_bb = initial_rect;
                            find_bb.from.x -= dims.from.x;
                            find_bb.from.y -= dims.from.y;
                            find_bb.to.x += dims.to.x;
                            find_bb.to.y += dims.to.y;
                            let mut finder = self.finder_begin(find_bb, false);
                            loop {
                                let n = self.finder_next(&mut finder);
                                if n.is_none() {
                                    break;
                                }
                                if self.pathfinder_unit_can_collide_with(u, n, UnitId::NONE, true) {
                                    let bounds = super_bb(self, n, u);
                                    vec = find_rects(&vec, bounds);
                                }
                            }
                            self.finder_end(finder);

                            let mut best_pos = sprite_pos;
                            let mut best_distance = 9999;
                            for v in &vec {
                                let mut pos = sprite_pos;
                                if pos.x > v.to.x {
                                    pos.x = v.to.x;
                                } else if pos.x < v.from.x {
                                    pos.x = v.from.x;
                                }
                                if pos.y > v.to.y {
                                    pos.y = v.to.y;
                                } else if pos.y < v.from.y {
                                    pos.y = v.from.y;
                                }
                                let distance = self.xy_length(pos - sprite_pos);
                                if distance < best_distance {
                                    best_distance = distance;
                                    best_pos = pos;
                                }
                            }
                            if best_distance != 9999 {
                                if self.unit_type_can_fit_at(self.units[u].unit_type, best_pos)
                                    && !self.is_blocked(u, best_pos).0
                                    && self.is_reachable(sprite_pos, best_pos)
                                {
                                    move_to = best_pos;
                                    break 'find_move_to;
                                }
                            }
                        }
                        let r = self.lcg_rand_range(50, -3, 3);
                        let mut dir =
                            self.units[u].next_velocity_direction + Direction((16 * r) as i8);
                        let r = self.lcg_rand_range(50, 2, 4);
                        let mut length = Fp8::integer(r * 4);
                        if !other_unit_is_moving && self.u_grounded_building(blocking_unit) {
                            length = length.mul_int(3);
                        }
                        move_to = sprite_pos + self.to_xy(self.direction_xy_fp8(dir, length));
                        if !self.is_blocked(u, move_to).0 && self.is_reachable(sprite_pos, move_to)
                        {
                            break 'find_move_to;
                        }
                        if self.xy_length(self.units[u].move_target.pos - sprite_pos) <= 32
                            || self.lcg_rand_range(50, 0, 31) >= 24
                        {
                            move_to = sprite_pos;
                            move_to.x += 16 * self.lcg_rand_range(50, -2, 2);
                            move_to.y += 16 * self.lcg_rand_range(50, -2, 2);
                        } else {
                            let r = self.lcg_rand_range(50, -1, 1);
                            dir = self.xy_direction(self.units[u].move_target.pos - sprite_pos)
                                + Direction((16 * r) as i8);
                            let r = self.lcg_rand_range(50, 0, 2);
                            length = Fp8::integer(8 + r * 4);
                            if !other_unit_is_moving && self.u_grounded_building(blocking_unit) {
                                length = length.mul_int(3);
                            }
                            move_to = sprite_pos + self.to_xy(self.direction_xy_fp8(dir, length));
                        }
                        if !self.is_in_inner_map_bounds(self.unit_inner_bounding_box(u, move_to))
                            || !self.is_reachable(sprite_pos, move_to)
                        {
                            move_to = sprite_pos;
                        } else {
                            let is_blocked_r = self.is_blocked(u, move_to);
                            if is_blocked_r.0 {
                                if is_blocked_r.1.is_none() {
                                    move_to = sprite_pos;
                                } else if other_unit_is_moving && !self.u_can_move(is_blocked_r.1) {
                                    move_to = sprite_pos;
                                }
                            }
                        }
                    }
                }
            } else {
                let r = self.get_region_at(sprite_pos);
                if self.regions.regions[r.idx()].walkable() {
                    let center = self.to_xy(self.regions.regions[r.idx()].center);
                    let rnd = self.lcg_rand_range(50, -2, 2);
                    let dir = self.xy_direction(center - sprite_pos) + Direction((16 * rnd) as i8);
                    let rnd = self.lcg_rand_range(50, 2, 4);
                    let mut length = Fp8::integer(rnd * 8);
                    let center_length = Fp8::integer(self.xy_length(center - sprite_pos));
                    if length > center_length - Fp8(1) {
                        length = center_length - Fp8(1);
                    }
                    move_to = sprite_pos + self.to_xy(self.direction_xy_fp8(dir, length));
                    if !self.is_reachable(sprite_pos, move_to) {
                        move_to = sprite_pos;
                    }
                } else {
                    let mut best_distance = i32::MAX;
                    let mut best_region = RegionId::NONE;
                    let mut last_center_pos = Xy::default();
                    for &n in &self.regions.regions[r.idx()].walkable_neighbors {
                        let n_center = self.to_xy(self.regions.regions[n.idx()].center);
                        last_center_pos = n_center;
                        let distance = self.xy_length(n_center - sprite_pos);
                        if distance < best_distance {
                            best_distance = distance;
                            best_region = n;
                        }
                    }
                    if best_region.is_some() {
                        let area = self.regions.regions[best_region.idx()].area;
                        let mut maybe_outside = false;
                        if sprite_pos.x + 32 < area.from.x {
                            maybe_outside = true;
                        }
                        if sprite_pos.x - 32 >= area.to.x {
                            maybe_outside = true;
                        }
                        if sprite_pos.y + 32 < area.from.y {
                            maybe_outside = true;
                        }
                        if sprite_pos.y - 32 >= area.to.y {
                            maybe_outside = true;
                        }
                        if maybe_outside {
                            // The original uses the last neighbor's center here, not the best region's.
                            let dir = self.xy_direction(last_center_pos - sprite_pos);
                            move_to = sprite_pos + self.to_xy(self.direction_xy_int(dir, 64));
                        } else {
                            move_to = self.pathfinder_adjust_destination(best_region, sprite_pos);
                            if move_to == sprite_pos {
                                move_to = sprite_pos - Xy::new(0, 64);
                            }
                        }
                    } else {
                        if !self.regions.regions[r.idx()]
                            .non_walkable_neighbors
                            .is_empty()
                        {
                            let size =
                                self.regions.regions[r.idx()].non_walkable_neighbors.len() as i32;
                            let random_index = self.lcg_rand_range(50, 0, size - 1) as usize;
                            let n =
                                self.regions.regions[r.idx()].non_walkable_neighbors[random_index];
                            let n_center = self.to_xy(self.regions.regions[n.idx()].center);
                            let mut length = self.xy_length(n_center - sprite_pos);
                            if length > 64 {
                                length = 64;
                            }
                            let dir = self.xy_direction(n_center - sprite_pos);
                            move_to = sprite_pos + self.to_xy(self.direction_xy_int(dir, length));
                        }
                    }
                }
            }

            move_to = self.restrict_move_target_to_valid_bounds(self.units[u].unit_type, move_to);
            if move_to != self.sprites[self.units[u].sprite].position {
                self.free_unit_path(u);
                if self.unit_is_at_move_target(f) || self.units[u].movement_flags & 4 != 0 {
                    self.set_unit_move_target(u, move_to);
                } else {
                    self.set_next_target_waypoint(f, move_to);
                    if self.units[u].next_movement_waypoint != move_to {
                        self.units[u].next_movement_waypoint = move_to;
                        self.u_set_movement_flag(f, 1);
                    }
                }
                let pos = self.sprites[self.units[u].sprite].position;
                let p = self.create_single_step_path(pos, move_to);
                self.units[u].path = p;
                self.units[u].terrain_no_collision_bounds = Rect::default();
                true
            } else {
                self.u_set_status_flag(u, unit_status::COLLISION);
                false
            }
        };
        if check_illegal {
            self.units[u].pathing_flags |= 2;
            self.units[u].movement_state = MovementState::MoveToLegal;
            false
        } else {
            self.units[u].pathing_flags &= !(2 | 4);
            if self.unit_is_at_move_target(f) || self.u_movement_flag(f, 4) {
                self.units[u].movement_state = MovementState::AtRest;
            } else {
                self.units[u].movement_state = MovementState::AnotherPath;
            }
            true
        }
    }

    pub(crate) fn movement_UM_Dormant(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        let mut rest = false;
        if self.u_collision(u) && self.u_ground_unit(u) {
            rest = true;
        }
        if !self.unit_is_at_move_target(f) {
            rest = true;
        }
        if self.units[u].position != self.units[u].next_target_waypoint {
            rest = true;
        }
        if rest {
            self.units[u].movement_state = MovementState::AtRest;
            return true;
        }
        false
    }

    pub(crate) fn movement_UM_Turret(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        ems.refresh_vision = false;
        let pos = self.sprites[self.units[u].sprite].position;
        self.set_unit_move_target(u, pos);
        let dir_error = self.units[u].desired_velocity_direction - self.units[u].heading;
        if dir_error != Direction(-128) {
            if dir_error >= Direction(-10) && dir_error <= Direction(10) {
                self.u_unset_movement_flag(f, 1);
            }
        }
        if self.u_status_flag(u, 0x2000000) {
            self.set_movement_flags(f, ems);
        } else {
            self.update_current_velocity_direction_towards_waypoint(f);
            self.set_movement_flags(f, ems);
            let dir = self.units[u].current_velocity_direction;
            self.update_unit_heading(f, dir);
        }
        false
    }

    pub(crate) fn movement_UM_Flyer(&mut self, u: UnitId, ems: &mut ExecuteMovementStruct) -> bool {
        let f = FlingyId::Unit(u);
        if self.sprites[self.units[u].sprite].position != self.units[u].move_target.pos {
            let move_target = self.restrict_unit_pos_to_bounds(
                self.units[u].move_target.pos,
                self.units[u].unit_type,
                self.map_bounds(),
            );
            if move_target != self.units[u].move_target.pos {
                self.set_flingy_move_target(f, move_target, UnitId::NONE);
                self.u_set_status_flag(u, unit_status::IMMOVABLE);
            }
        }
        self.update_unit_movement_values(f, ems);
        let being_repulsed = self.apply_repulse_field(u, ems);
        ems.position = self.restrict_unit_pos_to_bounds(
            ems.position,
            self.units[u].unit_type,
            self.map_bounds(),
        );
        self.finish_unit_movement(u, ems);
        if self.u_can_move(u)
            && !self.ut_building(self.units[u].unit_type)
            && self.ut(self.units[u].unit_type).id != UnitTypeId::ProtossInterceptor
        {
            let pos = self.units[u].position;
            let index = self.repulse_index(pos);
            if index != self.units[u].repulse_index {
                self.decrement_repulse_field(u);
                self.increment_repulse_field(u);
            }
            if being_repulsed {
                let target = self.units[u].move_target.pos;
                let pos = self.units[u].position;
                if std::cmp::max((target.x - pos.x).abs(), (target.y - pos.y).abs()) < 24 {
                    self.units[u].move_target.pos = pos;
                    self.units[u].next_movement_waypoint = pos;
                }
            }
        }
        false
    }

    pub(crate) fn movement_UM_AnotherPath(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let target = self.units[u].move_target.pos;
        let bug = self.consider_collision_with_unit_bug;
        if self.unit_path_to(u, target, bug, false) {
            self.units[u].movement_state = MovementState::FollowPath;
        } else {
            self.units[u].movement_state = MovementState::FailedPath;
        }
        false
    }

    pub(crate) fn movement_UM_StartPath(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let target = self.units[u].move_target.pos;
        let bug = self.consider_collision_with_unit_bug;
        if self.unit_path_to(u, target, bug, false) {
            let mut next_movement_state = MovementState::FollowPath;
            if self.units[u].user_action_flags & 2 != 0 {
                self.units[u].user_action_flags &= !2;
                if self.units[u].flingy_movement_type == 2 {
                    let delay = self.lcg_rand_range(51, 0, 2);
                    let p = self.units[u].path;
                    self.paths[p].delay = delay;
                    next_movement_state = MovementState::UIOrderDelay;
                }
            }
            self.units[u].movement_state = next_movement_state;
            true
        } else {
            self.units[u].movement_state = MovementState::FailedPath;
            false
        }
    }

    pub(crate) fn movement_UM_FollowPath(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.unit_update_path_movement_state(u, true) {
            return true;
        }
        let target = self.units[u].move_target.pos;
        let bug = self.consider_collision_with_unit_bug;
        if !self.unit_path_to(u, target, bug, false) {
            self.units[u].movement_state = MovementState::AnotherPath;
            return true;
        }
        let mut speed = self.units[u].next_speed;
        self.update_unit_movement_values(f, ems);
        if self.units[u].flingy_movement_type == 0 {
            speed = self.units[u].current_speed;
        }
        let collision_unit = self.check_ground_unit_movement_unit_collision(u, ems);
        if collision_unit.is_some() {
            let mut fix_collision = false;
            if self.check_unit_movement_terrain_collision(u, ems) {
                fix_collision = true;
            } else if self.units[u].velocity.x < Fp8(32) && self.units[u].velocity.y < Fp8(32) {
                fix_collision = true;
            } else if ems.speed != self.units[u].current_speed {
                fix_collision = true;
            } else {
                let pos = ems.position;
                let exact_pos = ems.exact_position;
                let velocity = self.units[u].velocity;
                ems.exact_position = self.units[u].exact_position
                    + XyFp8::new(velocity.x.div_int(2), velocity.y.div_int(2));
                ems.position = self.to_xy(ems.exact_position);
                if self.check_unit_movement_unit_collision(u, ems).is_some() {
                    let velocity = self.units[u].velocity;
                    ems.exact_position = self.units[u].exact_position
                        + XyFp8::new(velocity.x.div_int(4), velocity.y.div_int(4));
                    ems.position = self.to_xy(ems.exact_position);
                    if self.check_unit_movement_unit_collision(u, ems).is_some() {
                        ems.position = pos;
                        ems.exact_position = exact_pos;
                        fix_collision = true;
                    }
                }
            }
            if fix_collision {
                let id = self.get_unit_id(collision_unit);
                let p = self.units[u].path;
                self.paths[p].last_collision_unit = id;
                self.paths[p].last_collision_speed = speed;
                self.units[u].movement_state = MovementState::FixCollision;
                return true;
            }
        } else {
            if self.check_unit_movement_terrain_collision(u, ems) {
                let p = self.units[u].path;
                self.paths[p].last_collision_speed = speed;
                self.units[u].movement_state = MovementState::FixTerrain;
                return true;
            }
        }
        if self.sprites[self.units[u].sprite].position != ems.position {
            if self.units[u].pathing_collision_counter != 0 {
                if self.units[u].pathing_collision_counter > 2 {
                    self.units[u].pathing_collision_counter = 2;
                } else {
                    self.units[u].pathing_collision_counter -= 1;
                }
            }
        }
        self.finish_unit_movement(u, ems);
        if self.unit_is_at_move_target(f) {
            self.units[u].movement_state = MovementState::AtMoveTarget;
        } else {
            if self.units[u].path.is_some() {
                let p = self.units[u].path;
                if self.paths[p].delay != 0 {
                    self.paths[p].delay -= 1;
                } else {
                    self.paths[p].delay = 30;
                    self.units[u].movement_state = MovementState::ScoutPath;
                }
            }
        }
        false
    }

    pub(crate) fn movement_UM_ScoutPath(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        if self.unit_update_path_movement_state(u, true) {
            return true;
        }

        self.units[u].movement_state = MovementState::FollowPath;
        true
    }

    pub(crate) fn movement_UM_AtMoveTarget(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.units[u].path.is_some() {
            let p = self.units[u].path;
            self.free_path(p);
            self.units[u].path = PathId::NONE;
        }
        if self.units[u].next_movement_waypoint != self.units[u].move_target.pos {
            self.units[u].next_movement_waypoint = self.units[u].move_target.pos;
        }
        if !self.u_ground_unit(u) || self.u_movement_flag(f, 4) {
            self.units[u].movement_state = MovementState::AtRest;
        } else {
            self.units[u].movement_state = MovementState::CheckIllegal;
        }
        true
    }

    pub(crate) fn movement_UM_NewMoveTarget(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let p = self.units[u].path;
        self.paths[p].state_flags &= !1;
        if !self.unit_update_path_movement_state(u, true) {
            if self.units[u].path.is_some() {
                let p = self.units[u].path;
                self.free_path(p);
                self.units[u].path = PathId::NONE;
            }
            self.units[u].movement_state = MovementState::Repath;
        }
        true
    }

    pub(crate) fn movement_UM_Repath(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let mut collision_unit = self.consider_collision_with_unit_bug;
        if self.units[u].path.is_some() {
            let p = self.units[u].path;
            collision_unit = self.get_unit(self.paths[p].last_collision_unit);
            self.free_path(p);
            self.units[u].path = PathId::NONE;
        }
        self.consider_collision_with_unit_bug = UnitId::NONE;
        let target = self.units[u].move_target.pos;
        if self.unit_path_to(u, target, collision_unit, false) {
            self.units[u].movement_state = MovementState::FollowPath;
        } else {
            self.units[u].movement_state = MovementState::FailedPath;
        }
        true
    }

    pub(crate) fn movement_UM_UIOrderDelay(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        if self.unit_update_path_movement_state(u, true) {
            return true;
        }
        let p = self.units[u].path;
        if self.paths[p].delay == 0 {
            self.units[u].movement_state = MovementState::FollowPath;
            return true;
        }
        self.paths[p].delay -= 1;
        false
    }

    pub(crate) fn movement_UM_FixTerrain(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.units[u].pathing_collision_counter < 255 {
            self.units[u].pathing_collision_counter += 1;
        }
        if self.unit_update_path_movement_state(u, true) {
            return true;
        }
        let speed = self.paths[self.units[u].path].last_collision_speed;
        self.set_next_speed(f, speed);
        self.update_unit_movement_values(f, ems);
        if self.check_unit_movement_terrain_collision(u, ems)
            || self.check_unit_movement_unit_collision(u, ems).is_some()
        {
            self.update_unit_pathing_collision(u);
            let sprite_pos = self.sprites[self.units[u].sprite].position;
            if self.units[u].next_velocity_direction
                == self.xy_direction(self.units[u].next_movement_waypoint - sprite_pos)
            {
                let mut slide_free_direction = Direction(-1);
                let movement = ems.position - sprite_pos;
                let desired_quadrant =
                    self.direction_index(self.units[u].current_velocity_direction) / 64;
                if ems.position.x != sprite_pos.x
                    && (ems.position.y == sprite_pos.y
                        || self.check_unit_offset_terrain_collision(u, Xy::new(movement.x, 0)))
                {
                    if movement.x >= 0 {
                        if desired_quadrant == 0 {
                            slide_free_direction = Direction(0);
                        }
                        if desired_quadrant == 1 {
                            slide_free_direction = Direction(-128);
                        }
                    } else {
                        if desired_quadrant == 3 {
                            slide_free_direction = Direction(0);
                        }
                        if desired_quadrant == 2 {
                            slide_free_direction = Direction(-128);
                        }
                    }
                } else {
                    if movement.y < 0 {
                        if desired_quadrant == 0 {
                            slide_free_direction = Direction(64);
                        }
                        if desired_quadrant == 3 {
                            slide_free_direction = Direction(-64);
                        }
                    } else {
                        if desired_quadrant == 1 {
                            slide_free_direction = Direction(64);
                        }
                        if desired_quadrant == 2 {
                            slide_free_direction = Direction(-64);
                        }
                    }
                }
                let p = self.units[u].path;
                self.paths[p].slide_free_direction = slide_free_direction;

                self.units[u].movement_state = MovementState::TerrainSlide;
            } else {
                let dir = self.units[u].current_velocity_direction;
                self.update_unit_heading(f, dir);
            }
        } else {
            self.finish_unit_movement(u, ems);
            self.units[u].movement_flags |= 1;
            self.units[u].movement_state = MovementState::FollowPath;
        }
        false
    }

    pub(crate) fn movement_UM_FailedPath(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        self.units[u].pathing_collision_counter = 10;
        self.update_unit_pathing_collision(u);
        self.units[u].movement_state = MovementState::RetryPath;
        false
    }

    pub(crate) fn movement_UM_TerrainSlide(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.units[u].pathing_collision_counter < 255 {
            self.units[u].pathing_collision_counter += 1;
        }
        if self.unit_update_path_movement_state(u, true) {
            return true;
        }
        fn mv(
            sim: &mut Sim,
            u: UnitId,
            f: FlingyId,
            ems: &mut ExecuteMovementStruct,
            direction: Direction,
        ) {
            ems.pre_movement_flags = sim.units[u].movement_flags;
            sim.set_current_velocity_direction(f, direction);
            sim.update_current_speed_towards_waypoint(f);
            sim.set_movement_flags(f, ems);
            sim.set_movement_values(f, ems);
            ems.post_movement_flags = sim.units[u].movement_flags;
            sim.units[u].movement_flags = ems.pre_movement_flags;
        }
        self.units[u].movement_flags &= !1;
        let next_velocity_direction = self.units[u].next_velocity_direction;
        let dir = self.paths[self.units[u].path].slide_free_direction;
        mv(self, u, f, ems, dir);
        self.units[u].movement_flags |= 1;
        self.units[u].next_velocity_direction = next_velocity_direction;
        let dir = self.paths[self.units[u].path].slide_free_direction;
        self.set_desired_velocity_direction(f, dir);
        if self.check_unit_movement_unit_collision(u, ems).is_some()
            || self.check_unit_movement_terrain_collision(u, ems)
        {
            self.units[u].movement_state = MovementState::ForceMoveFree;
        } else {
            self.finish_unit_movement(u, ems);
            let next_speed = self.units[u].next_speed;
            let speed = self.paths[self.units[u].path].last_collision_speed;
            self.set_next_speed(f, speed);
            let dir = self.xy_direction(
                self.units[u].next_movement_waypoint - self.sprites[self.units[u].sprite].position,
            );
            mv(self, u, f, ems, dir);
            self.set_next_speed(f, next_speed);
            if !self.check_unit_movement_terrain_collision(u, ems) {
                self.units[u].movement_flags |= 1;
                self.units[u].movement_state = MovementState::FollowPath;
            }
        }
        false
    }

    pub(crate) fn movement_UM_TurnAndStart(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        let mut collision_unit = self.consider_collision_with_unit_bug;
        if self.units[u].path.is_some() {
            let p = self.units[u].path;
            collision_unit = self.get_unit(self.paths[p].last_collision_unit);
            self.free_path(p);
            self.units[u].path = PathId::NONE;
            self.consider_collision_with_unit_bug = collision_unit;
        }
        if self.unit_is_at_move_target(f) || self.units[u].movement_flags & 4 != 0 {
            self.units[u].movement_state = MovementState::AtMoveTarget;
            return true;
        }
        self.consider_collision_with_unit_bug = UnitId::NONE;
        let target = self.units[u].move_target.pos;
        if self.unit_path_to(u, target, collision_unit, false) {
            self.units[u].movement_state = MovementState::FaceTarget;
            false
        } else {
            self.units[u].movement_state = MovementState::FailedPath;
            true
        }
    }

    pub(crate) fn movement_UM_FaceTarget(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.unit_update_path_movement_state(u, true) {
            return true;
        }
        if self.unit_is_at_move_target(f) || self.units[u].movement_flags & 4 != 0 {
            self.units[u].movement_state = MovementState::AtMoveTarget;
            return true;
        }
        if self.units[u].next_velocity_direction
            == self.xy_direction(
                self.units[u].next_movement_waypoint - self.sprites[self.units[u].sprite].position,
            )
        {
            if self.paths[self.units[u].path].state_flags & 1 != 0 {
                self.units[u].movement_state = MovementState::NewMoveTarget;
            } else {
                self.units[u].movement_state = MovementState::FollowPath;
            }
            true
        } else {
            self.update_unit_movement_values(f, ems);
            let dir = self.units[u].current_velocity_direction;
            self.update_unit_heading(f, dir);
            false
        }
    }

    pub(crate) fn movement_UM_RetryPath(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        if self.unit_update_path_movement_state(u, false) {
            return true;
        }
        if self.units[u].pathing_collision_counter < 20 {
            self.units[u].pathing_collision_counter += 1;
            return false;
        }
        let target = self.units[u].move_target.pos;
        let bug = self.consider_collision_with_unit_bug;
        if self.unit_path_to(u, target, bug, false) {
            self.units[u].movement_state = MovementState::FollowPath;
            return true;
        }
        self.set_unit_immovable(u);
        self.units[u].movement_state = MovementState::AtMoveTarget;
        false
    }

    pub(crate) fn movement_UM_InitSeq(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        if self.u_status_flag(u, unit_status::ISCRIPT_NOBRK) {
            return false;
        }
        self.units[u].movement_state = MovementState::Init;
        true
    }

    pub(crate) fn movement_UM_ForceMoveFree(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.units[u].pathing_collision_counter < 255 {
            self.units[u].pathing_collision_counter += 1;
        }
        if self.unit_is_at_move_target(f) || self.u_movement_flag(f, 4) {
            self.units[u].movement_state = MovementState::AtMoveTarget;
            return false;
        }
        self.set_next_speed(f, Fp8(0));
        self.free_unit_path(u);
        self.units[u].movement_state = MovementState::TurnAndStart;
        true
    }

    pub(crate) fn movement_UM_FixCollision(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.unit_update_path_movement_state(u, false) {
            return true;
        }
        if self.units[u].pathing_collision_counter < 255 {
            self.units[u].pathing_collision_counter += 1;
        }
        let collision_unit = self.get_unit(self.paths[self.units[u].path].last_collision_unit);
        if collision_unit.is_none()
            || self.us_hidden(ThingyRef::Unit(collision_unit))
            || !self.unit_can_collide_with(u, collision_unit)
        {
            self.units[u].movement_state = MovementState::FollowPath;
            return false;
        }
        let cf = FlingyId::Unit(collision_unit);
        // Only read after the call below has set it, which is the only way to reach state 7.
        let mut slide_free_direction = Direction(0);
        let mut state = 1;
        let target_unit = self.units[u].move_target.unit;
        if target_unit.is_none()
            || !self.is_intersecting(
                self.unit_sprite_bounding_box(self.unit_main_unit(u)),
                self.unit_sprite_bounding_box(target_unit),
            )
        {
            if self.is_intersecting(
                self.unit_sprite_inner_bounding_box(collision_unit),
                self.unit_inner_bounding_box(u, self.units[u].move_target.pos),
            ) {
                if self.units[collision_unit].pathing_collision_counter >= 30 {
                    state = if target_unit.is_some() { 3 } else { 2 };
                } else if self.is_intersecting(
                    self.unit_inner_bounding_box(
                        collision_unit,
                        self.units[collision_unit].move_target.pos,
                    ),
                    self.unit_inner_bounding_box(u, self.units[u].move_target.pos),
                ) {
                    state = if target_unit.is_some() { 3 } else { 2 };
                }
            } else {
                if !self.is_intersecting(
                    self.unit_sprite_inner_bounding_box(collision_unit),
                    self.unit_inner_bounding_box(u, self.units[u].next_movement_waypoint),
                ) {
                    if self.u_movement_flag(cf, 2) {
                        let index = self
                            .direction_index(self.units[collision_unit].next_velocity_direction);
                        match self.cardinal_direction_from_to(u, collision_unit) {
                            0 => {
                                if index <= 64 || index >= 192 {
                                    state = 6;
                                }
                            }
                            1 => {
                                if index <= 128 {
                                    state = 6;
                                }
                            }
                            2 => {
                                if index >= 64 && index <= 192 {
                                    state = 6;
                                }
                            }
                            3 => {
                                if index == 0 || index >= 128 {
                                    state = 6;
                                }
                            }
                            _ => {}
                        }
                        if state == 1 {
                            if self.units[collision_unit].pathing_collision_counter <= 2 {
                                if !self.unit_is_at_move_target(cf) {
                                    let ms = self.units[collision_unit].movement_state;
                                    if ms == MovementState::FollowPath
                                        || ms == MovementState::ScoutPath
                                    {
                                        state = 6;
                                    } else if ms != MovementState::WaitFree {
                                        state = 4;
                                    }
                                }
                            }
                        }
                    }
                    if state == 1 {
                        if self.collision_get_slide_free_direction(
                            u,
                            collision_unit,
                            &mut slide_free_direction,
                        ) {
                            state = 7;
                        } else {
                            state = 5;
                        }
                    }
                }
                if state == 1 {
                    if self.units[collision_unit].pathing_collision_counter >= 30 {
                        state = 3;
                    } else if self.is_intersecting(
                        self.unit_inner_bounding_box(
                            collision_unit,
                            self.units[collision_unit].move_target.pos,
                        ),
                        self.unit_inner_bounding_box(u, self.units[u].next_movement_waypoint),
                    ) {
                        state = 3;
                    }
                }
            }
            if state == 1 {
                let collision_dir = self.xy_direction(
                    self.sprites[self.units[collision_unit].sprite].position
                        - self.sprites[self.units[u].sprite].position,
                );
                let mut cmp_dir = Direction(0);
                let index =
                    self.direction_index(self.units[collision_unit].next_velocity_direction);
                if index < 32 {
                    cmp_dir = Direction(0);
                } else if index < 96 {
                    cmp_dir = Direction(64);
                } else if index < 160 {
                    cmp_dir = Direction(-128);
                } else if index < 224 {
                    cmp_dir = Direction(-64);
                }
                if Fp8((cmp_dir - collision_dir).0 as i32).abs() > Fp8(64) {
                    state = 4;
                } else {
                    state = 6;
                }
            }
        }
        if self.current_frame - self.paths[self.units[u].path].creation_frame >= 7
            || state < 3
            || state > 5
        {
            match state {
                1 => {
                    self.set_unit_immovable(u);
                    self.u_unset_status_flag(u, unit_status::IMMOVABLE);
                    self.units[u].movement_state = MovementState::AtMoveTarget;
                }
                2 => {
                    self.set_unit_immovable(u);
                    self.units[u].movement_state = MovementState::AtMoveTarget;
                }
                3 => {
                    self.units[u].movement_state = MovementState::Repath;
                }
                4 => {
                    self.units[u].movement_state = MovementState::RepathMovers;
                }
                5 => {
                    self.units[u].movement_state = MovementState::TurnAndStart;
                    self.set_next_speed(f, Fp8(0));
                }
                6 => {
                    self.units[u].movement_state = MovementState::WaitFree;
                }
                7 => {
                    let p = self.units[u].path;
                    self.paths[p].slide_free_direction = slide_free_direction;
                    self.units[u].movement_state = MovementState::SlidePrep;
                }
                8 => {
                    self.units[u].movement_state = MovementState::GetFree;
                }
                _ => {}
            }
        } else {
            self.update_unit_pathing_collision(u);
        }
        false
    }

    pub(crate) fn movement_UM_WaitFree(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.units[u].pathing_collision_counter < 255 {
            self.units[u].pathing_collision_counter += 1;
        }
        if self.unit_update_path_movement_state(u, true) {
            return true;
        }
        let speed = self.paths[self.units[u].path].last_collision_speed;
        self.set_next_speed(f, speed);
        self.update_unit_movement_values(f, ems);
        if self.check_unit_movement_unit_collision(u, ems).is_some() {
            self.update_unit_pathing_collision(u);
            self.set_next_speed(f, Fp8(0));
            if self.units[u].next_velocity_direction
                != self.xy_direction(
                    self.units[u].next_movement_waypoint
                        - self.sprites[self.units[u].sprite].position,
                )
            {
                let dir = self.units[u].current_velocity_direction;
                self.update_unit_heading(f, dir);
            }
            if self.units[u].pathing_collision_counter >= 25 {
                if self.lcg_rand(51) < 0x7fff / 2 {
                    self.units[u].movement_state = MovementState::ForceMoveFree;
                } else {
                    self.units[u].movement_state = MovementState::RepathMovers;
                }
            }
        } else {
            if self.check_unit_movement_terrain_collision(u, ems) {
                self.units[u].movement_state = MovementState::Repath;
            } else {
                self.finish_unit_movement(u, ems);
                self.units[u].movement_state = MovementState::FollowPath;
            }
        }
        false
    }

    pub(crate) fn movement_UM_SlidePrep(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.unit_update_path_movement_state(u, true) {
            return true;
        }
        if self.units[u].flingy_movement_type == 0 {
            let p = self.units[u].path;
            if self.paths[p].last_collision_speed >= Fp8::integer(2) {
                self.paths[p].last_collision_speed = self.paths[p].last_collision_speed.div_int(2);
            } else if self.paths[p].last_collision_speed > Fp8::integer(1) {
                self.paths[p].last_collision_speed = Fp8::integer(1);
            }
        }
        let dir = self.units[u].next_velocity_direction;
        self.set_current_velocity_direction(f, dir);
        let speed = self.paths[self.units[u].path].last_collision_speed;
        self.set_next_speed(f, speed);
        self.units[u].movement_state = MovementState::SlideFree;
        true
    }

    pub(crate) fn movement_UM_SlideFree(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.units[u].pathing_collision_counter < 255 {
            self.units[u].pathing_collision_counter += 1;
        }
        if self.unit_update_path_movement_state(u, true) {
            return true;
        }
        self.units[u].movement_flags |= 1;
        let dir = self.paths[self.units[u].path].slide_free_direction;
        self.set_desired_velocity_direction(f, dir);
        let dir = self.units[u].current_velocity_direction;
        self.update_unit_heading(f, dir);
        if self.units[u].flingy_movement_type == 2 {
            self.units[u].current_speed = self.units[u].flingy_top_speed;
        } else {
            self.update_current_speed_towards_waypoint(f);
        }

        fn mv(sim: &mut Sim, u: UnitId, f: FlingyId, ems: &mut ExecuteMovementStruct) {
            ems.pre_movement_flags = sim.units[u].movement_flags;
            sim.set_movement_flags(f, ems);
            sim.set_movement_values(f, ems);
            ems.post_movement_flags = sim.units[u].movement_flags;
            sim.units[u].movement_flags = ems.pre_movement_flags;
        }

        let original_speed = self.units[u].current_speed;
        let original_velocity_direction = self.units[u].next_velocity_direction;
        let collision_unit = self.get_unit(self.paths[self.units[u].path].last_collision_unit);
        let mut next_collision_unit = UnitId::NONE;
        let mut force_move_free = false;
        let mut speed = original_speed;
        while speed > Fp8(0) {
            self.u_unset_movement_flag(f, 1);
            let dir = self.paths[self.units[u].path].slide_free_direction;
            self.set_current_velocity_direction(f, dir);
            self.set_next_speed(f, std::cmp::min(speed, Fp8::integer(1)));
            mv(self, u, f, ems);
            if self.check_unit_movement_unit_collision(u, ems).is_some()
                || self.check_unit_movement_terrain_collision(u, ems)
            {
                force_move_free = true;
                break;
            }
            self.finish_unit_movement(u, ems);
            self.units[u].next_velocity_direction = original_velocity_direction;
            self.update_current_velocity_direction_towards_waypoint(f);
            self.set_next_speed(f, original_speed);
            mv(self, u, f, ems);
            next_collision_unit = self.check_unit_movement_unit_collision(u, ems);
            if next_collision_unit != collision_unit {
                break;
            }
            speed -= Fp8::integer(1);
        }
        self.units[u].next_velocity_direction = original_velocity_direction;
        let dir = self.units[u].next_velocity_direction;
        self.set_current_velocity_direction(f, dir);
        self.set_next_speed(f, original_speed);
        if force_move_free {
            self.units[u].movement_state = MovementState::ForceMoveFree;
            return false;
        }
        if next_collision_unit.is_none() {
            self.u_set_movement_flag(f, 1);
            if self.current_frame - self.paths[self.units[u].path].creation_frame < 150 {
                self.units[u].movement_state = MovementState::FollowPath;
            } else {
                self.units[u].movement_state = MovementState::TurnAndStart;
            }
        }
        false
    }

    pub(crate) fn movement_UM_RepathMovers(
        &mut self,
        u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        self.free_unit_path(u);
        let move_target = self.units[u].move_target;
        let bug = self.consider_collision_with_unit_bug;
        if !self.unit_path_to(u, move_target.pos, bug, true) || self.u_immovable(u) {
            self.units[u].move_target = move_target;
            self.units[u].movement_state = MovementState::TurnAndStart;
            false
        } else {
            self.units[u].movement_state = MovementState::FaceTarget;
            true
        }
    }

    pub(crate) fn movement_UM_GetFree(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.units[u].pathing_collision_counter < 255 {
            self.units[u].pathing_collision_counter += 1;
        }
        if self.unit_update_path_movement_state(u, true) {
            return true;
        }
        let speed = self.paths[self.units[u].path].last_collision_speed;
        self.set_next_speed(f, speed);
        self.update_unit_movement_values(f, ems);
        let collision_unit = self.check_unit_movement_unit_collision(u, ems);
        if collision_unit.is_some() {
            if self.units[u].next_velocity_direction
                == self.xy_direction(
                    self.units[u].next_movement_waypoint
                        - self.sprites[self.units[u].sprite].position,
                )
            {
                let p = self.units[u].path;
                self.free_path(p);
                self.units[u].path = PathId::NONE;
            }
        } else {
            if self.check_unit_movement_terrain_collision(u, ems) {
                self.units[u].movement_state = MovementState::Repath;
            } else {
                self.finish_unit_movement(u, ems);
                self.units[u].movement_state = MovementState::FollowPath;
            }
        }
        false
    }

    pub(crate) fn movement_UM_Lump(
        &mut self,
        _u: UnitId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        false
    }

    pub(crate) fn movement_UM_MoveToLegal(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if self.units[u].path.is_none() {
            self.units[u].movement_state = MovementState::CheckIllegal;
            return true;
        }

        if self.units[u].pathing_flags & 4 != 0 {
            self.units[u].pathing_flags &= !4;
            self.u_set_status_flag(u, unit_status::COLLISION);
            if self.units[u].path.is_some() {
                let p = self.units[u].path;
                self.free_path(p);
                self.units[u].path = PathId::NONE;
            }
            self.units[u].movement_state = MovementState::AtRest;
            true
        } else {
            let p = self.units[u].path;
            if self.paths[p].state_flags & 1 != 0
                || self.paths[p].next != self.units[u].next_movement_waypoint
            {
                self.units[u].next_movement_waypoint = self.paths[p].next;
            }
            let moved = 'mv: {
                if !self.is_moving_along_path(u) {
                    break 'mv true;
                }
                self.update_unit_movement_values(f, ems);
                if self.unit_type_is_in_map_bounds(self.units[u].unit_type, ems.position) {
                    self.finish_unit_movement(u, ems);
                    false
                } else {
                    if self.units[u].next_velocity_direction
                        == self.xy_direction(
                            self.units[u].next_movement_waypoint
                                - self.sprites[self.units[u].sprite].position,
                        )
                    {
                        true
                    } else {
                        self.update_unit_movement_values(f, ems);
                        let dir = self.units[u].current_velocity_direction;
                        self.update_unit_heading(f, dir);
                        false
                    }
                }
            };
            if moved {
                if self.units[u].path.is_some() {
                    let p = self.units[u].path;
                    self.free_path(p);
                    self.units[u].path = PathId::NONE;
                }
                self.check_unit_collision(u);
                self.u_set_status_flag(u, unit_status::COLLISION);
                self.units[u].movement_state = MovementState::CheckIllegal;
            }
            false
        }
    }

    pub(crate) fn movement_UM_Hidden(
        &mut self,
        _u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        ems.refresh_vision = false;
        false
    }

    pub(crate) fn movement_UM_Bunker(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        ems.refresh_vision = false;
        self.update_current_velocity_direction_towards_waypoint(f);
        self.set_movement_flags(f, ems);
        let dir = self.units[u].current_velocity_direction;
        self.update_unit_heading(f, dir);
        false
    }

    pub(crate) fn movement_UM_LumpWannabe(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        if !self.unit_is_at_move_target(f) || self.u_movement_flag(f, 2) {
            self.update_unit_movement_values(f, ems);
            if self
                .check_ground_unit_movement_unit_collision(u, ems)
                .is_some()
                || self.check_unit_movement_terrain_collision(u, ems)
            {
                self.set_next_speed(f, Fp8(0));
                self.units[u].movement_flags = ems.post_movement_flags;
                let dir = self.units[u].current_velocity_direction;
                self.update_unit_heading(f, dir);
                let sprite = self.units[u].sprite;
                if ems.stopping_movement {
                    if !self.s_flag(sprite, sprite_flags::ISCRIPT_NOBRK) {
                        self.sprite_run_anim(sprite, Anim::WalkingToIdle);
                    }
                } else if ems.starting_movement {
                    self.sprite_run_anim(sprite, Anim::Walking);
                }

                let pos = self.sprites[self.units[u].sprite].position;
                self.set_flingy_move_target(f, pos, UnitId::NONE);
                self.stop_unit(u);
            } else {
                self.finish_unit_movement(u, ems);
            }
            false
        } else {
            self.units[u].movement_state = MovementState::Lump;
            true
        }
    }

    pub(crate) fn movement_UM_BldgTurret(
        &mut self,
        u: UnitId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let f = FlingyId::Unit(u);
        self.update_current_velocity_direction_towards_waypoint(f);
        self.set_movement_flags(f, ems);
        let dir = self.units[u].current_velocity_direction;
        self.update_unit_heading(f, dir);
        false
    }

    pub(crate) fn execute_movement(&mut self, u: UnitId) -> bool {
        let mut ems = ExecuteMovementStruct {
            refresh_vision: self.update_tiles,
            starting_movement: false,
            stopping_movement: false,
            speed: Fp8(0),
            position: Xy::default(),
            exact_position: XyFp8::default(),
            pre_movement_flags: 0,
            post_movement_flags: 0,
        };
        let ems = &mut ems;

        loop {
            let cont;
            match self.units[u].movement_state {
                MovementState::Init => cont = self.movement_UM_Init(u, ems),
                MovementState::InitSeq => cont = self.movement_UM_InitSeq(u, ems),
                MovementState::Lump => cont = self.movement_UM_Lump(u, ems),
                MovementState::Turret => cont = self.movement_UM_Turret(u, ems),
                MovementState::Bunker => cont = self.movement_UM_Bunker(u, ems),
                MovementState::BldgTurret => cont = self.movement_UM_BldgTurret(u, ems),
                MovementState::Hidden => cont = self.movement_UM_Hidden(u, ems),
                MovementState::Flyer => cont = self.movement_UM_Flyer(u, ems),

                MovementState::AtRest => cont = self.movement_UM_AtRest(u, ems),
                MovementState::Dormant => cont = self.movement_UM_Dormant(u, ems),
                MovementState::AtMoveTarget => cont = self.movement_UM_AtMoveTarget(u, ems),
                MovementState::CheckIllegal => cont = self.movement_UM_CheckIllegal(u, ems),
                MovementState::MoveToLegal => cont = self.movement_UM_MoveToLegal(u, ems),
                MovementState::LumpWannabe => cont = self.movement_UM_LumpWannabe(u, ems),
                MovementState::FailedPath => cont = self.movement_UM_FailedPath(u, ems),
                MovementState::RetryPath => cont = self.movement_UM_RetryPath(u, ems),
                MovementState::StartPath => cont = self.movement_UM_StartPath(u, ems),
                MovementState::UIOrderDelay => cont = self.movement_UM_UIOrderDelay(u, ems),
                MovementState::TurnAndStart => cont = self.movement_UM_TurnAndStart(u, ems),
                MovementState::FaceTarget => cont = self.movement_UM_FaceTarget(u, ems),
                MovementState::NewMoveTarget => cont = self.movement_UM_NewMoveTarget(u, ems),
                MovementState::AnotherPath => cont = self.movement_UM_AnotherPath(u, ems),
                MovementState::Repath => cont = self.movement_UM_Repath(u, ems),
                MovementState::RepathMovers => cont = self.movement_UM_RepathMovers(u, ems),
                MovementState::FollowPath => cont = self.movement_UM_FollowPath(u, ems),
                MovementState::ScoutPath => cont = self.movement_UM_ScoutPath(u, ems),
                MovementState::FixCollision => cont = self.movement_UM_FixCollision(u, ems),
                MovementState::WaitFree => cont = self.movement_UM_WaitFree(u, ems),
                MovementState::GetFree => cont = self.movement_UM_GetFree(u, ems),
                MovementState::SlidePrep => cont = self.movement_UM_SlidePrep(u, ems),
                MovementState::SlideFree => cont = self.movement_UM_SlideFree(u, ems),
                MovementState::ForceMoveFree => cont = self.movement_UM_ForceMoveFree(u, ems),
                MovementState::FixTerrain => cont = self.movement_UM_FixTerrain(u, ems),
                MovementState::TerrainSlide => cont = self.movement_UM_TerrainSlide(u, ems),

                other => panic!("fixme: movement state {:?}", other),
            }
            if !cont {
                break;
            }
        }
        ems.refresh_vision
    }
}
