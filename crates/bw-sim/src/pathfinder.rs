use crate::arena::*;
use crate::state::*;
use crate::tables::*;
use bw_types::ids::*;
use bw_types::{Fp8, Rect, Xy, XyFp8};
use std::collections::VecDeque;

#[derive(Clone, Debug, Default)]
pub struct Pathfinder {
    pub u: UnitId,
    pub target_unit: UnitId,
    pub source: Xy,
    pub source_region: RegionId,
    pub destination_region: RegionId,
    pub unit_bb: Rect,
    pub target_unit_bb: Rect,
    pub destination: Xy,

    pub long_path: VecDeque<RegionId>,
    pub full_long_path_size: usize,
    pub short_path: VecDeque<Xy>,

    pub current_long_path_index: usize,
    pub current_short_path_index: usize,

    pub short_highest_open_size: usize,
    pub short_all_nodes_size: usize,
    pub long_highest_open_size: usize,
    pub long_all_nodes_size: usize,

    pub destination_reached: bool,
    pub is_stuck: bool,

    pub consider_collision_with_unit: UnitId,
    pub consider_collision_with_moving_units: bool,
}

const NO_NODE: usize = usize::MAX;

#[derive(Clone, Copy)]
struct LongNode {
    prev: usize,
    pos: XyFp8,
    region: RegionId,
    total_cost: Fp8,
    estimated_remaining_cost: Fp8,
    estimated_final_cost: Fp8,
    visited: bool,
}

impl LongNode {
    fn new() -> LongNode {
        LongNode {
            prev: NO_NODE,
            pos: XyFp8::default(),
            region: RegionId::NONE,
            total_cost: Fp8(0),
            estimated_remaining_cost: Fp8(0),
            estimated_final_cost: Fp8(0),
            visited: false,
        }
    }
}

// Lives across both searches of one long path: the second search keeps the first one's nodes, open list and goal.
struct LongSearch {
    open: Vec<usize>,
    all_nodes: Vec<LongNode>,
    goal_node: usize,
}

#[derive(Clone, Copy)]
pub struct NeighborT {
    pub pos: Xy,
    pub flags: i32,
    pub is_goal: bool,
}

pub struct PfSearch {
    pub target_unit: UnitId,
    pub inner: [i32; 4],
    pub outer: [i32; 4],
    pub target_unit_bb: Rect,
    pub target: Xy,

    pub has_found_goal: bool,
    pub cur_pos: Xy,
    pub cur_pos_max: Xy,
    pub cur_pos_min: Xy,

    pub local_edges: [Vec<Contour>; 4],

    pub nearest_edge: [Option<Contour>; 4],

    pub neighbors: Vec<NeighborT>,

    pub visited_areas: Vec<Rect>,

    pub map_width: usize,
    pub map_height: usize,
}

#[derive(Clone, Copy)]
struct ShortNode {
    prev: usize,
    pos: Xy,
    total_cost: Fp8,
    estimated_remaining_cost: Fp8,
    estimated_final_cost: Fp8,
    is_goal: bool,
    depth: i32,
    directional_flags: i32,
    region: RegionId,
    is_target_region: bool,
    is_neighbor_region: bool,
    visited: bool,
}

impl ShortNode {
    fn new() -> ShortNode {
        ShortNode {
            prev: NO_NODE,
            pos: Xy::default(),
            total_cost: Fp8(0),
            estimated_remaining_cost: Fp8(0),
            estimated_final_cost: Fp8(0),
            is_goal: false,
            depth: 0,
            directional_flags: 0,
            region: RegionId::NONE,
            is_target_region: false,
            is_neighbor_region: false,
            visited: false,
        }
    }
}

pub struct PfVisited {
    pub x: i32,
    pub y: Vec<(i32, i32)>,
}

// The original's fixed-size vector throws when full, which ends the game; a Vec would grow instead.
fn push_capped<T>(v: &mut Vec<T>, capacity: usize, value: T) {
    if v.len() == capacity {
        panic!("static_vector resized beyond capacity");
    }
    v.push(value);
}

// libstdc++'s binary search probe order for lower_bound and upper_bound; `go_right` is the test on the middle element.
fn pf_bound(len: usize, mut go_right: impl FnMut(usize) -> bool) -> usize {
    let mut first = 0;
    let mut n = len;
    while n > 0 {
        let half = n >> 1;
        let mid = first + half;
        if go_right(mid) {
            first = mid + 1;
            n = n - half - 1;
        } else {
            n = half;
        }
    }
    first
}

fn to_xy_fp8(position: Xy) -> XyFp8 {
    XyFp8::new(Fp8::integer(position.x), Fp8::integer(position.y))
}

fn pf_remove_visited_flags(pf_area_visited: &[PfVisited], pos: Xy, flags: i32) -> i32 {
    let mut cur = pf_bound(pf_area_visited.len(), |k| !(pos.x < pf_area_visited[k].x));
    cur -= 1;

    let cur_y = &pf_area_visited[cur].y;
    let mut i = 0;
    while i != cur_y.len() {
        if pos.y <= cur_y[i].1 {
            break;
        }
        i += 1;
    }
    if i == cur_y.len() {
        return flags;
    }
    let mut mask = 0;
    if pos.y <= cur_y[i].0 {
        mask |= 0x19;
    }
    if pos.y >= cur_y[i].1 {
        mask |= 0x46;
    }
    if pos.x == pf_area_visited[cur].x {
        mask |= 0x8c;
        if cur != 0 {
            let prev_y = &pf_area_visited[cur - 1].y;
            let mut i = 0;
            while i != prev_y.len() {
                if pos.y <= prev_y[i].1 {
                    break;
                }
                i += 1;
            }
            if i != prev_y.len() {
                if pos.y >= prev_y[i].0 && pos.y <= prev_y[i].1 {
                    mask &= 0x7f;
                    if pos.y > prev_y[i].0 {
                        mask &= 0xf7;
                    }
                    if pos.y < prev_y[i].1 {
                        mask &= 0xfb;
                    }
                }
            }
        }
    }
    let next = cur + 1;
    if pos.x == pf_area_visited[next].x - 1 {
        mask |= 0x23;
        let next_y = &pf_area_visited[next].y;
        let mut i = 0;
        while i != next_y.len() {
            if pos.y <= next_y[i].1 {
                break;
            }
            i += 1;
        }
        if i != next_y.len() {
            if pos.y >= next_y[i].0 && pos.y <= next_y[i].1 {
                mask &= 0xdf;
                if pos.y > next_y[i].0 {
                    mask &= 0xfe;
                }
                if pos.y < next_y[i].1 {
                    mask &= 0xfd;
                }
            }
        }
    }
    flags & mask
}

fn merge_local_edge(inner: &[i32; 4], i: &mut Contour, c: &Contour) -> bool {
    if c.v[1] + inner[(c.flags & 3) as usize] <= i.v[2] + inner[((i.flags >> 2) & 3) as usize] {
        if c.v[2] + inner[((c.flags >> 2) & 3) as usize]
            >= i.v[1] + inner[(i.flags & 3) as usize] - 1
        {
            if c.v[1] < i.v[1] {
                i.v[1] = c.v[1];
            }
            if c.v[2] > i.v[2] {
                i.v[2] = c.v[2];
            }
            return true;
        }
    }
    false
}

fn pf_add_local_edge(w: &mut PfSearch, n: usize, c: &Contour) {
    let inner = w.inner;
    let local_edges = &mut w.local_edges[n];
    let mut i = pf_bound(local_edges.len(), |k| local_edges[k].v[0] < c.v[0]);
    while i != local_edges.len() && local_edges[i].v[0] == c.v[0] {
        if merge_local_edge(&inner, &mut local_edges[i], c) {
            return;
        }
        if c.v[1] + inner[(c.flags & 3) as usize]
            <= local_edges[i].v[2] + inner[((local_edges[i].flags >> 2) & 3) as usize]
        {
            break;
        }
        i += 1;
    }
    local_edges.insert(i, *c);
}

fn pf_push_back_local_edge(w: &mut PfSearch, n: usize, c: &Contour) {
    let inner = w.inner;
    let local_edges = &mut w.local_edges[n];
    if !local_edges.is_empty() && local_edges[local_edges.len() - 1].v[0] == c.v[0] {
        let i = local_edges.len() - 1;
        if merge_local_edge(&inner, &mut local_edges[i], c) {
            return;
        }
        if c.v[1] + inner[(c.flags & 3) as usize]
            <= local_edges[i].v[2] + inner[((local_edges[i].flags >> 2) & 3) as usize]
        {
            local_edges.insert(i, *c);
        } else {
            local_edges.push(*c);
        }
    } else {
        local_edges.push(*c);
    }
}

fn pf_local_edges_find(w: &PfSearch, dir: i32, v: i32, v0: i32, v1: i32, v2: i32) -> Option<usize> {
    let inner = &w.inner;
    let overlaps = |c: &Contour| {
        std::cmp::max(c.v[1] + inner[(c.flags & 3) as usize], v0)
            <= std::cmp::min(c.v[2] + inner[((c.flags >> 2) & 3) as usize], v1)
    };
    if dir == 0 {
        let c0 = &w.local_edges[0];
        let mut i = pf_bound(c0.len(), |k| !(v - inner[0] < c0[k].v[0]));
        while i != 0 {
            i -= 1;
            if c0[i].v[0] + inner[0] < v2 {
                break;
            }
            if overlaps(&c0[i]) {
                return Some(i);
            }
        }
    } else if dir == 1 {
        let c1 = &w.local_edges[1];
        let mut i = pf_bound(c1.len(), |k| c1[k].v[0] < v - inner[1]);
        while i != c1.len() {
            if c1[i].v[0] + inner[1] > v2 {
                break;
            }
            if overlaps(&c1[i]) {
                return Some(i);
            }
            i += 1;
        }
    } else if dir == 2 {
        let c2 = &w.local_edges[2];
        let mut i = pf_bound(c2.len(), |k| c2[k].v[0] < v - inner[2]);
        while i != c2.len() {
            if c2[i].v[0] + inner[2] > v2 {
                break;
            }
            if overlaps(&c2[i]) {
                return Some(i);
            }
            i += 1;
        }
    } else if dir == 3 {
        let c3 = &w.local_edges[3];
        let mut i = pf_bound(c3.len(), |k| !(v - inner[3] < c3[k].v[0]));
        while i != 0 {
            i -= 1;
            if c3[i].v[0] + inner[3] < v2 {
                break;
            }
            if overlaps(&c3[i]) {
                return Some(i);
            }
        }
    }
    None
}

fn pf_add_neighbor(w: &mut PfSearch, pos: Xy, mut flags: i32) {
    if (pos.x as usize) >= w.map_width || (pos.y as usize) >= w.map_height {
        return;
    }
    if pos == w.cur_pos {
        return;
    }
    let mut is_goal = false;
    if w.target_unit.is_some() {
        if pos.x == w.target_unit_bb.from.x || pos.x == w.target_unit_bb.to.x {
            if pos.y >= w.target_unit_bb.from.y && pos.y <= w.target_unit_bb.to.y {
                is_goal = true;
            }
        }
        if pos.y == w.target_unit_bb.from.y || pos.y == w.target_unit_bb.to.y {
            if pos.x >= w.target_unit_bb.from.x && pos.x <= w.target_unit_bb.to.x {
                is_goal = true;
            }
        }
    }
    if pos == w.target {
        is_goal = true;
    }
    if is_goal {
        flags = 0xff;
        w.has_found_goal = true;
    }
    if w.neighbors.len() < 32 {
        if is_goal || w.neighbors.is_empty() {
            push_capped(
                &mut w.neighbors,
                32,
                NeighborT {
                    pos,
                    flags,
                    is_goal,
                },
            );
        } else {
            let i = w.neighbors.iter().position(|v| v.pos == pos);
            if let Some(i) = i {
                w.neighbors[i].flags &= flags;
            } else {
                push_capped(
                    &mut w.neighbors,
                    32,
                    NeighborT {
                        pos,
                        flags,
                        is_goal,
                    },
                );
            }
        }
    }
}

fn visit_area(w: &mut PfSearch, mut from_x: i32, mut from_y: i32, mut to_x: i32, mut to_y: i32) {
    if to_x < from_x {
        std::mem::swap(&mut from_x, &mut to_x);
    }
    if to_y < from_y {
        std::mem::swap(&mut from_y, &mut to_y);
    }
    if w.target.x >= from_x && w.target.x <= to_x {
        if w.target.y >= from_y && w.target.y <= to_y {
            let target = w.target;
            push_capped(
                &mut w.neighbors,
                32,
                NeighborT {
                    pos: target,
                    flags: 0xff,
                    is_goal: true,
                },
            );
            w.has_found_goal = true;
        }
    }
    w.visited_areas.push(Rect {
        from: Xy::new(from_x, from_y),
        to: Xy::new(to_x, to_y),
    });
}

fn expand_inner(w: &PfSearch, n: usize, i: usize) -> Contour {
    let mut c = w.local_edges[n][i];
    c.v[0] += w.inner[c.dir];
    c.v[1] += w.inner[(c.flags & 3) as usize];
    c.v[2] += w.inner[((c.flags >> 2) & 3) as usize];
    c
}

fn expand_outer(w: &PfSearch, n: usize, i: usize) -> Contour {
    let mut c = w.local_edges[n][i];
    c.v[0] += w.outer[c.dir];
    c.v[1] += w.outer[(c.flags & 3) as usize];
    c.v[2] += w.outer[((c.flags >> 2) & 3) as usize];
    c
}

fn add_neighbors(w: &mut PfSearch, n: i32) -> bool {
    let mut c = Contour::default();
    let mut pos = w.cur_pos;
    let mut pos_max = w.cur_pos_max;
    let mut pos_min = w.cur_pos_min;
    if n == 0 {
        if pos.x < pos_max.x {
            let xval = pos_max.x;
            let mut yval = pos_min.y;
            let mut edge_y = pos_min.y;
            if let Some(i) = w.nearest_edge[1] {
                edge_y = i.v[1] + w.inner[(i.flags & 3) as usize] - 1;
                if edge_y > yval {
                    yval = edge_y;
                }
            }
            let mut flags = 0x3b;
            let found = pf_local_edges_find(w, 0, pos.y - 1, pos.x, xval, yval - 1);
            if let Some(i) = found {
                c = expand_outer(w, 0, i);
                yval = c.v[0];
                if xval == c.v[2] {
                    if c.flags & 0x20 != 0 {
                        flags = 0x33;
                    } else {
                        flags = 0;
                    }
                } else if xval < c.v[2] {
                    flags = 0x22;
                }
            }
            if w.nearest_edge[1].is_some() {
                flags &= 0xfd;
                if edge_y < yval {
                    flags &= 0xde;
                }
            }
            if yval >= pos.y {
                flags |= 0x44;
            } else {
                pf_add_neighbor(w, Xy::new(xval, pos.y), 0xe7);
            }
            pf_add_neighbor(w, Xy::new(xval, yval), flags);
            if yval == pos_min.y {
                pf_add_neighbor(w, Xy::new(pos.x, yval), 0xdd);
            }
            if let Some(mut i) = found {
                if xval > c.v[2] {
                    pf_add_neighbor(w, Xy::new(c.v[2], c.v[0]), 0x11);
                }
                loop {
                    if c.v[1] < pos.x {
                        pos_max.x = pos.x;
                        break;
                    }
                    pos_max.x = c.v[1];
                    pf_add_neighbor(w, Xy::new(c.v[1], c.v[0]), 0x18);
                    if i == 0 {
                        break;
                    }
                    i -= 1;
                    c = expand_outer(w, 0, i);
                    if c.v[0] != yval {
                        break;
                    }
                    if c.v[2] < pos.x {
                        break;
                    }
                    if c.v[2] <= xval {
                        pf_add_neighbor(w, Xy::new(c.v[2], c.v[0]), 0x11);
                    }
                }
            }
            visit_area(w, pos.x, pos.y, xval, yval);
            pos.y = yval;
        }
        if pos.y > pos_min.y {
            let mut xval = pos_max.x;
            let yval = pos_min.y;
            let mut edge_x = pos_min.y;
            if let Some(i) = w.nearest_edge[0] {
                edge_x = i.v[2] + w.inner[((i.flags >> 2) & 3) as usize] + 1;
                if edge_x < xval {
                    xval = edge_x;
                }
            }
            let mut flags = 0x3b;
            let found = pf_local_edges_find(w, 1, pos.x + 1, yval, pos.y, xval + 1);
            if let Some(i) = found {
                c = expand_outer(w, 1, i);
                xval = c.v[0];
                if yval == c.v[1] {
                    if c.flags & 0x10 != 0 {
                        flags = 0x39;
                    } else {
                        flags = 0;
                    }
                } else if yval > c.v[1] {
                    flags = 0x18;
                }
            }
            if w.nearest_edge[0].is_some() {
                flags &= 0xf7;
                if edge_x > xval {
                    flags &= 0xde;
                }
            }
            if xval <= pos.x {
                flags |= 0x84;
            } else {
                pf_add_neighbor(w, Xy::new(pos.x, yval), 0xdd);
            }
            pf_add_neighbor(w, Xy::new(xval, yval), flags);
            if xval < pos_max.x {
                pf_add_neighbor(w, Xy::new(xval, pos.y), 1);
            }
            if let Some(mut i) = found {
                if yval < c.v[1] {
                    pf_add_neighbor(w, Xy::new(c.v[0], c.v[1]), 0x21);
                }
                while c.v[2] <= pos.y {
                    pf_add_neighbor(w, Xy::new(c.v[0], c.v[2]), 0x22);
                    if i == w.local_edges[1].len() - 1 {
                        break;
                    }
                    i += 1;
                    c = expand_outer(w, 1, i);
                    if c.v[0] != xval || c.v[1] > pos.y {
                        pf_add_neighbor(w, Xy::new(xval, pos.y), 0x21);
                        break;
                    }
                    if c.v[1] >= yval {
                        pf_add_neighbor(w, Xy::new(c.v[0], c.v[1]), 0x21);
                    }
                }
            }
            visit_area(w, pos.x, pos.y, xval, yval);
        }
        false
    } else if n == 1 {
        if pos.x < pos_max.x {
            let xval = pos_max.x;
            let mut yval = pos_max.y;
            let mut edge_y = pos_max.y;
            if let Some(i) = w.nearest_edge[1] {
                edge_y = i.v[2] + w.inner[((i.flags >> 2) & 3) as usize] + 1;
                if edge_y < yval {
                    yval = edge_y;
                }
            }
            let mut flags = 0x67;
            let found = pf_local_edges_find(w, 2, pos.y + 1, pos.x, xval, yval + 1);
            if let Some(mut i) = found {
                c = expand_outer(w, 2, i);
                if pos.x < c.v[1] {
                    pf_add_neighbor(w, Xy::new(c.v[1], c.v[0]), 0x44);
                }
                yval = c.v[0];
                pos_max.x = c.v[1];
                while c.v[2] < xval {
                    pf_add_neighbor(w, Xy::new(c.v[2], c.v[0]), 0x42);
                    if i == w.local_edges[2].len() - 1 {
                        break;
                    }
                    i += 1;
                    let ic = expand_inner(w, 2, i);
                    if ic.v[0] - 1 != yval {
                        break;
                    }
                    if ic.v[1] - 1 >= xval {
                        break;
                    }
                    c = expand_outer(w, 2, i);
                    if c.v[1] <= xval {
                        pf_add_neighbor(w, Xy::new(c.v[1], c.v[0]), 0x44);
                    }
                }
                if xval == c.v[2] {
                    if c.flags & 0x20 != 0 {
                        flags = 0x63;
                    } else {
                        flags = 0;
                    }
                } else if xval < c.v[2] {
                    flags = 0x21;
                }
            }
            if w.nearest_edge[1].is_some() {
                flags &= 0xfe;
                if edge_y > yval {
                    flags &= 0xdd;
                }
            }
            if yval <= pos.y {
                flags |= 0x18;
            } else {
                pf_add_neighbor(w, Xy::new(xval, pos.y), 0xbb);
            }
            pf_add_neighbor(w, Xy::new(xval, yval), flags);
            if yval == pos_max.y {
                pf_add_neighbor(w, Xy::new(pos.x, yval), 0xde);
            }
            visit_area(w, pos.x, pos.y, xval, yval);
            pos.y = yval;
        }
        if pos.y < pos_max.y {
            let mut xval = pos_max.x;
            let yval = pos_max.y;
            let mut edge_x = pos_max.x;
            if let Some(i) = w.nearest_edge[2] {
                edge_x = i.v[2] + w.inner[((i.flags >> 2) & 3) as usize] + 1;
                if edge_x < xval {
                    xval = edge_x;
                }
            }
            let mut flags = 0x67;
            let found = pf_local_edges_find(w, 1, pos.x + 1, pos.y, yval, xval + 1);
            if let Some(mut i) = found {
                c = expand_outer(w, 1, i);
                if c.v[0] < pos_max.x {
                    pf_add_neighbor(w, Xy::new(c.v[0], pos.y), 2);
                }
                if c.v[1] > pos.y {
                    pf_add_neighbor(w, Xy::new(c.v[0], c.v[1]), 0x21);
                }
                xval = c.v[0];
                while c.v[2] < yval {
                    pf_add_neighbor(w, Xy::new(c.v[0], c.v[2]), 0x22);
                    if i == w.local_edges[1].len() - 1 {
                        break;
                    }
                    i += 1;
                    let ic = expand_inner(w, 1, i);
                    if ic.v[0] - 1 != xval {
                        break;
                    }
                    if ic.v[1] - 1 >= yval {
                        break;
                    }
                    c = expand_outer(w, 1, i);
                    if pos.y <= c.v[1] && c.v[1] <= pos_max.y {
                        pf_add_neighbor(w, Xy::new(c.v[0], c.v[1]), 0x21);
                    }
                }
                if yval == c.v[2] {
                    if c.flags & 0x20 != 0 {
                        flags = 0x66;
                    } else {
                        flags = 0;
                    }
                } else if yval < c.v[2] {
                    flags = 0x44;
                }
            }
            if w.nearest_edge[2].is_some() {
                flags &= 0xfb;
                if edge_x > xval {
                    flags &= 0xbd;
                }
            }
            if xval <= pos.x {
                flags |= 0x88;
            } else {
                pf_add_neighbor(w, Xy::new(pos.x, yval), 0xde);
            }
            pf_add_neighbor(w, Xy::new(xval, yval), flags);
            visit_area(w, pos.x, pos.y, xval, yval);
        }
        false
    } else if n == 2 {
        if pos.x > pos_min.x {
            let xval = pos_min.x;
            let mut yval = pos_max.y;
            let mut edge_y = pos_max.y;
            if let Some(i) = w.nearest_edge[3] {
                edge_y = i.v[2] + w.inner[((i.flags >> 2) & 3) as usize] + 1;
                if edge_y < yval {
                    yval = edge_y;
                }
            }
            let mut flags = 0xce;
            let found = pf_local_edges_find(w, 2, pos.y + 1, xval, pos.x, yval + 1);
            if let Some(i) = found {
                c = expand_outer(w, 2, i);
                yval = c.v[0];
                if xval == c.v[1] {
                    if c.flags & 0x10 != 0 {
                        flags = 0xcc;
                    } else {
                        flags = 0;
                    }
                } else if xval > c.v[1] {
                    flags = 0x88;
                }
            }
            if w.nearest_edge[3].is_some() {
                flags &= 0xf7;
                if edge_y > yval {
                    flags &= 0x7b;
                }
            }
            if yval <= pos.y {
                flags |= 0x11;
            } else {
                pf_add_neighbor(w, Xy::new(xval, pos.y), 0xbd);
            }
            pf_add_neighbor(w, Xy::new(xval, yval), flags);
            if yval == pos_max.y {
                pf_add_neighbor(w, Xy::new(pos.x, yval), 0x77);
            }
            if let Some(mut i) = found {
                if xval < c.v[1] {
                    pf_add_neighbor(w, Xy::new(c.v[1], c.v[0]), 0x44);
                }
                loop {
                    if c.v[2] > pos.x {
                        pf_add_neighbor(w, Xy::new(pos.x, c.v[0]), 0x21);
                        pos_min.x = pos.x;
                        break;
                    }
                    pos_min.x = c.v[2];
                    pf_add_neighbor(w, Xy::new(c.v[2], c.v[0]), 0x42);
                    if i == w.local_edges[2].len() - 1 {
                        break;
                    }
                    i += 1;
                    c = expand_outer(w, 2, i);
                    if c.v[0] != yval {
                        break;
                    }
                    if c.v[1] > pos.x {
                        break;
                    }
                    pf_add_neighbor(w, Xy::new(c.v[1], c.v[0]), 0x44);
                }
            }
            visit_area(w, pos.x, pos.y, xval, yval);
            pos.y = yval;
        }
        if pos.y < pos_max.y {
            let mut xval = pos_min.x;
            let yval = pos_max.y;
            let mut edge_x = pos_min.y;
            if let Some(i) = w.nearest_edge[2] {
                edge_x = i.v[1] + w.inner[(i.flags & 3) as usize] - 1;
                if edge_x > xval {
                    xval = edge_x;
                }
            }
            let mut flags = 0xce;
            let found = pf_local_edges_find(w, 3, pos.x - 1, pos.y, yval, xval - 1);
            if let Some(i) = found {
                c = expand_outer(w, 3, i);
                xval = c.v[0];
                if yval == c.v[2] {
                    if c.flags & 0x20 != 0 {
                        flags = 0xc6;
                    } else {
                        flags = 0;
                    }
                } else if yval < c.v[2] {
                    flags = 0x42;
                }
            }
            if w.nearest_edge[2].is_some() {
                flags &= 0xfd;
                if edge_x < xval {
                    flags &= 0xbb;
                }
            }
            if xval >= pos.x {
                flags |= 0x22;
            } else {
                pf_add_neighbor(w, Xy::new(pos.x, yval), 0x77);
            }
            pf_add_neighbor(w, Xy::new(xval, yval), flags);
            if xval > pos_min.x {
                pf_add_neighbor(w, Xy::new(xval, pos.y), 4);
            }
            if let Some(mut i) = found {
                if yval > c.v[2] {
                    pf_add_neighbor(w, Xy::new(c.v[0], c.v[2]), 0x84);
                }
                while c.v[1] >= pos.y {
                    pf_add_neighbor(w, Xy::new(c.v[0], c.v[1]), 0x88);
                    if i == 0 {
                        break;
                    }
                    i -= 1;
                    c = expand_outer(w, 3, i);
                    if c.v[0] != xval || c.v[2] < pos.y {
                        pf_add_neighbor(w, Xy::new(xval, pos.y), 0x84);
                        break;
                    }
                    if c.v[2] <= yval {
                        pf_add_neighbor(w, Xy::new(c.v[0], c.v[2]), 0x84);
                    }
                }
            }
            visit_area(w, pos.x, pos.y, xval, yval);
        }
        false
    } else {
        if pos.x > pos_min.x {
            let xval = pos_min.x;
            let mut yval = pos_min.y;
            let mut edge_y = pos_min.y;
            if let Some(i) = w.nearest_edge[3] {
                edge_y = i.v[1] + w.inner[(i.flags & 3) as usize] - 1;
                if edge_y > yval {
                    yval = edge_y;
                }
            }
            let mut flags = 0x9d;
            let found = pf_local_edges_find(w, 0, pos.y - 1, xval, pos.x, yval - 1);
            if let Some(mut i) = found {
                c = expand_outer(w, 0, i);
                if pos.x <= c.v[2] {
                    pf_add_neighbor(w, Xy::new(pos.x, c.v[0]), 0x22);
                } else {
                    pf_add_neighbor(w, Xy::new(c.v[2], c.v[0]), 0x11);
                }
                yval = c.v[0];
                pos_min.x = c.v[2];
                while c.v[1] > xval {
                    pf_add_neighbor(w, Xy::new(c.v[1], c.v[0]), 0x18);
                    if i == 0 {
                        break;
                    }
                    i -= 1;
                    let ic = expand_inner(w, 0, i);
                    if ic.v[0] + 1 != yval {
                        break;
                    }
                    if ic.v[2] + 1 <= xval {
                        break;
                    }
                    c = expand_outer(w, 0, i);
                    if c.v[2] >= xval {
                        pf_add_neighbor(w, Xy::new(c.v[2], c.v[0]), 0x11);
                    }
                }
                if xval == c.v[1] {
                    if c.flags & 0x10 != 0 {
                        flags = 0x9c;
                    } else {
                        flags = 0;
                    }
                } else if xval > c.v[1] {
                    flags = 0x84;
                }
            }
            if w.nearest_edge[3].is_some() {
                flags &= 0xfb;
                if edge_y < yval {
                    flags &= 0x77;
                }
            }
            if yval >= pos.y {
                flags |= 0x44;
            } else {
                pf_add_neighbor(w, Xy::new(xval, pos.y), 0xee);
            }
            pf_add_neighbor(w, Xy::new(xval, yval), flags);
            if yval == pos_min.y {
                pf_add_neighbor(w, Xy::new(pos.x, yval), 0x7b);
            }
            visit_area(w, pos.x, pos.y, xval, yval);
            pos.y = yval;
        }
        if pos.y > pos_min.y {
            let mut xval = pos_min.x;
            let yval = pos_min.y;
            let mut edge_x = pos_min.x;
            if let Some(i) = w.nearest_edge[0] {
                edge_x = i.v[1] + w.inner[(i.flags & 3) as usize] - 1;
                if edge_x > xval {
                    xval = edge_x;
                }
            }
            let mut flags = 0x9d;
            let found = pf_local_edges_find(w, 3, pos.x - 1, yval, pos.y, xval - 1);
            if let Some(mut i) = found {
                c = expand_outer(w, 3, i);
                if c.v[0] > pos_min.x {
                    pf_add_neighbor(w, Xy::new(c.v[0], pos.y), 8);
                }
                if c.v[2] < pos.y {
                    pf_add_neighbor(w, Xy::new(c.v[0], c.v[2]), 0x84);
                }
                xval = c.v[0];
                while c.v[1] > yval {
                    pf_add_neighbor(w, Xy::new(c.v[0], c.v[1]), 0x88);
                    if i == 0 {
                        break;
                    }
                    i -= 1;
                    let ic = expand_inner(w, 3, i);
                    if ic.v[0] + 1 != xval {
                        break;
                    }
                    if ic.v[2] + 1 <= yval {
                        break;
                    }
                    c = expand_outer(w, 3, i);
                    if c.v[2] >= yval {
                        pf_add_neighbor(w, Xy::new(c.v[0], c.v[2]), 0x84);
                    }
                }
                if yval == c.v[1] {
                    if c.flags & 0x10 != 0 {
                        flags = 0x99;
                    } else {
                        flags = 0;
                    }
                } else if yval > c.v[1] {
                    flags = 0x11;
                }
            }
            if w.nearest_edge[0].is_some() {
                flags &= 0xfe;
                if edge_x < xval {
                    flags &= 0xe7;
                }
            }
            if xval >= pos.x {
                flags |= 0x21;
            } else {
                pf_add_neighbor(w, Xy::new(pos.x, yval), 0x7b);
            }
            pf_add_neighbor(w, Xy::new(xval, yval), flags);
            visit_area(w, pos.x, pos.y, xval, yval);
        }
        false
    }
}

fn pf_mark_visited(pf_area_visited: &mut Vec<PfVisited>, area: Rect) {
    let mut next = pf_bound(pf_area_visited.len(), |k| {
        !(area.from.x < pf_area_visited[k].x)
    });
    let mut cur = next - 1;
    if area.from.x > pf_area_visited[cur].x {
        if pf_area_visited.len() == 128 + 1 {
            return;
        }
        let y = pf_area_visited[cur].y.clone();
        pf_area_visited.insert(next, PfVisited { x: area.from.x, y });
        cur = next;
        next = cur + 1;
    }
    if area.from.x > area.to.x {
        return;
    }
    loop {
        if pf_area_visited[next].x > area.to.x + 1 {
            if pf_area_visited.len() == 128 + 1 {
                return;
            }
            let y = pf_area_visited[cur].y.clone();
            pf_area_visited.insert(
                next,
                PfVisited {
                    x: area.to.x + 1,
                    y,
                },
            );
            cur = next - 1;
        }
        let cur_y = &mut pf_area_visited[cur].y;
        let mut i = 0;
        while i != cur_y.len() {
            if area.from.y <= cur_y[i].1 + 1 {
                break;
            }
            i += 1;
        }
        if i == cur_y.len() {
            if cur_y.len() == 10 {
                return;
            }
            cur_y.insert(i, (area.from.y, area.to.y));
        } else {
            if area.to.y < cur_y[i].0 - 1 || area.from.y > cur_y[i].1 + 1 {
                if cur_y.len() == 10 {
                    return;
                }
                cur_y.insert(i, (area.from.y, area.to.y));
            } else {
                if cur_y[i].0 > area.from.y {
                    cur_y[i].0 = area.from.y;
                }
                if cur_y[i].1 < area.to.y {
                    cur_y[i].1 = area.to.y;
                }
                let mut t = 0;
                let mut n = t + 1;
                while n != cur_y.len() {
                    if cur_y[n].0 - 1 <= cur_y[t].1 {
                        if cur_y[n].1 > cur_y[t].1 {
                            cur_y[t].1 = cur_y[n].1;
                        }
                        cur_y.remove(n);
                    } else {
                        t = n;
                    }
                    n = t + 1;
                }
            }
        }
        cur += 1;
        next += 1;
        if !(pf_area_visited[cur].x <= area.to.x) {
            break;
        }
    }
}

impl Sim {
    fn pf_long_region_pos(&self, pf: &Pathfinder, r: RegionId) -> XyFp8 {
        if r == pf.source_region {
            return to_xy_fp8(pf.source);
        }
        if r == pf.destination_region {
            return to_xy_fp8(pf.destination);
        }
        self.regions.regions[r.idx()].center
    }

    fn pf_long_add(
        &self,
        pf: &mut Pathfinder,
        s: &mut LongSearch,
        cur: usize,
        to_pos: XyFp8,
        r: RegionId,
    ) {
        if s.open.len() == 125 {
            return;
        }
        if s.all_nodes.len() == 350 {
            return;
        }
        let region = &self.regions.regions[r.idx()];
        let pos = self.pf_long_region_pos(pf, r);
        let mut cost = self.xy_fp8_length(pos - s.all_nodes[cur].pos);
        if region.group_index != self.regions.regions[pf.source_region.idx()].group_index {
            cost = cost.mul_int(2);
        }
        let total_cost = s.all_nodes[cur].total_cost + cost;
        let node_number = region.pathfinder_node.get();
        if node_number == 0 {
            s.all_nodes.push(LongNode::new());
            let n = s.all_nodes.len() - 1;
            s.all_nodes[n].prev = cur;
            s.all_nodes[n].pos = pos;
            s.all_nodes[n].region = r;
            s.all_nodes[n].total_cost = total_cost;
            s.all_nodes[n].estimated_remaining_cost = self.xy_fp8_length(to_pos - pos);
            s.all_nodes[n].estimated_final_cost =
                s.all_nodes[n].total_cost + s.all_nodes[n].estimated_remaining_cost;
            s.all_nodes[n].visited = false;
            region.pathfinder_node.set(n + 1);
            s.open.push(n);
            let element = s.open.len() - 1;
            let all_nodes = &s.all_nodes;
            self.binary_heap_up(&mut s.open, element, |a: &usize, b: &usize| {
                all_nodes[*a].estimated_final_cost < all_nodes[*b].estimated_final_cost
            });
        } else {
            let n = node_number - 1;
            if s.all_nodes[cur].prev != n {
                if total_cost < s.all_nodes[n].total_cost {
                    s.all_nodes[n].prev = cur;
                    s.all_nodes[n].total_cost = total_cost;
                    let estimated_final_cost =
                        s.all_nodes[n].total_cost + s.all_nodes[n].estimated_remaining_cost;
                    if s.all_nodes[n].visited {
                        s.all_nodes[n].estimated_final_cost = estimated_final_cost;
                        s.all_nodes[n].visited = false;
                        s.open.push(n);
                        let element = s.open.len() - 1;
                        let all_nodes = &s.all_nodes;
                        self.binary_heap_up(&mut s.open, element, |a: &usize, b: &usize| {
                            all_nodes[*a].estimated_final_cost < all_nodes[*b].estimated_final_cost
                        });
                    } else {
                        if estimated_final_cost >= s.all_nodes[n].estimated_final_cost {
                            panic!("unreachable; cost did not decrease");
                        }
                        s.all_nodes[n].estimated_final_cost = estimated_final_cost;
                        let element = s.open.iter().position(|&x| x == n).unwrap();
                        let all_nodes = &s.all_nodes;
                        self.binary_heap_up(&mut s.open, element, |a: &usize, b: &usize| {
                            all_nodes[*a].estimated_final_cost < all_nodes[*b].estimated_final_cost
                        });
                    }
                }
            }
        }
    }

    fn pf_long_find(
        &self,
        pf: &mut Pathfinder,
        s: &mut LongSearch,
        from_region: RegionId,
        to_region: RegionId,
    ) {
        let to_pos = self.pf_long_region_pos(pf, to_region);

        s.all_nodes.clear();
        s.open.clear();
        s.goal_node = NO_NODE;
        s.all_nodes.push(LongNode::new());
        let start_node = s.all_nodes.len() - 1;
        s.all_nodes[start_node].pos = self.pf_long_region_pos(pf, from_region);
        s.all_nodes[start_node].region = from_region;
        s.all_nodes[start_node].estimated_remaining_cost = Fp8::integer(128 * 128);
        s.all_nodes[start_node].estimated_final_cost =
            s.all_nodes[start_node].estimated_remaining_cost;
        self.regions.regions[from_region.idx()]
            .pathfinder_node
            .set(start_node + 1);

        s.open.push(start_node);
        let element = s.open.len() - 1;
        let all_nodes = &s.all_nodes;
        self.binary_heap_up(&mut s.open, element, |a: &usize, b: &usize| {
            all_nodes[*a].estimated_final_cost < all_nodes[*b].estimated_final_cost
        });

        while !s.open.is_empty() {
            let cur = s.open[0];
            let last = s.open.len() - 1;
            s.open.swap(0, last);
            s.open.pop();
            let all_nodes = &s.all_nodes;
            self.binary_heap_down(&mut s.open, 0, |a: &usize, b: &usize| {
                all_nodes[*a].estimated_final_cost < all_nodes[*b].estimated_final_cost
            });

            if s.all_nodes[cur].region == to_region {
                s.goal_node = cur;
                break;
            }
            s.all_nodes[cur].visited = true;

            let cur_region = &self.regions.regions[s.all_nodes[cur].region.idx()];
            for &n in &cur_region.walkable_neighbors {
                self.pf_long_add(pf, s, cur, to_pos, n);
            }
            if cur_region.group_index != self.regions.regions[pf.source_region.idx()].group_index {
                for &n in &cur_region.non_walkable_neighbors {
                    self.pf_long_add(pf, s, cur, to_pos, n);
                }
            }
            if s.open.len() > pf.long_highest_open_size {
                pf.long_highest_open_size = s.open.len();
            }
            if s.open.len() == 125 {
                break;
            }
            if s.all_nodes.len() == 350 {
                break;
            }
        }
        if s.goal_node == NO_NODE && !s.open.is_empty() {
            s.goal_node = s.open[0];
        }

        if s.goal_node == NO_NODE {
            let start_center = self.regions.regions[s.all_nodes[start_node].region.idx()].center;
            s.all_nodes[start_node].estimated_remaining_cost =
                self.xy_fp8_length(to_pos - start_center);
            let mut best_cost = s.all_nodes[start_node].estimated_remaining_cost;
            let mut best_node = start_node;
            for i in 1..s.all_nodes.len() {
                if s.all_nodes[i].estimated_remaining_cost < best_cost {
                    best_cost = s.all_nodes[i].estimated_remaining_cost;
                    best_node = i;
                }
            }
            s.goal_node = best_node;
        }
    }

    pub(crate) fn pathfinder_find_long_path(&self, pf: &mut Pathfinder) -> bool {
        if pf.source_region == pf.destination_region {
            return false;
        }

        let mut s = LongSearch {
            open: Vec::new(),
            all_nodes: Vec::new(),
            goal_node: NO_NODE,
        };
        let source_group = self.regions.regions[pf.source_region.idx()].group_index;

        let path_is_reversed;
        if source_group == self.regions.regions[pf.destination_region.idx()].group_index {
            let (from, to) = (pf.source_region, pf.destination_region);
            self.pf_long_find(pf, &mut s, from, to);
            path_is_reversed = false;
        } else {
            let (from, to) = (pf.destination_region, pf.source_region);
            self.pf_long_find(pf, &mut s, from, to);
            let mut reversed = true;
            if s.all_nodes[s.goal_node].region != pf.source_region {
                for v in &s.all_nodes {
                    self.regions.regions[v.region.idx()].pathfinder_node.set(0);
                }
                let goal_region = s.all_nodes[s.goal_node].region;
                let source_region = pf.source_region;
                self.pf_long_find(pf, &mut s, source_region, goal_region);
                reversed = false;
            }
            path_is_reversed = reversed;
        }

        pf.long_all_nodes_size = s.all_nodes.len();

        pf.long_path.clear();
        pf.full_long_path_size = 0;
        pf.current_long_path_index = 0usize.wrapping_sub(1);
        let mut full_path_size = 0usize;
        if path_is_reversed {
            let goal_group =
                self.regions.regions[s.all_nodes[s.goal_node].region.idx()].group_index;
            let mut n = s.goal_node;
            while n != NO_NODE {
                if self.regions.regions[s.all_nodes[n].region.idx()].group_index != goal_group {
                    break;
                }
                if pf.long_path.len() != 50 {
                    pf.long_path.push_back(s.all_nodes[n].region);
                }
                full_path_size += 1;
                n = s.all_nodes[n].prev;
            }
        } else {
            let mut n = s.goal_node;
            while n != NO_NODE {
                full_path_size += 1;
                n = s.all_nodes[n].prev;
            }
            let mut i = full_path_size;
            while i > 50 {
                s.goal_node = s.all_nodes[s.goal_node].prev;
                i -= 1;
            }
            let mut n = s.goal_node;
            while n != NO_NODE {
                pf.long_path.push_front(s.all_nodes[n].region);
                n = s.all_nodes[n].prev;
            }
        }
        pf.full_long_path_size = full_path_size;
        for v in &s.all_nodes {
            self.regions.regions[v.region.idx()].pathfinder_node.set(0);
        }
        !pf.long_path.is_empty()
    }

    /// `v` is the whole heap; `element` is the position the original passes as an iterator.
    /// Equal elements do swap upward here, which decides the order of equal-cost nodes.
    pub(crate) fn binary_heap_up<T>(
        &self,
        v: &mut [T],
        mut element: usize,
        mut compare: impl FnMut(&T, &T) -> bool,
    ) {
        while element != 0 {
            let parent = (element - 1) / 2;
            if compare(&v[parent], &v[element]) {
                break;
            }
            v.swap(parent, element);
            element = parent;
        }
    }

    pub(crate) fn binary_heap_down<T>(
        &self,
        v: &mut [T],
        mut element: usize,
        mut compare: impl FnMut(&T, &T) -> bool,
    ) {
        let end = v.len();
        loop {
            let mut child = element * 2 + 1;
            if child >= end {
                break;
            }
            if child + 1 != end {
                if compare(&v[child + 1], &v[child]) {
                    child += 1;
                }
            }
            if !compare(&v[child], &v[element]) {
                break;
            }
            v.swap(element, child);
            element = child;
        }
    }

    pub(crate) fn pathfinder_unit_can_collide_with(
        &self,
        u: UnitId,
        target: UnitId,
        consider_collision_with_unit: UnitId,
        consider_collision_with_moving_units: bool,
    ) -> bool {
        if target != consider_collision_with_unit && !consider_collision_with_moving_units {
            if !self.unit_is_at_move_target(FlingyId::Unit(target)) {
                return false;
            }
        }
        let target_type = self.units[target].unit_type;
        if self.unit_is(target_type, UnitTypeId::SpecialUpperLevelDoor) {
            return false;
        }
        if self.unit_is(target_type, UnitTypeId::SpecialRightUpperLevelDoor) {
            return false;
        }
        if self.unit_is(target_type, UnitTypeId::SpecialPitDoor) {
            return false;
        }
        if self.unit_is(target_type, UnitTypeId::SpecialRightPitDoor) {
            return false;
        }
        self.unit_can_collide_with(u, target)
    }

    pub(crate) fn pathfinder_can_collide_with(&self, pf: &Pathfinder, target: UnitId) -> bool {
        self.pathfinder_unit_can_collide_with(
            pf.u,
            target,
            pf.consider_collision_with_unit,
            pf.consider_collision_with_moving_units,
        )
    }

    fn pf_add_local_terrain(&self, w: &mut PfSearch) {
        let c0 = &self.regions.contours[0];
        let value = w.cur_pos_min.y - w.inner[0] - 1;
        for i in pf_bound(c0.len(), |k| c0[k].v[0] < value)..c0.len() {
            if c0[i].v[0] > w.cur_pos.y - w.inner[0] - 1 {
                break;
            }
            if c0[i].v[1] + w.inner[(c0[i].flags & 3) as usize] <= w.cur_pos_max.x {
                if c0[i].v[2] + w.inner[((c0[i].flags >> 2) & 3) as usize] >= w.cur_pos_min.x {
                    pf_push_back_local_edge(w, 0, &c0[i]);
                }
            }
        }
        let c1 = &self.regions.contours[1];
        let value = w.cur_pos.x - w.inner[1];
        for i in pf_bound(c1.len(), |k| !(value < c1[k].v[0]))..c1.len() {
            if c1[i].v[0] > w.cur_pos_max.x - w.inner[1] + 1 {
                break;
            }
            if c1[i].v[1] + w.inner[(c1[i].flags & 3) as usize] <= w.cur_pos_max.y {
                if c1[i].v[2] + w.inner[((c1[i].flags >> 2) & 3) as usize] >= w.cur_pos_min.y {
                    pf_push_back_local_edge(w, 1, &c1[i]);
                }
            }
        }
        let c2 = &self.regions.contours[2];
        let value = w.cur_pos.y - w.inner[2];
        for i in pf_bound(c2.len(), |k| !(value < c2[k].v[0]))..c2.len() {
            if c2[i].v[0] > w.cur_pos_max.y - w.inner[2] + 1 {
                break;
            }
            if c2[i].v[1] + w.inner[(c2[i].flags & 3) as usize] <= w.cur_pos_max.x {
                if c2[i].v[2] + w.inner[((c2[i].flags >> 2) & 3) as usize] >= w.cur_pos_min.x {
                    pf_push_back_local_edge(w, 2, &c2[i]);
                }
            }
        }
        let c3 = &self.regions.contours[3];
        let value = w.cur_pos_min.x - w.inner[3] - 1;
        for i in pf_bound(c3.len(), |k| c3[k].v[0] < value)..c3.len() {
            if c3[i].v[0] > w.cur_pos.x - w.inner[3] - 1 {
                break;
            }
            if c3[i].v[1] + w.inner[(c3[i].flags & 3) as usize] <= w.cur_pos_max.y {
                if c3[i].v[2] + w.inner[((c3[i].flags >> 2) & 3) as usize] >= w.cur_pos_min.y {
                    pf_push_back_local_edge(w, 3, &c3[i]);
                }
            }
        }
    }

    fn pf_add_local_units(&self, pf: &Pathfinder, w: &mut PfSearch) {
        let finder_y = &self.unit_finder_y;
        let finder_x = &self.unit_finder_x;
        let value = w.cur_pos_min.y - w.inner[0] - 1;
        for i in pf_bound(finder_y.len(), |k| finder_y[k].value < value)..finder_y.len() {
            let e = finder_y[i];
            let bb = self.units[e.u].unit_finder_bounding_box;
            if e.value >= w.cur_pos.y - w.inner[0] {
                break;
            }
            if e.value == bb.to.y {
                let c = Contour {
                    v: [bb.to.y, bb.from.x, bb.to.x],
                    dir: 0,
                    flags: 0x3d,
                };
                if c.v[1] + w.inner[1] <= w.cur_pos_max.x && c.v[2] + w.inner[3] >= w.cur_pos_min.x
                {
                    if e.u == w.target_unit || self.pathfinder_can_collide_with(pf, e.u) {
                        pf_add_local_edge(w, 0, &c);
                    }
                }
            }
        }
        let value = w.cur_pos.x - w.inner[1];
        for i in pf_bound(finder_x.len(), |k| finder_x[k].value < value)..finder_x.len() {
            let e = finder_x[i];
            let bb = self.units[e.u].unit_finder_bounding_box;
            if e.value > w.cur_pos_max.x - w.inner[1] + 1 {
                break;
            }
            if e.value == bb.from.x {
                let c = Contour {
                    v: [bb.from.x, bb.from.y, bb.to.y],
                    dir: 1,
                    flags: 0x32,
                };
                if c.v[1] + w.inner[2] <= w.cur_pos_max.y && c.v[2] + w.inner[0] >= w.cur_pos_min.y
                {
                    if e.u == w.target_unit || self.pathfinder_can_collide_with(pf, e.u) {
                        pf_add_local_edge(w, 1, &c);
                    }
                }
            }
        }
        let value = w.cur_pos.y - w.inner[2];
        for i in pf_bound(finder_y.len(), |k| finder_y[k].value < value)..finder_y.len() {
            let e = finder_y[i];
            let bb = self.units[e.u].unit_finder_bounding_box;
            if e.value > w.cur_pos_max.y - w.inner[2] + 1 {
                break;
            }
            if e.value == bb.from.y {
                let c = Contour {
                    v: [bb.from.y, bb.from.x, bb.to.x],
                    dir: 2,
                    flags: 0x3d,
                };
                if c.v[1] + w.inner[1] <= w.cur_pos_max.x && c.v[2] + w.inner[3] >= w.cur_pos_min.x
                {
                    if e.u == w.target_unit || self.pathfinder_can_collide_with(pf, e.u) {
                        pf_add_local_edge(w, 2, &c);
                    }
                }
            }
        }
        let value = w.cur_pos_min.x - w.inner[3] - 1;
        for i in pf_bound(finder_x.len(), |k| finder_x[k].value < value)..finder_x.len() {
            let e = finder_x[i];
            let bb = self.units[e.u].unit_finder_bounding_box;
            if e.value >= w.cur_pos.x - w.inner[3] {
                break;
            }
            if e.value == bb.to.x {
                let c = Contour {
                    v: [bb.to.x, bb.from.y, bb.to.y],
                    dir: 3,
                    flags: 0x32,
                };
                if c.v[1] + w.inner[2] <= w.cur_pos_max.y && c.v[2] + w.inner[0] >= w.cur_pos_min.y
                {
                    if e.u == w.target_unit || self.pathfinder_can_collide_with(pf, e.u) {
                        pf_add_local_edge(w, 3, &c);
                    }
                }
            }
        }
    }

    fn pf_generate_neighbors(
        &self,
        pf: &Pathfinder,
        w: &mut PfSearch,
        pf_area_visited: &mut Vec<PfVisited>,
        pos: Xy,
        mut flags: i32,
    ) {
        w.has_found_goal = false;
        w.neighbors.clear();
        w.visited_areas.clear();

        w.cur_pos = pos;
        w.cur_pos_max = pos + Xy::new(64, 64);
        w.cur_pos_min = pos - Xy::new(64, 64);
        if pos.x < 64 {
            w.cur_pos_min.x = 0;
        }
        if pos.y < 64 {
            w.cur_pos_min.y = 0;
        }
        if (pos.x as usize).wrapping_add(64) >= self.map_width {
            w.cur_pos_max.x = self.map_width as i32 - 1;
        }
        if (pos.y as usize).wrapping_add(64) >= self.map_height {
            w.cur_pos_max.y = self.map_height as i32 - 1;
        }
        if (flags & (0x10 | (8 | 1))) == 0 {
            w.cur_pos_min.y = pos.y;
        }
        if (flags & (0x20 | (1 | 2))) == 0 {
            w.cur_pos_max.x = pos.x;
        }
        if (flags & (0x40 | (2 | 4))) == 0 {
            w.cur_pos_max.y = pos.y;
        }
        if (flags & (0x80 | (4 | 8))) == 0 {
            w.cur_pos_min.x = pos.x;
        }

        for v in w.local_edges.iter_mut() {
            v.clear();
        }

        self.pf_add_local_terrain(w);
        self.pf_add_local_units(pf, w);

        let found = pf_local_edges_find(w, 0, pos.y, pos.x, pos.x, w.cur_pos_min.y - 1);
        w.nearest_edge[0] = found.map(|i| w.local_edges[0][i]);
        if let Some(e) = w.nearest_edge[0] {
            w.cur_pos_min.y = e.v[0] + w.inner[0] + 1;
        }
        let found = pf_local_edges_find(w, 1, pos.x, pos.y, pos.y, w.cur_pos_max.x + 1);
        w.nearest_edge[1] = found.map(|i| w.local_edges[1][i]);
        if let Some(e) = w.nearest_edge[1] {
            w.cur_pos_max.x = e.v[0] + w.inner[1] - 1;
        }
        let found = pf_local_edges_find(w, 2, pos.y, pos.x, pos.x, w.cur_pos_max.y + 1);
        w.nearest_edge[2] = found.map(|i| w.local_edges[2][i]);
        if let Some(e) = w.nearest_edge[2] {
            w.cur_pos_max.y = e.v[0] + w.inner[2] - 1;
        }
        let found = pf_local_edges_find(w, 3, pos.x, pos.y, pos.y, w.cur_pos_min.x - 1);
        w.nearest_edge[3] = found.map(|i| w.local_edges[3][i]);
        if let Some(e) = w.nearest_edge[3] {
            w.cur_pos_min.x = e.v[0] + w.inner[3] + 1;
        }

        if w.cur_pos_min.y == pos.y && w.cur_pos_max.x == pos.x {
            flags &= !1;
        }
        if w.cur_pos_max.y == pos.y {
            if w.cur_pos_max.x == pos.x {
                flags &= !2;
            }
            if w.cur_pos_min.x == pos.x {
                flags &= !4;
            }
        }
        if w.cur_pos_min.y == pos.y {
            if w.cur_pos_min.x == pos.x {
                flags &= !8;
            }
            if w.cur_pos_min.y == pos.y {
                flags &= !0x10;
            }
        }
        if w.cur_pos_max.x == pos.x {
            flags &= !0x20;
        }
        if w.cur_pos_max.y == pos.y {
            flags &= !0x40;
        }
        if w.cur_pos_min.x == pos.x {
            flags &= !0x80;
        }

        if flags & 0x10 != 0 {
            flags |= 9;
            let neighbor_flags = if w.nearest_edge[0].is_some() {
                0xa6
            } else {
                0xbf
            };
            let neighbor_pos = Xy::new(pos.x, w.cur_pos_min.y);
            pf_add_neighbor(w, neighbor_pos, neighbor_flags);
        }
        if flags & 0x20 != 0 {
            flags |= 3;
            let neighbor_flags = if w.nearest_edge[1].is_some() {
                0x5c
            } else {
                0x7f
            };
            let neighbor_pos = Xy::new(w.cur_pos_max.x, pos.y);
            pf_add_neighbor(w, neighbor_pos, neighbor_flags);
        }
        if flags & 0x40 != 0 {
            flags |= 6;
            let neighbor_flags = if w.nearest_edge[2].is_some() {
                0xa9
            } else {
                0xef
            };
            let neighbor_pos = Xy::new(pos.x, w.cur_pos_max.y);
            pf_add_neighbor(w, neighbor_pos, neighbor_flags);
        }
        if flags & 0x80 != 0 {
            flags |= 0xc;
            let neighbor_flags = if w.nearest_edge[3].is_some() {
                0x53
            } else {
                0xdf
            };
            let neighbor_pos = Xy::new(w.cur_pos_min.x, pos.y);
            pf_add_neighbor(w, neighbor_pos, neighbor_flags);
        }

        for dir in 0..4 {
            if flags & (1 << dir) != 0 {
                if add_neighbors(w, dir) {
                    break;
                }
            }
        }

        for k in 0..w.visited_areas.len() {
            pf_mark_visited(pf_area_visited, w.visited_areas[k]);
        }
    }

    pub(crate) fn pathfinder_find_short_path(
        &self,
        pf: &mut Pathfinder,
        target: Xy,
        target_region: RegionId,
    ) {
        let regions = &self.regions.regions;

        let target_is_destination = target == pf.destination;
        let target_region_walkable =
            target_region.is_some() && regions[target_region.idx()].walkable();

        let source_region = pf.source_region;
        let destination_region = self.get_region_at(pf.destination);

        let move_to_region = if target_region.is_some() {
            target_region
        } else {
            destination_region
        };

        for &nr in &regions[move_to_region.idx()].walkable_neighbors {
            if nr == source_region {
                continue;
            }
            regions[nr.idx()].pathfinder_flag.set(1);
        }

        let dimensions = self.ut(self.units[pf.u].unit_type).dimensions;
        let mut w = PfSearch {
            map_width: self.map_width,
            map_height: self.map_height,
            target_unit: pf.target_unit,
            inner: [
                dimensions.from.y,
                -dimensions.to.x,
                -dimensions.to.y,
                dimensions.from.x,
            ],
            outer: [
                dimensions.from.y + 1,
                -dimensions.to.x - 1,
                -dimensions.to.y - 1,
                dimensions.from.x + 1,
            ],
            target_unit_bb: pf.target_unit_bb,
            target,
            has_found_goal: false,
            cur_pos: Xy::default(),
            cur_pos_max: Xy::default(),
            cur_pos_min: Xy::default(),
            local_edges: Default::default(),
            nearest_edge: [None; 4],
            neighbors: Vec::new(),
            visited_areas: Vec::new(),
        };

        let mut open: Vec<usize> = Vec::new();

        let mut all_nodes: Vec<ShortNode> = Vec::new();
        push_capped(&mut all_nodes, 250, ShortNode::new());
        let start_node = all_nodes.len() - 1;
        all_nodes[start_node].pos = pf.source;
        all_nodes[start_node].estimated_remaining_cost = Fp8::integer(128 * 128);
        all_nodes[start_node].estimated_final_cost = all_nodes[start_node].estimated_remaining_cost;
        all_nodes[start_node].directional_flags = 0xff;
        all_nodes[start_node].region = source_region;

        push_capped(&mut open, 150, start_node);
        let element = open.len() - 1;
        self.binary_heap_up(&mut open, element, |a: &usize, b: &usize| {
            all_nodes[*a].estimated_final_cost < all_nodes[*b].estimated_final_cost
        });

        let mut pf_area_visited: Vec<PfVisited> = Vec::new();
        pf_area_visited.push(PfVisited {
            x: 0,
            y: Vec::new(),
        });
        pf_area_visited.push(PfVisited {
            x: self.map_width as i32,
            y: Vec::new(),
        });

        let mut has_found_goal = false;
        let mut is_tired = false;
        let mut n_open_nodes_in_neighbor_region = 0;
        let mut n_open_nodes_in_target_region = 0;

        let mut goal_node = NO_NODE;
        while !open.is_empty() {
            let cur = open[0];
            let last = open.len() - 1;
            open.swap(0, last);
            open.pop();
            self.binary_heap_down(&mut open, 0, |a: &usize, b: &usize| {
                all_nodes[*a].estimated_final_cost < all_nodes[*b].estimated_final_cost
            });
            if all_nodes[cur].is_goal {
                goal_node = cur;
                pf.destination_reached = true;
                break;
            }

            if all_nodes[cur].directional_flags != 0 {
                all_nodes[cur].directional_flags = pf_remove_visited_flags(
                    &pf_area_visited,
                    all_nodes[cur].pos,
                    all_nodes[cur].directional_flags,
                );
            }

            let mut is_exhausted;
            if n_open_nodes_in_target_region <= 0
                || has_found_goal
                || (target_is_destination && all_nodes.len() < 150)
            {
                is_exhausted = is_tired;
            } else {
                is_exhausted = true;
                is_tired = true;
            }
            if n_open_nodes_in_neighbor_region != 0 && !has_found_goal {
                if all_nodes.len() >= 200 {
                    is_exhausted = true;
                    is_tired = true;
                }
            }
            if all_nodes[cur].is_target_region && is_exhausted {
                goal_node = cur;
                break;
            }
            all_nodes[cur].visited = true;
            if all_nodes[cur].is_target_region {
                n_open_nodes_in_target_region -= 1;
            }
            if all_nodes[cur].is_neighbor_region {
                n_open_nodes_in_neighbor_region -= 1;
                if is_exhausted {
                    break;
                }
            }
            if has_found_goal || is_exhausted || all_nodes[cur].directional_flags == 0 {
                continue;
            }
            self.pf_generate_neighbors(
                pf,
                &mut w,
                &mut pf_area_visited,
                all_nodes[cur].pos,
                all_nodes[cur].directional_flags,
            );

            let mut found_goal = false;
            for neighbor_index in 0..w.neighbors.len() {
                let mut v = w.neighbors[neighbor_index];
                if v.is_goal {
                    found_goal = true;
                } else {
                    if v.flags != 0 {
                        v.flags = pf_remove_visited_flags(&pf_area_visited, v.pos, v.flags);
                        if v.flags == 0 {
                            continue;
                        }
                    }
                }
                let n_region = self.get_region_at(v.pos);
                let mut cost = self.xy_fp8_length(to_xy_fp8(v.pos) - to_xy_fp8(all_nodes[cur].pos));
                if target_region_walkable && n_region != target_region && n_region != source_region
                {
                    cost = cost.mul_int(2);
                }
                let total_cost = all_nodes[cur].total_cost + cost;
                let mut n = NO_NODE;
                for i in 1..all_nodes.len() {
                    if all_nodes[i].pos == v.pos {
                        n = i;
                        break;
                    }
                }
                if n == NO_NODE {
                    push_capped(&mut all_nodes, 250, ShortNode::new());
                    n = all_nodes.len() - 1;
                    all_nodes[n].prev = cur;
                    all_nodes[n].pos = v.pos;
                    all_nodes[n].region = n_region;
                    all_nodes[n].depth = all_nodes[cur].depth + 1;
                    all_nodes[n].directional_flags = v.flags;
                    all_nodes[n].total_cost = total_cost;
                    all_nodes[n].estimated_remaining_cost =
                        self.xy_fp8_length(to_xy_fp8(target) - to_xy_fp8(all_nodes[n].pos));
                    all_nodes[n].estimated_final_cost =
                        all_nodes[n].total_cost + all_nodes[n].estimated_remaining_cost;
                    // is_goal is still false here because the original assigns it only after this line.
                    all_nodes[n].visited =
                        all_nodes[n].directional_flags == 0 && !all_nodes[n].is_goal;
                    all_nodes[n].is_target_region = all_nodes[n].region == target_region;
                    all_nodes[n].is_neighbor_region =
                        regions[all_nodes[n].region.idx()].pathfinder_flag.get() != 0;
                    all_nodes[n].is_goal = v.is_goal;
                    if !all_nodes[n].visited {
                        push_capped(&mut open, 150, n);
                        let element = open.len() - 1;
                        self.binary_heap_up(&mut open, element, |a: &usize, b: &usize| {
                            all_nodes[*a].estimated_final_cost < all_nodes[*b].estimated_final_cost
                        });
                        if all_nodes[n].is_target_region {
                            n_open_nodes_in_target_region += 1;
                        }
                        if all_nodes[n].is_neighbor_region {
                            n_open_nodes_in_neighbor_region += 1;
                        }
                    }
                    if open.len() == 150 {
                        break;
                    }
                    if all_nodes.len() == 250 {
                        break;
                    }
                } else if all_nodes[cur].prev != n {
                    if total_cost < all_nodes[n].total_cost {
                        all_nodes[n].prev = cur;
                        all_nodes[n].depth = all_nodes[cur].depth + 1;
                        all_nodes[n].total_cost = total_cost;
                        let estimated_final_cost =
                            all_nodes[n].total_cost + all_nodes[n].estimated_remaining_cost;
                        if all_nodes[n].visited {
                            all_nodes[n].directional_flags = v.flags;
                            all_nodes[n].estimated_final_cost = estimated_final_cost;
                            all_nodes[n].visited = false;
                            all_nodes[n].is_goal = v.is_goal;
                            push_capped(&mut open, 150, n);
                            let element = open.len() - 1;
                            self.binary_heap_up(&mut open, element, |a: &usize, b: &usize| {
                                all_nodes[*a].estimated_final_cost
                                    < all_nodes[*b].estimated_final_cost
                            });
                            if all_nodes[n].is_target_region {
                                n_open_nodes_in_target_region += 1;
                            }
                            if all_nodes[n].is_neighbor_region {
                                n_open_nodes_in_neighbor_region += 1;
                            }
                        } else {
                            all_nodes[n].estimated_final_cost = estimated_final_cost;
                            let element = open.iter().position(|&x| x == n).unwrap();
                            self.binary_heap_up(&mut open, element, |a: &usize, b: &usize| {
                                all_nodes[*a].estimated_final_cost
                                    < all_nodes[*b].estimated_final_cost
                            });
                        }
                        if open.len() == 150 {
                            break;
                        }
                    } else if !all_nodes[n].visited {
                        all_nodes[n].directional_flags &= v.flags;
                    }
                }
            }

            if open.len() > pf.short_highest_open_size {
                pf.short_highest_open_size = open.len();
            }

            has_found_goal = found_goal;
            if open.len() == 150 || all_nodes.len() == 250 {
                if !found_goal && n_open_nodes_in_target_region == 0 {
                    break;
                }
            }
        }

        if goal_node == NO_NODE {
            let mut n_unvisited_nodes = 0;
            let mut n_unvisited_destination_region_nodes = 0;

            for i in 1..all_nodes.len() {
                let flag = &regions[all_nodes[i].region.idx()].pathfinder_flag;
                if flag.get() != 0 {
                    flag.set(flag.get() + 1);
                }
                if !all_nodes[i].visited {
                    if all_nodes[i].directional_flags != 0 {
                        all_nodes[i].directional_flags = pf_remove_visited_flags(
                            &pf_area_visited,
                            all_nodes[i].pos,
                            all_nodes[i].directional_flags,
                        );
                    }
                    if all_nodes[i].directional_flags != 0 {
                        n_unvisited_nodes += 1;
                        if all_nodes[i].region == destination_region {
                            n_unvisited_destination_region_nodes += 1;
                        }
                    } else {
                        all_nodes[i].visited = true;
                        if all_nodes[i].is_target_region {
                            n_open_nodes_in_target_region -= 1;
                        }
                    }
                }
            }

            if target_is_destination {
                n_unvisited_nodes = n_unvisited_destination_region_nodes;
                for &nr in &regions[move_to_region.idx()].walkable_neighbors {
                    if nr == source_region {
                        continue;
                    }
                    let flag = regions[nr.idx()].pathfinder_flag.get();
                    if flag < 2 {
                        n_unvisited_nodes += 1;
                        break;
                    } else {
                        n_unvisited_nodes -= flag / 2;
                        if n_unvisited_nodes < 0 {
                            n_unvisited_nodes = 0;
                        }
                    }
                }
            }
            all_nodes[start_node].estimated_remaining_cost =
                self.xy_fp8_length(to_xy_fp8(target - all_nodes[start_node].pos));
            if n_unvisited_nodes == 0 && n_open_nodes_in_target_region == 0 {
                let mut best_cost = Fp8::integer(128 * 128);
                if n_open_nodes_in_target_region == 0 {
                    best_cost = all_nodes[start_node].estimated_remaining_cost;
                }
                let mut best_node = start_node;
                for i in 1..all_nodes.len() {
                    if all_nodes[i].estimated_remaining_cost < best_cost {
                        if target_is_destination
                            || all_nodes[i].region == source_region
                            || (n_open_nodes_in_target_region != 0
                                && all_nodes[i].region == destination_region)
                        {
                            best_cost = all_nodes[i].estimated_remaining_cost;
                            best_node = i;
                        }
                    }
                }
                goal_node = best_node;
                pf.destination_reached = true;
                pf.is_stuck = true;
            } else {
                let mut best_cost = Fp8::integer(128 * 128);
                let mut best_node = start_node;
                for i in 1..all_nodes.len() {
                    let mut cost = all_nodes[i].estimated_remaining_cost;
                    if all_nodes[i].region == destination_region
                        || all_nodes[i].region == target_region
                    {
                        cost += all_nodes[i].total_cost.div_int(2);
                    } else {
                        if regions[all_nodes[i].region.idx()].pathfinder_flag.get() != 0 {
                            cost = cost.mul_int(3).div_int(2);
                        } else {
                            if all_nodes[i].region == source_region {
                                cost = cost.mul_int(2);
                            } else {
                                cost = cost.mul_int(4);
                            }
                        }
                    }
                    if all_nodes[i].visited {
                        cost = cost.mul_int(32);
                    }
                    if cost < best_cost {
                        best_cost = cost;
                        best_node = i;
                    }
                }
                goal_node = best_node;
            }
        }

        pf.short_all_nodes_size = all_nodes.len();

        pf.short_path.clear();
        pf.current_short_path_index = 0;
        let mut n = goal_node;
        while n != start_node && pf.short_path.len() < 128 {
            pf.short_path.push_front(all_nodes[n].pos);
            n = all_nodes[n].prev;
        }
        if pf.short_path.len() > 50 {
            let back = pf.short_path[pf.short_path.len() - 1];
            pf.short_path[49] = back;
            pf.short_path.resize(50, Xy::default());
        }
        for &nr in &regions[move_to_region.idx()].walkable_neighbors {
            if nr == source_region {
                continue;
            }
            regions[nr.idx()].pathfinder_flag.set(0);
        }
    }

    pub(crate) fn pathfinder_adjust_target_pos(
        &self,
        unit_inner_bb: Rect,
        mut target: Xy,
    ) -> (bool, Xy) {
        let mut width = 1usize;
        while width < 10 {
            for dir in 0..4usize {
                for _n in 0..width {
                    let bb = self.translate_rect(unit_inner_bb, target);
                    if self.is_in_inner_map_bounds(bb) {
                        let mut entirely_walkable = true;
                        let from_x = (bb.from.x as u32 / 32) as usize;
                        let from_y = (bb.from.y as u32 / 32) as usize;
                        let to_x = (bb.to.x as u32 / 32) as usize;
                        let to_y = (bb.to.y as u32 / 32) as usize;
                        let mut y = from_y;
                        while entirely_walkable && y <= to_y {
                            let mut x = from_x;
                            while x <= to_x {
                                let index = self.regions.tile_region_index[256 * y + x];
                                if index < 0x2000 {
                                    if !self.regions.regions[index].walkable() {
                                        entirely_walkable = false;
                                        break;
                                    }
                                }
                                x += 1;
                            }
                            y += 1;
                        }
                        if entirely_walkable {
                            return (true, target);
                        }
                    }
                    target += Xy::new(
                        CARDINAL_DIRECTION_XY[dir].x * 8,
                        CARDINAL_DIRECTION_XY[dir].y * 8,
                    );
                }
                target -= Xy::new(
                    CARDINAL_DIRECTION_XY[dir].x * 8,
                    CARDINAL_DIRECTION_XY[dir].y * 8,
                );
            }
            target -= Xy::new(8, 8);
            width += 2;
        }
        (false, target)
    }

    pub(crate) fn pathfinder_adjust_destination(
        &self,
        source_region: RegionId,
        destination: Xy,
    ) -> Xy {
        let nearest =
            self.nearest_pos_in_rect(destination, self.regions.regions[source_region.idx()].area);
        let mut target = Xy::new(nearest.x / 32, nearest.y / 32);
        let mut width = 1usize;
        while width < 16 {
            for dir in 0..4usize {
                for _n in 0..width {
                    if (target.x as usize) < self.map_tile_width
                        && (target.y as usize) < self.map_tile_height
                    {
                        let r = self.get_region_at_prefer_walkable(Xy::new(
                            target.x.wrapping_mul(32),
                            target.y.wrapping_mul(32),
                        ));
                        if r == source_region {
                            return Xy::new(target.x * 32, target.y * 32) + Xy::new(16, 16);
                        }
                    }
                    target += CARDINAL_DIRECTION_XY[dir];
                }
                target -= CARDINAL_DIRECTION_XY[dir];
            }
            target -= Xy::new(1, 1);
            width += 2;
        }
        self.to_xy(self.regions.regions[source_region.idx()].center)
    }

    pub(crate) fn pathfinder_find_next_short_path(&self, pf: &mut Pathfinder) -> bool {
        pf.current_long_path_index = pf.current_long_path_index.wrapping_add(1);
        if pf.current_long_path_index >= pf.long_path.len() {
            return false;
        }
        let mut source_region = pf.long_path[pf.current_long_path_index];
        while source_region != pf.source_region {
            pf.current_long_path_index = pf.current_long_path_index.wrapping_add(1);
            if pf.current_long_path_index >= pf.long_path.len() {
                return false;
            }
            source_region = pf.long_path[pf.current_long_path_index];
        }
        let mut target = pf.destination;
        let mut is_near_destination = true;
        if pf.long_path.len().wrapping_sub(pf.current_long_path_index) > 3 {
            target = self.to_xy(
                self.regions.regions[pf.long_path[pf.current_long_path_index + 2].idx()].center,
            );
            is_near_destination = false;
        }
        let mut target_region = RegionId::NONE;
        if pf.current_long_path_index != pf.long_path.len().wrapping_sub(1) {
            target_region = pf.long_path[pf.current_long_path_index + 1];
        } else {
            if source_region != pf.destination_region {
                pf.destination = self.pathfinder_adjust_destination(source_region, pf.destination);
                pf.is_stuck = true;
                is_near_destination = true;
                target_region = RegionId::NONE;
            }
        }
        if is_near_destination {
            pf.target_unit = self.units[pf.u].move_target.unit;
            if pf.target_unit.is_none() {
                let unit_bb = self.unit_bounding_box(pf.u, pf.destination);
                let add = Xy::new(self.max_unit_width / 2 + 1, self.max_unit_height / 2 + 1);
                let search_bb = Rect {
                    from: pf.destination - add,
                    to: pf.destination + add,
                };
                let mut f = self.finder_begin(search_bb, false);
                loop {
                    let u = self.finder_next(&mut f);
                    if u.is_none() {
                        break;
                    }
                    if self.is_intersecting(unit_bb, self.unit_sprite_bounding_box(u)) {
                        if self.pathfinder_can_collide_with(pf, u) {
                            pf.target_unit = u;
                            break;
                        }
                    }
                }
                self.finder_end(f);
            }
            if pf.target_unit.is_some() {
                if self.unit_is_special_beacon(self.units[pf.target_unit].unit_type) {
                    pf.target_unit = UnitId::NONE;
                }
            }
            if pf.target_unit.is_some() {
                pf.target_unit_bb = self.unit_sprite_inner_bounding_box(pf.target_unit);
                let dimensions = self.ut(self.units[pf.u].unit_type).dimensions;
                pf.target_unit_bb.from -= dimensions.to + Xy::new(1, 1);
                pf.target_unit_bb.to += dimensions.from + Xy::new(1, 1);
                let mut is_goal = false;
                if pf.source.x == pf.target_unit_bb.from.x || pf.source.x == pf.target_unit_bb.to.x
                {
                    if pf.source.y >= pf.target_unit_bb.from.y
                        && pf.source.y <= pf.target_unit_bb.to.y
                    {
                        is_goal = true;
                    }
                }
                if pf.source.y == pf.target_unit_bb.from.y || pf.source.y == pf.target_unit_bb.to.y
                {
                    if pf.source.x >= pf.target_unit_bb.from.x
                        && pf.source.x <= pf.target_unit_bb.to.x
                    {
                        is_goal = true;
                    }
                }
                if is_goal {
                    pf.short_path.clear();
                    pf.short_path.push_back(pf.source);
                    pf.destination = pf.source;
                    pf.current_short_path_index = 0;
                    pf.destination_reached = true;
                    pf.is_stuck = false;
                    return true;
                }
            } else {
                pf.target_unit_bb = Rect {
                    from: Xy::new(-32000, -32000),
                    to: Xy::new(-32000, -32000),
                };
                let adjusted_target = self.pathfinder_adjust_target_pos(pf.unit_bb, target);
                if adjusted_target.0 && adjusted_target.1 != target {
                    target = adjusted_target.1;
                    pf.destination = target;
                }
            }
        }
        self.pathfinder_find_short_path(pf, target, target_region);
        if !pf.short_path.is_empty() {
            let last_path_pos = pf.short_path[pf.short_path.len() - 1];
            if pf.destination_reached {
                if is_near_destination || last_path_pos != target {
                    pf.destination = last_path_pos;
                } else {
                    pf.destination_reached = false;
                }
            } else {
                if target_region.is_none() {
                    pf.destination = last_path_pos;
                    pf.destination_reached = true;
                    pf.is_stuck = true;
                }
            }
            true
        } else {
            false
        }
    }

    pub(crate) fn pathfinder_find_long_path_between(
        &self,
        pf: &mut Pathfinder,
        from: Xy,
        to: Xy,
    ) -> bool {
        pf.source = from;
        pf.destination = to;
        pf.source_region = self.get_region_at(pf.source);
        pf.destination_region = self.get_region_at(pf.destination);
        pf.long_all_nodes_size = 0;
        pf.long_highest_open_size = 0;
        pf.destination_reached = false;
        pf.is_stuck = false;
        if pf.source_region == pf.destination_region {
            pf.long_path.clear();
            pf.long_path.push_back(pf.source_region);
            pf.full_long_path_size = 1;
            pf.current_long_path_index = 0usize.wrapping_sub(1);
            true
        } else {
            self.pathfinder_find_long_path(pf)
        }
    }

    pub(crate) fn pathfinder_find(&mut self, pf: &mut Pathfinder, short_path_only: bool) -> bool {
        pf.source_region = self.get_region_at(pf.source);
        pf.destination_region = self.get_region_at(pf.destination);
        pf.unit_bb = self.unit_type_inner_bounding_box(self.units[pf.u].unit_type);
        pf.short_highest_open_size = 0;
        pf.short_all_nodes_size = 0;
        pf.long_all_nodes_size = 0;
        pf.long_highest_open_size = 0;
        pf.destination_reached = false;
        pf.is_stuck = false;
        if short_path_only {
            return self.pathfinder_find_next_short_path(pf);
        }
        if pf.source_region == pf.destination_region {
            pf.long_path.clear();
            pf.long_path.push_back(pf.source_region);
            pf.full_long_path_size = 1;
            pf.current_long_path_index = 0usize.wrapping_sub(1);
            self.pathfinder_find_next_short_path(pf)
        } else {
            if !self.pathfinder_find_long_path(pf) {
                return false;
            }
            self.pathfinder_find_next_short_path(pf)
        }
    }

    pub(crate) fn new_path(&mut self) -> PathId {
        if !self.free_paths.is_empty() {
            let r = self.free_paths.first;
            self.free_paths.pop_front(&mut self.path_links);
            return r;
        }
        if self.paths.len() >= 1024 {
            return PathId::NONE;
        }
        self.path_links.push(Link::default());
        self.paths.push(Path::default())
    }

    pub(crate) fn free_unit_path(&mut self, u: UnitId) {
        if self.units[u].path.is_none() {
            return;
        }
        let path = self.units[u].path;
        self.free_path(path);
        self.units[u].path = PathId::NONE;
    }

    pub(crate) fn free_path(&mut self, path: PathId) {
        self.free_paths.push_front(&mut self.path_links, path);
    }

    pub(crate) fn path_progress(
        &mut self,
        u: UnitId,
        mut to: Xy,
        consider_collision_with_unit: UnitId,
        consider_collision_with_moving_units: bool,
    ) -> bool {
        self.u_unset_movement_flag(FlingyId::Unit(u), 0x40);
        self.u_set_movement_flag(FlingyId::Unit(u), 0x10);
        let mut pf = Pathfinder::default();
        pf.consider_collision_with_unit = consider_collision_with_unit;
        pf.consider_collision_with_moving_units = consider_collision_with_moving_units;
        let mut find_new_path = true;
        let u_path = self.units[u].path;
        if u_path.is_some() {
            self.paths[u_path].current_short_path_index += 1;
            if self.paths[u_path].current_short_path_index < self.paths[u_path].short_path.len() {
                find_new_path = false;
            } else {
                pf.u = u;
                pf.source = self.sprites[self.units[u].sprite].position;
                pf.destination = self.paths[u_path].destination;
                pf.long_path = std::mem::take(&mut self.paths[u_path].long_path);
                pf.full_long_path_size = self.paths[u_path].full_long_path_size;
                pf.current_long_path_index = self.paths[u_path].current_long_path_index;
                pf.short_path = std::mem::take(&mut self.paths[u_path].short_path);
                pf.current_short_path_index = self.paths[u_path].current_short_path_index;
                self.free_path(u_path);
                self.units[u].path = PathId::NONE;
                if pf.current_long_path_index.wrapping_add(1) < pf.long_path.len() {
                    if pf.full_long_path_size == pf.long_path.len()
                        || pf.current_long_path_index.wrapping_add(4) < pf.long_path.len()
                    {
                        if pf.source != pf.destination {
                            if self.pathfinder_find(&mut pf, true) {
                                if !pf.long_path.is_empty() && !pf.short_path.is_empty() {
                                    find_new_path = false;
                                }
                            }
                        }
                    }
                }
            }
        }
        if find_new_path {
            pf.u = u;
            pf.source = self.sprites[self.units[u].sprite].position;
            pf.destination = to;
            self.pathfinder_find(&mut pf, false);
            if pf.long_path.is_empty() || pf.short_path.is_empty() {
                return false;
            }
        }
        let mut path = self.units[u].path;
        if path.is_none() {
            if pf.destination_reached {
                if to != pf.destination {
                    to = pf.destination;
                    let mut move_target = to;
                    let move_target_unit = self.units[u].move_target.unit;
                    if move_target_unit.is_some()
                        && self.u_movement_flag(FlingyId::Unit(move_target_unit), 2)
                    {
                        let halt_distance = self.unit_halt_distance(FlingyId::Unit(u));
                        let length = halt_distance.mul_int(3);
                        let table_entry = DIRECTION_TABLE[self
                            .direction_index(self.units[move_target_unit].next_velocity_direction)];
                        let offset =
                            XyFp8::new(table_entry.x.mul(length), table_entry.y.mul(length));
                        let pos = self.sprites[self.units[move_target_unit].sprite].position
                            + self.to_xy(offset);
                        if self.is_in_map_bounds(pos) {
                            move_target = pos;
                        }
                    }
                    self.set_flingy_move_target(FlingyId::Unit(u), move_target, UnitId::NONE);
                    self.units[u].move_target.unit = move_target_unit;
                    self.u_set_status_flag_to(u, unit_status::IMMOVABLE, pf.is_stuck);
                }
            }

            if (pf.long_path.len() + pf.short_path.len() * 2).div_ceil(2) * 2 > 48 {
                if pf.short_path.len() >= 24 {
                    pf.short_path.resize(23, Xy::default());
                    pf.long_path.resize(1, RegionId::NONE);
                } else {
                    let new_size = (24 - pf.short_path.len()) * 2;
                    pf.long_path.resize(new_size, RegionId::NONE);
                }
            }
            path = self.new_path();
            if path.is_none() {
                return false;
            }
            let current_frame = self.current_frame;
            let source = self.sprites[self.units[u].sprite].position;
            let p = &mut self.paths[path];
            p.delay = 0;
            p.creation_frame = current_frame;
            p.state_flags = 0;
            p.long_path = std::mem::take(&mut pf.long_path);
            p.full_long_path_size = pf.full_long_path_size;
            p.current_long_path_index =
                std::cmp::min(pf.current_long_path_index, p.long_path.len());
            p.short_path = std::mem::take(&mut pf.short_path);
            p.current_short_path_index = 0;

            p.source = source;
            p.destination = to;

            self.units[u].path = path;
        }
        let next = self.paths[path].short_path[self.paths[path].current_short_path_index];
        self.paths[path].next = next;
        if next == self.units[u].move_target.pos {
            self.u_unset_movement_flag(FlingyId::Unit(u), 0x10);
        } else if self.xy_length(self.paths[path].destination - next) < 16 {
            self.u_set_movement_flag(FlingyId::Unit(u), 0x40);
        }
        true
    }
}
