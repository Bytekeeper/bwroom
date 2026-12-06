//! Divides the map into regions, the coarse graph the pathfinder searches.
use crate::arena::*;
use crate::state::*;
use bw_types::{Fp8, Rect, Xy, XyFp8};

// The walk grid has fixed rows of 256 * 4. Coordinates can wrap below zero, as C++ size_t does,
// and then land in the previous row.
fn walk_index(walk_x: usize, walk_y: usize) -> usize {
    walk_y.wrapping_mul(256 * 4).wrapping_add(walk_x)
}

fn is_unwalkable(f: &[u8], walk_x: usize, walk_y: usize) -> bool {
    f[walk_index(walk_x, walk_y)] & 0x80 != 0
}

fn is_walkable(f: &[u8], walk_x: usize, walk_y: usize) -> bool {
    !f[walk_index(walk_x, walk_y)] & 0x80 != 0
}

fn set_unwalkable(f: &mut [u8], walk_x: usize, walk_y: usize) {
    f[walk_index(walk_x, walk_y)] |= 0x80;
}

fn is_dir_walkable(f: &[u8], walk_x: usize, walk_y: usize, dir: usize) -> bool {
    !f[walk_index(walk_x, walk_y)] & (1u8 << dir) != 0
}

fn is_dir_unwalkable(f: &[u8], walk_x: usize, walk_y: usize, dir: usize) -> bool {
    f[walk_index(walk_x, walk_y)] & (1u8 << dir) != 0
}

fn set_dir_unwalkable(f: &mut [u8], walk_x: usize, walk_y: usize, dir: usize) {
    f[walk_index(walk_x, walk_y)] |= 1u8 << dir;
}

fn flip_dir_walkable(f: &mut [u8], walk_x: usize, walk_y: usize, dir: usize) {
    f[walk_index(walk_x, walk_y)] ^= 1u8 << dir;
}

fn is_every_dir_walkable(f: &[u8], walk_x: usize, walk_y: usize) -> bool {
    f[walk_index(walk_x, walk_y)] & 0x7f == 0
}

fn is_2x2_walkable(f: &[u8], walk_x: usize, walk_y: usize) -> bool {
    if !is_walkable(f, walk_x, walk_y) {
        return false;
    }
    if !is_walkable(f, walk_x + 1, walk_y) {
        return false;
    }
    if !is_walkable(f, walk_x, walk_y + 1) {
        return false;
    }
    if !is_walkable(f, walk_x + 1, walk_y + 1) {
        return false;
    }
    true
}

fn count_4x1_walkable(f: &[u8], walk_x: usize, walk_y: usize) -> usize {
    let mut r = 0;
    if is_walkable(f, walk_x, walk_y) {
        r += 1;
    }
    if is_walkable(f, walk_x + 1, walk_y) {
        r += 1;
    }
    if is_walkable(f, walk_x + 2, walk_y) {
        r += 1;
    }
    if is_walkable(f, walk_x + 3, walk_y) {
        r += 1;
    }
    r
}

fn count_1x4_walkable(f: &[u8], walk_x: usize, walk_y: usize) -> usize {
    let mut r = 0;
    if is_walkable(f, walk_x, walk_y) {
        r += 1;
    }
    if is_walkable(f, walk_x, walk_y + 1) {
        r += 1;
    }
    if is_walkable(f, walk_x, walk_y + 2) {
        r += 1;
    }
    if is_walkable(f, walk_x, walk_y + 3) {
        r += 1;
    }
    r
}

fn contours_next(
    f: &[u8],
    map_walk_width: usize,
    map_walk_height: usize,
    next_x: &mut usize,
    next_y: &mut usize,
) -> bool {
    let mut x = *next_x;
    let mut y = *next_y;
    if x >= map_walk_width {
        panic!("create_contours::next: unreachable");
    }
    x = x / 4 * 4;
    let start_x = x;
    let start_y = y;
    while is_every_dir_walkable(f, x, y)
        && is_every_dir_walkable(f, x + 1, y)
        && is_every_dir_walkable(f, x + 2, y)
        && is_every_dir_walkable(f, x + 3, y)
    {
        x += 4;
        if x == map_walk_width {
            x = 0;
            y += 1;
            if y == map_walk_height {
                y = 0;
            }
        }
        if x == start_x && y == start_y {
            return false;
        }
    }
    while !is_walkable(f, x, y) || is_every_dir_walkable(f, x, y) {
        x += 1;
        if x == map_walk_width {
            panic!("create_contours: out of bounds");
        }
    }
    *next_x = x;
    *next_y = y;
    true
}

impl Sim {
    pub(crate) fn get_new_region(&mut self) -> RegionId {
        if self.regions.regions.len() >= 5000 {
            panic!("too many regions");
        }
        self.regions.regions.push(Region::default());
        RegionId::new(self.regions.regions.len() - 1)
    }

    pub(crate) fn set_unwalkable_flags(&self, f: &mut [u8]) {
        for y in 0..self.map_tile_height {
            for x in 0..self.map_tile_width {
                let mega_tile_index = self.tiles_mega_tile_index[y * self.map_tile_width + x];

                let mt = &self.vf4[(mega_tile_index & 0x7fff) as usize];
                for sy in 0..4 {
                    for sx in 0..4 {
                        if !mt[sy * 4 + sx] & vf4_flags::WALKABLE != 0 {
                            set_unwalkable(f, x * 4 + sx, y * 4 + sy);
                        }
                    }
                }
            }
        }
        // The bottom of the map lies under the game's interface, which makes it unwalkable.
        if self.map_walk_height >= 8 {
            for y in (self.map_walk_height - 8)..self.map_walk_height {
                for x in 0..20 {
                    set_unwalkable(f, x, y);
                }
                if self.map_walk_width >= 20 {
                    for x in (self.map_walk_width - 20)..self.map_walk_width {
                        set_unwalkable(f, x, y);
                    }
                }
                if y >= self.map_walk_height - 4 {
                    for x in 0..self.map_walk_width {
                        set_unwalkable(f, x, y);
                    }
                }
            }
        }

        if self.map_walk_width == 0 || self.map_walk_height == 0 {
            panic!("map width/height is zero");
        }

        for y in 0..self.map_walk_height {
            for x in 0..self.map_walk_width {
                if is_unwalkable(f, x, y) {
                    continue;
                }
                if y == 0 || is_unwalkable(f, x, y - 1) {
                    set_dir_unwalkable(f, x, y, 0);
                }
                if x == self.map_walk_width - 1 || is_unwalkable(f, x + 1, y) {
                    set_dir_unwalkable(f, x, y, 1);
                }
                if y == self.map_walk_height - 1 || is_unwalkable(f, x, y + 1) {
                    set_dir_unwalkable(f, x, y, 2);
                }
                if x == 0 || is_unwalkable(f, x - 1, y) {
                    set_dir_unwalkable(f, x, y, 3);
                }
            }
        }
    }

    pub(crate) fn create_region(&mut self, area: Rectu) -> RegionId {
        let r = self.get_new_region();
        let flags = self.regions.tile_region_index[area.from.y * 256 + area.from.x] as u16;
        if flags < 5000 {
            panic!("attempt to create region inside another region");
        }
        let region = &mut self.regions.regions[r.idx()];
        region.flags = flags;
        region.tile_area = area;
        region.tile_center.x = (area.from.x + area.to.x) / 2;
        region.tile_center.y = (area.from.y + area.to.y) / 2;
        let mut tile_count = 0;
        let index = r.idx();
        for y in area.from.y..area.to.y {
            for x in area.from.x..area.to.x {
                if self.regions.tile_region_index[y * 256 + x] < 5000 {
                    panic!("attempt to create overlapping region");
                }
                self.regions.tile_region_index[y * 256 + x] = (index as u16) as usize;
                tile_count += 1;
            }
        }
        self.regions.regions[r.idx()].tile_count = tile_count;
        r
    }

    pub(crate) fn create_unreachable_bottom_region(&mut self) {
        let r = self.create_region(Rectu {
            from: Xyu {
                x: 0,
                y: self.map_tile_height - 1,
            },
            to: Xyu {
                x: self.map_tile_width,
                y: self.map_tile_height,
            },
        });
        let map_width = self.map_width as i32;
        let map_height = self.map_height as i32;
        let region = &mut self.regions.regions[r.idx()];
        region.area = Rect {
            from: Xy::new(0, map_height - 32),
            to: Xy::new(map_width, map_height),
        };
        region.center.x =
            (Fp8::integer(region.area.from.x) + Fp8::integer(region.area.to.x)).div_int(2);
        region.center.y =
            (Fp8::integer(region.area.from.y) + Fp8::integer(region.area.to.y)).div_int(2);
        region.flags = 0x1ffd;
        region.group_index = 0x4000;
    }

    /// The first unmapped tile from (x, y) on, wrapping around the map: its value and position.
    pub(crate) fn find_empty_region(
        &self,
        mut x: usize,
        mut y: usize,
    ) -> Option<(usize, usize, usize)> {
        let bb = self.regions.tile_bounding_box;
        if x >= bb.to.x {
            x = bb.from.x;
            y = if y + 1 >= bb.to.y { bb.from.y } else { y + 1 };
        }
        let start_x = x;
        let start_y = y;
        loop {
            let index = self.regions.tile_region_index[y * 256 + x];
            if index >= 5000 {
                return Some((index, x, y));
            }
            x += 1;
            if x >= bb.to.x {
                x = bb.from.x;
                y = if y + 1 >= bb.to.y { bb.from.y } else { y + 1 };
            }
            if x == start_x && y == start_y {
                return None;
            }
        }
    }

    pub(crate) fn find_area(&self, begin_x: usize, begin_y: usize, index: usize) -> Rectu {
        let max_end_x = (begin_x + 8).min(self.map_tile_width);
        let max_end_y = (begin_y + 7).min(self.map_tile_height);

        let mut end_x = begin_x + 1;
        let mut end_y = begin_y + 1;
        let mut x_is_good = true;
        let mut y_is_good = true;
        let mut its_all_good = true;
        while (x_is_good || y_is_good) && (end_x != max_end_x && end_y != max_end_y) {
            if x_is_good {
                for y in begin_y..end_y {
                    if self.regions.tile_region_index[y * 256 + end_x] != index {
                        x_is_good = false;
                        break;
                    }
                }
            }
            if y_is_good {
                for x in begin_x..end_x {
                    if self.regions.tile_region_index[end_y * 256 + x] != index {
                        y_is_good = false;
                        break;
                    }
                }
            }

            if self.regions.tile_region_index[end_y * 256 + end_x] != index {
                its_all_good = false;
            }
            if its_all_good {
                if y_is_good {
                    end_y += 1;
                }
                if x_is_good {
                    end_x += 1;
                }
            } else {
                if y_is_good {
                    end_y += 1;
                } else if x_is_good {
                    end_x += 1;
                }
            }
        }

        let mut width = end_x - begin_x;
        let mut height = end_y - begin_y;
        if width > height * 3 {
            width = height * 3;
        } else if height > width * 3 {
            height = width * 3;
        }
        end_x = begin_x + width;
        end_y = begin_y + height;

        Rectu {
            from: Xyu {
                x: begin_x,
                y: begin_y,
            },
            to: Xyu { x: end_x, y: end_y },
        }
    }

    pub(crate) fn expand_region(&mut self, r: usize) {
        let map_tile_width = self.map_tile_width;
        let map_tile_height = self.map_tile_height;
        let region = &mut self.regions.regions[r];
        if region.tile_area.from.x > 0 {
            region.tile_area.from.x -= 1;
        }
        if region.tile_area.from.y > 0 {
            region.tile_area.from.y -= 1;
        }
        if region.tile_area.to.x < map_tile_width {
            region.tile_area.to.x += 1;
        }
        if region.tile_area.to.y < map_tile_height {
            region.tile_area.to.y += 1;
        }
        let begin_x = region.tile_area.from.x;
        let begin_y = region.tile_area.from.y;
        let end_x = region.tile_area.to.x;
        let end_y = region.tile_area.to.y;

        let flags = region.flags as usize;
        let index = r;

        let tri = &mut self.regions.tile_region_index;
        for _ in 0..2 {
            for y in begin_y..end_y {
                for x in begin_x..end_x {
                    if tri[y * 256 + x] == flags {
                        let is_neighbor = (x != 0 && tri[y * 256 + x - 1] == index)
                            || (x != map_tile_width - 1 && tri[y * 256 + x + 1] == index)
                            || (y != 0 && tri[(y - 1) * 256 + x] == index)
                            || (y != map_tile_height - 1 && tri[(y + 1) * 256 + x] == index);
                        if is_neighbor {
                            tri[y * 256 + x] = index;
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn get_neighbors(&self, tile_x: usize, tile_y: usize) -> [usize; 8] {
        let tri = &self.regions.tile_region_index;
        let test = |cond: bool, x: usize, y: usize| -> usize {
            if !cond { 0x1fff } else { tri[y * 256 + x] }
        };
        let w = self.map_tile_width;
        let h = self.map_tile_height;
        let left = tile_x.wrapping_sub(1);
        let up = tile_y.wrapping_sub(1);
        [
            test(tile_y > 0, tile_x, up),
            test(tile_x > 0, left, tile_y),
            test(tile_x + 1 < w, tile_x + 1, tile_y),
            test(tile_y + 1 < h, tile_x, tile_y + 1),
            test(tile_y > 0 && tile_x > 0, left, up),
            test(tile_y > 0 && tile_x + 1 < w, tile_x + 1, up),
            test(tile_y + 1 < h && tile_x > 0, left, tile_y + 1),
            test(tile_y + 1 < h && tile_x + 1 < w, tile_x + 1, tile_y + 1),
        ]
    }

    pub(crate) fn refresh_regions(&mut self, f: &[u8]) {
        for r in self.regions.regions.iter_mut() {
            let max = i32::MAX;
            let min = i32::MIN;
            r.area = Rect {
                from: Xy::new(max, max),
                to: Xy::new(min, min),
            };
            r.tile_count = 0;
        }
        for y in 0..self.map_tile_height {
            for x in 0..self.map_tile_width {
                let index = self.regions.tile_region_index[y * 256 + x];
                if index < 5000 {
                    let r = &mut self.regions.regions[index];
                    r.tile_count += 1;
                    let (x, y) = (x as i32, y as i32);
                    if r.area.from.x > x * 32 {
                        r.area.from.x = 32 * x;
                    }
                    if r.area.from.y > y * 32 {
                        r.area.from.y = 32 * y;
                    }
                    if r.area.to.x < (x + 1) * 32 {
                        r.area.to.x = 32 * (x + 1);
                    }
                    if r.area.to.y < (y + 1) * 32 {
                        r.area.to.y = 32 * (y + 1);
                    }
                }
            }
        }

        for r in self.regions.regions.iter_mut() {
            if r.tile_count == 0 {
                r.flags = 0x1fff;
            }
        }

        for r in 0..self.regions.regions.len() {
            if self.regions.regions[r].tile_count == 0 {
                continue;
            }

            self.regions.regions[r].walkable_neighbors.clear();
            self.regions.regions[r].non_walkable_neighbors.clear();

            let area = self.regions.regions[r].area;
            let mut y = area.from.y / 32;
            while y != area.to.y / 32 {
                let mut x = area.from.x / 32;
                while x != area.to.x / 32 {
                    'tile: {
                        if self.regions.tile_region_index[(y * 256 + x) as usize] != r {
                            break 'tile;
                        }
                        let neighbors = self.get_neighbors(x as usize, y as usize);
                        for i in 0..8 {
                            let nindex = neighbors[i];
                            if nindex == 0x1fff || nindex == r {
                                continue;
                            }
                            let nr_walkable = self.regions.regions[nindex].walkable();
                            let mut add = false;
                            if i < 4 || !self.regions.regions[r].walkable() || !nr_walkable {
                                add = true;
                            } else {
                                let walk_x = (x * 4) as usize;
                                let walk_y = (y * 4) as usize;
                                let w2 = |dx: isize, dy: isize| {
                                    is_2x2_walkable(
                                        f,
                                        walk_x.wrapping_add_signed(dx),
                                        walk_y.wrapping_add_signed(dy),
                                    )
                                };
                                if i == 4 {
                                    if w2(-2, -2) && w2(0, 0) {
                                        if w2(-2, 0) {
                                            add = true;
                                        } else if w2(0, -2) {
                                            add = true;
                                        }
                                    }
                                } else if i == 5 {
                                    if w2(4, -2) && w2(2, 0) {
                                        if w2(2, -2) {
                                            add = true;
                                        } else if w2(4, 0) {
                                            add = true;
                                        }
                                    }
                                } else if i == 6 {
                                    if w2(0, 2) && w2(-2, 4) {
                                        if w2(-2, 2) {
                                            add = true;
                                        } else if w2(0, 4) {
                                            add = true;
                                        }
                                    }
                                } else if i == 7 {
                                    if w2(2, 2) && w2(4, 4) {
                                        if w2(4, 2) {
                                            add = true;
                                        } else if w2(2, 4) {
                                            add = true;
                                        }
                                    }
                                }
                            }
                            if add {
                                let nr = RegionId::new(nindex);
                                let region = &mut self.regions.regions[r];
                                if nr_walkable {
                                    if !region.walkable_neighbors.contains(&nr) {
                                        region.walkable_neighbors.push(nr);
                                    }
                                } else {
                                    if !region.non_walkable_neighbors.contains(&nr) {
                                        region.non_walkable_neighbors.push(nr);
                                    }
                                }
                            }
                        }
                    }
                    x += 1;
                }
                y += 1;
            }

            let list = &mut self.regions.regions[r].non_walkable_neighbors;
            if !list.is_empty() {
                let last = list.len() - 1;
                for i in 0..list.len() {
                    if list[i] == RegionId::new(0) && i != last {
                        list.swap(i, last);
                    }
                }
            }
        }

        for r in self.regions.regions.iter_mut() {
            r.center = XyFp8::new(
                Fp8::integer((r.tile_center.x * 32 + 16) as i32),
                Fp8::integer((r.tile_center.y * 32 + 16) as i32),
            );
        }

        for r in self.regions.regions.iter_mut() {
            if r.group_index < 0x4000 {
                r.group_index = 0;
            }
        }
        let mut stack: Vec<usize> = Vec::new();
        let mut next_group_index = 1;
        for r in 0..self.regions.regions.len() {
            if self.regions.regions[r].group_index == 0 && self.regions.regions[r].tile_count != 0 {
                let group_index = next_group_index;
                next_group_index += 1;
                self.regions.regions[r].group_index = group_index;
                stack.push(r);
                while let Some(cr) = stack.pop() {
                    let cr_walkable = self.regions.regions[cr].walkable();
                    let count = if cr_walkable {
                        self.regions.regions[cr].walkable_neighbors.len()
                    } else {
                        self.regions.regions[cr].non_walkable_neighbors.len()
                    };
                    for k in 0..count {
                        let nr = if cr_walkable {
                            self.regions.regions[cr].walkable_neighbors[k]
                        } else {
                            self.regions.regions[cr].non_walkable_neighbors[k]
                        };
                        if self.regions.regions[nr.idx()].group_index == 0 {
                            self.regions.regions[nr.idx()].group_index = group_index;
                            stack.push(nr.idx());
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn create_regions(&mut self, f: &[u8]) {
        let mut region_tile_index;
        let mut region_x;
        let mut region_y;

        let bb = self.regions.tile_bounding_box;

        let mut next_x = bb.from.x;
        let mut next_y = bb.from.y;

        let mut has_expanded_all = false;
        let initial_regions_size = self.regions.regions.len();

        let mut prev_size = 7 * 8;

        loop {
            let mut start_x = next_x;
            let mut start_y = next_y;
            if start_x >= bb.to.x {
                start_x = bb.from.x;
                start_y += 1;
                if start_y >= bb.to.y {
                    start_y = bb.from.y;
                }
            }
            if let Some((index, x, y)) = self.find_empty_region(start_x, start_y) {
                region_tile_index = index;
                region_x = x;
                region_y = y;

                let mut area = self.find_area(region_x, region_y, region_tile_index);

                let mut size = (area.to.x - area.from.x) * (area.to.y - area.from.y);
                if size < prev_size {
                    let mut best_area = area;
                    let mut best_size = size;

                    for _ in 0..25 {
                        match self.find_empty_region(area.to.x, region_y) {
                            Some((index, x, y)) => {
                                region_tile_index = index;
                                region_x = x;
                                region_y = y;
                            }
                            None => break,
                        }
                        area = self.find_area(region_x, region_y, region_tile_index);
                        let size = (area.to.x - area.from.x) * (area.to.y - area.from.y);
                        if size > best_size {
                            best_size = size;
                            best_area = area;
                            if size >= prev_size {
                                break;
                            }
                        }
                    }

                    area = best_area;
                    size = best_size;
                }

                prev_size = size;

                next_x = area.to.x;
                next_y = area.from.y;

                if self.regions.regions.len() >= 5000 {
                    panic!("too many regions (nooks and crannies)");
                }

                let r = self.create_region(area);

                self.expand_region(r.idx());

                if size <= 6 && !has_expanded_all {
                    has_expanded_all = true;
                    for i in initial_regions_size..self.regions.regions.len() {
                        self.expand_region(i);
                    }
                }
            } else {
                if self.regions.regions.len() >= 5000 {
                    panic!("too many regions (nooks and crannies)");
                }
                break;
            }
        }

        self.refresh_regions(f);

        let mut n = 6;
        loop {
            for r in (0..self.regions.regions.len()).rev() {
                let region = &self.regions.regions[r];
                if region.tile_count == 0 || region.tile_count >= n || region.group_index >= 0x4000
                {
                    continue;
                }
                let mut smallest_neighbor: Option<usize> = None;
                let neighbors = region
                    .walkable_neighbors
                    .iter()
                    .chain(region.non_walkable_neighbors.iter());
                for nid in neighbors {
                    let nr = &self.regions.regions[nid.idx()];
                    if nr.tile_count == 0 || nr.group_index >= 0x4000 || nr.flags != region.flags {
                        continue;
                    }
                    if smallest_neighbor.is_none()
                        || nr.tile_count
                            < self.regions.regions[smallest_neighbor.unwrap()].tile_count
                    {
                        smallest_neighbor = Some(nid.idx());
                    }
                }
                if let Some(merge_into) = smallest_neighbor {
                    let r_area = region.area;
                    let r_tile_count = region.tile_count;
                    for y in
                        (r_area.from.y as u32 / 32) as usize..(r_area.to.y as u32 / 32) as usize
                    {
                        for x in
                            (r_area.from.x as u32 / 32) as usize..(r_area.to.x as u32 / 32) as usize
                        {
                            let index = &mut self.regions.tile_region_index[y * 256 + x];
                            if *index == r {
                                *index = merge_into;
                            }
                        }
                    }
                    self.regions.regions[merge_into].tile_count += r_tile_count;
                    self.regions.regions[r].tile_count = 0;
                    self.regions.regions[r].flags = 0x1fff;
                    let into = &mut self.regions.regions[merge_into];
                    if r_area.from.x < into.area.from.x {
                        into.area.from.x = r_area.from.x;
                    }
                    if r_area.from.y < into.area.from.y {
                        into.area.from.y = r_area.from.y;
                    }
                    if r_area.to.x > into.area.to.x {
                        into.area.to.x = r_area.to.x;
                    }
                    if r_area.to.y > into.area.to.y {
                        into.area.to.y = r_area.to.y;
                    }
                }
            }

            let mut n_non_empty_regions = 0;
            for r in self.regions.regions.iter() {
                if r.tile_count != 0 {
                    n_non_empty_regions += 1;
                }
            }
            if n_non_empty_regions < 2500 {
                break;
            }
            n += 2;
        }

        let mut reindex = vec![0usize; 5000];
        let mut new_region_count = 0;
        for i in 0..self.regions.regions.len() {
            let r = &mut self.regions.regions[i];
            r.walkable_neighbors.clear();
            r.non_walkable_neighbors.clear();
            if r.tile_count == 0 {
                continue;
            }
            let new_index = new_region_count;
            new_region_count += 1;
            reindex[i] = new_index;
            if i != new_index {
                // The source is dead after the C++ move, so a swap leaves the same live regions.
                self.regions.regions.swap(new_index, i);
            }
        }
        for y in 0..self.map_tile_height {
            for x in 0..self.map_tile_width {
                let index = &mut self.regions.tile_region_index[y * 256 + x];
                *index = reindex[*index];
            }
        }
        self.regions
            .regions
            .resize(new_region_count, Region::default());

        self.refresh_regions(f);

        self.regions.split_regions.clear();

        for y in 0..self.map_tile_height {
            for x in 0..self.map_tile_width {
                let index = y * self.map_tile_width + x;
                let tile = self.tiles[index];
                if !tile.flags & tile_flags::PARTIALLY_WALKABLE != 0 {
                    continue;
                }
                let neighbors = self.get_neighbors(x, y);
                let r = self.regions.tile_region_index[y * 256 + x];
                let r_walkable = self.regions.regions[r].walkable();
                let mut mask: u16 = 0;
                let megatile_index = self.tiles_mega_tile_index[index] as usize;
                for sy in 0..4 {
                    for sx in 0..4 {
                        let flags = self.vf4[megatile_index][sy * 4 + sx];
                        mask >>= 1;
                        if !flags & vf4_flags::WALKABLE != 0 {
                            mask |= 0x8000;
                        }
                    }
                }

                let walk_x = x * 4;
                let walk_y = y * 4;
                let mut r2: Option<usize> = None;
                if !r_walkable {
                    let mut n_walkable = [0usize; 4];
                    n_walkable[0] = count_4x1_walkable(f, walk_x, walk_y);
                    n_walkable[1] = count_1x4_walkable(f, walk_x, walk_y);
                    n_walkable[2] = count_1x4_walkable(f, walk_x + 3, walk_y);
                    n_walkable[3] = count_4x1_walkable(f, walk_x, walk_y + 3);
                    let mut highest_n = 0;
                    let mut highest_nindex = 0;
                    let mut i = 4;
                    while i != 0 {
                        i -= 1;
                        let n = n_walkable[i];
                        if n <= highest_n {
                            continue;
                        }
                        let nindex = neighbors[i];
                        if nindex == r {
                            continue;
                        }
                        if nindex < 0x2000 {
                            if nindex >= 5000 {
                                continue;
                            }
                            if self.regions.regions[nindex].walkable() {
                                highest_n = n;
                                highest_nindex = nindex;
                            }
                        } else {
                            let mut set = false;
                            if i == 0 && count_4x1_walkable(f, walk_x, walk_y.wrapping_sub(1)) != 0
                            {
                                set = true;
                            }
                            if i == 1 && count_1x4_walkable(f, walk_x.wrapping_sub(1), walk_y) != 0
                            {
                                set = true;
                            }
                            if i == 2 && count_1x4_walkable(f, walk_x + 4, walk_y) != 0 {
                                set = true;
                            }
                            if i == 3 && count_4x1_walkable(f, walk_x, walk_y + 4) != 0 {
                                set = true;
                            }
                            if set {
                                highest_n = n;
                                highest_nindex = nindex;
                            }
                        }
                    }
                    if highest_n != 0 {
                        if highest_nindex < 0x2000 {
                            r2 = Some(highest_nindex);
                        } else {
                            r2 = Some(self.regions.split_regions[highest_nindex - 0x2000].a.idx());
                        }
                    }
                } else {
                    let mut n_unwalkable = [0usize; 8];
                    n_unwalkable[0] = 4 - count_4x1_walkable(f, walk_x, walk_y);
                    n_unwalkable[1] = 4 - count_1x4_walkable(f, walk_x, walk_y);
                    n_unwalkable[2] = 4 - count_1x4_walkable(f, walk_x + 3, walk_y);
                    n_unwalkable[3] = 4 - count_4x1_walkable(f, walk_x, walk_y + 3);
                    n_unwalkable[4] = if is_walkable(f, walk_x, walk_y) { 0 } else { 1 };
                    n_unwalkable[5] = if is_walkable(f, walk_x + 3, walk_y) {
                        0
                    } else {
                        1
                    };
                    n_unwalkable[6] = if is_walkable(f, walk_x, walk_y + 3) {
                        0
                    } else {
                        1
                    };
                    n_unwalkable[7] = if is_walkable(f, walk_x + 3, walk_y + 3) {
                        0
                    } else {
                        1
                    };
                    let mut highest_n = 0;
                    let mut highest_nindex = 0;
                    let mut i = 8;
                    while i != 0 {
                        i -= 1;
                        let n = n_unwalkable[i];
                        if n <= highest_n {
                            continue;
                        }
                        let nindex = neighbors[i];
                        if nindex == r {
                            continue;
                        }
                        if nindex < 0x2000 {
                            if nindex >= 5000 {
                                continue;
                            }
                            if !self.regions.regions[nindex].walkable() {
                                highest_n = n;
                                highest_nindex = nindex;
                            }
                        } else {
                            let left = walk_x.wrapping_sub(1);
                            let up = walk_y.wrapping_sub(1);
                            let mut set = false;
                            if i == 0 && count_4x1_walkable(f, walk_x, up) != 4 {
                                set = true;
                            }
                            if i == 1 && count_1x4_walkable(f, left, walk_y) != 4 {
                                set = true;
                            }
                            if i == 2 && count_1x4_walkable(f, walk_x + 4, walk_y) != 4 {
                                set = true;
                            }
                            if i == 3 && count_4x1_walkable(f, walk_x, walk_y + 4) != 4 {
                                set = true;
                            }
                            if i == 4 && !is_walkable(f, left, up) {
                                set = true;
                            }
                            if i == 5 && !is_walkable(f, walk_x + 4, up) {
                                set = true;
                            }
                            if i == 6 && !is_walkable(f, left, walk_y + 4) {
                                set = true;
                            }
                            if i == 7 && !is_walkable(f, walk_x + 4, walk_y + 4) {
                                set = true;
                            }
                            if set {
                                highest_n = n;
                                highest_nindex = nindex;
                            }
                        }
                    }
                    if highest_n != 0 {
                        if highest_nindex < 0x2000 {
                            r2 = Some(highest_nindex);
                        } else {
                            r2 = Some(self.regions.split_regions[highest_nindex - 0x2000].b.idx());
                        }
                    }
                }
                if r2.is_none() || r2 == Some(r) {
                    mask = if r_walkable { 0 } else { 0xffff };
                } else if let Some(r2) = r2
                    && !r_walkable
                    && !self.regions.regions[r2].walkable()
                {
                    mask = 0xffff;
                }
                self.regions.tile_region_index[y * 256 + x] =
                    0x2000 + self.regions.split_regions.len();
                let r_id = RegionId::new(r);
                let r2_or_r = RegionId::new(r2.unwrap_or(r));
                if r_walkable {
                    self.regions.split_regions.push(SplitRegion {
                        mask,
                        a: r_id,
                        b: r2_or_r,
                    });
                } else {
                    self.regions.split_regions.push(SplitRegion {
                        mask,
                        a: r2_or_r,
                        b: r_id,
                    });
                }
            }
        }
    }

    pub(crate) fn create_contours(&mut self, f: &mut [u8]) {
        self.regions.contours = Default::default();

        let map_walk_width = self.map_walk_width;
        let map_walk_height = self.map_walk_height;

        let mut next_x = 0;
        let mut next_y = 0;

        while contours_next(f, map_walk_width, map_walk_height, &mut next_x, &mut next_y) {
            let clut: [i32; 16] = [-1, -1, 8, -1, 8, 8, -1, 8, 0, -1, 8, 0, 7, 8, -1, 7];
            let nlut: [i32; 16] = [8, -1, 8, 8, -1, 8, -1, -1, 7, -1, 8, 7, 0, 8, -1, 0];

            let mut x: usize = next_x;
            let mut y: usize = next_y;

            if is_dir_walkable(f, x, y, 0)
                && is_dir_walkable(f, x, y, 1)
                && is_dir_unwalkable(f, x, y, 2)
            {
                y = y.wrapping_add(1);
                x = x.wrapping_sub(1);
            }
            let mut first_unwalkable_dir: usize = 0;
            let mut lut1val: i32 = if is_dir_unwalkable(f, x, y, 0) && is_dir_unwalkable(f, x, y, 3)
            {
                0
            } else {
                1
            };
            for i in 0..4 {
                if is_dir_unwalkable(f, x, y, i) {
                    first_unwalkable_dir = i;
                    break;
                }
            }

            let clut_index = first_unwalkable_dir + 4 * lut1val as usize;
            let start_cx = (clut[clut_index * 2] as usize).wrapping_add(x.wrapping_mul(8)) as i32;
            let start_cy =
                (clut[clut_index * 2 + 1] as usize).wrapping_add(y.wrapping_mul(8)) as i32;

            flip_dir_walkable(f, x, y, first_unwalkable_dir);

            let mut cx = start_cx;
            let mut cy = start_cy;

            let mut cur_dir = first_unwalkable_dir;
            loop {
                let next_dir = (cur_dir + 1) & 3;
                let relx: isize = if next_dir == 1 {
                    1
                } else if next_dir == 3 {
                    -1
                } else {
                    0
                };
                let rely: isize = if next_dir == 0 {
                    -1
                } else if next_dir == 2 {
                    1
                } else {
                    0
                };
                flip_dir_walkable(f, x, y, cur_dir);
                let mut next_walkable: i32 = 0;
                if is_dir_walkable(f, x, y, next_dir) {
                    next_walkable = 1;
                    while is_dir_unwalkable(
                        f,
                        x.wrapping_add_signed(relx),
                        y.wrapping_add_signed(rely),
                        cur_dir,
                    ) {
                        x = x.wrapping_add_signed(relx);
                        y = y.wrapping_add_signed(rely);
                        flip_dir_walkable(f, x, y, cur_dir);
                        if is_dir_unwalkable(f, x, y, next_dir) {
                            next_walkable = 0;
                            break;
                        }
                    }
                }
                let nlut_index = cur_dir + 4 * next_walkable as usize;

                let nx = (nlut[nlut_index * 2] as usize).wrapping_add(x.wrapping_mul(8)) as i32;
                let ny = (nlut[nlut_index * 2 + 1] as usize).wrapping_add(y.wrapping_mul(8)) as i32;

                let flags0 = (cur_dir ^ 2 * lut1val as usize ^ (!(2 * cur_dir) & 3)) as u8 as i32;
                let flags1 =
                    (cur_dir ^ 2 * (next_walkable as usize ^ (cur_dir & 1)) ^ 1) as u8 as i32;
                if cur_dir == 0 {
                    let flags = ((flags0 & 3)
                        | 4 * ((flags1 & 3) | 4 * (lut1val | 2 * next_walkable)))
                        as u8;
                    self.regions.contours[cur_dir].push(Contour {
                        v: [cy, cx, nx],
                        dir: cur_dir,
                        flags,
                    });
                } else if cur_dir == 1 {
                    let flags = ((flags0 & 3)
                        | 4 * ((flags1 & 3) | 4 * (lut1val | 2 * next_walkable)))
                        as u8;
                    self.regions.contours[cur_dir].push(Contour {
                        v: [cx, cy, ny],
                        dir: cur_dir,
                        flags,
                    });
                } else if cur_dir == 2 {
                    let flags = ((flags1 & 3)
                        | 4 * ((flags0 & 3) | 4 * (next_walkable | 2 * lut1val)))
                        as u8;
                    self.regions.contours[cur_dir].push(Contour {
                        v: [cy, nx, cx],
                        dir: cur_dir,
                        flags,
                    });
                } else {
                    let flags = ((flags1 & 3)
                        | 4 * ((flags0 & 3) | 4 * (next_walkable | 2 * lut1val)))
                        as u8;
                    self.regions.contours[cur_dir].push(Contour {
                        v: [cx, ny, cy],
                        dir: cur_dir,
                        flags,
                    });
                }

                if next_walkable == 0 {
                    cur_dir = next_dir;
                } else {
                    let nrel: [[isize; 2]; 4] = [[1, -1], [1, 1], [-1, 1], [-1, -1]];
                    x = x.wrapping_add_signed(nrel[cur_dir][0]);
                    y = y.wrapping_add_signed(nrel[cur_dir][1]);
                    if cur_dir == 0 {
                        cur_dir = 3;
                    } else {
                        cur_dir -= 1;
                    }
                }
                cx = nx;
                cy = ny;
                lut1val = next_walkable;

                if cx == start_cx && cy == start_cy {
                    break;
                }
            }

            flip_dir_walkable(f, x, y, cur_dir);
        }

        for v in self.regions.contours.iter_mut() {
            crate::cpp_sort::cpp_sort(v, |a, b| {
                if a.v[0] != b.v[0] {
                    return a.v[0] < b.v[0];
                }
                a.v[1] < b.v[1]
            });
        }
    }

    pub(crate) fn regions_create(&mut self) {
        let mut unwalkable_flags = vec![0u8; 256 * 4 * 256 * 4];

        self.regions.tile_bounding_box = Rectu {
            from: Xyu { x: 0, y: 0 },
            to: Xyu {
                x: self.map_tile_width,
                y: self.map_tile_height,
            },
        };

        self.set_unwalkable_flags(&mut unwalkable_flags);

        for y in 0..self.map_tile_height {
            for x in 0..self.map_tile_width {
                let t = self.tiles[y * self.map_tile_width + x];
                let index = &mut self.regions.tile_region_index[y * 256 + x];
                if !t.flags & tile_flags::WALKABLE != 0 {
                    *index = 0x1ffd;
                } else if t.flags & tile_flags::MIDDLE != 0 {
                    *index = 0x1ff9;
                } else if t.flags & tile_flags::HIGH != 0 {
                    *index = 0x1ffa;
                } else {
                    *index = 0x1ffb;
                }
            }
        }

        self.create_unreachable_bottom_region();

        self.create_regions(&unwalkable_flags);

        self.create_contours(&mut unwalkable_flags);
    }
}
