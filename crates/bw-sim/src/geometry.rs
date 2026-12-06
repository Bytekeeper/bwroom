use crate::arena::*;
use crate::state::*;
use crate::tables::*;
use bw_types::ids::*;
use bw_types::{Direction, Fp8, Rect, Xy, XyFp8};

impl Sim {
    pub(crate) fn unit_can_move_from_to_region(
        &mut self,
        owner: i32,
        from: RegionId,
        to: RegionId,
    ) -> bool {
        if from == to {
            return true;
        }
        if owner >= 8 {
            return true;
        }
        let from_group_index = self.regions.regions[from.idx()].group_index;
        if from_group_index != self.regions.regions[to.idx()].group_index {
            return false;
        }
        for &r in self.regions.regions[to.idx()].walkable_neighbors.iter() {
            if r == from {
                return true;
            }
            if self.regions.regions[r.idx()].group_index == from_group_index {
                return true;
            }
        }
        for &r in self.regions.regions[to.idx()].non_walkable_neighbors.iter() {
            if r.idx() == 0 {
                continue;
            }
            if r == to {
                return true;
            }
        }
        false
    }

    pub(crate) fn cardinal_direction_from_to(&self, from_u: UnitId, to_u: UnitId) -> i32 {
        let a_bb = self.unit_sprite_inner_bounding_box(to_u);
        let b_bb = self.unit_sprite_inner_bounding_box(from_u);
        if a_bb.to.x < b_bb.from.x {
            return 3;
        }
        if a_bb.from.x > b_bb.to.x {
            return 1;
        }
        if a_bb.to.y < b_bb.from.y {
            return 0;
        }
        if a_bb.from.y > b_bb.to.y {
            return 2;
        }
        let up_distance = (a_bb.to.y - b_bb.from.y).abs();
        let right_distance = (a_bb.from.x - b_bb.to.x).abs();
        let down_distance = (a_bb.from.y - b_bb.to.y).abs();
        let left_distance = (a_bb.to.x - b_bb.from.x).abs();
        let distances: [i32; 4] = [right_distance, left_distance, down_distance, up_distance];
        let r: [i32; 4] = [1, 3, 2, 0];
        let mut best = 0;
        let mut best_score = distances[0];
        for i in 1..4 {
            if distances[i] < best_score {
                best = i;
                best_score = distances[i];
            }
        }
        r[best]
    }

    pub(crate) fn get_unique_sided_positions_within_bounds(
        &self,
        from: &mut Xy,
        to: &mut Xy,
        bounds: Rect,
    ) -> bool {
        let get_flags = |pos: Xy| -> i32 {
            let mut r = 0;
            if pos.y < bounds.from.y {
                r |= 8;
            }
            if pos.y > bounds.to.y {
                r |= 4;
            }
            if pos.x > bounds.to.x {
                r |= 2;
            }
            if pos.x < bounds.from.x {
                r |= 1;
            }
            r
        };

        let initial_from = *from;
        let initial_to = *to;

        let mut from_flags = get_flags(*from);
        let mut to_flags = get_flags(*to);

        loop {
            if (from_flags | to_flags) == 0 {
                return true;
            }
            if from_flags & to_flags != 0 {
                *from = initial_from;
                *to = initial_to;
                return false;
            }
            let visit = |flags: i32, from: Xy, to: Xy| -> Xy {
                let mut pos = Xy::default();
                if flags & 8 != 0 {
                    pos.x = from.x + (bounds.from.y - from.y) * (to.x - from.x) / (to.y - from.y);
                    pos.y = bounds.from.y;
                } else if flags & 4 != 0 {
                    pos.x = from.x + (bounds.to.y - from.y) * (to.x - from.x) / (to.y - from.y);
                    pos.y = bounds.to.y;
                } else if flags & 2 != 0 {
                    pos.x = bounds.to.x;
                    pos.y = from.y + (bounds.to.x - from.x) * (to.y - from.y) / (to.x - from.x);
                } else {
                    pos.x = bounds.from.x;
                    pos.y = from.y + (bounds.from.x - from.x) * (to.y - from.y) / (to.x - from.x);
                }
                pos
            };
            if from_flags != 0 {
                *from = visit(from_flags, *from, *to);
                from_flags = get_flags(*from);
            } else {
                *to = visit(to_flags, *from, *to);
                to_flags = get_flags(*to);
            }
        }
    }

    pub fn tile_index(&self, pos: Xy) -> usize {
        let ux = pos.x as usize / 32;
        let uy = pos.y as usize / 32;
        if ux >= self.map_tile_width || uy >= self.map_tile_height {
            panic!(
                "attempt to get tile index for invalid position {} {}",
                pos.x, pos.y
            );
        }
        uy * self.map_tile_width + ux
    }

    pub(crate) fn get_ground_height_at(&self, pos: Xy) -> i32 {
        let index = self.tile_index(pos);
        let tile_id = self.gfx_tiles[index];
        let megatile_index =
            self.cv5[tile_id.group_index()].mega_tile_index[tile_id.subtile_index()] as usize;
        let ux = pos.x as usize;
        let uy = pos.y as usize;
        let flags = self.vf4[megatile_index][uy / 8 % 4 * 4 + ux / 8 % 4];
        if flags & vf4_flags::HIGH != 0 {
            return 2;
        }
        if flags & vf4_flags::MIDDLE != 0 {
            return 1;
        }
        0
    }

    pub(crate) fn unit_type_is_in_map_bounds(&self, unit_type: UnitTypeId, pos: Xy) -> bool {
        let dimensions = self.ut(unit_type).dimensions;
        if pos.x - dimensions.from.x < 0 {
            return false;
        }
        if pos.y - dimensions.from.y < 0 {
            return false;
        }
        if (pos.x + dimensions.to.x) as usize >= self.map_width {
            return false;
        }
        if (pos.y + dimensions.to.y) as usize >= self.map_height {
            return false;
        }
        true
    }

    pub(crate) fn rect_is_in_map_bounds(&self, area: Rect) -> bool {
        if area.from.x < 0 {
            return false;
        }
        if area.to.x as usize > self.map_width {
            return false;
        }
        if area.from.y < 0 {
            return false;
        }
        if area.to.y as usize > self.map_height {
            return false;
        }
        true
    }

    pub(crate) fn is_in_inner_map_bounds(&self, area: Rect) -> bool {
        if area.from.x < 0 {
            return false;
        }
        if area.to.x as usize >= self.map_width {
            return false;
        }
        if area.from.y < 0 {
            return false;
        }
        if area.to.y as usize >= self.map_height {
            return false;
        }
        true
    }

    pub fn is_in_map_bounds(&self, pos: Xy) -> bool {
        (pos.x as usize) < self.map_width && (pos.y as usize) < self.map_height
    }

    pub(crate) fn rect_is_in_bounds(&self, area: Rect, bounds: Rect) -> bool {
        if area.from.x < bounds.from.x {
            return false;
        }
        if area.to.x > bounds.to.x {
            return false;
        }
        if area.from.y < bounds.from.y {
            return false;
        }
        if area.to.y > bounds.to.y {
            return false;
        }
        true
    }

    pub(crate) fn rect_is_in_inner_bounds(&self, area: Rect, bounds: Rect) -> bool {
        if area.from.x < bounds.from.x {
            return false;
        }
        if area.to.x >= bounds.to.x {
            return false;
        }
        if area.from.y < bounds.from.y {
            return false;
        }
        if area.to.y >= bounds.to.y {
            return false;
        }
        true
    }

    pub(crate) fn is_in_bounds(&self, pos: Xy, bounds: Rect) -> bool {
        pos.x >= bounds.from.x
            && pos.y >= bounds.from.y
            && pos.x < bounds.to.x
            && pos.y < bounds.to.y
    }

    pub(crate) fn is_in_inner_bounds(&self, pos: Xy, bounds: Rect) -> bool {
        pos.x >= bounds.from.x
            && pos.y >= bounds.from.y
            && pos.x <= bounds.to.x
            && pos.y <= bounds.to.y
    }

    pub(crate) fn translate_rect(&self, src: Rect, translation: Xy) -> Rect {
        Rect {
            from: src.from + translation,
            to: src.to + translation,
        }
    }

    pub(crate) fn square_at(&self, pos: Xy, half_width: i32) -> Rect {
        Rect {
            from: pos - Xy::new(half_width, half_width),
            to: pos + Xy::new(half_width, half_width),
        }
    }

    pub(crate) fn unit_type_bounding_box(&self, unit_type: UnitTypeId) -> Rect {
        let dimensions = self.ut(unit_type).dimensions;
        Rect {
            from: -dimensions.from,
            to: dimensions.to + Xy::new(1, 1),
        }
    }

    pub(crate) fn unit_type_bounding_box_at(&self, unit_type: UnitTypeId, origin: Xy) -> Rect {
        let dimensions = self.ut(unit_type).dimensions;
        Rect {
            from: origin - dimensions.from,
            to: origin + dimensions.to + Xy::new(1, 1),
        }
    }

    pub(crate) fn unit_bounding_box(&self, u: UnitId, origin: Xy) -> Rect {
        self.unit_type_bounding_box_at(self.units[u].unit_type, origin)
    }

    pub(crate) fn unit_sprite_bounding_box(&self, u: UnitId) -> Rect {
        let position = self.sprites[self.units[u].sprite].position;
        let dimensions = self.ut(self.units[u].unit_type).dimensions;
        Rect {
            from: position - dimensions.from,
            to: position + dimensions.to + Xy::new(1, 1),
        }
    }

    pub(crate) fn unit_type_inner_bounding_box(&self, unit_type: UnitTypeId) -> Rect {
        let dimensions = self.ut(unit_type).dimensions;
        Rect {
            from: -dimensions.from,
            to: dimensions.to,
        }
    }

    pub(crate) fn unit_type_inner_bounding_box_at(
        &self,
        unit_type: UnitTypeId,
        origin: Xy,
    ) -> Rect {
        let dimensions = self.ut(unit_type).dimensions;
        Rect {
            from: origin - dimensions.from,
            to: origin + dimensions.to,
        }
    }

    pub(crate) fn unit_inner_bounding_box(&self, u: UnitId, origin: Xy) -> Rect {
        self.unit_type_inner_bounding_box_at(self.units[u].unit_type, origin)
    }

    pub(crate) fn unit_sprite_inner_bounding_box(&self, u: UnitId) -> Rect {
        let position = self.sprites[self.units[u].sprite].position;
        let dimensions = self.ut(self.units[u].unit_type).dimensions;
        Rect {
            from: position - dimensions.from,
            to: position + dimensions.to,
        }
    }

    pub(crate) fn map_bounds(&self) -> Rect {
        Rect {
            from: Xy::new(0, 0),
            to: Xy::new(self.map_width as i32, self.map_height as i32),
        }
    }

    pub(crate) fn restrict_unit_pos_to_bounds(&self, pos: Xy, ut: UnitTypeId, bounds: Rect) -> Xy {
        let mut pos = pos;
        let bb = self.unit_type_bounding_box_at(ut, pos);
        if bb.from.x < bounds.from.x {
            pos.x -= bb.from.x - bounds.from.x;
        } else if bb.to.x >= bounds.to.x {
            pos.x -= bb.to.x - bounds.to.x;
        }
        if bb.from.y < bounds.from.y {
            pos.y -= bb.from.y - bounds.from.y;
        } else if bb.to.y >= bounds.to.y {
            pos.y -= bb.to.y - bounds.to.y;
        }
        pos
    }

    pub(crate) fn restrict_pos_to_map_bounds(&self, pos: Xy) -> Xy {
        let mut pos = pos;
        if pos.x < 0 {
            pos.x = 0;
        } else if pos.x >= self.map_width as i32 {
            pos.x = self.map_width as i32 - 1;
        }
        if pos.y < 0 {
            pos.y = 0;
        } else if pos.y >= self.map_height as i32 {
            pos.y = self.map_height as i32 - 1;
        }
        pos
    }

    pub(crate) fn is_inner_bb_move_target_in_valid_bounds(&self, bb: Rect) -> bool {
        let mb = self.map_bounds();
        self.rect_is_in_inner_bounds(
            bb,
            Rect {
                from: mb.from + Xy::new(0, 0),
                to: mb.to + Xy::new(0, -32),
            },
        )
    }

    pub(crate) fn restrict_move_target_to_valid_bounds(
        &self,
        ut: UnitTypeId,
        move_target: Xy,
    ) -> Xy {
        let mb = self.map_bounds();
        self.restrict_unit_pos_to_bounds(
            move_target,
            ut,
            Rect {
                from: mb.from + Xy::new(0, 0),
                to: mb.to + Xy::new(0, -32),
            },
        )
    }

    pub fn is_walkable(&self, pos: Xy) -> bool {
        let index = self.tile_index(pos);
        let tile = self.tiles[index];
        if tile.flags & tile_flags::HAS_CREEP != 0 {
            return true;
        }
        if tile.flags & tile_flags::PARTIALLY_WALKABLE != 0 {
            let ux = pos.x as usize;
            let uy = pos.y as usize;
            let megatile_index = self.tiles_mega_tile_index[index] as usize;
            let flags = self.vf4[megatile_index][uy / 8 % 4 * 4 + ux / 8 % 4];
            return flags & vf4_flags::WALKABLE != 0;
        }
        if tile.flags & tile_flags::WALKABLE != 0 {
            return true;
        }
        false
    }

    pub(crate) fn tiles_flags_and(
        &mut self,
        offset_x: usize,
        offset_y: usize,
        width: usize,
        height: usize,
        flags: i32,
    ) {
        if offset_x >= self.map_tile_width {
            panic!("attempt to mask tile out of bounds");
        }
        if offset_y >= self.map_tile_height {
            panic!("attempt to mask tile out of bounds");
        }
        if width > self.map_tile_width || offset_x + width > self.map_tile_width {
            panic!("attempt to mask tile out of bounds");
        }
        if height > self.map_tile_height || offset_y + height > self.map_tile_height {
            panic!("attempt to mask tile out of bounds");
        }
        let mut y = offset_y;
        while y != offset_y + height {
            let mut x = offset_x;
            while x != offset_x + width {
                let i = x + y * self.map_tile_width;
                self.tiles[i].flags &= flags as u16;
                x += 1;
            }
            y += 1;
        }
    }

    pub(crate) fn tiles_flags_or(
        &mut self,
        offset_x: usize,
        offset_y: usize,
        width: usize,
        height: usize,
        flags: i32,
    ) {
        if offset_x >= self.map_tile_width {
            panic!("attempt to mask tile out of bounds");
        }
        if offset_y >= self.map_tile_height {
            panic!("attempt to mask tile out of bounds");
        }
        if width > self.map_tile_width || offset_x + width > self.map_tile_width {
            panic!("attempt to mask tile out of bounds");
        }
        if height > self.map_tile_height || offset_y + height > self.map_tile_height {
            panic!("attempt to mask tile out of bounds");
        }
        let mut y = offset_y;
        while y != offset_y + height {
            let mut x = offset_x;
            while x != offset_x + width {
                let i = x + y * self.map_tile_width;
                self.tiles[i].flags |= flags as u16;
                x += 1;
            }
            y += 1;
        }
    }

    pub fn get_region_at(&self, pos: Xy) -> RegionId {
        let index = self.regions.tile_region_index[(pos.y as usize / 32)
            .wrapping_mul(256)
            .wrapping_add(pos.x as usize / 32)];
        if index >= 0x2000 {
            let mask_index = (pos.y as usize / 8 & 3) * 4 + (pos.x as usize / 8 & 3);
            let split = &self.regions.split_regions[index - 0x2000];
            if (split.mask as i32 & (1 << mask_index)) != 0 {
                split.b
            } else {
                split.a
            }
        } else {
            RegionId(index as u32)
        }
    }

    pub(crate) fn get_region_at_prefer_walkable(&self, pos: Xy) -> RegionId {
        let index = self.regions.tile_region_index[(pos.y as usize / 32)
            .wrapping_mul(256)
            .wrapping_add(pos.x as usize / 32)];
        if index >= 0x2000 {
            let split = &self.regions.split_regions[index - 0x2000];
            split.a
        } else {
            RegionId(index as u32)
        }
    }

    pub(crate) fn is_reachable(&self, from: Xy, to: Xy) -> bool {
        self.regions.regions[self.get_region_at(from).idx()].group_index
            == self.regions.regions[self.get_region_at(to).idx()].group_index
    }

    pub(crate) fn unit_can_reach(&self, u: UnitId, to: Xy) -> bool {
        if !self.units[u].pathing_flags & 1 != 0 {
            return true;
        }
        self.is_reachable(self.sprites[self.units[u].sprite].position, to)
    }

    pub(crate) fn unit_can_reach_unit(&self, from_u: UnitId, to_u: UnitId) -> bool {
        self.is_reachable(
            self.sprites[self.units[from_u].sprite].position,
            self.sprites[self.units[to_u].sprite].position,
        )
    }

    pub(crate) fn rect_difference(&self, a: Rect, b: Rect) -> Xy {
        let x;
        let y;
        if a.from.x > b.to.x {
            x = a.from.x - b.to.x;
        } else if b.from.x > a.to.x {
            x = b.from.x - a.to.x;
        } else {
            x = 0;
        }
        if a.from.y > b.to.y {
            y = a.from.y - b.to.y;
        } else if b.from.y > a.to.y {
            y = b.from.y - a.to.y;
        } else {
            y = 0;
        }

        Xy::new(x, y)
    }

    pub(crate) fn nearest_pos_in_rect(&self, pos: Xy, area: Rect) -> Xy {
        let mut pos = pos;
        if area.from.x > pos.x {
            pos.x = area.from.x;
        } else if area.to.x < pos.x {
            pos.x = area.to.x;
        }
        if area.from.y > pos.y {
            pos.y = area.from.y;
        } else if area.to.y < pos.y {
            pos.y = area.to.y;
        }
        pos
    }

    pub(crate) fn xy_length(&self, vec: Xy) -> i32 {
        let mut x: u32 = vec.x.wrapping_abs() as u32;
        let mut y: u32 = vec.y.wrapping_abs() as u32;
        if x < y {
            std::mem::swap(&mut x, &mut y);
        }
        if x / 4 < y {
            x = x
                .wrapping_sub(x / 16)
                .wrapping_add(y.wrapping_mul(3) / 8)
                .wrapping_sub(x / 64)
                .wrapping_add(y.wrapping_mul(3) / 256);
        }
        x as i32
    }

    pub(crate) fn xy_fp8_length(&self, vec: XyFp8) -> Fp8 {
        Fp8(self.xy_length(Xy::new(vec.x.0, vec.y.0)))
    }

    pub(crate) fn to_xy_fp8(&self, position: Xy) -> XyFp8 {
        XyFp8::new(Fp8::integer(position.x), Fp8::integer(position.y))
    }

    pub fn to_xy(&self, position: XyFp8) -> Xy {
        Xy::new(position.x.integer_part(), position.y.integer_part())
    }

    pub(crate) fn units_distance(&self, a: UnitId, b: UnitId) -> i32 {
        let a_rect = self.unit_sprite_bounding_box(a);
        let b_rect = self.unit_sprite_bounding_box(b);
        self.xy_length(self.rect_difference(a_rect, b_rect))
    }

    pub(crate) fn unit_distance_to(&self, u: UnitId, pos: Xy) -> i32 {
        self.xy_length(pos - self.nearest_pos_in_rect(pos, self.unit_sprite_bounding_box(u)))
    }

    pub(crate) fn atan(&self, x: Fp8) -> Direction {
        let mut x = x;
        let negative = x < Fp8(0);
        if negative {
            x = -x;
        }
        let uv = x.0 as u32;
        let r = TAN_TABLE.partition_point(|&e| e < uv);
        if negative {
            -Direction(r as i8)
        } else {
            Direction(r as i8)
        }
    }

    pub(crate) fn xy_direction(&self, pos: Xy) -> Direction {
        if pos.x == 0 {
            return if pos.y <= 0 {
                Direction(0)
            } else {
                Direction(-128)
            };
        }
        let mut r = self.atan(Fp8::integer(pos.y).div_int(pos.x));
        if pos.x > 0 {
            r = Direction(64) + r;
        } else {
            r = Direction(-64) + r;
        }
        r
    }

    pub(crate) fn direction_xy_fp8(&self, dir: Direction, length: Fp8) -> XyFp8 {
        let v = DIRECTION_TABLE[self.direction_index(dir)];
        XyFp8::new(v.x.mul(length), v.y.mul(length))
    }

    pub(crate) fn direction_xy_int(&self, dir: Direction, length: i32) -> XyFp8 {
        let v = DIRECTION_TABLE[self.direction_index(dir)];
        XyFp8::new(v.x.mul_int(length), v.y.mul_int(length))
    }

    pub(crate) fn direction_xy(&self, dir: Direction) -> XyFp8 {
        DIRECTION_TABLE[self.direction_index(dir)]
    }

    pub(crate) fn direction_index(&self, dir: Direction) -> usize {
        let v = dir.0 as i32;
        if v < 0 {
            (256 + v) as usize
        } else {
            v as usize
        }
    }

    pub(crate) fn direction_from_index(&self, index: usize) -> Direction {
        let mut v = index as i32;
        if v >= 128 {
            v = -(256 - v);
        }
        Direction(v as i8)
    }

    pub(crate) fn is_intersecting(&self, a: Rect, b: Rect) -> bool {
        if b.from.x > a.to.x {
            return false;
        }
        if b.from.y > a.to.y {
            return false;
        }
        if a.from.x > b.to.x {
            return false;
        }
        if a.from.y > b.to.y {
            return false;
        }
        true
    }
}
