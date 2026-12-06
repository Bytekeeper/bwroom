use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Rect, Xy};

impl Sim {
    pub(crate) fn set_unit_disabled(&mut self, u: UnitId) {
        let subunit = self.units[u].subunit;
        if subunit.is_some() {
            self.u_set_status_flag(subunit, unit_status::DISABLED);
        }
        self.stop_unit(u);
        let connected = self.units[u].connected_unit;
        if self.unit_is_ghost(self.units[u].unit_type)
            && connected.is_some()
            && self.unit_is(
                self.units[connected].unit_type,
                UnitTypeId::TerranNuclearMissile,
            )
        {
            self.units[connected].connected_unit = UnitId::NONE;
            self.units[u].connected_unit = UnitId::NONE;
        }
        if self.unit_is_carrier(self.units[u].unit_type) {
            self.return_interceptors(u);
        }
        let order_type = self.units[u].order_type;
        if order_type == OrderId::Repair || order_type == OrderId::DroneLand {
            self.units[u].order_state = 0;
        }
        if self.ordert(self.units[u].order_type).unk9 == 0 {
            self.units[u].order_target.unit = UnitId::NONE;
        }
        self.iscript_run_to_idle(u);
    }

    pub(crate) fn lockdown_unit(&mut self, u: UnitId) {
        if self.units[u].lockdown_timer == 0 {
            self.create_sized_image(
                u,
                ImageTypeId::IMAGEID_Lockdown_Field_Small,
                true,
                ImageOrder::Top,
            );
        }
        if self.units[u].lockdown_timer < 131 {
            self.units[u].lockdown_timer = 131;
        }
        self.set_unit_disabled(u);
    }

    pub(crate) fn blind_unit(&mut self, u: UnitId, source_owner: i32) {
        if self.u_hallucination(u) {
            self.kill_unit(u);
            return;
        }
        self.units[u].blinded_by |= 1 << source_owner;
        self.play_sound(1019, None, u, false);
        self.create_sized_image(
            u,
            ImageTypeId::IMAGEID_Optical_Flare_Hit_Small,
            true,
            ImageOrder::Top,
        );
        self.update_tiles_countdown = 1;
    }

    pub(crate) fn restore_unit(&mut self, u: UnitId) {
        if self.u_hallucination(u) {
            self.kill_unit(u);
            return;
        }
        self.create_sized_image(
            u,
            ImageTypeId::IMAGEID_Restoration_Hit_Small,
            true,
            ImageOrder::Top,
        );
        self.units[u].parasite_flags = 0;
        self.units[u].blinded_by = 0;
        if self.units[u].ensnare_timer != 0 {
            self.remove_ensnare(u);
        }
        if self.units[u].plague_timer != 0 {
            self.remove_plague(u);
        }
        if self.units[u].irradiate_timer != 0 {
            self.remove_irradiate(u);
        }
        if self.units[u].lockdown_timer != 0 {
            self.remove_lockdown(u);
        }
        if self.units[u].maelstrom_timer != 0 {
            self.remove_maelstrom(u);
        }
        if self.units[u].acid_spore_count != 0 {
            self.remove_acid_spores(u);
        }
    }

    pub(crate) fn emp_shockwave(&mut self, position: Xy, source_unit: UnitId) {
        let range = self.wt(WeaponTypeId::EMPShockwave).inner_splash_radius;
        let area = self.square_at(position, range);
        let mut f = self.finder_begin(area, false);
        loop {
            let target = self.finder_next(&mut f);
            if target.is_none() {
                break;
            }
            if target == source_unit {
                continue;
            }
            if source_unit.is_some() && target == self.units[source_unit].subunit {
                continue;
            }
            if self.u_hallucination(target) {
                self.kill_unit(target);
                continue;
            }
            if self.units[target].stasis_timer != 0 {
                continue;
            }
            self.units[target].energy = Fp8(0);
            self.units[target].shield_points = Fp8(0);
        }
        self.finder_end(f);
    }

    pub(crate) fn spawn_broodlings(&mut self, target: UnitId, source_unit: UnitId) {
        if !self.u_hallucination(target) {
            let broodling_type = UnitTypeId::ZergBroodling;
            for offset in [Xy::new(-2, -2), Xy::new(2, 2)] {
                let mut pos = self.sprites[self.units[target].sprite].position + offset;
                if !self.unit_type_can_fit_at(
                    broodling_type,
                    self.sprites[self.units[target].sprite].position,
                ) {
                    let bounds = Rect {
                        from: pos - Xy::new(32, 32),
                        to: pos + Xy::new(32, 32),
                    };
                    if !self
                        .find_unit_placement_in_bounds(source_unit, pos, bounds, false)
                        .0
                    {
                        continue;
                    }
                }
                pos = self.restrict_move_target_to_valid_bounds(broodling_type, pos);
                let owner = self.units[source_unit].owner;
                let broodling = self.create_unit(broodling_type, pos, owner);
                if broodling.is_some() {
                    self.finish_building_unit(broodling);
                    self.complete_unit(broodling);
                    self.set_default_remove_timer(broodling);
                } else {
                    self.display_last_error_for_player(self.units[source_unit].owner);
                }
            }
        }
        self.kill_unit(target);
    }

    pub(crate) fn ensnare_unit(&mut self, u: UnitId) {
        if self.units[u].ensnare_timer == 0 && !self.u_burrowed(u) {
            self.create_sized_image(
                u,
                ImageTypeId::IMAGEID_Ensnare_Overlay_Small,
                true,
                ImageOrder::Top,
            );
        }
        self.units[u].ensnare_timer = 75;
        self.update_unit_speed(u);
    }

    pub(crate) fn ensnare(&mut self, pos: Xy, source_unit: UnitId) {
        let t = self.create_thingy(SpriteTypeId::SPRITEID_Ensnare, pos, 0);
        let sprite = self.thingies[t].sprite;
        self.sprites[sprite].elevation_level = 19;
        if !self.us_hidden(ThingyRef::Thingy(t)) {
            let visibility = self.tile_visibility(self.sprites[sprite].position) as i32;
            self.set_sprite_visibility(sprite, visibility);
        }
        let area = self.square_at(pos, 64);
        let mut f = self.finder_begin(area, false);
        loop {
            let target = self.finder_next(&mut f);
            if target.is_none() {
                break;
            }
            if target == source_unit {
                continue;
            }
            if self.ut_building(self.units[target].unit_type) {
                continue;
            }
            if self.u_invincible(target) {
                continue;
            }
            if self.u_burrowed(target) {
                continue;
            }
            self.ensnare_unit(target);
        }
        self.finder_end(f);
    }

    pub(crate) fn consume_unit(&mut self, target: UnitId, source_unit: UnitId) {
        if target.is_none() || self.u_invincible(target) {
            return;
        }
        if !self.unit_tech_target_valid(source_unit, TechTypeId::Consume, target) {
            return;
        }
        self.count_destroyed(target, UnitId::NONE, -1);
        self.kill_unit(target);
        if !self.u_hallucination(target) {
            let max_energy = self.unit_max_energy(source_unit);
            self.units[source_unit].energy =
                (self.units[source_unit].energy + Fp8::integer(50)).min(max_energy);
        }
    }

    pub(crate) fn dark_swarm(&mut self, pos: Xy, owner: i32) {
        let unit_type = UnitTypeId::SpellDarkSwarm;
        let pos = self.restrict_move_target_to_valid_bounds(unit_type, pos);
        let u = self.create_unit(unit_type, pos, 11);
        if u.is_some() {
            self.u_set_status_flag(u, unit_status::NO_COLLIDE);
            self.sprites[self.units[u].sprite].elevation_level = 11;
            self.finish_building_unit(u);
            self.complete_unit(u);
            self.set_remove_timer(u, 900);
        } else {
            self.display_last_error_for_player(owner);
        }
    }

    pub(crate) fn plague_unit(&mut self, u: UnitId) {
        if self.units[u].plague_timer == 0 && !self.u_burrowed(u) {
            self.create_sized_image(
                u,
                ImageTypeId::IMAGEID_Plague_Overlay_Small,
                true,
                ImageOrder::Top,
            );
        }
        self.units[u].plague_timer = 75;
    }

    pub(crate) fn plague(&mut self, pos: Xy, source_unit: UnitId) {
        let area = self.square_at(pos, 64);
        let mut f = self.finder_begin(area, false);
        loop {
            let target = self.finder_next(&mut f);
            if target.is_none() {
                break;
            }
            if target == source_unit {
                continue;
            }
            if self.u_invincible(target) {
                continue;
            }
            if self.u_burrowed(target) {
                continue;
            }
            self.plague_unit(target);
            // Despite its name this is game logic (target changes, sight), not a user interface hook.
            if source_unit.is_some() {
                self.on_unit_damage(target, source_unit, true);
            }
        }
        self.finder_end(f);
    }

    pub(crate) fn parasite_unit(&mut self, u: UnitId, owner: i32) {
        self.units[u].parasite_flags |= 1 << owner;
    }

    pub(crate) fn stasis_unit(&mut self, u: UnitId) {
        if self.units[u].stasis_timer == 0 {
            self.create_sized_image(
                u,
                ImageTypeId::IMAGEID_Stasis_Field_Small,
                true,
                ImageOrder::Top,
            );
            self.u_set_status_flag(u, unit_status::INVINCIBLE);
        }
        if self.units[u].stasis_timer < 131 {
            self.units[u].stasis_timer = 131;
        }
        self.set_unit_disabled(u);
    }

    pub(crate) fn stasis_field(&mut self, pos: Xy, source_unit: UnitId) {
        let t = self.create_thingy(SpriteTypeId::SPRITEID_Stasis_Field_Hit, pos, 0);
        if t.is_some() {
            let sprite = self.thingies[t].sprite;
            self.sprites[sprite].elevation_level = 17;
            if !self.us_hidden(ThingyRef::Thingy(t)) {
                let visibility = self.tile_visibility(self.sprites[sprite].position) as i32;
                self.set_sprite_visibility(sprite, visibility);
            }
        }
        let area = self.square_at(pos, 48);
        let mut f = self.finder_begin(area, false);
        loop {
            let target = self.finder_next(&mut f);
            if target.is_none() {
                break;
            }
            if target == source_unit {
                continue;
            }
            if self.u_invincible(target) {
                continue;
            }
            if self.u_burrowed(target) {
                continue;
            }
            if self.ut_building(self.units[target].unit_type) {
                continue;
            }
            self.stasis_unit(target);
        }
        self.finder_end(f);
    }

    pub(crate) fn maelstrom_unit(&mut self, u: UnitId) {
        if self.units[u].maelstrom_timer == 0 {
            self.create_sized_image(
                u,
                ImageTypeId::IMAGEID_Maelstorm_Overlay_Small,
                true,
                ImageOrder::Top,
            );
        }
        if self.units[u].maelstrom_timer < 22 {
            self.units[u].maelstrom_timer = 22;
        }
        self.set_unit_disabled(u);
    }

    pub(crate) fn maelstrom(&mut self, pos: Xy, source_unit: UnitId) {
        let t = self.create_thingy(SpriteTypeId::SPRITEID_Maelstrom_Hit, pos, 0);
        if t.is_some() {
            let sprite = self.thingies[t].sprite;
            self.sprites[sprite].elevation_level = 17;
            if !self.us_hidden(ThingyRef::Thingy(t)) {
                let visibility = self.tile_visibility(self.sprites[sprite].position) as i32;
                self.set_sprite_visibility(sprite, visibility);
            }
        }
        self.play_sound(1064, None, source_unit, false);
        let area = self.square_at(pos, 48);
        let mut f = self.finder_begin(area, false);
        loop {
            let target = self.finder_next(&mut f);
            if target.is_none() {
                break;
            }
            if self.u_hallucination(target) {
                self.kill_unit(target);
                continue;
            }
            if target == source_unit {
                continue;
            }
            if self.u_invincible(target) {
                continue;
            }
            if self.u_burrowed(target) {
                continue;
            }
            if self.ut_building(self.units[target].unit_type) {
                continue;
            }
            if !self.ut_organic(self.units[target].unit_type) {
                continue;
            }
            self.maelstrom_unit(target);
        }
        self.finder_end(f);
    }

    pub(crate) fn disruption_web(&mut self, pos: Xy, owner: i32) {
        let unit_type = UnitTypeId::SpellDisruptionWeb;
        let pos = self.restrict_move_target_to_valid_bounds(unit_type, pos);
        let u = self.create_unit(unit_type, pos, 11);
        if u.is_some() {
            self.u_set_status_flag(u, unit_status::NO_COLLIDE);
            self.sprites[self.units[u].sprite].elevation_level = 11;
            self.finish_building_unit(u);
            self.complete_unit(u);
            self.set_remove_timer(u, 360);
        } else {
            self.display_last_error_for_player(owner);
        }
    }

    pub(crate) fn acid_spore_image(&self, u: UnitId) -> ImageTypeId {
        let n = ((self.units[u].acid_spore_count / 2) as usize).min(3);
        let size = self.unit_sprite_size(self.units[u].unit_type);
        let base = ImageTypeId::IMAGEID_Acid_Spores_1_Overlay_Small.0 as i32 + 4 * size;
        ImageTypeId((base as usize + n) as u16)
    }

    pub(crate) fn update_acid_spore_image(&mut self, u: UnitId) {
        let image_id = self.acid_spore_image(u);
        if self
            .find_unit_image_in_range(u, image_id, image_id)
            .is_none()
        {
            self.destroy_unit_images_in_range(
                u,
                ImageTypeId::IMAGEID_Acid_Spores_1_Overlay_Small,
                ImageTypeId::IMAGEID_Acid_Spores_6_9_Overlay_Large,
            );
            let subunit = self.units[u].subunit;
            let owner_of_sprite = if subunit.is_some() { subunit } else { u };
            let sprite = self.units[owner_of_sprite].sprite;
            self.create_image(
                image_id,
                sprite,
                Xy::default(),
                ImageOrder::Top,
                ImageId::NONE,
            );
        }
    }

    pub(crate) fn add_acid_spore(&mut self, u: UnitId) {
        if self.units[u].acid_spore_count < 9 {
            self.units[u].acid_spore_count += 1;
        }
        self.update_acid_spore_image(u);
        let times = &mut self.units[u].acid_spore_time;
        let mut best = 0;
        for i in 1..times.len() {
            if times[i] < times[best] {
                best = i;
            }
        }
        times[best] = 150;
    }

    pub(crate) fn add_acid_spore_at(&mut self, pos: Xy, owner: i32) {
        let area = self.square_at(pos, 64);
        let mut f = self.finder_begin(area, false);
        loop {
            let target = self.finder_next(&mut f);
            if target.is_none() {
                break;
            }
            if self.units[target].owner == owner {
                continue;
            }
            if self.ut_building(self.units[target].unit_type) {
                continue;
            }
            if !self.u_flying(target) {
                continue;
            }
            if self.u_invincible(target) {
                continue;
            }
            if self.unit_is_undetected(target, owner) {
                continue;
            }
            self.add_acid_spore(target);
        }
        self.finder_end(f);
    }

    pub(crate) fn unit_is_under_dark_swarm(&self, u: UnitId) -> bool {
        if self.ut_building(self.units[u].unit_type) {
            return false;
        }
        if self.completed_unit_counts[11][UnitTypeId::SpellDarkSwarm as usize] == 0 {
            return false;
        }
        self.find_unit(self.unit_sprite_inner_bounding_box(u), |n| {
            self.unit_is(self.units[n].unit_type, UnitTypeId::SpellDarkSwarm)
        })
        .is_some()
    }

    pub(crate) fn update_disruption_web(&mut self) {
        if self.disruption_webbed_units != 0 {
            let mut it = self.visible_units.first;
            while it.is_some() {
                let u = it;
                if !self.u_flying(u) || self.u_cannot_attack(u) {
                    if self.u_cannot_attack(u) {
                        self.u_unset_status_flag(u, unit_status::CANNOT_ATTACK);
                        self.disruption_webbed_units -= 1;
                    }
                    if self.unit_provides_space(u) {
                        for i in 0..8 {
                            let nu = self.get_unit(self.units[u].loaded_units[i]);
                            if nu.is_none() {
                                continue;
                            }
                            if self.u_cannot_attack(nu) {
                                self.u_unset_status_flag(nu, unit_status::CANNOT_ATTACK);
                                self.disruption_webbed_units -= 1;
                            }
                        }
                    } else if self.units[u].subunit.is_some() {
                        if self.u_cannot_attack(self.units[u].subunit) {
                            self.u_unset_status_flag(
                                self.units[u].subunit,
                                unit_status::CANNOT_ATTACK,
                            );
                            self.disruption_webbed_units -= 1;
                        }
                    }
                }
                it = self.unit_links[u].next;
            }
        }
        if self.completed_unit_counts[11][UnitTypeId::SpellDisruptionWeb as usize] != 0 {
            let mut it = self.player_units[11].first;
            while it.is_some() {
                let u = it;
                'body: {
                    if !self.unit_is(self.units[u].unit_type, UnitTypeId::SpellDisruptionWeb) {
                        break 'body;
                    }
                    let area = self.unit_sprite_inner_bounding_box(u);
                    let mut f = self.finder_begin(area, false);
                    loop {
                        let target = self.finder_next(&mut f);
                        if target.is_none() {
                            break;
                        }
                        if self.u_flying(target) {
                            continue;
                        }
                        if !self.u_cannot_attack(target) {
                            self.u_set_status_flag(target, unit_status::CANNOT_ATTACK);
                            self.disruption_webbed_units += 1;
                        }
                        if self.unit_provides_space(target) {
                            for i in 0..8 {
                                let n = self.get_unit(self.units[target].loaded_units[i]);
                                if n.is_none() {
                                    continue;
                                }
                                if !self.u_cannot_attack(n) {
                                    self.u_set_status_flag(n, unit_status::CANNOT_ATTACK);
                                    self.disruption_webbed_units += 1;
                                }
                            }
                        } else if self.units[target].subunit.is_some() {
                            if !self.u_cannot_attack(self.units[target].subunit) {
                                self.u_set_status_flag(
                                    self.units[target].subunit,
                                    unit_status::CANNOT_ATTACK,
                                );
                                self.disruption_webbed_units += 1;
                            }
                        }
                    }
                    self.finder_end(f);
                }
                it = self.player_unit_links[u].next;
            }
        }
    }

    pub(crate) fn create_defensive_matrix_image(&mut self, u: UnitId) {
        if self.units[u].defensive_matrix_timer != 0 && !self.u_burrowed(u) {
            self.create_sized_image(
                u,
                ImageTypeId::IMAGEID_Defensive_Matrix_Front_Small,
                true,
                ImageOrder::Top,
            );
            self.create_sized_image(
                u,
                ImageTypeId::IMAGEID_Defensive_Matrix_Back_Small,
                false,
                ImageOrder::Below,
            );
        }
    }

    pub(crate) fn deal_defensive_matrix_damage(&mut self, u: UnitId, damage: Fp8) {
        if damage < self.units[u].defensive_matrix_hp {
            self.units[u].defensive_matrix_hp -= damage;
        } else {
            self.units[u].defensive_matrix_hp = Fp8(0);
            self.units[u].defensive_matrix_timer = 0;
            self.destroy_unit_images_in_range(
                u,
                ImageTypeId::IMAGEID_Defensive_Matrix_Front_Small,
                ImageTypeId::IMAGEID_Defensive_Matrix_Front_Large,
            );
            self.destroy_sprite_images_in_range(
                self.units[u].sprite,
                ImageTypeId::IMAGEID_Defensive_Matrix_Back_Small,
                ImageTypeId::IMAGEID_Defensive_Matrix_Back_Large,
            );
        }
        if self.units[u].defensive_matrix_timer != 0 && !self.u_burrowed(u) {
            self.create_sized_image(
                u,
                ImageTypeId::IMAGEID_Defensive_Matrix_Hit_Small,
                true,
                ImageOrder::Top,
            );
        }
    }

    pub(crate) fn irradiate_unit(&mut self, u: UnitId, source_unit: UnitId, source_owner: i32) {
        if self.units[u].irradiate_timer == 0 && !self.u_burrowed(u) {
            self.create_sized_image(
                u,
                ImageTypeId::IMAGEID_Irradiate_Small,
                true,
                ImageOrder::Top,
            );
        }
        self.units[u].irradiate_timer = self.wt(WeaponTypeId::Irradiate).cooldown;
        self.units[u].irradiated_by = source_unit;
        self.units[u].irradiate_owner = source_owner;
    }

    pub(crate) fn copy_status_effects(&mut self, to: UnitId, from: UnitId) {
        self.units[to].remove_timer = self.units[from].remove_timer;
        self.units[to].defensive_matrix_hp = self.units[from].defensive_matrix_hp;
        self.units[to].defensive_matrix_timer = self.units[from].defensive_matrix_timer;
        self.units[to].stim_timer = self.units[from].stim_timer;
        self.units[to].ensnare_timer = self.units[from].ensnare_timer;
        self.units[to].lockdown_timer = self.units[from].lockdown_timer;
        self.units[to].irradiate_timer = self.units[from].irradiate_timer;
        self.units[to].stasis_timer = self.units[from].stasis_timer;
        self.units[to].plague_timer = self.units[from].plague_timer;
        self.units[to].storm_timer = self.units[from].storm_timer;
        self.units[to].irradiated_by = self.units[from].irradiated_by;
        self.units[to].irradiate_owner = self.units[from].irradiate_owner;
        self.units[to].parasite_flags = self.units[from].parasite_flags;
        self.units[to].cycle_counter = self.units[from].cycle_counter;
        self.units[to].blinded_by = self.units[from].blinded_by;
        self.units[to].maelstrom_timer = self.units[from].maelstrom_timer;
        self.units[to].acid_spore_count = self.units[from].acid_spore_count;
        self.units[to].acid_spore_time = self.units[from].acid_spore_time;
        self.apply_unit_effects(to);
        self.update_unit_speed(to);
    }

    pub(crate) fn merge_status_effects(&mut self, to: UnitId, from: UnitId) {
        self.units[to].defensive_matrix_hp = std::cmp::max(
            self.units[to].defensive_matrix_hp,
            self.units[from].defensive_matrix_hp,
        );
        self.units[to].defensive_matrix_timer = std::cmp::max(
            self.units[to].defensive_matrix_timer,
            self.units[from].defensive_matrix_timer,
        );
        self.units[to].stim_timer =
            std::cmp::max(self.units[to].stim_timer, self.units[from].stim_timer);
        self.units[to].ensnare_timer =
            std::cmp::max(self.units[to].ensnare_timer, self.units[from].ensnare_timer);
        self.units[to].lockdown_timer = std::cmp::max(
            self.units[to].lockdown_timer,
            self.units[from].lockdown_timer,
        );
        self.units[to].stasis_timer =
            std::cmp::max(self.units[to].stasis_timer, self.units[from].stasis_timer);
        self.units[to].plague_timer =
            std::cmp::max(self.units[to].plague_timer, self.units[from].plague_timer);
        if self.units[from].irradiate_timer > self.units[to].irradiate_timer {
            self.units[to].irradiate_timer = self.units[from].irradiate_timer;
            self.units[to].irradiated_by = self.units[from].irradiated_by;
            self.units[to].irradiate_owner = self.units[from].irradiate_owner;
        }
        let parasite_flags = self.units[from].parasite_flags;
        self.units[to].parasite_flags |= parasite_flags;
        let blinded_by = self.units[from].blinded_by;
        self.units[to].blinded_by |= blinded_by;
        self.units[to].maelstrom_timer = std::cmp::max(
            self.units[from].maelstrom_timer,
            self.units[to].maelstrom_timer,
        );
        self.units[to].acid_spore_count = self.units[from].acid_spore_count;
        self.units[to].acid_spore_time = self.units[from].acid_spore_time;
    }

    pub(crate) fn apply_unit_effects(&mut self, u: UnitId) {
        if self.units[u].defensive_matrix_timer != 0 {
            if self.u_invincible(u)
                || !self.unit_tech_target_valid(u, TechTypeId::DefensiveMatrix, u)
            {
                self.units[u].defensive_matrix_hp = Fp8(0);
                self.units[u].defensive_matrix_timer = 0;
            } else {
                self.create_defensive_matrix_image(u);
            }
        }

        if self.units[u].lockdown_timer != 0 {
            let timer = self.units[u].lockdown_timer;
            self.units[u].lockdown_timer = 0;
            self.lockdown_unit(u);
            self.units[u].lockdown_timer = timer;
        }
        if self.units[u].maelstrom_timer != 0 {
            let timer = self.units[u].maelstrom_timer;
            self.units[u].maelstrom_timer = 0;
            self.maelstrom_unit(u);
            self.units[u].maelstrom_timer = timer;
        }
        if self.units[u].irradiate_timer != 0 {
            if !self.weapon_can_target_unit(WeaponTypeId::Irradiate, u) {
                self.units[u].irradiate_timer = 0;
                self.units[u].irradiated_by = UnitId::NONE;
            } else {
                let timer = self.units[u].irradiate_timer;
                self.units[u].irradiate_timer = 0;
                let irradiated_by = self.units[u].irradiated_by;
                let irradiate_owner = self.units[u].irradiate_owner;
                self.irradiate_unit(u, irradiated_by, irradiate_owner);
                self.units[u].irradiate_timer = timer;
            }
        }
        if self.units[u].ensnare_timer != 0 {
            let timer = self.units[u].ensnare_timer;
            self.units[u].ensnare_timer = 0;
            self.ensnare_unit(u);
            self.units[u].ensnare_timer = timer;
        }
        if self.units[u].stasis_timer != 0 {
            let timer = self.units[u].stasis_timer;
            self.units[u].stasis_timer = 0;
            self.stasis_unit(u);
            self.units[u].stasis_timer = timer;
        }
        if self.units[u].plague_timer != 0 {
            let timer = self.units[u].plague_timer;
            self.units[u].plague_timer = 0;
            self.plague_unit(u);
            self.units[u].plague_timer = timer;
        }
        if self.units[u].acid_spore_count != 0 {
            let image_type = self.acid_spore_image(u);
            let subunit = self.units[u].subunit;
            let sprite = self.units[if subunit.is_some() { subunit } else { u }].sprite;
            self.create_image(
                image_type,
                sprite,
                Xy::default(),
                ImageOrder::Top,
                ImageId::NONE,
            );
        }
    }

    pub(crate) fn disable_effect_end(&mut self, u: UnitId, first: ImageTypeId, last: ImageTypeId) {
        let still_disabled = self.unit_is_disabled(u);
        if self.units[u].subunit.is_some() && !still_disabled {
            let subunit = self.units[u].subunit;
            self.u_unset_status_flag(subunit, unit_status::DISABLED);
            let return_to_idle = self.ut(self.units[subunit].unit_type).return_to_idle;
            self.set_unit_order(subunit, return_to_idle);
        }
        let mut image = self.find_sprite_image_in_range(self.units[u].sprite, first, last);
        if image.is_none() && self.units[u].subunit.is_some() {
            image = self.find_sprite_image_in_range(
                self.units[self.units[u].subunit].sprite,
                first,
                last,
            );
        }
        if image.is_some() {
            self.iscript_run_anim(image, Anim::Death);
        }
        if self.ut_worker(self.units[u].unit_type) && !still_disabled {
            let target = self.units[u].worker_gather_target;
            if target.is_some() && self.ut_resource(self.units[target].unit_type) {
                if self.units[u].worker_is_gathering
                    && self.units[target].resource_is_being_gathered
                {
                    if self.units[u].order_type == OrderId::WaitForMinerals
                        || self.units[u].order_type == OrderId::WaitForGas
                    {
                        if self.units[u].order_state == 2 {
                            self.resource_gather_queue[target.idx()]
                                .remove(&mut self.gather_links, u);
                            self.remove_one_order(u, OrderId::GatherWaitInterrupted);
                            self.try_gather_resource(u, target);
                        }
                    }
                }
            }
        }
        self.units[u].order_process_timer = 15;
    }

    pub(crate) fn remove_stasis(&mut self, u: UnitId) {
        self.units[u].stasis_timer = 0;
        let invincible = self.ut_invincible(self.units[u].unit_type);
        self.u_set_status_flag_to(u, unit_status::INVINCIBLE, invincible);
        self.disable_effect_end(
            u,
            ImageTypeId::IMAGEID_Stasis_Field_Small,
            ImageTypeId::IMAGEID_Stasis_Field_Large,
        );
    }

    pub(crate) fn deal_irradiate_damage(&mut self, source_unit: UnitId) {
        let damage = |this: &mut Sim, target: UnitId| {
            let target_type = this.units[target].unit_type;
            if !this.ut_organic(target_type) {
                return;
            }
            if this.ut_building(target_type) {
                return;
            }
            if this.unit_is(target_type, UnitTypeId::ZergLarva) {
                return;
            }
            if this.unit_is(target_type, UnitTypeId::ZergEgg) {
                return;
            }
            if this.unit_is(target_type, UnitTypeId::ZergLurkerEgg) {
                return;
            }
            if this.u_burrowed(target) && target != source_unit {
                return;
            }
            if !this.u_loaded(target) {
                if !this.unit_target_in_range(source_unit, target, 32) {
                    return;
                }
            }
            let w = WeaponTypeId::Irradiate;
            let amount = Fp8::integer(this.wt(w).damage_amount).div_int(this.wt(w).cooldown);
            let irradiated_by = this.units[source_unit].irradiated_by;
            let irradiate_owner = this.units[source_unit].irradiate_owner;
            this.weapon_deal_damage(
                w,
                amount,
                1,
                target,
                Direction(0),
                irradiated_by,
                irradiate_owner,
            );
        };
        if self.u_burrowed(source_unit) {
            damage(self, source_unit);
        } else if self.u_loaded(source_unit) {
            if self.units[source_unit].connected_unit.is_some() {
                let connected_unit = self.units[source_unit].connected_unit;
                damage(self, connected_unit);
            }
        } else {
            let area = self.square_at(self.sprites[self.units[source_unit].sprite].position, 160);
            let mut f = self.finder_begin(area, false);
            loop {
                let n = self.finder_next(&mut f);
                if n.is_none() {
                    break;
                }
                damage(self, n);
            }
            self.finder_end(f);
        }
    }

    pub(crate) fn remove_irradiate(&mut self, u: UnitId) {
        self.units[u].irradiate_timer = 0;
        self.units[u].irradiated_by = UnitId::NONE;
        self.units[u].irradiate_owner = 8;
        self.destroy_unit_images_in_range(
            u,
            ImageTypeId::IMAGEID_Irradiate_Small,
            ImageTypeId::IMAGEID_Irradiate_Large,
        );
    }

    pub(crate) fn remove_ensnare(&mut self, u: UnitId) {
        self.units[u].ensnare_timer = 0;
        self.destroy_unit_images_in_range(
            u,
            ImageTypeId::IMAGEID_Ensnare_Overlay_Small,
            ImageTypeId::IMAGEID_Ensnare_Overlay_Large,
        );
        self.update_unit_speed(u);
    }

    pub(crate) fn remove_lockdown(&mut self, u: UnitId) {
        self.units[u].lockdown_timer = 0;
        self.disable_effect_end(
            u,
            ImageTypeId::IMAGEID_Lockdown_Field_Small,
            ImageTypeId::IMAGEID_Lockdown_Field_Large,
        );
    }

    pub(crate) fn remove_plague(&mut self, u: UnitId) {
        self.units[u].plague_timer = 0;
        self.destroy_unit_images_in_range(
            u,
            ImageTypeId::IMAGEID_Plague_Overlay_Small,
            ImageTypeId::IMAGEID_Plague_Overlay_Large,
        );
    }

    pub(crate) fn remove_maelstrom(&mut self, u: UnitId) {
        self.units[u].maelstrom_timer = 0;
        self.disable_effect_end(
            u,
            ImageTypeId::IMAGEID_Maelstorm_Overlay_Small,
            ImageTypeId::IMAGEID_Maelstorm_Overlay_Large,
        );
    }

    pub(crate) fn remove_acid_spores(&mut self, u: UnitId) {
        self.units[u].acid_spore_count = 0;
        self.units[u].acid_spore_time = [0; 9];
        self.destroy_unit_images_in_range(
            u,
            ImageTypeId::IMAGEID_Acid_Spores_1_Overlay_Small,
            ImageTypeId::IMAGEID_Acid_Spores_6_9_Overlay_Large,
        );
    }

    pub(crate) fn update_unit_status_timers(&mut self, u: UnitId) {
        if self.units[u].stasis_timer != 0 {
            self.units[u].stasis_timer -= 1;
            if self.units[u].stasis_timer == 0 {
                self.remove_stasis(u);
            }
        }
        if self.units[u].stim_timer != 0 {
            self.units[u].stim_timer -= 1;
            if self.units[u].stim_timer == 0 {
                self.update_unit_speed(u);
            }
        }
        if self.units[u].ensnare_timer != 0 {
            self.units[u].ensnare_timer -= 1;
            if self.units[u].ensnare_timer == 0 {
                self.remove_ensnare(u);
            }
        }
        if self.units[u].defensive_matrix_timer != 0 {
            self.units[u].defensive_matrix_timer -= 1;
            if self.units[u].defensive_matrix_timer == 0 {
                let defensive_matrix_hp = self.units[u].defensive_matrix_hp;
                self.deal_defensive_matrix_damage(u, defensive_matrix_hp);
            }
        }
        if self.units[u].irradiate_timer != 0 {
            self.units[u].irradiate_timer -= 1;
            self.deal_irradiate_damage(u);
            if self.units[u].irradiate_timer == 0 {
                self.remove_irradiate(u);
            }
        }
        if self.units[u].lockdown_timer != 0 {
            self.units[u].lockdown_timer -= 1;
            if self.units[u].lockdown_timer == 0 {
                self.remove_lockdown(u);
            }
        }
        if self.units[u].maelstrom_timer != 0 {
            self.units[u].maelstrom_timer -= 1;
            if self.units[u].maelstrom_timer == 0 {
                self.remove_maelstrom(u);
            }
        }
        if self.units[u].plague_timer != 0 {
            self.units[u].plague_timer -= 1;
            if !self.u_invincible(u) {
                let damage = Fp8::integer(self.wt(WeaponTypeId::Plague).damage_amount).div_int(76);
                if self.units[u].hp > damage {
                    self.unit_deal_damage(u, damage, UnitId::NONE, !0, true);
                }
            }
            if self.units[u].plague_timer == 0 {
                self.remove_plague(u);
            }
        }
        if self.units[u].storm_timer != 0 {
            self.units[u].storm_timer -= 1;
        }
        let prev_acid_spore_count = self.units[u].acid_spore_count;
        if prev_acid_spore_count != 0 {
            for i in 0..self.units[u].acid_spore_time.len() {
                if self.units[u].acid_spore_time[i] == 0 {
                    continue;
                }
                self.units[u].acid_spore_time[i] -= 1;
                if self.units[u].acid_spore_time[i] == 0 {
                    self.units[u].acid_spore_count -= 1;
                }
            }
            if self.units[u].acid_spore_count != 0 {
                self.update_acid_spore_image(u);
            } else {
                self.remove_acid_spores(u);
            }
        }
    }
}
