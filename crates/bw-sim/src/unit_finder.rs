use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::{Rect, Xy};

impl Sim {
    pub(crate) fn rectangle_can_fit_at(&self, pos: Xy, width: i32, height: i32) -> bool {
        let mut area = Rect::default();
        area.from = pos - Xy::new(width / 2, width / 2);
        area.to = area.from + Xy::new(width, height);
        if !self.is_in_inner_map_bounds(area) {
            return false;
        }
        if !self.is_walkable(pos) {
            return false;
        }
        let mut inner = [0i32; 4];
        inner[0] = (height - 1) / 2;
        inner[1] = -(width - (width / 2) - 1);
        inner[2] = -(height - (height / 2) - 1);
        inner[3] = (width - 1) / 2;
        self.can_fit_at(pos, inner)
    }

    pub(crate) fn unit_type_can_fit_at(&self, unit_type: UnitTypeId, pos: Xy) -> bool {
        if !self.unit_type_is_in_map_bounds(unit_type, pos) {
            return false;
        }
        if !self.is_walkable(pos) {
            return false;
        }
        let dimensions = self.ut(unit_type).dimensions;
        let mut inner = [0i32; 4];
        inner[0] = dimensions.from.y;
        inner[1] = -dimensions.to.x;
        inner[2] = -dimensions.to.y;
        inner[3] = dimensions.from.x;
        self.can_fit_at(pos, inner)
    }

    pub(crate) fn can_fit_at(&self, pos: Xy, inner: [i32; 4]) -> bool {
        let c0 = &self.regions.contours[0];
        let mut i = c0.partition_point(|c| c.v[0] < pos.y);
        while i != 0 {
            i -= 1;
            if inner[0] + c0[i].v[0] < pos.y {
                break;
            }
            if inner[1] + c0[i].v[1] <= pos.x && inner[3] + c0[i].v[2] >= pos.x {
                return false;
            }
        }
        let c1 = &self.regions.contours[1];
        let mut i = c1.partition_point(|c| c.v[0] <= pos.x);
        while i != c1.len() {
            if inner[1] + c1[i].v[0] > pos.x {
                break;
            }
            if inner[2] + c1[i].v[1] <= pos.y && inner[0] + c1[i].v[2] >= pos.y {
                return false;
            }
            i += 1;
        }
        let c2 = &self.regions.contours[2];
        let mut i = c2.partition_point(|c| c.v[0] <= pos.y);
        while i != c2.len() {
            if inner[2] + c2[i].v[0] > pos.y {
                break;
            }
            if inner[1] + c2[i].v[1] <= pos.x && inner[3] + c2[i].v[2] >= pos.x {
                return false;
            }
            i += 1;
        }
        let c3 = &self.regions.contours[3];
        let mut i = c3.partition_point(|c| c.v[0] < pos.x);
        while i != 0 {
            i -= 1;
            if inner[3] + c3[i].v[0] < pos.x {
                break;
            }
            if inner[2] + c3[i].v[1] <= pos.y && inner[0] + c3[i].v[2] >= pos.y {
                return false;
            }
        }

        true
    }

    pub(crate) fn get_largest_blocking_unit(&self, u: UnitId, bounds: Rect) -> UnitId {
        let mut largest_unit_area = 0;
        let mut largest_unit = UnitId::NONE;
        let mut f = self.finder_begin(bounds, true);
        loop {
            let nu = self.finder_next(&mut f);
            if nu.is_none() {
                break;
            }
            if self.unit_can_collide_with(u, nu) && self.unit_finder_unit_in_bounds(nu, bounds) {
                let n_bb = self.unit_type_bounding_box(self.units[nu].unit_type);
                let p = (n_bb.to.x - n_bb.from.x) * (n_bb.to.y - n_bb.from.y);
                if p > largest_unit_area {
                    largest_unit_area = p;
                    largest_unit = nu;
                }
            }
        }
        self.finder_end(f);
        largest_unit
    }

    pub(crate) fn is_blocked(&self, u: UnitId, pos: Xy) -> (bool, UnitId) {
        let bounds = self.unit_inner_bounding_box(u, pos);
        if !self.is_in_inner_map_bounds(bounds) {
            return (true, UnitId::NONE);
        }
        let largest_unit = self.get_largest_blocking_unit(u, bounds);
        if largest_unit.is_none() {
            return (
                !self.unit_type_can_fit_at(self.units[u].unit_type, pos),
                UnitId::NONE,
            );
        }
        (true, largest_unit)
    }

    pub(crate) fn unit_finder_insert(&mut self, u: UnitId) {
        if self.ut_turret(self.units[u].unit_type) {
            return;
        }

        let bb = self.unit_sprite_inner_bounding_box(u);
        self.unit_finder_insert_bounds(u, bb);
    }

    pub(crate) fn unit_finder_reinsert(&mut self, u: UnitId) {
        if self.units[u].unit_finder_bounding_box.to.x == -1 {
            return;
        }
        let bb = self.unit_sprite_inner_bounding_box(u);
        self.unit_finder_reinsert_bounds(u, bb);
    }

    pub(crate) fn unit_finder_remove(&mut self, u: UnitId) {
        if self.units[u].unit_finder_bounding_box.to.x == -1 {
            return;
        }
        if self.unit_finder_search_index.get() != 0 {
            panic!("attempt to modify unit finder while search is active");
        }
        fn remove(vec: &mut Vec<UnitFinderEntry>, u: UnitId, value: i32) {
            let mut i = vec.partition_point(|a| a.value < value);
            while vec[i].u != u {
                i += 1;
            }
            vec.remove(i);
        }
        let bb = self.units[u].unit_finder_bounding_box;
        remove(&mut self.unit_finder_x, u, bb.from.x);
        remove(&mut self.unit_finder_x, u, bb.to.x);
        remove(&mut self.unit_finder_y, u, bb.from.y);
        remove(&mut self.unit_finder_y, u, bb.to.y);
        self.units[u].unit_finder_bounding_box = Rect {
            from: Xy::new(-1, -1),
            to: Xy::new(-1, -1),
        };
    }

    pub(crate) fn unit_finder_insert_bounds(&mut self, u: UnitId, bb: Rect) {
        if self.unit_finder_search_index.get() != 0 {
            panic!("attempt to modify unit finder while search is active");
        }
        fn insert(vec: &mut Vec<UnitFinderEntry>, u: UnitId, from_value: i32, to_value: i32) {
            let from_i = vec.partition_point(|a| a.value < from_value);
            vec.insert(
                from_i,
                UnitFinderEntry {
                    u,
                    value: from_value,
                },
            );
            let to_i = vec.partition_point(|a| a.value < to_value);
            vec.insert(to_i, UnitFinderEntry { u, value: to_value });
        }
        insert(&mut self.unit_finder_x, u, bb.from.x, bb.to.x);
        insert(&mut self.unit_finder_y, u, bb.from.y, bb.to.y);
        self.units[u].unit_finder_bounding_box = bb;
    }

    pub(crate) fn unit_finder_reinsert_bounds(&mut self, u: UnitId, bb: Rect) {
        if self.unit_finder_search_index.get() != 0 {
            panic!("attempt to modify unit finder while search is active");
        }
        fn reinsert(vec: &mut [UnitFinderEntry], u: UnitId, old_value: i32, new_value: i32) {
            if old_value == new_value {
                return;
            }
            let mut i = vec.partition_point(|a| a.value < old_value);
            while vec[i].u != u {
                i += 1;
            }
            if new_value > old_value {
                let mut ni = i + 1;
                while ni != vec.len() && vec[ni].value < new_value {
                    vec[i] = vec[ni];
                    i += 1;
                    ni += 1;
                }
                vec[i] = UnitFinderEntry {
                    u,
                    value: new_value,
                };
            } else {
                while i != 0 {
                    let ni = i;
                    i -= 1;
                    if vec[i].value <= new_value {
                        i += 1;
                        break;
                    }
                    vec[ni] = vec[i];
                }
                vec[i] = UnitFinderEntry {
                    u,
                    value: new_value,
                };
            }
        }
        let old = self.units[u].unit_finder_bounding_box;
        if bb.from.x <= old.from.x {
            reinsert(&mut self.unit_finder_x, u, old.from.x, bb.from.x);
            reinsert(&mut self.unit_finder_x, u, old.to.x, bb.to.x);
        } else {
            reinsert(&mut self.unit_finder_x, u, old.to.x, bb.to.x);
            reinsert(&mut self.unit_finder_x, u, old.from.x, bb.from.x);
        }
        if bb.from.y <= old.from.y {
            reinsert(&mut self.unit_finder_y, u, old.from.y, bb.from.y);
            reinsert(&mut self.unit_finder_y, u, old.to.y, bb.to.y);
        } else {
            reinsert(&mut self.unit_finder_y, u, old.to.y, bb.to.y);
            reinsert(&mut self.unit_finder_y, u, old.from.y, bb.from.y);
        }
        self.units[u].unit_finder_bounding_box = bb;
    }

    /// The four positions are indexes into `unit_finder_x` (left, right) and `unit_finder_y` (up, down).
    pub(crate) fn find_nearest_unit_from_indices(
        &self,
        pos: Xy,
        mut search_area: Rect,
        mut left_i: usize,
        mut up_i: usize,
        mut right_i: usize,
        mut down_i: usize,
        mut predicate: impl FnMut(UnitId) -> bool,
    ) -> UnitId {
        let x_begin = 0usize;
        let y_begin = 0usize;
        let x_end = self.unit_finder_x.len();
        let y_end = self.unit_finder_y.len();

        let mut best_distance = self.xy_length(Xy::new(
            std::cmp::max(pos.x - search_area.from.x, search_area.to.x - pos.x),
            std::cmp::max(pos.y - search_area.from.y, search_area.to.y - pos.y),
        ));
        let mut best_unit = UnitId::NONE;

        loop {
            let mut done = true;
            let prev_best_distance = best_distance;
            if left_i != x_begin {
                left_i -= 1;
                done = false;
                let u = self.unit_finder_x[left_i].u;
                let sp = self.sprites[self.units[u].sprite].position;
                if sp.x >= search_area.from.x {
                    if sp.y >= search_area.from.y && sp.y < search_area.to.y {
                        let d = self.xy_length(pos - sp);
                        if d < best_distance && predicate(u) {
                            best_distance = d;
                            best_unit = u;
                        }
                    }
                } else {
                    left_i = x_begin;
                }
            }
            if right_i != x_end {
                done = false;
                let u = self.unit_finder_x[right_i].u;
                let sp = self.sprites[self.units[u].sprite].position;
                if sp.x < search_area.to.x {
                    if sp.y >= search_area.from.y && sp.y < search_area.to.y {
                        let d = self.xy_length(pos - sp);
                        if d < best_distance && predicate(u) {
                            best_distance = d;
                            best_unit = u;
                        }
                    }
                    right_i += 1;
                } else {
                    right_i = x_end;
                }
            }
            if up_i != y_begin {
                done = false;
                up_i -= 1;
                let u = self.unit_finder_y[up_i].u;
                let sp = self.sprites[self.units[u].sprite].position;
                if sp.y >= search_area.from.y {
                    if sp.x >= search_area.from.x && sp.x < search_area.to.x {
                        let d = self.xy_length(pos - sp);
                        if d < best_distance && predicate(u) {
                            best_distance = d;
                            best_unit = u;
                        }
                    }
                } else {
                    up_i = y_begin;
                }
            }
            if down_i != y_end {
                done = false;
                let u = self.unit_finder_y[down_i].u;
                let sp = self.sprites[self.units[u].sprite].position;
                if sp.y < search_area.to.y {
                    if sp.x >= search_area.from.x && sp.x < search_area.to.x {
                        let d = self.xy_length(pos - sp);
                        if d < best_distance && predicate(u) {
                            best_distance = d;
                            best_unit = u;
                        }
                    }
                    down_i += 1;
                } else {
                    down_i = y_end;
                }
            }
            if best_distance != prev_best_distance {
                if search_area.from.x < pos.x - best_distance {
                    search_area.from.x = pos.x - best_distance;
                }
                if search_area.from.y < pos.y - best_distance {
                    search_area.from.y = pos.y - best_distance;
                }
                if search_area.to.x > pos.x + best_distance {
                    search_area.to.x = pos.x + best_distance;
                }
                if search_area.to.y > pos.y + best_distance {
                    search_area.to.y = pos.y + best_distance;
                }
            }
            if done {
                break;
            }
        }
        best_unit
    }

    pub(crate) fn find_nearest_unit(
        &self,
        pos: Xy,
        search_area: Rect,
        predicate: impl FnMut(UnitId) -> bool,
    ) -> UnitId {
        let x_i = self.unit_finder_x.partition_point(|a| a.value < pos.x);
        let y_i = self.unit_finder_y.partition_point(|a| a.value < pos.y);

        self.find_nearest_unit_from_indices(pos, search_area, x_i, y_i, x_i, y_i, predicate)
    }

    pub(crate) fn find_nearest_unit_to_unit(
        &self,
        u: UnitId,
        search_area: Rect,
        predicate: impl FnMut(UnitId) -> bool,
    ) -> UnitId {
        let sprite_pos = self.sprites[self.units[u].sprite].position;
        if self.us_hidden(ThingyRef::Unit(u)) {
            self.find_nearest_unit(sprite_pos, search_area, predicate)
        } else {
            let get = |vec: &Vec<UnitFinderEntry>, value: i32| -> usize {
                let mut i = vec.partition_point(|a| a.value < value);
                while vec[i].u != u {
                    i += 1;
                }
                i
            };
            let bb = self.units[u].unit_finder_bounding_box;
            let left_i = get(&self.unit_finder_x, bb.to.x);
            let up_i = get(&self.unit_finder_y, bb.to.y);
            let right_i = get(&self.unit_finder_x, bb.from.x) + 1;
            let down_i = get(&self.unit_finder_y, bb.from.y) + 1;
            self.find_nearest_unit_from_indices(
                sprite_pos,
                search_area,
                left_i,
                up_i,
                right_i,
                down_i,
                predicate,
            )
        }
    }

    // The index lists this as const, but it writes last_error, which is a plain field here. Every caller is non-const.
    pub(crate) fn find_unit_placement_in_bounds(
        &mut self,
        u: UnitId,
        pos: Xy,
        mut bounds: Rect,
        terrain_displaces_unit: bool,
    ) -> (bool, Xy) {
        if bounds.from.x < 0 {
            bounds.from.x = 0;
        }
        if bounds.from.y < 0 {
            bounds.from.y = 0;
        }
        if bounds.to.x >= self.map_width as i32 {
            bounds.to.x = self.map_width as i32 - 1;
        }
        if bounds.to.y >= self.map_height as i32 - 32 {
            bounds.to.y = self.map_height as i32 - 32 - 1;
        }
        let this = &*self;
        let u_ut = this.units[u].unit_type;
        let u_dimensions = this.ut(u_ut).dimensions;
        let blocking_unit_pred = |target: UnitId| -> bool {
            if this.unit_dead(target) {
                return false;
            }
            if this.u_no_collide(u) || this.u_no_collide(target) {
                return false;
            }
            let target_ut = this.units[target].unit_type;
            if this.ut_powerup(u_ut) {
                return this.u_grounded_building(target) || this.ut_powerup(target_ut);
            }
            if this.unit_is(target_ut, UnitTypeId::TerranStarport) {
                if this.unit_is(u_ut, UnitTypeId::TerranWraith) {
                    return true;
                }
                if this.unit_is(u_ut, UnitTypeId::TerranDropship) {
                    return true;
                }
                if this.unit_is(u_ut, UnitTypeId::TerranScienceVessel) {
                    return true;
                }
                if this.unit_is(u_ut, UnitTypeId::TerranBattlecruiser) {
                    return true;
                }
                if this.unit_is(u_ut, UnitTypeId::TerranValkyrie) {
                    return true;
                }
            }
            if this.unit_is(target_ut, UnitTypeId::ProtossRoboticsFacility) {
                if this.unit_is(u_ut, UnitTypeId::ProtossShuttle) {
                    return true;
                }
                if this.unit_is(u_ut, UnitTypeId::ProtossObserver) {
                    return true;
                }
            }
            if this.unit_is(target_ut, UnitTypeId::ProtossStargate) {
                if this.unit_is(u_ut, UnitTypeId::ProtossScout) {
                    return true;
                }
                if this.unit_is(u_ut, UnitTypeId::ProtossCarrier) {
                    return true;
                }
                if this.unit_is(u_ut, UnitTypeId::ProtossArbiter) {
                    return true;
                }
                if this.unit_is(u_ut, UnitTypeId::ProtossCorsair) {
                    return true;
                }
            }
            this.u_flying(u) == this.u_flying(target)
        };
        let blocking_unit =
            this.find_unit(this.unit_inner_bounding_box(u, pos), &blocking_unit_pred);
        if blocking_unit.is_none()
            && this.rect_is_in_bounds(
                this.unit_inner_bounding_box(u, pos),
                Rect {
                    from: Xy::new(0, 0),
                    to: Xy::new(this.map_width as i32, this.map_height as i32 - 32),
                },
            )
        {
            if this.u_flying(u) || this.unit_type_can_fit_at(u_ut, pos) {
                return (true, pos);
            }
            if !terrain_displaces_unit {
                self.last_error = 60;
                return (false, Xy::default());
            }
        }

        let mut find_result = Xy::default();

        let mut find = |pos: Xy, width: i32, height: i32| -> bool {
            let mut bb = Rect::default();
            bb.from.x = (pos.x as u32 / 8 * 8) as i32;
            bb.from.y = (pos.y as u32 / 8 * 8) as i32;
            bb.to.x = ((pos.x + width + 7) as u32 / 8 * 8) as i32;
            bb.to.y = ((pos.y + height + 7) as u32 / 8 * 8) as i32;
            if bb.from.x < bounds.from.x {
                bb.from.x = bounds.from.x;
            }
            if bb.from.y < bounds.from.y {
                bb.from.y = bounds.from.y;
            }
            if bb.to.x > bounds.to.x {
                bb.to.x = bounds.to.x;
            }
            if bb.to.y > bounds.to.y {
                bb.to.y = bounds.to.y;
            }

            if width > (u_dimensions.from.x + u_dimensions.to.x + 1) * 2 {
                bb.from.x = bb.from.x.wrapping_add(
                    ((u_dimensions.from.x + u_dimensions.to.x + 1 + 7) as u32 / 8 * 8) as i32,
                );
            }

            let mut search_bb = this.unit_inner_bounding_box(u, Xy::new(bb.from.x, bb.to.y));

            let mut x = bb.from.x;
            while x <= bb.to.x {
                if this.is_inner_bb_move_target_in_valid_bounds(search_bb) {
                    let n = this.find_unit(search_bb, &blocking_unit_pred);
                    if n.is_some() {
                        let n_position = this.sprites[this.units[n].sprite].position;
                        let n_dimensions = this.ut(this.units[n].unit_type).dimensions;
                        let mut inc = n_position.x + n_dimensions.to.x + 1 - search_bb.from.x;
                        inc += (8 - ((x + inc) & 7)) & 7;
                        search_bb.from.x += inc;
                        search_bb.to.x += inc;
                        x += inc;
                        continue;
                    } else {
                        let pos = Xy::new(x, bb.to.y);
                        if this.unit_can_reach(u, pos) {
                            if this.u_flying(u) || this.unit_type_can_fit_at(u_ut, pos) {
                                find_result = pos;
                                return true;
                            }
                        }
                    }
                }
                search_bb.from.x += 8;
                search_bb.to.x += 8;
                x += 8;
            }

            search_bb = this.unit_inner_bounding_box(u, Xy::new(bb.to.x, bb.to.y));

            let mut y = bb.to.y;
            while y >= bb.from.y {
                if this.is_inner_bb_move_target_in_valid_bounds(search_bb) {
                    let n = this.find_unit(search_bb, &blocking_unit_pred);
                    if n.is_some() {
                        let n_position = this.sprites[this.units[n].sprite].position;
                        let n_dimensions = this.ut(this.units[n].unit_type).dimensions;
                        let mut dec = search_bb.to.y - (n_position.y - n_dimensions.from.y - 1);
                        dec += (8 - ((y - dec) & 7)) & 7;
                        search_bb.from.y -= dec;
                        search_bb.to.y -= dec;
                        y -= dec;
                        continue;
                    } else {
                        let pos = Xy::new(bb.to.x, y);
                        if this.unit_can_reach(u, pos) {
                            if this.u_flying(u) || this.unit_type_can_fit_at(u_ut, pos) {
                                find_result = pos;
                                return true;
                            }
                        }
                    }
                }
                search_bb.from.y -= 8;
                search_bb.to.y -= 8;
                y -= 8;
            }

            if width > (u_dimensions.from.x + u_dimensions.to.x + 1) * 2 {
                bb.from.x = bb.from.x.wrapping_sub(
                    ((u_dimensions.from.x + u_dimensions.to.x + 1 + 7) as u32 / 8 * 8) as i32,
                );
            }

            search_bb = this.unit_inner_bounding_box(u, Xy::new(bb.to.x, bb.from.y));

            let mut x = bb.to.x;
            while x >= bb.from.x {
                if this.is_inner_bb_move_target_in_valid_bounds(search_bb) {
                    let n = this.find_unit(search_bb, &blocking_unit_pred);
                    if n.is_some() {
                        let n_position = this.sprites[this.units[n].sprite].position;
                        let n_dimensions = this.ut(this.units[n].unit_type).dimensions;
                        let mut dec = search_bb.to.x - (n_position.x - n_dimensions.from.x - 1);
                        dec += (8 - ((x - dec) & 7)) & 7;
                        search_bb.from.x -= dec;
                        search_bb.to.x -= dec;
                        x -= dec;
                        continue;
                    } else {
                        let pos = Xy::new(x, bb.from.y);
                        if this.unit_can_reach(u, pos) {
                            if this.u_flying(u) || this.unit_type_can_fit_at(u_ut, pos) {
                                find_result = pos;
                                return true;
                            }
                        }
                    }
                }
                search_bb.from.x -= 8;
                search_bb.to.x -= 8;
                x -= 8;
            }

            search_bb = this.unit_inner_bounding_box(u, Xy::new(bb.from.x, bb.from.y));

            let mut y = bb.from.y;
            while y <= bb.to.y {
                if this.is_inner_bb_move_target_in_valid_bounds(search_bb) {
                    let n = this.find_unit(search_bb, &blocking_unit_pred);
                    if n.is_some() {
                        let n_position = this.sprites[this.units[n].sprite].position;
                        let n_dimensions = this.ut(this.units[n].unit_type).dimensions;
                        let mut inc = n_position.y + n_dimensions.to.y + 1 - search_bb.from.y;
                        inc += (8 - ((y + inc) & 7)) & 7;
                        search_bb.from.y += inc;
                        search_bb.to.y += inc;
                        y += inc;
                        continue;
                    } else {
                        let pos = Xy::new(bb.from.x, y);
                        if this.unit_can_reach(u, pos) {
                            if this.u_flying(u) || this.unit_type_can_fit_at(u_ut, pos) {
                                find_result = pos;
                                return true;
                            }
                        }
                    }
                }
                search_bb.from.y += 8;
                search_bb.to.y += 8;
                y += 8;
            }

            false
        };

        let mut width = 8;
        let mut height = 8;
        if blocking_unit.is_some() {
            let blocking_dimensions = this.ut(this.units[blocking_unit].unit_type).dimensions;
            let new_width = u_dimensions.from.x + blocking_dimensions.to.x + 2;
            let new_height = u_dimensions.from.y + blocking_dimensions.to.y + 2;
            if new_width > width {
                width = new_width;
            }
            if new_height > height {
                height = new_height;
            }
        }
        loop {
            let npos = pos - Xy::new(width, height);
            if npos.x < bounds.from.x
                && npos.y < bounds.from.y
                && pos.x + width > bounds.to.x
                && pos.y + height > bounds.to.y
            {
                break;
            }
            if find(npos, width * 2, height * 2) {
                return (true, find_result);
            }
            width += 16;
            height += 16;
        }
        self.last_error = 60;
        (false, Xy::default())
    }

    pub(crate) fn find_unit_placement(
        &mut self,
        u: UnitId,
        pos: Xy,
        terrain_displaces_unit: bool,
    ) -> (bool, Xy) {
        self.find_unit_placement_in_bounds(
            u,
            pos,
            Rect {
                from: pos - Xy::new(128, 128),
                to: pos + Xy::new(127, 127),
            },
            terrain_displaces_unit,
        )
    }

    pub(crate) fn unit_can_collide_with(&self, u: UnitId, target: UnitId) -> bool {
        if target == u {
            return false;
        }
        if !self.units[target].pathing_flags & 1 != 0 {
            return false;
        }
        if self.u_no_collide(target) {
            return false;
        }
        if self.u_status_flag(target, unit_status::FLAG_400000) {
            if self.unit_target_is_enemy(u, target) {
                return false;
            }
        }
        if self.u_gathering(u) && !self.u_grounded_building(target) {
            if !self.u_gathering(target) {
                return false;
            }
            if self.units[u].order_type == OrderId::ReturnGas {
                return false;
            }
            if self.units[target].order_type != OrderId::WaitForGas {
                return false;
            }
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLarva) {
            if !self.u_grounded_building(target) {
                return false;
            }
        } else if self.unit_is(self.units[target].unit_type, UnitTypeId::ZergLarva) {
            return false;
        }
        true
    }

    pub(crate) fn unit_finder_units_intersecting(&self, a: UnitId, b: UnitId) -> bool {
        self.is_intersecting(
            self.units[a].unit_finder_bounding_box,
            self.units[b].unit_finder_bounding_box,
        )
    }

    pub(crate) fn unit_finder_unit_in_bounds(&self, u: UnitId, bounds: Rect) -> bool {
        self.is_intersecting(self.units[u].unit_finder_bounding_box, bounds)
    }

    pub(crate) fn check_unit_collision(&mut self, u: UnitId) {
        let area = self.unit_sprite_inner_bounding_box(u);
        let mut f = self.finder_begin(area, true);
        loop {
            let nu = self.finder_next(&mut f);
            if nu.is_none() {
                break;
            }
            if self.u_grounded_building(nu) {
                self.u_set_status_flag(u, unit_status::COLLISION);
            } else if !self.u_flying(nu) && (!self.u_gathering(nu) || self.u_grounded_building(u)) {
                if self.unit_finder_units_intersecting(u, nu) {
                    self.u_set_status_flag(nu, unit_status::COLLISION);
                }
            }
        }
        self.finder_end(f);
    }
}
