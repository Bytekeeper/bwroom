use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Rect, Xy};

impl Sim {
    pub(crate) fn recede_creep(&mut self) {
        if self.creep_life.recede_timer != 0 {
            self.creep_life.recede_timer -= 1;
            return;
        }
        let lut: [i32; 9] = [1, 3, 5, 6, 7, 8, 9, 9, 9];
        self.creep_life.recede_timer = lut[self.creep_life.free_list_size >> 7];

        for i in 0..self.creep_life.lists.len() {
            if self.creep_life.lists[i].is_empty() {
                continue;
            }
            let size = self.creep_life.lists_size[i];
            let steps = self.lcg_rand_range(27, 0, size as i32 - 1);
            let mut it = self.creep_life.lists[i].first;
            for _ in 0..steps {
                it = self.creep_life.list_links[it].next;
            }
            let v = it;
            let creep_life = &mut self.creep_life;
            creep_life.lists[i].remove(&mut creep_life.list_links, v);
            creep_life.lists_size[i] -= 1;
            creep_life.remove_from_table(v);
            creep_life.entries[v].n_neighboring_creep_tiles = 9;
            creep_life
                .free_list
                .push_front(&mut creep_life.list_links, v);
            creep_life.free_list_size += 1;

            let tile_pos = self.creep_life.entries[v].tile_pos;
            let index = tile_pos.y * self.map_tile_width + tile_pos.x;
            self.tiles[index].flags &= !tile_flags::CREEP_RECEDING;
            self.set_tile_creep(tile_pos, false);
            break;
        }
    }

    pub fn tile_has_creep(&mut self, pos: Xy) -> bool {
        (self.tiles[self.tile_index(pos)].flags & tile_flags::HAS_CREEP) != 0
    }

    pub(crate) fn creep_is_being_sustained(&mut self, tile_pos: Xyu) -> bool {
        let pos = Xy::new(tile_pos.x as i32 * 32 + 16, tile_pos.y as i32 * 32 + 16);
        let mut area = Rect::default();
        area.from = pos - Xy::new(640, 400);
        area.to = pos + Xy::new(640, 400);
        if area.from.x < 0 {
            area.from.x = 0;
        } else if area.to.x >= self.map_width as i32 {
            area.to.x = self.map_width as i32 - 1;
        }
        if area.from.y < 0 {
            area.from.y = 0;
        } else if area.to.y >= self.map_height as i32 {
            area.to.y = self.map_height as i32 - 1;
        }
        let mut f = self.finder_begin(area, false);
        loop {
            let u = self.finder_next(&mut f);
            if u.is_none() {
                break;
            }
            if !self.u_grounded_building(u) {
                continue;
            }
            if !self.ut_building(self.units[u].unit_type) {
                continue;
            }
            if self.unit_race(self.units[u].unit_type) != RACE_ZERG {
                continue;
            }
            let u_position = self.sprites[self.units[u].sprite].position;
            let completed = self.u_completed(u);
            let bb = self.get_max_creep_bb(self.units[u].unit_type, u_position, completed);
            if tile_pos.x < bb.from.x {
                continue;
            }
            if tile_pos.y < bb.from.y {
                continue;
            }
            if tile_pos.x > bb.to.x {
                continue;
            }
            if tile_pos.y > bb.to.y {
                continue;
            }
            let diff = pos - u_position;
            let d = diff.x * diff.x * 25 + diff.y * diff.y * 64;
            if d > 320 * 320 * 25 {
                continue;
            }
            self.finder_end(f);
            return true;
        }
        self.finder_end(f);
        false
    }

    pub(crate) fn set_creep_receding(&mut self, tile_pos: Xyu) -> bool {
        if self.creep_life.free_list.is_empty() {
            return false;
        }
        let v = self.creep_life.free_list.first;
        self.creep_life
            .free_list
            .pop_front(&mut self.creep_life.list_links);
        self.creep_life.free_list_size = self.creep_life.free_list_size.wrapping_sub(1);
        let n_neighbors = self.count_neighboring_creep_tiles(tile_pos);
        self.creep_life.entries[v].n_neighboring_creep_tiles = n_neighbors;
        self.creep_life.entries[v].tile_pos = tile_pos;
        self.creep_life.lists[n_neighbors].push_front(&mut self.creep_life.list_links, v);
        self.creep_life.lists_size[n_neighbors] += 1;
        self.creep_life.insert_into_table(v);

        let index = tile_pos.y * self.map_tile_width + tile_pos.x;
        self.tiles[index].flags |= tile_flags::CREEP_RECEDING;
        true
    }

    pub(crate) fn remove_creep_provider(
        &mut self,
        unit_type: UnitTypeId,
        pos: Xy,
        is_completed: bool,
    ) -> bool {
        let mut flags_mask: u16 = tile_flags::CREEP_RECEDING;
        if !self.unit_is(unit_type, UnitTypeId::ZergExtractor) {
            flags_mask |= tile_flags::OCCUPIED;
        }
        let spreads_creep = self.unit_type_spreads_creep(unit_type, is_completed);
        let area = self.get_max_creep_bb(unit_type, pos, is_completed);
        let mut dy = area.from.y as i32 * 32 - pos.y + 16;
        let mut tile_y = area.from.y;
        while tile_y != area.to.y.wrapping_add(1) {
            let mut dx = area.from.x as i32 * 32 - pos.x + 16;
            let mut tile_x = area.from.x;
            while tile_x != area.to.x.wrapping_add(1) {
                'body: {
                    let index = tile_y * self.map_tile_width + tile_x;
                    if !self.tiles[index].flags & tile_flags::HAS_CREEP != 0 {
                        break 'body;
                    }
                    if self.tiles[index].flags & flags_mask != 0 {
                        break 'body;
                    }
                    if spreads_creep {
                        let d = dx * dx * 25 + dy * dy * 64;
                        if d > 320 * 320 * 25 {
                            break 'body;
                        }
                    }
                    if !self.creep_is_being_sustained(Xyu {
                        x: tile_x,
                        y: tile_y,
                    }) {
                        if !self.set_creep_receding(Xyu {
                            x: tile_x,
                            y: tile_y,
                        }) {
                            return false;
                        }
                    }
                }
                tile_x = tile_x.wrapping_add(1);
                dx += 32;
            }
            tile_y = tile_y.wrapping_add(1);
            dy += 32;
        }
        self.creep_life.check_dead_unit_timer = 0;
        true
    }

    pub(crate) fn remove_unit_creep_provider(&mut self, u: UnitId) -> bool {
        let unit_type = self.units[u].unit_type;
        let position = self.units[u].position;
        let completed = self.u_completed(u);
        self.remove_creep_provider(unit_type, position, completed)
    }

    pub(crate) fn remove_extractor_creep(
        &mut self,
        unit_type: UnitTypeId,
        pos: Xy,
        is_completed: bool,
    ) -> bool {
        let spreads_creep = self.unit_type_spreads_creep(unit_type, is_completed);
        let area = self.get_max_creep_bb(unit_type, pos, is_completed);
        let mut dy = area.from.y as i32 * 32 - pos.y + 16;
        let mut tile_y = area.from.y;
        while tile_y != area.to.y.wrapping_add(1) {
            let mut dx = area.from.x as i32 * 32 - pos.x + 16;
            let mut tile_x = area.from.x;
            while tile_x != area.to.x.wrapping_add(1) {
                'body: {
                    let index = tile_y * self.map_tile_width + tile_x;
                    if !self.tiles[index].flags & tile_flags::HAS_CREEP != 0 {
                        break 'body;
                    }
                    if spreads_creep {
                        let d = dx * dx * 25 + dy * dy * 64;
                        if d > 320 * 320 * 25 {
                            break 'body;
                        }
                    }
                    self.set_tile_creep(
                        Xyu {
                            x: tile_x,
                            y: tile_y,
                        },
                        false,
                    );
                }
                tile_x = tile_x.wrapping_add(1);
                dx += 32;
            }
            tile_y = tile_y.wrapping_add(1);
            dy += 32;
        }
        self.creep_life.check_dead_unit_timer = 0;
        true
    }

    pub(crate) fn add_creep_provider(&mut self, u: UnitId) {
        let pos = self.units[u].position;
        let completed = self.u_completed(u);
        let spreads_creep = self.unit_type_spreads_creep(self.units[u].unit_type, completed);
        let completed = self.u_completed(u);
        let area = self.get_max_creep_bb(self.units[u].unit_type, pos, completed);
        let mut dy = area.from.y as i32 * 32 - pos.y + 16;
        let mut tile_y = area.from.y;
        while tile_y != area.to.y.wrapping_add(1) {
            let mut dx = area.from.x as i32 * 32 - pos.x + 16;
            let mut tile_x = area.from.x;
            while tile_x != area.to.x.wrapping_add(1) {
                'body: {
                    let index = tile_y * self.map_tile_width + tile_x;
                    let flags = self.tiles[index].flags;
                    if !flags & tile_flags::CREEP_RECEDING != 0 {
                        break 'body;
                    }
                    if spreads_creep {
                        let d = dx * dx * 25 + dy * dy * 64;
                        if d > 320 * 320 * 25 {
                            break 'body;
                        }
                    }
                    let v = self.creep_life.find(Xyu {
                        x: tile_x,
                        y: tile_y,
                    });
                    if v.is_none() {
                        break 'body;
                    }
                    self.creep_life.remove_from_table(v);
                    let n = self.creep_life.entries[v].n_neighboring_creep_tiles;
                    self.creep_life.lists[n].remove(&mut self.creep_life.list_links, v);
                    self.creep_life.lists_size[n] = self.creep_life.lists_size[n].wrapping_sub(1);
                    self.creep_life.entries[v].n_neighboring_creep_tiles = 9;
                    self.creep_life
                        .free_list
                        .push_front(&mut self.creep_life.list_links, v);
                    self.creep_life.free_list_size += 1;

                    self.tiles[index].flags &= !tile_flags::CREEP_RECEDING;
                }
                tile_x = tile_x.wrapping_add(1);
                dx += 32;
            }
            tile_y = tile_y.wrapping_add(1);
            dy += 32;
        }
    }

    pub(crate) fn set_creep_building_tiles(&mut self, unit_type: UnitTypeId, pos: Xy) {
        if !self.unit_type_spreads_creep(unit_type, true) && self.ut_requires_creep(unit_type) {
            return;
        }

        self.set_unit_tiles_unoccupied(unit_type, pos);

        let placement_size = self.ut(unit_type).placement_size;
        let placement_x = placement_size.x as u32 / 32;
        let placement_y = placement_size.y as u32 / 32;
        let mut creep_area = Rectu::default();
        // This arithmetic is 32-bit unsigned in C++ and only then widens, so a wrap stays near 2^32.
        creep_area.from.x = (pos.x as u32 / 32).wrapping_sub(placement_x / 2) as usize;
        creep_area.from.y = (pos.y as u32 / 32).wrapping_sub(placement_y / 2) as usize;
        creep_area.to.x = creep_area.from.x.wrapping_add(placement_x as usize);
        creep_area.to.y = creep_area.from.y.wrapping_add(placement_y as usize);
        let mut rounded_corners = false;
        if self.ut_flag(unit_type, unit_flags::FLAG_80000000) {
            creep_area.from.x = creep_area.from.x.wrapping_sub(2);
            creep_area.from.y = creep_area.from.y.wrapping_sub(1);
            creep_area.to.x = creep_area.to.x.wrapping_add(2);
            creep_area.to.y = creep_area.to.y.wrapping_add(1);
            rounded_corners = true;
        }
        let mut y = creep_area.from.y;
        while y != creep_area.to.y {
            'y_body: {
                if y >= self.map_tile_height {
                    break 'y_body;
                }
                let mut x = creep_area.from.x;
                while x != creep_area.to.x {
                    'x_body: {
                        if x >= self.map_tile_width {
                            break 'x_body;
                        }
                        if rounded_corners {
                            if (x == creep_area.from.x || x == creep_area.to.x.wrapping_sub(1))
                                && (y == creep_area.from.y || y == creep_area.to.y.wrapping_sub(1))
                            {
                                break 'x_body;
                            }
                        }
                        if !self.tile_can_have_creep(Xyu { x, y }) {
                            break 'x_body;
                        }
                        if self.tiles[y * self.map_tile_width + x].flags & tile_flags::OCCUPIED != 0
                        {
                            break 'x_body;
                        }
                        self.set_tile_creep(Xyu { x, y }, true);
                    }
                    x = x.wrapping_add(1);
                }
            }
            y = y.wrapping_add(1);
        }

        self.set_unit_tiles_occupied(unit_type, pos);
    }

    pub(crate) fn tile_can_have_creep(&mut self, tile_pos: Xyu) -> bool {
        let index = tile_pos
            .y
            .wrapping_mul(self.map_tile_width)
            .wrapping_add(tile_pos.x);
        if self.tiles[index].flags & (tile_flags::UNBUILDABLE | tile_flags::PARTIALLY_WALKABLE) != 0
        {
            return false;
        }
        if tile_pos.y == self.map_tile_height.wrapping_sub(1) {
            return true;
        }
        if self.tiles[index + self.map_tile_width].flags & tile_flags::UNBUILDABLE != 0 {
            return false;
        }
        true
    }

    pub(crate) fn get_max_creep_bb(
        &mut self,
        unit_type: UnitTypeId,
        pos: Xy,
        unit_is_completed: bool,
    ) -> Rectu {
        let mut r = Rect::default();
        if self.unit_type_spreads_creep(unit_type, unit_is_completed) {
            r.from = pos - Xy::new(320, 200);
            r.to = pos + Xy::new(320, 200);
        } else {
            let ps = self.ut(unit_type).placement_size;
            r.from = Xy::new(
                (pos.x / 32 - ps.x / 32 / 2) * 32,
                (pos.y / 32 - ps.y / 32 / 2) * 32,
            );
            r.to = Xy::new(
                (r.from.x / 32 + ps.x / 32 - 1) * 32,
                (r.from.y / 32 + ps.y / 32 - 1) * 32,
            );
        }
        let mut rt = Rectu::default();
        // `/ 32u` in the C++ divides as unsigned, which changes the result for a negative `to`.
        if r.from.x <= 0 {
            rt.from.x = 0;
        } else {
            rt.from.x = (r.from.x as u32 / 32) as usize;
        }
        if r.from.y <= 0 {
            rt.from.y = 0;
        } else {
            rt.from.y = (r.from.y as u32 / 32) as usize;
        }
        if r.to.x >= self.map_width as i32 {
            rt.to.x = self.map_tile_width.wrapping_sub(1);
        } else {
            rt.to.x = (r.to.x as u32 / 32) as usize;
        }
        if r.to.y >= self.map_height as i32 {
            rt.to.y = self.map_tile_height.wrapping_sub(1);
        } else {
            rt.to.y = (r.to.y as u32 / 32) as usize;
        }
        rt
    }

    pub(crate) fn count_neighboring_creep_tiles(&mut self, tile_pos: Xyu) -> usize {
        let mut r = 0;
        let width = self.map_tile_width;
        let mut index = tile_pos.y.wrapping_mul(width).wrapping_add(tile_pos.x);
        index = index.wrapping_sub(width);
        index = index.wrapping_sub(1);
        let tiles = &self.tiles;
        let test = |index: usize| -> usize {
            if tiles[index].flags & tile_flags::HAS_CREEP != 0 {
                1
            } else {
                0
            }
        };
        if tile_pos.y != 0 {
            if tile_pos.x != 0 {
                r += test(index);
            }
            index = index.wrapping_add(1);
            r += test(index);
            index = index.wrapping_add(1);
            if tile_pos.x != width.wrapping_sub(1) {
                r += test(index);
            }
            index = index.wrapping_sub(2);
        }
        index = index.wrapping_add(width);
        if tile_pos.x != 0 {
            r += test(index);
        }
        index = index.wrapping_add(2);
        if tile_pos.x != width.wrapping_sub(1) {
            r += test(index);
        }
        index = index.wrapping_sub(2);
        index = index.wrapping_add(width);
        if tile_pos.y != self.map_tile_height.wrapping_sub(1) {
            if tile_pos.x != 0 {
                r += test(index);
            }
            index = index.wrapping_add(1);
            r += test(index);
            index = index.wrapping_add(1);
            if tile_pos.x != width.wrapping_sub(1) {
                r += test(index);
            }
        }
        r
    }

    pub(crate) fn set_tile_creep(&mut self, tile_pos: Xyu, has_creep: bool) {
        let mut tile_pos = tile_pos;
        let mut index = tile_pos
            .y
            .wrapping_mul(self.map_tile_width)
            .wrapping_add(tile_pos.x);
        if has_creep {
            self.tiles[index].flags |= tile_flags::HAS_CREEP;
        } else {
            self.tiles[index].flags &= !tile_flags::HAS_CREEP;
        }

        let width = self.map_tile_width;
        let height = self.map_tile_height;
        index = index.wrapping_sub(width);
        tile_pos.x = tile_pos.x.wrapping_sub(1);
        index = index.wrapping_sub(1);
        tile_pos.y = tile_pos.y.wrapping_sub(1);
        fn test(sim: &mut Sim, index: usize, tile_pos: Xyu) {
            if !sim.tiles[index].flags & tile_flags::HAS_CREEP != 0 {
                return;
            }
            if !sim.tiles[index].flags & tile_flags::CREEP_RECEDING != 0 {
                return;
            }
            let v = sim.creep_life.find(tile_pos);
            if v.is_none() {
                panic!("set_tile_creep: receding creep not found");
            }
            let n_neighbors = sim.count_neighboring_creep_tiles(tile_pos);
            let old = sim.creep_life.entries[v].n_neighboring_creep_tiles;
            if old == n_neighbors {
                return;
            }

            sim.creep_life.lists[old].remove(&mut sim.creep_life.list_links, v);
            sim.creep_life.lists_size[old] -= 1;
            sim.creep_life.entries[v].n_neighboring_creep_tiles = n_neighbors;
            sim.creep_life.lists[n_neighbors].push_front(&mut sim.creep_life.list_links, v);
            sim.creep_life.lists_size[n_neighbors] += 1;
        }
        if tile_pos.y < height {
            if tile_pos.x < width {
                test(self, index, tile_pos);
            }
            index = index.wrapping_add(1);
            tile_pos.x = tile_pos.x.wrapping_add(1);
            test(self, index, tile_pos);
            index = index.wrapping_add(1);
            tile_pos.x = tile_pos.x.wrapping_add(1);
            if tile_pos.x < width {
                test(self, index, tile_pos);
            }
            index = index.wrapping_sub(2);
            tile_pos.x = tile_pos.x.wrapping_sub(2);
        }
        index = index.wrapping_add(width);
        tile_pos.y = tile_pos.y.wrapping_add(1);
        if tile_pos.x < width {
            test(self, index, tile_pos);
        }
        index = index.wrapping_add(2);
        tile_pos.x = tile_pos.x.wrapping_add(2);
        if tile_pos.x < width {
            test(self, index, tile_pos);
        }
        index = index.wrapping_sub(2);
        tile_pos.x = tile_pos.x.wrapping_sub(2);
        index = index.wrapping_add(width);
        tile_pos.y = tile_pos.y.wrapping_add(1);
        if tile_pos.y < height {
            if tile_pos.x < width {
                test(self, index, tile_pos);
            }
            index = index.wrapping_add(1);
            tile_pos.x = tile_pos.x.wrapping_add(1);
            test(self, index, tile_pos);
            index = index.wrapping_add(1);
            tile_pos.x = tile_pos.x.wrapping_add(1);
            if tile_pos.x < width {
                test(self, index, tile_pos);
            }
        }
    }

    /// The C++ nullable `bool*` out-parameter is `Option<&mut bool>`.
    pub(crate) fn spread_creep(
        &mut self,
        unit_type: UnitTypeId,
        pos: Xy,
        out_any_tiles_occupied: Option<&mut bool>,
    ) -> bool {
        let mut target_tiles: [Vec<usize>; 8] = Default::default();
        let spreads_creep = self.unit_type_spreads_creep(unit_type, true);
        let area = self.get_max_creep_bb(unit_type, pos, true);
        let mut dy = (area.from.y as i32)
            .wrapping_mul(32)
            .wrapping_sub(pos.y)
            .wrapping_add(16);
        let mut any_tiles_occupied = false;
        let mut tile_y = area.from.y;
        while tile_y != area.to.y.wrapping_add(1) {
            let mut dx = (area.from.x as i32)
                .wrapping_mul(32)
                .wrapping_sub(pos.x)
                .wrapping_add(16);
            let mut tile_x = area.from.x;
            while tile_x != area.to.x.wrapping_add(1) {
                'body: {
                    let index = tile_y
                        .wrapping_mul(self.map_tile_width)
                        .wrapping_add(tile_x);
                    let flags = self.tiles[index].flags;
                    if flags & tile_flags::HAS_CREEP != 0 {
                        break 'body;
                    }
                    if !self.tile_can_have_creep(Xyu {
                        x: tile_x,
                        y: tile_y,
                    }) {
                        break 'body;
                    }
                    if flags & tile_flags::OCCUPIED != 0 {
                        if !any_tiles_occupied {
                            any_tiles_occupied = true;
                        }
                        break 'body;
                    }
                    if spreads_creep {
                        let d = dx * dx * 25 + dy * dy * 64;
                        if d > 320 * 320 * 25 {
                            break 'body;
                        }
                    }
                    let n = self.count_neighboring_creep_tiles(Xyu {
                        x: tile_x,
                        y: tile_y,
                    });
                    if n == 0 {
                        break 'body;
                    }
                    // The C++ list holds at most 240 entries and throws when it is full.
                    if target_tiles[n - 1].len() == 240 {
                        panic!("static_vector resized beyond capacity");
                    }
                    target_tiles[n - 1].push(index);
                }
                tile_x = tile_x.wrapping_add(1);
                dx = dx.wrapping_add(32);
            }
            tile_y = tile_y.wrapping_add(1);
            dy = dy.wrapping_add(32);
        }
        if let Some(out) = out_any_tiles_occupied {
            *out = any_tiles_occupied;
        }
        for i in (0..8).rev() {
            if target_tiles[i].is_empty() {
                continue;
            }
            let index = target_tiles[i][(self.lcg_rand(26) >> 4) as usize % target_tiles[i].len()];
            self.set_tile_creep(
                Xyu {
                    x: index % self.map_tile_width,
                    y: index / self.map_tile_width,
                },
                true,
            );
            return true;
        }
        false
    }

    pub(crate) fn spread_creep_completely(&mut self, unit_type: UnitTypeId, pos: Xy) {
        let ps = self.ut(unit_type).placement_size;
        let mut unit_area = Rectu::default();
        // The C++ does this in 32-bit unsigned numbers and only then widens the result.
        unit_area.from.x = (pos.x as u32 / 32).wrapping_sub(ps.x as u32 / 32 / 2) as usize;
        unit_area.from.y = (pos.y as u32 / 32).wrapping_sub(ps.y as u32 / 32 / 2) as usize;
        unit_area.to.x = unit_area.from.x.wrapping_add((ps.x as u32 / 32) as usize);
        unit_area.to.y = unit_area.from.y.wrapping_add((ps.y as u32 / 32) as usize);
        let first = unit_area
            .from
            .y
            .wrapping_mul(self.map_tile_width)
            .wrapping_add(unit_area.from.x);
        assert!(
            first < self.tiles.len(),
            "spread_creep_completely: tile out of range"
        );
        if unit_area.from != unit_area.to {
            let last = unit_area
                .to
                .y
                .wrapping_sub(1)
                .wrapping_mul(self.map_tile_width)
                .wrapping_add(unit_area.to.x)
                .wrapping_sub(1);
            assert!(
                last < self.tiles.len(),
                "spread_creep_completely: tile out of range"
            );
        }
        let mut y = unit_area.from.y;
        while y != unit_area.to.y {
            let mut x = unit_area.from.x;
            while x != unit_area.to.x {
                if self.tile_can_have_creep(Xyu { x, y }) {
                    self.set_tile_creep(Xyu { x, y }, true);
                }
                x = x.wrapping_add(1);
            }
            y = y.wrapping_add(1);
        }
        while self.spread_creep(unit_type, pos, None) {}
    }

    pub(crate) fn unit_type_spreads_creep(&self, ut: UnitTypeId, unit_is_completed: bool) -> bool {
        if self.unit_is(ut, UnitTypeId::ZergHatchery) && unit_is_completed {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergLair) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergHive) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergCreepColony) && unit_is_completed {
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
}
