use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::{Fp8, Xy};

impl Sim {
    pub(crate) fn image_update_cloak(&mut self, image: ImageId) {
        if self.images[image].modifier_data2 != 0 {
            self.images[image].modifier_data2 -= 1;
        } else {
            self.images[image].modifier_data1 += 1;
            self.images[image].modifier_data2 = 3;
            if self.images[image].modifier_data1 >= 8 {
                self.set_image_modifier(image, self.images[image].modifier + 1);
                let iscript_unit = self.iscript_unit;
                if iscript_unit.is_some() {
                    self.u_set_status_flag(iscript_unit, unit_status::CLOAKED);
                    self.u_set_status_flag(iscript_unit, unit_status::REQUIRES_DETECTOR);
                }
            }
        }
    }

    pub(crate) fn image_update_decloak(&mut self, image: ImageId) {
        if self.images[image].modifier_data2 != 0 {
            self.images[image].modifier_data2 -= 1;
        } else {
            self.images[image].modifier_data2 = 3;
            if self.images[image].modifier_data1 != 0 {
                self.images[image].modifier_data1 -= 1;
            } else {
                self.set_image_modifier(image, 0);
                let iscript_unit = self.iscript_unit;
                if iscript_unit.is_some() {
                    self.u_unset_status_flag(iscript_unit, unit_status::CLOAKED);
                    self.u_unset_status_flag(iscript_unit, unit_status::REQUIRES_DETECTOR);
                }
            }
        }
    }

    pub(crate) fn reveal_sight_at(&mut self, pos: Xy, range: i32, reveal_to: i32, in_air: bool) {
        let visibility_mask: i32 = !reveal_to;
        let mut height_mask: i32 = 0;
        if !in_air {
            let height = self.get_ground_height_at(pos);
            if height == 2 {
                height_mask = tile_flags::VERY_HIGH as i32;
            } else if height == 1 {
                height_mask = (tile_flags::VERY_HIGH | tile_flags::HIGH) as i32;
            } else {
                height_mask =
                    (tile_flags::VERY_HIGH | tile_flags::HIGH | tile_flags::MIDDLE) as i32;
            }
        }
        const MAX_WIDTH: usize = 11 * 2 + 3;
        let mut vision_propagation = [0u32; MAX_WIDTH * MAX_WIDTH];
        let required_tile_mask: u32 = (height_mask as u32) << 16
            | ((!visibility_mask) as u8 as u32) << 8
            | ((!visibility_mask) as u8 as u32);
        let sight_vals = &self.sight_values[range as usize];
        let map_tile_width = self.map_tile_width;
        let map_tile_height = self.map_tile_height;
        let tile_x = pos.x as usize / 32;
        let tile_y = pos.y as usize / 32;
        let base_tile = tile_x.wrapping_add(tile_y.wrapping_mul(map_tile_width));
        if !in_air {
            let mut end = sight_vals.min_mask_size as usize;
            for index in 0..end {
                let cur = sight_vals.maskdat[index];
                vision_propagation[index] = 0xff;
                if tile_x.wrapping_add(cur.x as usize) >= map_tile_width {
                    continue;
                }
                if tile_y.wrapping_add(cur.y as usize) >= map_tile_height {
                    continue;
                }
                let tile =
                    &mut self.tiles[base_tile.wrapping_add(cur.relative_tile_index as usize)];
                tile.visible &= visibility_mask as u8;
                tile.explored &= visibility_mask as u8;
                vision_propagation[index] =
                    (tile.flags as u32) << 16 | (tile.explored as u32) << 8 | tile.visible as u32;
            }
            let start = end;
            end += sight_vals.ext_masked_count as usize;
            for index in start..end {
                let cur = sight_vals.maskdat[index];
                vision_propagation[index] = 0xff;
                if tile_x.wrapping_add(cur.x as usize) >= map_tile_width {
                    continue;
                }
                if tile_y.wrapping_add(cur.y as usize) >= map_tile_height {
                    continue;
                }
                if vision_propagation[cur.prev] & required_tile_mask != 0 {
                    if cur.prev2 == usize::MAX
                        || (vision_propagation[cur.prev2] & required_tile_mask) != 0
                    {
                        continue;
                    }
                }
                let tile =
                    &mut self.tiles[base_tile.wrapping_add(cur.relative_tile_index as usize)];
                tile.visible &= visibility_mask as u8;
                tile.explored &= visibility_mask as u8;
                vision_propagation[index] =
                    (tile.flags as u32) << 16 | (tile.explored as u32) << 8 | tile.visible as u32;
            }
        } else {
            // The original stops at ext_masked_count here too, so air units miss the last nodes.
            for index in 0..sight_vals.ext_masked_count as usize {
                let cur = sight_vals.maskdat[index];
                if tile_x.wrapping_add(cur.x as usize) >= map_tile_width {
                    continue;
                }
                if tile_y.wrapping_add(cur.y as usize) >= map_tile_height {
                    continue;
                }
                let tile =
                    &mut self.tiles[base_tile.wrapping_add(cur.relative_tile_index as usize)];
                tile.visible &= visibility_mask as u8;
                tile.explored &= visibility_mask as u8;
            }
        }
    }

    pub(crate) fn refresh_unit_vision(&mut self, u: UnitId) {
        if self.units[u].owner >= 8 && self.units[u].parasite_flags == 0 {
            return;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::TerranNuclearMissile) {
            return;
        }
        let mut visible_to: i32;
        if self.visible_to_everyone(u)
            || (self.unit_is(self.units[u].unit_type, UnitTypeId::PowerupFlag)
                && self.units[u].order_type == OrderId::UnusedPowerup)
        {
            visible_to = 0xff;
        } else {
            let parasite_flags = self.units[u].parasite_flags;
            visible_to = self.shared_vision[self.units[u].owner as usize] as i32 | parasite_flags;
            if parasite_flags != 0 {
                visible_to |= parasite_flags;
                for i in 0..12usize {
                    if !parasite_flags & (1 << i) != 0 {
                        continue;
                    }
                    visible_to |= self.shared_vision[i] as i32;
                }
            }
        }
        let position = self.sprites[self.units[u].sprite].position;
        let range = (self.unit_sight_range(u, false) as u32 / 32) as i32;
        let in_air = self.u_flying(u);
        self.reveal_sight_at(position, range, visible_to, in_air);
    }

    pub(crate) fn update_thingy_visibility(&mut self, t: ThingyRef, size: Xy) -> bool {
        let sprite = self.th(t).sprite;
        if sprite.is_none() || self.s_flag(sprite, sprite_flags::HIDDEN) {
            return false;
        }
        let position = self.sprites[sprite].position;
        let mut tile_from_x: i32 = (position.x - size.x / 2) / 32;
        let mut tile_from_y: i32 = (position.y - size.y / 2) / 32;
        // The sum is 32-bit unsigned in the original, so a negative start wraps before it widens.
        let mut tile_to_x: usize =
            (tile_from_x as u32).wrapping_add((size.x + 31) as u32 / 32) as usize;
        let mut tile_to_y: usize =
            (tile_from_y as u32).wrapping_add((size.y + 31) as u32 / 32) as usize;
        if tile_from_x < 0 {
            tile_from_x = 0;
        }
        if tile_from_y < 0 {
            tile_from_y = 0;
        }
        if tile_to_x > self.map_tile_width {
            tile_to_x = self.map_tile_width;
        }
        if tile_to_y > self.map_tile_height {
            tile_to_y = self.map_tile_height;
        }

        if tile_from_x as usize == tile_to_x && tile_from_y as usize == tile_to_y {
            return false;
        }

        let mut visibility_flags: u8 = 0;
        let mut y = tile_from_y as usize;
        while y != tile_to_y {
            let mut x = tile_from_x as usize;
            while x != tile_to_x {
                visibility_flags |= !self.tiles[y * self.map_tile_width + x].visible;
                x += 1;
            }
            y += 1;
        }
        if self.sprites[sprite].visibility_flags != visibility_flags as i32 {
            self.set_sprite_visibility(sprite, visibility_flags as i32);
            return true;
        }
        false
    }

    pub(crate) fn unit_can_detect(&self, u: UnitId) -> bool {
        if !self.ut_detector(self.units[u].unit_type) {
            return false;
        }
        if !self.u_completed(u) {
            return false;
        }
        if self.unit_is_disabled(u) {
            return false;
        }
        if self.units[u].blinded_by != 0 {
            return false;
        }
        true
    }

    pub(crate) fn unit_calculate_detected_flags(&self, u: UnitId) -> u32 {
        let unit = &self.units[u];
        if unit.defensive_matrix_hp != Fp8(0)
            || unit.lockdown_timer != 0
            || unit.maelstrom_timer != 0
            || unit.irradiate_timer != 0
            || unit.ensnare_timer != 0
            || unit.stasis_timer != 0
            || unit.plague_timer != 0
            || unit.acid_spore_count != 0
        {
            return 0xff;
        } else if self.visible_to_everyone(u) {
            return 0xff;
        }

        let mut detected_flags: u32 = 0;

        detected_flags |= (1i32 << unit.owner) as u32;
        detected_flags |= self.shared_vision[unit.owner as usize];
        detected_flags |= unit.parasite_flags as u32;

        for i in 0..self.shared_vision.len() {
            if unit.parasite_flags & (1 << i) != 0 {
                detected_flags |= self.shared_vision[i];
            }
        }

        let mut test = |detector: UnitId| {
            if !self.unit_can_detect(detector) {
                return;
            }
            if detector == u {
                return;
            }
            if self.u_hallucination(detector) {
                return;
            }
            let detector_owner = self.units[detector].owner;
            if !self.sprites[self.units[u].sprite].visibility_flags & (1 << detector_owner) != 0 {
                return;
            }
            let range = if self.u_grounded_building(detector) {
                32 * 7
            } else {
                self.unit_sight_range(detector, false)
            };
            if !self.unit_target_in_range(detector, u, range) {
                return;
            }
            detected_flags |= (1i32 << detector_owner) as u32
                | self.shared_vision[detector_owner as usize]
                | self.units[detector].parasite_flags as u32;
        };
        let area = self.square_at(self.sprites[self.units[u].sprite].position, 32 * 11);
        let mut f = self.finder_begin(area, false);
        loop {
            let nu = self.finder_next(&mut f);
            if nu.is_none() {
                break;
            }
            test(nu);
        }
        self.finder_end(f);
        let mut it = self.map_revealer_units.first;
        while it.is_some() {
            let nu = it;
            test(nu);
            it = self.unit_links[nu].next;
        }

        detected_flags
    }

    pub(crate) fn update_unit_detected_flags(&mut self, u: UnitId) {
        let new_flags = self.unit_calculate_detected_flags(u);
        if self.units[u].detected_flags == new_flags {
            return;
        }
        let mut old_flags = self.units[u].detected_flags;
        if old_flags == 0x80000000 {
            old_flags = !new_flags & 0xff;
        }
        let mut removed_flags = old_flags & !new_flags;
        self.units[u].detected_flags = new_flags;
        let mut i = 0usize;
        while removed_flags != 0 {
            if removed_flags & (1u32 << i) != 0 {
                removed_flags &= !(1u32 << i);
                let mut it = self.player_units[i].first;
                while it.is_some() {
                    let nu = it;
                    self.remove_unit_target_references(nu, u);
                    it = self.player_unit_links[nu].next;
                }
            }
            i += 1;
        }
    }

    pub(crate) fn unit_sight_range(&self, u: UnitId, ignore_blindness: bool) -> i32 {
        let ut = self.units[u].unit_type;
        let owner = self.units[u].owner;
        if self.u_grounded_building(u) && !self.u_completed(u) && !self.unit_is_morphing_building(u)
        {
            return 32 * 4;
        }
        if !ignore_blindness && self.units[u].blinded_by != 0 {
            return 32 * 2;
        }
        if self.unit_is(ut, UnitTypeId::TerranGhost)
            && self.player_has_upgrade(owner, UpgradeTypeId::OcularImplants)
        {
            return 32 * 11;
        }
        if self.unit_is(ut, UnitTypeId::ZergOverlord)
            && self.player_has_upgrade(owner, UpgradeTypeId::Antennae)
        {
            return 32 * 11;
        }
        if self.unit_is(ut, UnitTypeId::ProtossObserver)
            && self.player_has_upgrade(owner, UpgradeTypeId::SensorArray)
        {
            return 32 * 11;
        }
        if self.unit_is(ut, UnitTypeId::ProtossScout)
            && self.player_has_upgrade(owner, UpgradeTypeId::ApialSensors)
        {
            return 32 * 11;
        }
        32 * self.ut(ut).sight_range
    }

    pub(crate) fn visible_to_everyone(&self, u: UnitId) -> bool {
        if self.ut_worker(self.units[u].unit_type) {
            let powerup = self.units[u].worker_powerup;
            if powerup.is_some()
                && self.unit_is(self.units[powerup].unit_type, UnitTypeId::PowerupFlag)
            {
                return true;
            } else {
                return false;
            }
        }
        if !self.unit_provides_space(u) {
            return false;
        }
        for &uid in &self.units[u].loaded_units {
            let lu = self.get_unit(uid);
            if lu.is_none() {
                continue;
            }
            let powerup = self.units[lu].worker_powerup;
            if powerup.is_some()
                && self.unit_is(self.units[powerup].unit_type, UnitTypeId::PowerupFlag)
            {
                return true;
            }
        }
        false
    }

    pub(crate) fn tile_visibility(&self, pos: Xy) -> u8 {
        !self.tiles[self.tile_index(pos)].visible
    }

    pub(crate) fn set_unit_cloaked(&mut self, u: UnitId) {
        self.units[u].cloak_counter += 1;
        // The C++ tests a null prev link, which means "not in the list". The Rust list head also has
        // a NONE prev link where C++ has its sentinel, so the head needs its own test.
        let in_cloaked_list =
            self.cloaked_unit_links[u].prev.is_some() || self.cloaked_units.first == u;
        if self.units[u].cloak_counter == 1 && !self.u_requires_detector(u) && !in_cloaked_list {
            self.cloaked_units
                .push_front(&mut self.cloaked_unit_links, u);
        }
    }

    pub(crate) fn unit_can_see_order_target(&self, u: UnitId) -> bool {
        if self.units[u].order_target.unit.is_some() {
            return self.unit_can_see_target(u, self.units[u].order_target.unit);
        }
        self.player_position_is_visible(self.units[u].owner, self.units[u].order_target.pos)
    }

    pub(crate) fn unit_cloak_energy_cost(&self, u: UnitId) -> Fp8 {
        match self.units[u].unit_type {
            UnitTypeId::TerranGhost
            | UnitTypeId::HeroSarahKerrigan
            | UnitTypeId::HeroAlexeiStukov
            | UnitTypeId::HeroSamirDuran
            | UnitTypeId::HeroInfestedDuran
            | UnitTypeId::HeroInfestedKerrigan => Fp8(10),
            UnitTypeId::TerranWraith | UnitTypeId::HeroTomKazansky => Fp8(13),
            _ => Fp8(0),
        }
    }

    pub(crate) fn unit_is_undetected(&self, u: UnitId, owner: i32) -> bool {
        if !self.u_cloaked(u) && !self.u_requires_detector(u) {
            return false;
        }
        if self.units[u].detected_flags & (1u32 << owner) != 0 {
            return false;
        }
        true
    }

    pub(crate) fn unit_target_is_undetected(&self, u: UnitId, target: UnitId) -> bool {
        self.unit_is_undetected(target, self.units[u].owner)
    }

    pub(crate) fn unit_target_is_visible(&self, u: UnitId, target: UnitId) -> bool {
        (self.sprites[self.units[target].sprite].visibility_flags & (1 << self.units[u].owner)) != 0
    }

    // The test for zero is inverted compared to the name, exactly as in the original.
    pub(crate) fn unit_position_is_visible(&self, u: UnitId, position: Xy) -> bool {
        (self.tiles[self.tile_index(position)].visible as i32 & (1 << self.units[u].owner)) == 0
    }

    // The test for zero is inverted compared to the name, exactly as in the original.
    pub(crate) fn unit_position_is_explored(&self, u: UnitId, position: Xy) -> bool {
        (self.tiles[self.tile_index(position)].explored as i32 & (1 << self.units[u].owner)) == 0
    }

    pub(crate) fn unit_can_see_target(&self, u: UnitId, target: UnitId) -> bool {
        if self.unit_target_is_undetected(u, target) {
            return false;
        }
        self.unit_target_is_visible(u, target)
    }

    pub(crate) fn player_position_is_visible(&self, owner: i32, position: Xy) -> bool {
        (self.tile_visibility(position) as i32 & (1 << owner)) != 0
    }

    pub(crate) fn show_unit(&mut self, u: UnitId) {
        if !self.us_hidden(ThingyRef::Unit(u)) {
            return;
        }
        let sprite = self.units[u].sprite;
        self.sprites[sprite].flags &= !sprite_flags::HIDDEN;
        let turret = self.unit_turret(u);
        if turret.is_some() {
            let turret_sprite = self.units[turret].sprite;
            self.sprites[turret_sprite].flags &= !sprite_flags::HIDDEN;
        }
        self.refresh_unit_vision(u);
        self.update_unit_sprite(u);
        self.unit_finder_insert(u);
        if self.u_grounded_building(u) {
            let pos = self.sprites[self.units[u].sprite].position;
            self.set_unit_tiles_occupied(self.units[u].unit_type, pos);
        }
        self.check_unit_collision(u);
        if self.u_flying(u) {
            self.increment_repulse_field(u);
        }
        self.reset_movement_state(u);
        if turret.is_some() {
            self.reset_movement_state(turret);
        }
        self.hidden_units.remove(&mut self.unit_links, u);
        self.visible_units.bw_insert(&mut self.unit_links, u);
    }

    pub(crate) fn hide_unit(&mut self, u: UnitId, deselect: bool) {
        if self.us_hidden(ThingyRef::Unit(u)) {
            return;
        }
        let mut it = self.visible_units.first;
        while it.is_some() {
            let n = it;
            self.remove_unit_target_references(n, u);
            it = self.unit_links[n].next;
        }
        let mut it = self.active_bullets.first;
        while it.is_some() {
            let n = it;
            self.remove_bullet_target_references(n, u);
            it = self.bullet_links[n].next;
        }
        self.unit_finder_remove(u);
        if self.u_grounded_building(u) {
            let pos = self.sprites[self.units[u].sprite].position;
            self.set_unit_tiles_unoccupied(self.units[u].unit_type, pos);
        }
        if self.u_flying(u) {
            self.decrement_repulse_field(u);
        }
        self.reset_movement_state(u);
        self.visible_units.remove(&mut self.unit_links, u);
        self.hidden_units.bw_insert(&mut self.unit_links, u);

        let sprite = self.units[u].sprite;
        self.sprites[sprite].flags |= sprite_flags::HIDDEN;
        self.set_sprite_visibility(sprite, 0);
        let turret = self.unit_turret(u);
        if turret.is_some() {
            let turret_sprite = self.units[turret].sprite;
            self.sprites[turret_sprite].flags |= sprite_flags::HIDDEN;
            self.set_sprite_visibility(turret_sprite, 0);
        }
        if deselect {
            self.on_unit_deselect(u);
        }
    }

    pub(crate) fn set_sprite_cloak_modifier(
        &mut self,
        sprite: SpriteId,
        requires_detector: bool,
        cloaked: bool,
        burrowed: bool,
        data1: i32,
        data2: i32,
    ) {
        let mut it = self.sprites[sprite].images.first;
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
        if burrowed {
            let mut it = self.sprites[sprite].images.first;
            while it.is_some() {
                let image = it;
                if self.images[image].modifier >= 2 && self.images[image].modifier <= 7 {
                    self.set_image_modifier(image, 0);
                }
                it = self.image_links[image].next;
            }
        } else if requires_detector && !cloaked {
            let mut it = self.sprites[sprite].images.first;
            while it.is_some() {
                let image = it;
                if self.images[image].modifier == 0 {
                    self.images[image].modifier = 2;
                    self.images[image].modifier_data1 = data1;
                    self.images[image].modifier_data2 = data2;
                }
                it = self.image_links[image].next;
            }
        } else if !requires_detector && cloaked {
            let mut it = self.sprites[sprite].images.first;
            while it.is_some() {
                let image = it;
                if self.images[image].modifier == 0 {
                    self.images[image].modifier = 4;
                    self.images[image].modifier_data1 = data1;
                    self.images[image].modifier_data2 = data2;
                }
                it = self.image_links[image].next;
            }
        } else {
            let mut it = self.sprites[sprite].images.first;
            while it.is_some() {
                let image = it;
                let modifier = self.images[image].modifier;
                if modifier == 0 || modifier == 2 || modifier == 4 {
                    self.images[image].modifier = 3;
                }
                it = self.image_links[image].next;
            }
        }
    }

    pub(crate) fn cloak_unit(&mut self, u: UnitId) {
        if self.u_burrowed(u) {
            if !self.u_requires_detector(u) {
                self.set_unit_cloaked(u);
                self.u_set_status_flag(u, unit_status::REQUIRES_DETECTOR);
                self.u_set_status_flag(u, unit_status::CLOAKED);
                self.set_sprite_cloak_modifier(self.units[u].sprite, true, true, true, 0, 0);
                self.set_secondary_order(u, OrderId::Cloak);
                self.units[u].detected_flags = 0x80000000;
            }
            self.update_unit_detected_flags(u);
            self.units[u].secondary_order_timer = 30;
        } else {
            self.play_sound(273, None, u, false);
            let cloak = |sim: &mut Sim, u: UnitId| {
                sim.u_unset_status_flag(u, unit_status::CLOAKED);
                sim.u_set_status_flag(u, unit_status::REQUIRES_DETECTOR);
                let mut it = sim.sprites[sim.units[u].sprite].images.first;
                while it.is_some() {
                    let image = it;
                    let modifier = sim.images[image].modifier;
                    if modifier == 0 || modifier == 4 || modifier == 7 {
                        sim.images[image].modifier = 2;
                        sim.images[image].modifier_data1 = 0;
                        sim.images[image].modifier_data2 = 3;
                    }
                    if !sim.imaget(sim.images[image].image_type).always_visible {
                        sim.hide_image(image);
                    }
                    it = sim.image_links[image].next;
                }
                sim.units[u].detected_flags = 0x80000000;
            };
            cloak(self, u);
            let subunit = self.units[u].subunit;
            if subunit.is_some() {
                cloak(self, subunit);
            }
            self.update_unit_detected_flags(u);
            self.units[u].secondary_order_timer = 30;
        }
    }

    pub(crate) fn decloak_unit(&mut self, u: UnitId) {
        if self.u_burrowed(u) {
            self.u_unset_status_flag(u, unit_status::REQUIRES_DETECTOR);
            self.u_unset_status_flag(u, unit_status::CLOAKED);
            let mut it = self.sprites[self.units[u].sprite].images.first;
            while it.is_some() {
                let image = it;
                if !self.imaget(self.images[image].image_type).always_visible {
                    self.show_image(image);
                }
                if self.images[image].modifier >= 2 && self.images[image].modifier <= 7 {
                    self.set_image_modifier(image, 0);
                }
                it = self.image_links[image].next;
            }
        } else {
            self.play_sound(274, None, u, false);
            let decloak = |sim: &mut Sim, u: UnitId| {
                sim.u_unset_status_flag(u, unit_status::REQUIRES_DETECTOR);
                sim.u_set_status_flag(u, unit_status::CLOAKED);
                let mut it = sim.sprites[sim.units[u].sprite].images.first;
                while it.is_some() {
                    let image = it;
                    sim.show_image(image);
                    if sim.images[image].modifier == 2 || sim.images[image].modifier == 3 {
                        sim.set_image_modifier(image, 4);
                        sim.images[image].modifier_data1 = 8;
                        sim.images[image].modifier_data2 = 3;
                    } else if sim.images[image].modifier == 5 || sim.images[image].modifier == 6 {
                        sim.set_image_modifier(image, 7);
                        sim.images[image].modifier_data1 = 8;
                        sim.images[image].modifier_data2 = 3;
                    }
                    it = sim.image_links[image].next;
                }
            };
            decloak(self, u);
            let subunit = self.units[u].subunit;
            if subunit.is_some() {
                decloak(self, subunit);
            }
        }
    }
}
