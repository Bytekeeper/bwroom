use crate::arena::*;
use crate::isqrt;
use crate::pathfinder::Pathfinder;
use crate::state::*;
use bw_types::ids::*;
use bw_types::map::*;
use bw_types::rules::*;
use bw_types::{Fp8, Rect, Xy};

/// The original's `static_vector<unit_t*, 12>`. Erasing and clearing leave old values in the
/// slots past `len`: the selection loops read those slots, so they are game logic.
#[derive(Clone, Copy, Debug, Default)]
pub struct SelectionList {
    pub units: [UnitId; 12],
    pub len: usize,
}

impl SelectionList {
    pub(crate) fn contains(&self, u: UnitId) -> bool {
        self.units[..self.len].contains(&u)
    }
    pub(crate) fn push(&mut self, u: UnitId) {
        if self.len == 12 {
            panic!("static_vector resized beyond capacity");
        }
        self.units[self.len] = u;
        self.len += 1;
    }
    pub(crate) fn clear(&mut self) {
        self.len = 0;
    }
    pub(crate) fn erase(&mut self, pos: usize) {
        for i in pos..self.len - 1 {
            self.units[i] = self.units[i + 1];
        }
        self.len -= 1;
    }
}

#[derive(Clone, Default)]
pub struct ActionState {
    pub player_id: [i32; 12],
    pub actions_data_position: usize,
    pub next_action_frame: i32,
    pub selection: [SelectionList; 8],
    pub control_groups: [[Vec<UnitRef>; 10]; 8],
    /// Replay commands per player so far, for the viewer's APM. The game never reads it.
    pub command_counts: [u32; 12],
}

/// The original's `data_reader_le`: reading past the end of `data` panics.
pub struct ActionReader<'a> {
    pub data: &'a [u8],
    pub pos: usize,
}

impl<'a> ActionReader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> ActionReader<'a> {
        ActionReader { data, pos: 0 }
    }
    pub(crate) fn get_n(&mut self, n: usize) -> &'a [u8] {
        if self.data.len() - self.pos < n {
            panic!("data_reader: attempt to read past end");
        }
        let r = &self.data[self.pos..self.pos + n];
        self.pos += n;
        r
    }
    pub(crate) fn get_u8(&mut self) -> u8 {
        self.get_n(1)[0]
    }
    pub(crate) fn get_i8(&mut self) -> i8 {
        self.get_u8() as i8
    }
    pub(crate) fn get_u16(&mut self) -> u16 {
        let b = self.get_n(2);
        u16::from_le_bytes([b[0], b[1]])
    }
    pub(crate) fn get_i16(&mut self) -> i16 {
        self.get_u16() as i16
    }
    pub(crate) fn get_u32(&mut self) -> u32 {
        let b = self.get_n(4);
        u32::from_le_bytes([b[0], b[1], b[2], b[3]])
    }
    pub(crate) fn get_i32(&mut self) -> i32 {
        self.get_u32() as i32
    }
}

/// Commands of the remastered game follow each unit number with a further 16 bits, not yet understood.
fn read_unit_ref(r: &mut ActionReader, wide: bool) -> UnitRef {
    let id = UnitRef(r.get_u16());
    if wide {
        r.get_u16();
    }
    id
}

// The IDs below come straight from replay bytes, and the original's get_*_type rejects bad ones.
/// The number a replay uses for "no unit type".
const NO_UNIT_TYPE_RAW: u16 = 228;

fn checked_unit_type(id: u16) -> UnitTypeId {
    if id >= 228 {
        panic!("invalid unit id {}", id);
    }
    UnitTypeId::from_raw(id as i32).unwrap()
}

fn checked_order_type(id: u8) -> OrderId {
    if id >= 189 {
        panic!("invalid order id {}", id);
    }
    OrderId::from_raw(id as i32).unwrap()
}

fn checked_tech_type(id: u8) -> TechTypeId {
    if id >= 44 {
        panic!("invalid tech id {}", id);
    }
    TechTypeId::from_raw(id as i32).unwrap()
}

fn checked_upgrade_type(id: u8) -> UpgradeTypeId {
    if id >= 61 {
        panic!("invalid upgrade id {}", id);
    }
    UpgradeTypeId::from_raw(id as i32).unwrap()
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GroupMoveT {
    pub original_target_pos: Xy,
    pub target_pos: Xy,
    pub move_offset: Xy,
    pub has_move_offset: bool,
    pub target_is_in_unit_bounds: bool,
}

impl Sim {
    pub(crate) fn unit_can_be_multi_selected(&self, u: UnitId) -> bool {
        let ut = self.units[u].unit_type;
        if self.ut_building(ut) {
            return false;
        }
        if self.ut_flag(ut, 0x800) {
            return false;
        }
        if self.unit_is_disabled(u) {
            return false;
        }
        let tid = ut;
        if tid >= UnitTypeId::SpecialFloorMissileTrap
            && tid <= UnitTypeId::SpecialRightWallFlameTrap
        {
            return false;
        }
        if tid == UnitTypeId::TerranVultureSpiderMine {
            return false;
        }
        if tid == UnitTypeId::ZergEgg {
            return false;
        }
        if tid == UnitTypeId::CritterRhynadon {
            return false;
        }
        if tid == UnitTypeId::CritterBengalaas {
            return false;
        }
        if tid == UnitTypeId::CritterScantid {
            return false;
        }
        if tid == UnitTypeId::CritterKakaru {
            return false;
        }
        if tid == UnitTypeId::CritterRagnasaur {
            return false;
        }
        if tid == UnitTypeId::CritterUrsadon {
            return false;
        }
        if tid == UnitTypeId::SpellDarkSwarm {
            return false;
        }
        if tid == UnitTypeId::SpellDisruptionWeb {
            return false;
        }
        true
    }

    /// One step of the original's filter iterator over the selection: the first slot from `i` on
    /// that holds a living unit, or `end`. Loops whose body can change the selection fix `end` at
    /// the start and step with this, because the original walks a stale range: when a unit is
    /// removed mid-loop the next unit is skipped and the old last slot is read again.
    pub(crate) fn selection_skip(&self, owner: i32, mut i: usize, end: usize) -> usize {
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            if u.is_some() && !self.unit_dead(u) {
                break;
            }
            i += 1;
        }
        i
    }

    /// A snapshot, so only for loops whose body cannot change the selection.
    pub(crate) fn selected_units(&self, owner: i32) -> Vec<UnitId> {
        let end = self.action_st.selection[owner as usize].len;
        let mut r = Vec::new();
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            r.push(self.action_st.selection[owner as usize].units[i]);
            i = self.selection_skip(owner, i + 1, end);
        }
        r
    }

    pub(crate) fn get_first_selected_unit(&self, owner: i32) -> UnitId {
        let end = self.action_st.selection[owner as usize].len;
        let i = self.selection_skip(owner, 0, end);
        if i != end {
            return self.action_st.selection[owner as usize].units[i];
        }
        UnitId::NONE
    }

    pub(crate) fn get_single_selected_unit(&self, owner: i32) -> UnitId {
        let end = self.action_st.selection[owner as usize].len;
        let i = self.selection_skip(owner, 0, end);
        if i == end {
            return UnitId::NONE;
        }
        if self.selection_skip(owner, i + 1, end) != end {
            return UnitId::NONE;
        }
        self.action_st.selection[owner as usize].units[i]
    }

    /// Unlike the other `on_*` hooks this one is game logic: the unit stops receiving orders.
    pub(crate) fn on_unit_deselect(&mut self, u: UnitId) {
        for i in 0..8 {
            let selection = &mut self.action_st.selection[i];
            let it = selection.units[..selection.len]
                .iter()
                .position(|n| *n == u);
            if let Some(pos) = it {
                selection.erase(pos);
            }
        }
    }

    fn calc_group_move_find_target(&self, target_pos: &mut Xy, bb: Rect, source_pos: Xy) {
        let source_region = self.get_region_at_prefer_walkable(source_pos);
        let mut target_region = self.get_region_at_prefer_walkable(*target_pos);
        if !self.is_walkable(*target_pos)
            || self.regions.regions[source_region.idx()].group_index
                != self.regions.regions[target_region.idx()].group_index
        {
            let mut pf = Pathfinder::default();
            if self.pathfinder_find_long_path_between(&mut pf, source_pos, *target_pos) {
                target_region = pf.long_path[pf.long_path.len() - 1];
            }
        }
        *target_pos = self.pathfinder_adjust_destination(target_region, *target_pos);
        *target_pos = self.pathfinder_adjust_target_pos(bb, *target_pos).1;
    }

    pub(crate) fn calc_group_move(
        &self,
        g: &mut GroupMoveT,
        owner: i32,
        target_pos: Xy,
        can_be_obstructed: bool,
    ) {
        let mut target_pos = target_pos;
        g.original_target_pos = target_pos;
        g.has_move_offset = false;
        g.target_is_in_unit_bounds = false;

        let mut area = Rect {
            from: Xy::new(i32::MAX, i32::MAX),
            to: Xy::new(0, 0),
        };
        let mut any_collision_enabled_units = false;
        let mut n_units: usize = 0;
        let mut sum_pos = Xy::default();
        let mut units_area: u32 = 0;
        for u in self.selected_units(owner) {
            n_units += 1;
            if self.units[u].pathing_flags & 1 != 0 {
                any_collision_enabled_units = true;
            }
            let pos = self.sprites[self.units[u].sprite].position;
            if pos.x < area.from.x {
                area.from.x = pos.x;
            }
            if pos.y < area.from.y {
                area.from.y = pos.y;
            }
            if pos.x > area.to.x {
                area.to.x = pos.x;
            }
            if pos.y > area.to.y {
                area.to.y = pos.y;
            }
            sum_pos += pos;
            let dimensions = self.ut(self.units[u].unit_type).dimensions;
            let w = dimensions.from.x + dimensions.to.x + 1;
            let h = dimensions.from.y + dimensions.to.y + 1;
            units_area = units_area.wrapping_add(w.wrapping_mul(h) as u32);
        }
        if n_units == 0 {
            return;
        }

        let average_pos = Xy::new(sum_pos.x / n_units as i32, sum_pos.y / n_units as i32);
        if any_collision_enabled_units && can_be_obstructed {
            if n_units == 1 {
                let u = self.get_first_selected_unit(owner);
                let ut = self.units[u].unit_type;
                if !self.unit_type_can_fit_at(ut, target_pos) {
                    let bb = self.unit_type_inner_bounding_box(ut);
                    let source_pos = self.sprites[self.units[u].sprite].position;
                    self.calc_group_move_find_target(&mut target_pos, bb, source_pos);
                }
            } else {
                let units_area_square_width = isqrt(units_area.wrapping_mul(2) as u64) as i32;
                if !self.rectangle_can_fit_at(
                    target_pos,
                    units_area_square_width,
                    units_area_square_width,
                ) {
                    let mut bb = Rect::default();
                    bb.from.x = -units_area_square_width / 2;
                    bb.from.y = -units_area_square_width / 2;
                    bb.to.x = bb.from.x + units_area_square_width;
                    bb.to.y = bb.from.y + units_area_square_width;
                    self.calc_group_move_find_target(&mut target_pos, bb, average_pos);
                }
            }
            target_pos = self.restrict_pos_to_map_bounds(target_pos);
        }
        if n_units >= 2 {
            if self.is_in_inner_bounds(g.original_target_pos, area) {
                g.target_is_in_unit_bounds = true;
                g.move_offset = Xy::default();
            } else if any_collision_enabled_units {
                if area.to.x - area.from.x <= 192 && area.to.y - area.from.y <= 192 {
                    g.move_offset = g.original_target_pos - average_pos;
                    g.has_move_offset = true;
                }
            } else {
                if area.to.x - area.from.x <= 256 && area.to.y - area.from.y <= 256 {
                    g.move_offset = g.original_target_pos - average_pos;
                    g.has_move_offset = true;
                }
            }
        }

        g.target_pos = target_pos;
    }

    pub(crate) fn get_group_move_pos(&self, u: UnitId, pos: Xy, g: &GroupMoveT) -> Xy {
        let mut pos = pos;
        let target_pos = if self.units[u].pathing_flags & 1 != 0 {
            g.target_pos
        } else {
            g.original_target_pos
        };
        let sprite_pos = self.sprites[self.units[u].sprite].position;
        if g.target_is_in_unit_bounds {
            pos = sprite_pos;
            if pos.x <= target_pos.x - 32 {
                pos.x = target_pos.x - 32;
            } else if pos.x >= target_pos.x + 32 {
                pos.x = target_pos.x + 32;
            }
            if pos.y <= target_pos.y - 32 {
                pos.y = target_pos.y - 32;
            } else if pos.y >= target_pos.y + 32 {
                pos.y = target_pos.y + 32;
            }
        } else {
            if g.has_move_offset {
                pos.x = sprite_pos.x + g.move_offset.x;
                pos.y = sprite_pos.y + g.move_offset.y;
            }
        }

        let ut = self.units[u].unit_type;
        pos = self.restrict_move_target_to_valid_bounds(ut, pos);
        if !self.units[u].pathing_flags & 1 != 0 {
            return pos;
        }
        let source_region = self.get_region_at(target_pos);
        if self.unit_type_can_fit_at(ut, pos) {
            let pos_region = self.get_region_at(pos);
            if pos_region == source_region {
                return pos;
            }
            for n in self.regions.regions[source_region.idx()]
                .walkable_neighbors
                .iter()
            {
                if *n == pos_region {
                    return pos;
                }
            }
        }
        let mut distance_to_target = self.xy_length(target_pos - pos);
        if distance_to_target == 0 {
            distance_to_target = 1;
        }
        let mut step_distance = std::cmp::min(distance_to_target / 4, 16);
        if step_distance < 2 {
            step_distance = distance_to_target;
        }
        let mut distance = step_distance;
        while distance <= distance_to_target {
            let d = target_pos - pos;
            let npos = pos
                + Xy::new(
                    d.x.wrapping_mul(distance) / distance_to_target,
                    d.y.wrapping_mul(distance) / distance_to_target,
                );
            if self.unit_type_can_fit_at(ut, npos) {
                let npos_region = self.get_region_at(npos);
                if npos_region == source_region {
                    return npos;
                }
                for n in self.regions.regions[source_region.idx()]
                    .walkable_neighbors
                    .iter()
                {
                    if *n == npos_region {
                        return npos;
                    }
                }
            }
            distance += step_distance;
        }
        target_pos
    }

    pub(crate) fn morph_archon_impl(&mut self, owner: i32, is_dark_archon: bool) -> bool {
        let sel = self.selected_units(owner);
        if sel.is_empty() {
            return false;
        }
        let tech = if is_dark_archon {
            TechTypeId::DarkArchonMeld
        } else {
            TechTypeId::ArchonWarp
        };
        if !self.unit_can_use_tech_for_owner(sel[0], tech, owner) {
            return false;
        }
        let mut retval = false;
        let mut units: Vec<UnitId> = Vec::new();
        let templar = if is_dark_archon {
            UnitTypeId::ProtossDarkTemplar
        } else {
            UnitTypeId::ProtossHighTemplar
        };
        for u in sel {
            if self.unit_is(self.units[u].unit_type, templar) {
                units.push(u);
            }
        }
        if units.len() < 2 {
            return false;
        }
        let order = if is_dark_archon {
            OrderId::DarkArchonMeld
        } else {
            OrderId::ArchonWarp
        };
        for index in 0..units.len() {
            let u = units[index];
            if u.is_none() {
                continue;
            }
            let mut nearest_distance = i32::MAX;
            let mut nearest_unit = UnitId::NONE;
            for index2 in index + 1..units.len() {
                let u2 = units[index2];
                if u2.is_none() {
                    continue;
                }
                let relpos = self.sprites[self.units[u].sprite].position
                    - self.sprites[self.units[u2].sprite].position;
                let d = relpos
                    .x
                    .wrapping_mul(relpos.x)
                    .wrapping_add(relpos.y.wrapping_mul(relpos.y));
                if d < nearest_distance {
                    units[index2] = nearest_unit;
                    nearest_distance = d;
                    nearest_unit = u2;
                }
            }
            if nearest_unit.is_none() {
                continue;
            }
            self.set_unit_order_on_unit(u, order, nearest_unit);
            self.set_unit_order_on_unit(nearest_unit, order, u);
            retval = true;
        }
        retval
    }

    pub(crate) fn action_select(&mut self, owner: i32, units: &[UnitId]) -> bool {
        self.action_st.selection[owner as usize].clear();
        let mut retval = false;
        for &u in units {
            if u.is_some() && self.units[u].unit_type != UnitTypeId::TerranNuclearMissile {
                if !self.action_st.selection[owner as usize].contains(u) {
                    if !self.us_hidden(ThingyRef::Unit(u))
                        && (self.action_st.selection[owner as usize].len == 0
                            || self.unit_can_be_multi_selected(u))
                    {
                        if self.action_st.selection[owner as usize].len == 12 {
                            panic!("action_select: attempt to select more than 12 units");
                        }
                        self.action_st.selection[owner as usize].push(u);
                        retval = true;
                    }
                }
            }
        }
        retval
    }

    pub(crate) fn action_shift_select(&mut self, owner: i32, units: &[UnitId]) -> bool {
        if self.action_st.selection[owner as usize].len + units.len() > 12 {
            return false;
        }
        let mut retval = false;
        for &u in units {
            if u.is_some() {
                if !self.action_st.selection[owner as usize].contains(u) {
                    if !self.us_hidden(ThingyRef::Unit(u))
                        && (self.action_st.selection[owner as usize].len == 0
                            || self.unit_can_be_multi_selected(u))
                    {
                        if self.action_st.selection[owner as usize].len == 12 {
                            panic!("action_shift_select: attempt to select more than 12 units");
                        }
                        self.action_st.selection[owner as usize].push(u);
                        retval = true;
                    }
                }
            }
        }
        retval
    }

    pub(crate) fn action_deselect(&mut self, owner: i32, units: &[UnitId]) -> bool {
        let selection = &mut self.action_st.selection[owner as usize];
        let mut retval = false;
        for &u in units {
            if u.is_some() {
                let i = selection.units[..selection.len]
                    .iter()
                    .position(|n| *n == u);
                if let Some(pos) = i {
                    selection.erase(pos);
                    retval = true;
                }
            }
        }
        retval
    }

    pub(crate) fn action_train(&mut self, owner: i32, unit_type: UnitTypeId) -> bool {
        let u = self.get_single_selected_unit(owner);
        if u.is_none() {
            return false;
        }
        if self.units[u].owner != owner {
            return false;
        }
        if !self.unit_can_build(u, unit_type) {
            return false;
        }
        if unit_type > UnitTypeId::SpellDisruptionWeb {
            return false;
        }
        if !self.build_queue_push(u, unit_type) {
            return false;
        }
        self.set_secondary_order(u, OrderId::Train);
        true
    }

    pub(crate) fn action_build(
        &mut self,
        owner: i32,
        order_type: OrderId,
        unit_type: UnitTypeId,
        tile_pos: Xyu,
    ) -> bool {
        let u = self.get_single_selected_unit(owner);
        if u.is_none() {
            return false;
        }
        if self.units[u].owner != owner {
            return false;
        }
        if !self.unit_build_order_valid(u, order_type, unit_type, owner) {
            return false;
        }
        let placement_size = self.ut(unit_type).placement_size;
        let tile_x = tile_pos.x.wrapping_mul(32);
        let tile_y = tile_pos.y.wrapping_mul(32);
        if self.ut_addon(unit_type) {
            let pos = Xy::new(
                tile_x as i32 + placement_size.x / 2,
                tile_y as i32 + placement_size.y / 2,
            );
            if self.can_place_building(u, owner, unit_type, pos, false, false) {
                let builder_type = self.units[u].unit_type;
                let builder_size = self.ut(builder_type).placement_size;
                let mut builder_pos = Xy::new(
                    tile_x.wrapping_add((builder_size.x / 2) as usize) as i32,
                    tile_y.wrapping_add((builder_size.y / 2) as usize) as i32,
                );
                let addon_position = self.ut(unit_type).addon_position;
                builder_pos.x -= addon_position.x / 32 * 32;
                builder_pos.y -= addon_position.y / 32 * 32;
                if self.can_place_building(u, owner, builder_type, builder_pos, false, false) {
                    self.place_building(u, order_type, unit_type, builder_pos);
                }
            }
        } else {
            let pos = Xy::new(
                tile_x as i32 + placement_size.x / 2,
                tile_y as i32 + placement_size.y / 2,
            );
            if self.can_place_building(u, owner, unit_type, pos, false, false) {
                self.place_building(u, order_type, unit_type, pos);
            }
        }
        true
    }

    pub(crate) fn action_default_order(
        &mut self,
        owner: i32,
        pos: Xy,
        target: UnitId,
        target_unit_type: Option<UnitTypeId>,
        queue: bool,
    ) -> bool {
        let mut target = target;
        let mut target_unit_type = target_unit_type;
        if !self.is_in_map_bounds(pos) {
            return false;
        }
        if target.is_some() {
            target_unit_type = None;
        } else if target_unit_type.is_some() {
            if self.player_position_is_visible(owner, pos) {
                let area = Rect {
                    from: pos - Xy::new(96, 96),
                    to: pos + Xy::new(96, 96),
                };
                target = self.find_unit_noexpand(area, |n| {
                    let n_type = self.units[n].unit_type;
                    if Some(n_type) != target_unit_type {
                        return false;
                    }
                    let n_pos = self.sprites[self.units[n].sprite].position;
                    let size = self.ut(n_type).placement_size;
                    if ((n_pos.x + size.x / 2) as u32).wrapping_sub(pos.x as u32) >= size.x as u32 {
                        return false;
                    }
                    if ((n_pos.y + size.y / 2) as u32).wrapping_sub(pos.y as u32) >= size.y as u32 {
                        return false;
                    }
                    true
                });
                target_unit_type = None;
            }
        }
        let mut g = GroupMoveT::default();
        let mut has_calculated_group_move = false;
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            let action = self.default_action(u);
            let default_order = self.get_default_order(action, u, pos, target, target_unit_type);
            if let Some(mut order) = default_order {
                if order == OrderId::RallyPointUnit {
                    if self.unit_is_factory(u) {
                        retval = true;
                        if target.is_none() {
                            target = u;
                        }
                        self.units[u].building_rally.unit = target;
                        let target_pos = self.sprites[self.units[target].sprite].position;
                        self.units[u].building_rally.pos = target_pos;
                    }
                } else if target != u {
                    if order == OrderId::RallyPointTile {
                        if self.unit_is_factory(u) {
                            retval = true;
                            self.units[u].building_rally.unit = UnitId::NONE;
                            self.units[u].building_rally.pos = pos;
                        }
                    } else {
                        if order == OrderId::AttackDefault {
                            let subunit = self.units[u].subunit;
                            if subunit.is_some() {
                                let subunit_order =
                                    self.ut(self.units[subunit].unit_type).attack_unit;
                                let order_target = OrderTarget {
                                    unit: target,
                                    ..OrderTarget::default()
                                };
                                self.issue_order(subunit, queue, subunit_order, order_target);
                            }
                            order = self.ut(self.units[u].unit_type).attack_unit;
                        }
                        if self.unit_can_receive_order(u, order, owner) {
                            retval = true;
                            if target.is_some() {
                                let mut order_target = OrderTarget::default();
                                order_target.unit = target;
                                self.issue_order(u, queue, order, order_target);
                            } else {
                                let mut order_target = OrderTarget::default();
                                order_target.position = pos;
                                order_target.unit_type = target_unit_type;
                                if target_unit_type.is_none() {
                                    if !has_calculated_group_move {
                                        has_calculated_group_move = true;
                                        self.calc_group_move(&mut g, owner, pos, true);
                                    }
                                    order_target.position = self.get_group_move_pos(u, pos, &g);
                                }
                                self.issue_order(u, queue, order, order_target);
                            }
                            self.units[u].user_action_flags |= 2;
                        }
                    }
                }
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_order(
        &mut self,
        owner: i32,
        input_order: OrderId,
        pos: Xy,
        target: UnitId,
        target_unit_type: Option<UnitTypeId>,
        queue: bool,
    ) -> bool {
        let mut target = target;
        if !self.is_in_map_bounds(pos) {
            return false;
        }
        if matches!(
            input_order,
            OrderId::Die
                | OrderId::InfestedCommandCenter
                | OrderId::SpiderMine
                | OrderId::DroneStartBuild
                | OrderId::InfestingCommandCenter
                | OrderId::PlaceBuilding
                | OrderId::PlaceProtossBuilding
                | OrderId::CreateProtossBuilding
                | OrderId::ConstructingBuilding
                | OrderId::PlaceAddon
                | OrderId::BuildNydusExit
                | OrderId::BuildingLand
                | OrderId::BuildingLiftoff
                | OrderId::DroneLiftOff
                | OrderId::Harvest2
                | OrderId::MoveToGas
                | OrderId::WaitForGas
                | OrderId::HarvestGas
                | OrderId::MoveToMinerals
                | OrderId::WaitForMinerals
                | OrderId::MiningMinerals
                | OrderId::GatheringInterrupted
                | OrderId::GatherWaitInterrupted
                | OrderId::CTFCOP2
        ) {
            return false;
        }
        let can_be_obstructed = self.ordert(input_order).can_be_obstructed;
        let mut g = GroupMoveT::default();
        let mut has_calculated_group_move = false;
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                let mut order = input_order;
                if let Some(tech) = self.ordert(order).tech_type {
                    if !self.unit_can_use_tech_for_owner(u, tech, owner) {
                        break 'body;
                    }
                } else {
                    if !self.unit_can_receive_order(u, order, owner) {
                        break 'body;
                    }
                }
                if u == target {
                    if !self.unit_order_can_target_self(u, order) {
                        break 'body;
                    }
                }
                if self.units[u].order_type == OrderId::NukeLaunch {
                    break 'body;
                }
                if self.default_action(u) == 0 {
                    let oid = order;
                    if oid != OrderId::RallyPointUnit
                        && oid != OrderId::RallyPointTile
                        && oid != OrderId::RechargeShieldsBattery
                        && oid != OrderId::PickupBunker
                    {
                        break 'body;
                    }
                }
                if self.unit_is(self.units[u].unit_type, UnitTypeId::TerranMedic) {
                    if order == OrderId::AttackMove || order == OrderId::AttackDefault {
                        order = OrderId::HealMove;
                    }
                }
                let mut subunit_order = OrderId::Nothing;
                if order == OrderId::AttackDefault {
                    if target.is_some() {
                        order = self.ut(self.units[u].unit_type).attack_unit;
                    } else {
                        order = self.ut(self.units[u].unit_type).attack_move;
                    }
                    if order == OrderId::Nothing {
                        break 'body;
                    }
                    let subunit = self.units[u].subunit;
                    if subunit.is_some() {
                        if target.is_some() {
                            subunit_order = self.ut(self.units[subunit].unit_type).attack_unit;
                        } else {
                            subunit_order = self.ut(self.units[subunit].unit_type).attack_move;
                        }
                    }
                }
                if order == OrderId::RallyPointUnit {
                    if self.unit_is_factory(u) {
                        retval = true;
                        if target.is_none() {
                            target = u;
                        }
                        self.units[u].building_rally.unit = target;
                        let target_pos = self.sprites[self.units[target].sprite].position;
                        self.units[u].building_rally.pos = target_pos;
                    }
                    self.units[u].user_action_flags |= 2;
                } else if order == OrderId::RallyPointTile {
                    if self.unit_is_factory(u) {
                        retval = true;
                        self.units[u].building_rally.unit = UnitId::NONE;
                        self.units[u].building_rally.pos = pos;
                    }
                    self.units[u].user_action_flags |= 2;
                } else {
                    retval = true;
                    if target.is_some() {
                        let mut order_target = OrderTarget::default();
                        order_target.unit = target;
                        self.issue_order(u, queue, order, order_target);
                        if subunit_order != OrderId::Nothing {
                            let subunit = self.units[u].subunit;
                            self.issue_order(subunit, queue, subunit_order, order_target);
                        }
                    } else {
                        let mut order_target = OrderTarget::default();
                        order_target.position = pos;
                        order_target.unit_type = target_unit_type;
                        if target_unit_type.is_none() {
                            if !has_calculated_group_move {
                                has_calculated_group_move = true;
                                self.calc_group_move(&mut g, owner, pos, can_be_obstructed);
                            }
                            order_target.position = self.get_group_move_pos(u, pos, &g);
                        }
                        self.issue_order(u, queue, order, order_target);
                        if subunit_order != OrderId::Nothing {
                            let subunit = self.units[u].subunit;
                            self.issue_order(subunit, queue, subunit_order, order_target);
                        }
                    }
                    self.units[u].user_action_flags |= 2;
                }
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_stop(&mut self, owner: i32, queue: bool) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            if self.unit_can_receive_order(u, OrderId::Stop, owner) {
                retval = true;
                self.issue_order(u, queue, OrderId::Stop, OrderTarget::default());
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_cancel_building_unit(&mut self, owner: i32) -> bool {
        let u = self.get_single_selected_unit(owner);
        if u.is_none() || self.units[u].owner != owner {
            return false;
        }
        self.cancel_building_unit(u);
        true
    }

    pub(crate) fn action_cancel_build_queue(&mut self, owner: i32, slot: usize) -> bool {
        let mut slot = slot;
        let u = self.get_single_selected_unit(owner);
        if u.is_none() || self.units[u].owner != owner {
            return false;
        }
        if !self.u_completed(u) {
            return false;
        }
        let ut = self.units[u].unit_type;
        if self.unit_is(ut, UnitTypeId::ZergLarva) {
            return false;
        }
        if self.unit_is(ut, UnitTypeId::ZergMutalisk) {
            return false;
        }
        if self.unit_is(ut, UnitTypeId::ZergHydralisk) {
            return false;
        }
        if self.unit_is(ut, UnitTypeId::ZergHatchery) {
            return false;
        }
        if self.unit_is(ut, UnitTypeId::ZergLair) {
            return false;
        }
        if self.unit_is(ut, UnitTypeId::ZergSpire) {
            return false;
        }
        if self.unit_is(ut, UnitTypeId::ZergCreepColony) {
            return false;
        }
        if self.units[u].build_queue.is_empty() {
            return false;
        }
        if slot == 254 {
            slot = self.units[u].build_queue.len() - 1;
        }
        if slot >= self.units[u].build_queue.len() {
            return false;
        }
        self.cancel_build_queue_entry(u, slot);
        true
    }

    pub(crate) fn action_control_group(
        &mut self,
        owner: i32,
        group_n: usize,
        subaction: i32,
    ) -> bool {
        if group_n >= 10 {
            return false;
        }
        let o = owner as usize;
        let mut retval = false;
        if subaction == 1 {
            if !self.action_st.control_groups[o][group_n].is_empty() {
                self.action_st.selection[o].clear();
                let mut i: usize = 0;
                while i != self.action_st.control_groups[o][group_n].len() {
                    let u = self.get_unit(self.action_st.control_groups[o][group_n][i]);
                    if u.is_some()
                        && !self.us_hidden(ThingyRef::Unit(u))
                        && self.units[u].owner == owner
                        && (self.action_st.control_groups[o][group_n].len() == 1
                            || self.unit_can_be_multi_selected(u))
                    {
                        self.action_st.selection[o].push(u);
                        retval = true;
                    } else {
                        let group = &mut self.action_st.control_groups[o][group_n];
                        let last = group.len() - 1;
                        if i != last {
                            group.swap(i, last);
                        }
                        group.pop();
                        i = i.wrapping_sub(1);
                    }
                    i = i.wrapping_add(1);
                }
            }
        } else if subaction == 0 || subaction == 2 {
            if subaction == 0 {
                self.action_st.control_groups[o][group_n].clear();
                for u in self.selected_units(owner) {
                    if self.units[u].owner != owner {
                        break;
                    }
                    let uid = self.get_unit_id(u);
                    if self.action_st.control_groups[o][group_n].len() == 12 {
                        panic!("attempt to control group more than 12 units");
                    }
                    self.action_st.control_groups[o][group_n].push(uid);
                    retval = true;
                }
            } else {
                if !self.action_st.control_groups[o][group_n].is_empty() {
                    let u = self.get_unit(self.action_st.control_groups[o][group_n][0]);
                    if u.is_some() && !self.unit_dead(u) && !self.unit_can_be_multi_selected(u) {
                        return false;
                    }
                }
                for u in self.selected_units(owner) {
                    if self.units[u].owner != owner {
                        break;
                    }
                    let uid = self.get_unit_id(u);
                    if self.action_st.control_groups[o][group_n].is_empty()
                        || self.unit_can_be_multi_selected(u)
                    {
                        if !self.action_st.control_groups[o][group_n].contains(&uid) {
                            if self.action_st.control_groups[o][group_n].len() == 12 {
                                // The original game's buffer overflow: the 13th unit lands in the next group.
                                if group_n != 9 {
                                    let next_group =
                                        &mut self.action_st.control_groups[o][group_n + 1];
                                    if next_group.is_empty() {
                                        next_group.push(uid);
                                    } else {
                                        next_group[0] = uid;
                                    }
                                }
                                break;
                            }
                            self.action_st.control_groups[o][group_n].push(uid);
                            retval = true;
                            if self.action_st.control_groups[o][group_n].len() == 12 {
                                break;
                            }
                        }
                    }
                }
            }
        } else {
            panic!("action_control_group: unknown subaction {}", subaction);
        }
        retval
    }

    pub(crate) fn action_unload_all(&mut self, owner: i32, queue: bool) -> bool {
        let retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if !self.unit_can_receive_order(u, OrderId::Unload, owner) {
                    break 'body;
                }
                if !self.units[u]
                    .loaded_units
                    .iter()
                    .any(|uid| self.get_unit(*uid).is_some())
                {
                    break 'body;
                }
                self.issue_order(u, queue, OrderId::Unload, OrderTarget::default());
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_unload(&mut self, owner: i32, target: UnitId) -> bool {
        if target.is_none() {
            return false;
        }
        if self.units[target].owner != owner {
            return false;
        }
        if self.units[target].connected_unit.is_none() || !self.u_loaded(target) {
            return false;
        }
        self.unit_unload(target)
    }

    pub(crate) fn action_liftoff(&mut self, owner: i32, pos: Xy) -> bool {
        if !self.is_in_map_bounds(pos) {
            return false;
        }
        let u = self.get_single_selected_unit(owner);
        if u.is_none() {
            return false;
        }
        if self.unit_is_constructing(u) {
            return false;
        }
        if self.unit_is_researching(u) || self.unit_is_upgrading(u) {
            return false;
        }
        if !self.unit_can_receive_order(u, OrderId::BuildingLiftoff, owner) {
            return false;
        }
        self.set_unit_order_at(u, OrderId::BuildingLiftoff, pos);
        let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
        let target = OrderTarget {
            position: pos - Xy::new(0, 42),
            ..OrderTarget::default()
        };
        self.set_queued_order(u, false, return_to_idle, target);
        true
    }

    pub(crate) fn action_research(&mut self, owner: i32, tech: TechTypeId) -> bool {
        let u = self.get_single_selected_unit(owner);
        if u.is_none() {
            return false;
        }
        if !self.unit_can_research_for_owner(u, tech, owner) {
            return false;
        }
        let u_owner = self.units[u].owner;
        if !self.has_resources_for_tech(u_owner, tech, true) {
            return false;
        }
        let mineral_cost = self.techt(tech).mineral_cost;
        let gas_cost = self.techt(tech).gas_cost;
        let research_time = self.techt(tech).research_time;
        self.current_minerals[u_owner as usize] -= mineral_cost;
        self.current_gas[u_owner as usize] -= gas_cost;
        self.units[u].building_researching_type = Some(tech);
        self.units[u].building_upgrade_research_time = research_time;
        self.tech_researching[u_owner as usize][tech as usize] = true;
        let sprite = self.units[u].sprite;
        self.sprite_run_anim(sprite, Anim::IsWorking);
        self.set_unit_order(u, OrderId::ResearchTech);
        true
    }

    pub(crate) fn action_cancel_research(&mut self, owner: i32) -> bool {
        let u = self.get_single_selected_unit(owner);
        if u.is_none() || self.units[u].owner != owner {
            return false;
        }
        if !self.ut_building(self.units[u].unit_type) {
            return false;
        }
        if !self.u_completed(u) {
            return false;
        }
        if !self.unit_is_researching(u) {
            return false;
        }
        self.cancel_research(u, false);
        true
    }

    pub(crate) fn action_upgrade(&mut self, owner: i32, upgrade: UpgradeTypeId) -> bool {
        let u = self.get_single_selected_unit(owner);
        if u.is_none() {
            return false;
        }
        if !self.unit_can_upgrade_for_owner(u, upgrade, owner) {
            return false;
        }
        let u_owner = self.units[u].owner;
        if !self.has_resources_for_upgrade(u_owner, upgrade, true) {
            return false;
        }
        let mineral_cost = self.upgrade_mineral_cost(owner, upgrade);
        self.current_minerals[u_owner as usize] -= mineral_cost;
        let gas_cost = self.upgrade_gas_cost(owner, upgrade);
        self.current_gas[u_owner as usize] -= gas_cost;
        self.units[u].building_upgrading_type = Some(upgrade);
        let time_cost = self.upgrade_time_cost(owner, upgrade);
        self.units[u].building_upgrade_research_time = time_cost;
        let level = self.player_upgrade_level(owner, upgrade) + 1;
        self.units[u].building_upgrading_level = level;
        self.upgrade_upgrading[u_owner as usize][upgrade as usize] = true;
        let sprite = self.units[u].sprite;
        self.sprite_run_anim(sprite, Anim::IsWorking);
        self.set_unit_order(u, OrderId::Upgrade);
        true
    }

    pub(crate) fn action_cancel_upgrade(&mut self, owner: i32) -> bool {
        let u = self.get_single_selected_unit(owner);
        if u.is_none() || self.units[u].owner != owner {
            return false;
        }
        if !self.ut_building(self.units[u].unit_type) {
            return false;
        }
        if !self.u_completed(u) {
            return false;
        }
        if !self.unit_is_upgrading(u) {
            return false;
        }
        self.cancel_upgrade(u, false);
        true
    }

    pub(crate) fn action_unsiege(&mut self, owner: i32, queue: bool) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if self.units[u].owner != owner {
                    break 'body;
                }
                if !self.unit_is_sieged_tank(self.units[u].unit_type) {
                    break 'body;
                }
                if self.units[u].order_type == OrderId::Unsieging {
                    break 'body;
                }
                if !self.unit_can_use_tech(u, TechTypeId::TankSiegeMode) {
                    break 'body;
                }
                self.issue_order(u, queue, OrderId::Unsieging, OrderTarget::default());
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_siege(&mut self, owner: i32, queue: bool) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if self.units[u].owner != owner {
                    break 'body;
                }
                if !self.unit_is_unsieged_tank(self.units[u].unit_type) {
                    break 'body;
                }
                if self.units[u].order_type == OrderId::Sieging {
                    break 'body;
                }
                if !self.unit_can_use_tech(u, TechTypeId::TankSiegeMode) {
                    break 'body;
                }
                self.issue_order(u, queue, OrderId::Sieging, OrderTarget::default());
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_return_cargo(&mut self, owner: i32, queue: bool) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                let mut order = None;
                if self.units[u].carrying_flags & 2 != 0 {
                    order = Some(OrderId::ReturnMinerals);
                } else if self.units[u].carrying_flags & 1 != 0 {
                    order = Some(OrderId::ReturnGas);
                }
                let Some(order) = order else {
                    break 'body;
                };
                if !self.unit_can_receive_order(u, order, owner) {
                    break 'body;
                }
                self.issue_order(u, queue, order, OrderTarget::default());
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_hold_position(&mut self, owner: i32, queue: bool) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                let ut = self.units[u].unit_type;
                let mut order = OrderId::HoldPosition;
                if self.unit_is_carrier(ut) {
                    order = OrderId::CarrierHoldPosition;
                } else if self.unit_is_reaver(ut) {
                    order = OrderId::ReaverHoldPosition;
                } else if self.unit_is_queen(ut) {
                    order = OrderId::QueenHoldPosition;
                } else if self.unit_is(ut, UnitTypeId::ZergScourge)
                    || self.unit_is(ut, UnitTypeId::ZergInfestedTerran)
                {
                    order = OrderId::SuicideHoldPosition;
                } else if self.unit_is(ut, UnitTypeId::TerranMedic) {
                    order = OrderId::MedicHoldPosition;
                }
                if !self.unit_can_receive_order(u, order, owner) {
                    break 'body;
                }
                self.issue_order(u, queue, order, OrderTarget::default());
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_cloak(&mut self, owner: i32) -> bool {
        let retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if self.units[u].owner != owner {
                    break 'body;
                }
                let ut = self.units[u].unit_type;
                let mut tech = None;
                if self.unit_is_ghost(ut) {
                    tech = Some(TechTypeId::PersonnelCloaking);
                } else if self.unit_is_wraith(ut) {
                    tech = Some(TechTypeId::CloakingField);
                }
                let Some(tech) = tech else {
                    break 'body;
                };
                if !self.unit_can_use_tech(u, tech) {
                    break 'body;
                }
                if self.u_requires_detector(u) {
                    break 'body;
                }
                let energy_cost = self.techt(tech).energy_cost;
                if self.units[u].energy < Fp8::integer(energy_cost) {
                    break 'body;
                }
                self.units[u].energy -= Fp8::integer(energy_cost);
                self.set_secondary_order(u, OrderId::Cloak);
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_decloak(&mut self, owner: i32) -> bool {
        let retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if self.units[u].owner != owner {
                    break 'body;
                }
                let ut = self.units[u].unit_type;
                let mut tech = None;
                if self.unit_is_ghost(ut) {
                    tech = Some(TechTypeId::PersonnelCloaking);
                } else if self.unit_is_wraith(ut) {
                    tech = Some(TechTypeId::CloakingField);
                }
                let Some(tech) = tech else {
                    break 'body;
                };
                if !self.unit_can_use_tech(u, tech) {
                    break 'body;
                }
                self.set_secondary_order(u, OrderId::Decloak);
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_set_alliances(&mut self, owner: i32, alliances: [i32; 12]) -> bool {
        self.alliances[owner as usize] = alliances;
        let mut it = self.player_units[owner as usize].first;
        while it.is_some() {
            let u = it;
            let target = self.units[u].order_target.unit;
            if target.is_some() && self.ordert(self.units[u].order_type).targets_enemies {
                if alliances[self.units[target].owner as usize] != 0
                    && !self.unit_target_is_enemy(u, target)
                {
                    self.units[u].order_target.unit = UnitId::NONE;
                }
            }
            it = self.player_unit_links[u].next;
        }
        true
    }

    pub(crate) fn action_set_shared_vision(&mut self, owner: i32, flags: u32) -> bool {
        let mut flags = flags;
        flags &= 0xff;
        flags |= self.shared_vision[owner as usize] & 0xff00;
        self.shared_vision[owner as usize] = flags;
        true
    }

    pub(crate) fn action_cancel_addon(&mut self, owner: i32) -> bool {
        let u = self.get_single_selected_unit(owner);
        if u.is_none() || self.units[u].owner != owner {
            return false;
        }
        if !self.u_completed(u) {
            return false;
        }
        if !self.u_grounded_building(u) {
            return false;
        }
        if self.units[u].secondary_order_type != Some(OrderId::BuildAddon) {
            return false;
        }
        let addon = self.units[u].current_build_unit;
        if addon.is_none() {
            return false;
        }
        if self.u_completed(addon) {
            return false;
        }
        self.cancel_building_unit(addon);
        true
    }

    pub(crate) fn action_stim_pack(&mut self, owner: i32) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if self.units[u].owner != owner {
                    break 'body;
                }
                if !self.unit_can_use_tech(u, TechTypeId::StimPacks) {
                    break 'body;
                }
                if self.units[u].hp <= Fp8::integer(10) {
                    break 'body;
                }
                // Picks the sound, which is not played here, but the random number must still be used.
                self.lcg_rand_range(31, 278, 279);
                self.unit_deal_damage(u, Fp8::integer(10), UnitId::NONE, -1, true);
                if self.units[u].stim_timer < 37 {
                    self.units[u].stim_timer = 37;
                    self.update_unit_speed(u);
                }
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_cancel_nuke(&mut self, owner: i32) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if !self.unit_is_ghost(self.units[u].unit_type) {
                    break 'body;
                }
                let connected = self.units[u].connected_unit;
                if connected.is_none()
                    || !self.unit_is(
                        self.units[connected].unit_type,
                        UnitTypeId::TerranNuclearMissile,
                    )
                {
                    break 'body;
                }
                self.units[connected].connected_unit = UnitId::NONE;
                self.units[u].connected_unit = UnitId::NONE;
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_morph(&mut self, owner: i32, unit_type: UnitTypeId) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if self.units[u].owner != owner {
                    break 'body;
                }
                let ut = self.units[u].unit_type;
                if self.unit_is(ut, UnitTypeId::ZergHydralisk)
                    && self.unit_is(unit_type, UnitTypeId::ZergLurker)
                {
                    if !self.unit_can_use_tech(u, TechTypeId::LurkerAspect) {
                        break 'body;
                    }
                } else if self.unit_is(ut, UnitTypeId::ZergLarva)
                    || self.unit_is(ut, UnitTypeId::ZergMutalisk)
                {
                    if !self.unit_can_build(u, unit_type) {
                        break 'body;
                    }
                } else {
                    break 'body;
                }
                if self.units[u].order_type == OrderId::ZergUnitMorph {
                    break 'body;
                }
                if !self.build_queue_push(u, unit_type) {
                    break 'body;
                }
                self.set_unit_order(u, OrderId::ZergUnitMorph);
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_morph_building(&mut self, owner: i32, unit_type: UnitTypeId) -> bool {
        if !self.unit_is_zerg_building(unit_type) {
            return false;
        }
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if self.units[u].owner != owner {
                    break 'body;
                }
                if !self.unit_is_zerg_building(self.units[u].unit_type) {
                    break 'body;
                }
                if !self.unit_can_build(u, unit_type) {
                    break 'body;
                }
                if !self.build_queue_push(u, unit_type) {
                    break 'body;
                }
                if self.units[u].order_type != OrderId::ZergBuildingMorph {
                    self.set_unit_order(u, OrderId::ZergBuildingMorph);
                }
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_burrow(&mut self, owner: i32, queue: bool) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if !self.unit_can_use_tech_for_owner(u, TechTypeId::Burrowing, owner) {
                    break 'body;
                }
                if self.u_burrowed(u) {
                    break 'body;
                }
                if self.units[u].order_type == OrderId::Burrowing {
                    break 'body;
                }
                self.issue_order(u, queue, OrderId::Burrowing, OrderTarget::default());
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_unburrow(&mut self, owner: i32) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if !self.unit_can_use_tech_for_owner(u, TechTypeId::Burrowing, owner) {
                    break 'body;
                }
                if !self.ut_can_burrow(self.units[u].unit_type) {
                    break 'body;
                }
                self.unburrow_unit(u);
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_cancel_morph(&mut self, owner: i32) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            if u.is_none() || self.units[u].owner != owner {
                return false;
            }
            if self.cancel_building_unit(u) {
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_morph_archon(&mut self, owner: i32) -> bool {
        self.morph_archon_impl(owner, false)
    }

    pub(crate) fn action_carrier_stop(&mut self, owner: i32) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if !self.unit_can_receive_order(u, OrderId::CarrierStop, owner) {
                    break 'body;
                }
                self.set_unit_order(u, OrderId::CarrierStop);
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_train_fighter(&mut self, owner: i32) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if self.units[u].owner != owner {
                    break 'body;
                }
                let ut = self.units[u].unit_type;
                let mut build_type = None;
                if self.unit_is_carrier(ut) {
                    build_type = Some(UnitTypeId::ProtossInterceptor);
                } else if self.unit_is_reaver(ut) {
                    build_type = Some(UnitTypeId::ProtossScarab);
                }
                let Some(build_type) = build_type else {
                    break 'body;
                };
                if !self.unit_can_build(u, build_type) {
                    break 'body;
                }
                if !self.build_queue_push(u, build_type) {
                    break 'body;
                }
                if self.units[u].secondary_order_state != 2 {
                    self.units[u].secondary_order_type = None;
                    self.set_secondary_order(u, OrderId::TrainFighter);
                }
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_morph_dark_archon(&mut self, owner: i32) -> bool {
        self.morph_archon_impl(owner, true)
    }

    pub(crate) fn action_reaver_stop(&mut self, owner: i32) -> bool {
        let mut retval = false;
        let end = self.action_st.selection[owner as usize].len;
        let mut i = self.selection_skip(owner, 0, end);
        while i != end {
            let u = self.action_st.selection[owner as usize].units[i];
            'body: {
                if !self.unit_can_receive_order(u, OrderId::ReaverStop, owner) {
                    break 'body;
                }
                self.set_unit_order(u, OrderId::ReaverStop);
                retval = true;
            }
            i = self.selection_skip(owner, i + 1, end);
        }
        retval
    }

    pub(crate) fn action_player_leave(&mut self, owner: i32, reason: i32) -> bool {
        if reason == 6 {
            self.player_dropped(owner);
        } else {
            self.player_left(owner);
        }
        true
    }

    pub(crate) fn action_cheat(&mut self, _owner: i32, flags: i32) -> bool {
        let mut flags = flags;
        if !self.cheats_enabled {
            return false;
        }
        self.cheat_operation_cwal = (flags & 2) != 0;
        if flags & 2 != 0 {
            flags &= !2;
        }
        if flags & 0x10 != 0 {
            flags &= !0x10;
            for i in 0..12 {
                if self.players[i].controller == CONTROLLER_OCCUPIED {
                    self.current_minerals[i] += 10000;
                    self.current_gas[i] += 10000;
                }
            }
        }
        if flags != 0 {
            panic!("unknown cheat flag(s) {:#x}", flags);
        }
        true
    }

    pub(crate) fn read_action_select(
        &mut self,
        owner: i32,
        r: &mut ActionReader,
        wide: bool,
    ) -> bool {
        let n = r.get_u8() as usize;
        if n > 12 {
            panic!("invalid selection of {} units", n);
        }
        let mut units: Vec<UnitId> = Vec::with_capacity(n);
        for _ in 0..n {
            let uid = read_unit_ref(r, wide);
            units.push(self.get_unit(uid));
        }
        self.action_select(owner, &units)
    }

    pub(crate) fn read_action_shift_select(
        &mut self,
        owner: i32,
        r: &mut ActionReader,
        wide: bool,
    ) -> bool {
        let n = r.get_u8() as usize;
        if n > 12 {
            panic!("invalid selection of {} units", n);
        }
        let mut units: Vec<UnitId> = Vec::with_capacity(n);
        for _ in 0..n {
            let uid = read_unit_ref(r, wide);
            units.push(self.get_unit(uid));
        }
        self.action_shift_select(owner, &units)
    }

    pub(crate) fn read_action_deselect(
        &mut self,
        owner: i32,
        r: &mut ActionReader,
        wide: bool,
    ) -> bool {
        let n = r.get_u8() as usize;
        if n > 12 {
            panic!("invalid deselection of {} units", n);
        }
        let mut units: Vec<UnitId> = Vec::with_capacity(n);
        for _ in 0..n {
            let uid = read_unit_ref(r, wide);
            units.push(self.get_unit(uid));
        }
        self.action_deselect(owner, &units)
    }

    pub(crate) fn read_action_train(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let unit_type = checked_unit_type(r.get_u16());
        self.action_train(owner, unit_type)
    }

    pub(crate) fn read_action_default_order(
        &mut self,
        owner: i32,
        r: &mut ActionReader,
        wide: bool,
    ) -> bool {
        let x = r.get_i16() as i32;
        let y = r.get_i16() as i32;
        let target = self.get_unit(read_unit_ref(r, wide));
        let target_unit_type_id = r.get_u16();
        let target_unit_type = if target_unit_type_id == NO_UNIT_TYPE_RAW {
            None
        } else {
            Some(checked_unit_type(target_unit_type_id))
        };
        let queue = r.get_u8() != 0;
        self.action_default_order(owner, Xy::new(x, y), target, target_unit_type, queue)
    }

    pub(crate) fn read_action_player_leave(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let reason = r.get_i8() as i32;
        self.action_player_leave(owner, reason)
    }

    pub(crate) fn read_action_build(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let order_type = checked_order_type(r.get_u8());
        let tile_x = r.get_u16() as usize;
        let tile_y = r.get_u16() as usize;
        let unit_type = checked_unit_type(r.get_u16());
        self.action_build(
            owner,
            order_type,
            unit_type,
            Xyu {
                x: tile_x,
                y: tile_y,
            },
        )
    }

    pub(crate) fn read_action_stop(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let queue = r.get_u8() != 0;
        self.action_stop(owner, queue)
    }

    pub(crate) fn read_action_order(
        &mut self,
        owner: i32,
        r: &mut ActionReader,
        wide: bool,
    ) -> bool {
        let x = r.get_i16() as i32;
        let y = r.get_i16() as i32;
        let target = self.get_unit(read_unit_ref(r, wide));
        let target_unit_type_id = r.get_u16();
        let target_unit_type = if target_unit_type_id == NO_UNIT_TYPE_RAW {
            None
        } else {
            Some(checked_unit_type(target_unit_type_id))
        };
        let order_type = checked_order_type(r.get_u8());
        let queue = r.get_u8() != 0;
        self.action_order(
            owner,
            order_type,
            Xy::new(x, y),
            target,
            target_unit_type,
            queue,
        )
    }

    pub(crate) fn read_action_cancel_building_unit(
        &mut self,
        owner: i32,
        _r: &mut ActionReader,
    ) -> bool {
        self.action_cancel_building_unit(owner)
    }

    pub(crate) fn read_action_cancel_build_queue(
        &mut self,
        owner: i32,
        r: &mut ActionReader,
    ) -> bool {
        let slot = r.get_u16() as usize;
        self.action_cancel_build_queue(owner, slot)
    }

    pub(crate) fn read_action_control_group(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let subaction = r.get_u8() as i32;
        let group_n = r.get_u8() as usize;
        if group_n > 10 {
            return false;
        }
        self.action_control_group(owner, group_n, subaction)
    }

    pub(crate) fn read_action_unload_all(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let queue = r.get_u8() != 0;
        self.action_unload_all(owner, queue)
    }

    pub(crate) fn read_action_unload(
        &mut self,
        owner: i32,
        r: &mut ActionReader,
        wide: bool,
    ) -> bool {
        let target = self.get_unit(read_unit_ref(r, wide));
        self.action_unload(owner, target)
    }

    pub(crate) fn read_action_liftoff(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let x = r.get_i16() as i32;
        let y = r.get_i16() as i32;
        self.action_liftoff(owner, Xy::new(x, y))
    }

    pub(crate) fn read_action_research(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let tech = checked_tech_type(r.get_u8());
        self.action_research(owner, tech)
    }

    pub(crate) fn read_action_cancel_research(
        &mut self,
        owner: i32,
        _r: &mut ActionReader,
    ) -> bool {
        self.action_cancel_research(owner)
    }

    pub(crate) fn read_action_upgrade(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let upgrade = checked_upgrade_type(r.get_u8());
        self.action_upgrade(owner, upgrade)
    }

    pub(crate) fn read_action_cancel_upgrade(&mut self, owner: i32, _r: &mut ActionReader) -> bool {
        self.action_cancel_upgrade(owner)
    }

    pub(crate) fn read_action_unsiege(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let queue = r.get_u8() != 0;
        self.action_unsiege(owner, queue)
    }

    pub(crate) fn read_action_siege(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let queue = r.get_u8() != 0;
        self.action_siege(owner, queue)
    }

    pub(crate) fn read_action_chat(&mut self, _owner: i32, r: &mut ActionReader) -> bool {
        r.get_n(81);
        true
    }

    pub(crate) fn read_action_return_cargo(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let queue = r.get_u8() != 0;
        self.action_return_cargo(owner, queue)
    }

    pub(crate) fn read_action_hold_position(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let queue = r.get_u8() != 0;
        self.action_hold_position(owner, queue)
    }

    pub(crate) fn read_action_cloak(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        r.get_u8();
        self.action_cloak(owner)
    }

    pub(crate) fn read_action_decloak(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        r.get_u8();
        self.action_decloak(owner)
    }

    pub(crate) fn read_action_set_alliances(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let mut arr = [0i32; 12];
        let mut vals = r.get_u32();
        for i in 0..12 {
            arr[i] = (vals & 3) as i32;
            vals >>= 2;
        }
        self.action_set_alliances(owner, arr)
    }

    pub(crate) fn read_action_set_shared_vision(
        &mut self,
        owner: i32,
        r: &mut ActionReader,
    ) -> bool {
        let flags = r.get_u16() as u32;
        self.action_set_shared_vision(owner, flags)
    }

    pub(crate) fn read_action_cancel_addon(&mut self, owner: i32, _r: &mut ActionReader) -> bool {
        self.action_cancel_addon(owner)
    }

    pub(crate) fn read_action_stim_pack(&mut self, owner: i32, _r: &mut ActionReader) -> bool {
        self.action_stim_pack(owner)
    }

    pub(crate) fn read_action_cancel_nuke(&mut self, owner: i32, _r: &mut ActionReader) -> bool {
        self.action_cancel_nuke(owner)
    }

    pub(crate) fn read_action_ping_minimap(&mut self, _owner: i32, r: &mut ActionReader) -> bool {
        r.get_u16();
        r.get_u16();
        true
    }

    pub(crate) fn read_action_morph(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let unit_type = checked_unit_type(r.get_u16());
        self.action_morph(owner, unit_type)
    }

    pub(crate) fn read_action_morph_building(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let unit_type = checked_unit_type(r.get_u16());
        self.action_morph_building(owner, unit_type)
    }

    pub(crate) fn read_action_burrow(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let queue = r.get_u8() != 0;
        self.action_burrow(owner, queue)
    }

    pub(crate) fn read_action_unburrow(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        r.get_u8();
        self.action_unburrow(owner)
    }

    pub(crate) fn read_action_cancel_morph(&mut self, owner: i32, _r: &mut ActionReader) -> bool {
        self.action_cancel_morph(owner)
    }

    pub(crate) fn read_action_morph_archon(&mut self, owner: i32, _r: &mut ActionReader) -> bool {
        self.action_morph_archon(owner)
    }

    pub(crate) fn read_action_carrier_stop(&mut self, owner: i32, _r: &mut ActionReader) -> bool {
        self.action_carrier_stop(owner)
    }

    pub(crate) fn read_action_train_fighter(&mut self, owner: i32, _r: &mut ActionReader) -> bool {
        self.action_train_fighter(owner)
    }

    pub(crate) fn read_action_morph_dark_archon(
        &mut self,
        owner: i32,
        _r: &mut ActionReader,
    ) -> bool {
        self.action_morph_dark_archon(owner)
    }

    pub(crate) fn read_action_reaver_stop(&mut self, owner: i32, _r: &mut ActionReader) -> bool {
        self.action_reaver_stop(owner)
    }

    pub(crate) fn read_action_cheat(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let flags = r.get_u32() as i32;
        self.action_cheat(owner, flags)
    }

    pub(crate) fn read_action_ext_cheat(&mut self, _owner: i32, r: &mut ActionReader) -> bool {
        let action_type = r.get_u8() as i32;
        if action_type == 0 {
            let subtype = r.get_u8() as i32;
            let target = self.get_unit(UnitRef(r.get_u16()));
            if subtype == 0 {
                let value = r.get_i32();
                self.set_unit_hp(target, Fp8::integer(value));
            } else if subtype == 1 {
                let value = r.get_i32();
                self.set_unit_shield_points(target, Fp8::integer(value));
            } else if subtype == 2 {
                let value = r.get_i32();
                self.set_unit_energy(target, Fp8::integer(value));
            } else {
                panic!("unknown ext cheat unit subtype {}", subtype);
            }
        } else if action_type == 1 {
            let subtype = r.get_u8() as i32;
            let player = r.get_u8() as i32;
            if subtype == 0 {
                let upgrade = checked_upgrade_type(r.get_u8());
                let level = r.get_i8() as i32;
                self.upgrade_levels[player as usize][upgrade as usize] = level;
                self.apply_upgrades_to_player_units(player);
            } else if subtype == 1 {
                let tech = checked_tech_type(r.get_u8());
                let researched = r.get_i8() as i32;
                self.tech_researched[player as usize][tech as usize] = researched != 0;
            } else if subtype == 2 {
                let value = r.get_i32();
                self.current_minerals[player as usize] = value;
            } else if subtype == 3 {
                let value = r.get_i32();
                self.current_gas[player as usize] = value;
            } else {
                panic!("unknown ext cheat player subtype {}", subtype);
            }
        } else {
            panic!("unknown ext cheat type {}", action_type);
        }
        true
    }

    pub(crate) fn read_action(&mut self, r: &mut ActionReader) -> bool {
        let player_id = r.get_u8() as i32;
        let i = self
            .action_st
            .player_id
            .iter()
            .position(|n| *n == player_id);
        let owner = match i {
            Some(i) => i as i32,
            None => panic!("execute_action: player id {} not found", player_id),
        };
        self.action_st.command_counts[owner as usize] += 1;
        self.read_action_owner(owner, r)
    }

    pub(crate) fn read_action_owner(&mut self, owner: i32, r: &mut ActionReader) -> bool {
        let action_id = r.get_u8() as i32;
        match action_id {
            9 => self.read_action_select(owner, r, false),
            10 => self.read_action_shift_select(owner, r, false),
            11 => self.read_action_deselect(owner, r, false),
            12 => self.read_action_build(owner, r),
            13 => self.read_action_set_shared_vision(owner, r),
            14 => self.read_action_set_alliances(owner, r),
            18 => self.read_action_cheat(owner, r),
            19 => self.read_action_control_group(owner, r),
            20 => self.read_action_default_order(owner, r, false),
            21 => self.read_action_order(owner, r, false),
            24 => self.read_action_cancel_building_unit(owner, r),
            25 => self.read_action_cancel_morph(owner, r),
            26 => self.read_action_stop(owner, r),
            27 => self.read_action_carrier_stop(owner, r),
            28 => self.read_action_reaver_stop(owner, r),
            30 => self.read_action_return_cargo(owner, r),
            31 => self.read_action_train(owner, r),
            32 => self.read_action_cancel_build_queue(owner, r),
            33 => self.read_action_cloak(owner, r),
            34 => self.read_action_decloak(owner, r),
            35 => self.read_action_morph(owner, r),
            37 => self.read_action_unsiege(owner, r),
            38 => self.read_action_siege(owner, r),
            39 => self.read_action_train_fighter(owner, r),
            40 => self.read_action_unload_all(owner, r),
            41 => self.read_action_unload(owner, r, false),
            42 => self.read_action_morph_archon(owner, r),
            43 => self.read_action_hold_position(owner, r),
            44 => self.read_action_burrow(owner, r),
            45 => self.read_action_unburrow(owner, r),
            46 => self.read_action_cancel_nuke(owner, r),
            47 => self.read_action_liftoff(owner, r),
            48 => self.read_action_research(owner, r),
            49 => self.read_action_cancel_research(owner, r),
            50 => self.read_action_upgrade(owner, r),
            51 => self.read_action_cancel_upgrade(owner, r),
            52 => self.read_action_cancel_addon(owner, r),
            53 => self.read_action_morph_building(owner, r),
            54 => self.read_action_stim_pack(owner, r),
            87 => self.read_action_player_leave(owner, r),
            88 => self.read_action_ping_minimap(owner, r),
            90 => self.read_action_morph_dark_archon(owner, r),
            92 => self.read_action_chat(owner, r),
            96 => self.read_action_default_order(owner, r, true),
            97 => self.read_action_order(owner, r, true),
            98 => self.read_action_unload(owner, r, true),
            99 => self.read_action_select(owner, r, true),
            100 => self.read_action_shift_select(owner, r, true),
            101 => self.read_action_deselect(owner, r, true),
            210 => self.read_action_ext_cheat(owner, r),
            _ => panic!("execute_action: unknown action {}", action_id),
        }
    }

    pub(crate) fn execute_actions(&mut self, actions_data: &[u8]) {
        if self.current_frame != self.action_st.next_action_frame {
            return;
        }
        while self.action_st.actions_data_position != actions_data.len() {
            let position = self.action_st.actions_data_position;
            let mut r = ActionReader::new(&actions_data[position..]);
            let frame = r.get_i32();
            if frame != self.current_frame {
                self.action_st.next_action_frame = frame;
                return;
            }
            let actions_size = r.get_u8() as usize;
            let actions = r.get_n(actions_size);
            let mut r2 = ActionReader::new(actions);
            while r2.pos != actions.len() {
                self.read_action(&mut r2);
            }
            self.action_st.actions_data_position = position + r.pos;
        }
    }

    /// Applies one command a player gave during a live game, the same way a replay's would be.
    pub fn apply_live_action(&mut self, owner: i32, data: &[u8]) {
        self.read_action_owner(owner, &mut ActionReader::new(data));
    }

    pub fn replay_next_frame(&mut self) {
        if self.current_frame == self.replay_end_frame {
            panic!("replay: attempt to play past end");
        }
        let actions = std::mem::take(&mut self.replay_actions);
        self.execute_actions(&actions);
        self.replay_actions = actions;
        self.next_frame();
    }

    pub fn replay_is_done(&self) -> bool {
        self.current_frame == self.replay_end_frame
    }
}
