use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::map::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp1, Fp8, Rect, Xy};

impl Sim {
    pub(crate) fn update_dead_unit(&mut self, u: UnitId) {
        if self.units[u].sprite.is_some() {
            if self.us_hidden(ThingyRef::Unit(u)) {
                self.destroy_sprite(self.units[u].sprite);
                self.units[u].sprite = SpriteId::NONE;
            } else if !self.iscript_execute_sprite(self.units[u].sprite) {
                self.units[u].sprite = SpriteId::NONE;
            }
        }
        // The building died while the receding-creep table was full. It tries again every frame
        // and stays a dead unit until it succeeds, which matches 1.16.1.
        if self.u_status_flag(u, 0x4000) {
            if self.remove_unit_creep_provider(u) {
                self.u_unset_status_flag(u, 0x4000);
            } else if self.units[u].sprite.is_none() {
                return;
            }
        }
        if self.units[u].sprite.is_some() {
            if self.update_tiles
                && self.players[self.units[u].owner as usize].controller == CONTROLLER_OCCUPIED
            {
                let position = self.sprites[self.units[u].sprite].position;
                let reveal_to = self.shared_vision[self.units[u].owner as usize] as i32;
                let in_air = self.u_flying(u);
                self.reveal_sight_at(position, 1, reveal_to, in_air);
            }
            self.update_unit_sprite(u);
        } else {
            while !self.unit_order_queue[u.idx()].is_empty() {
                let front = self.unit_order_queue[u.idx()].first;
                self.remove_queued_order(u, front);
            }
            self.dead_units.remove(&mut self.unit_links, u);
            self.units_pool.push(&mut self.unit_links, u);
        }
    }

    // Loops written `u = &*i++` in the original step before the body, so the body may unlink `u`.
    // Loops written `for (u : ptr(list))` step after the body. The two forms below keep that difference.
    pub(crate) fn update_units(&mut self) {
        self.order_timer_counter -= 1;
        if self.order_timer_counter == 0 {
            self.order_timer_counter = 150;
            let mut v = 0;
            let mut it = self.visible_units.first;
            while it.is_some() {
                let u = it;
                self.units[u].order_process_timer = v;
                v += 1;
                if v == 8 {
                    v = 0;
                }
                it = self.unit_links[u].next;
            }
        }
        self.secondary_order_timer_counter -= 1;
        if self.secondary_order_timer_counter == 0 {
            self.secondary_order_timer_counter = 300;
            let mut v = 0;
            let mut it = self.visible_units.first;
            while it.is_some() {
                let u = it;
                self.units[u].secondary_order_timer = v;
                v += 1;
                if v == 30 {
                    v = 0;
                }
                it = self.unit_links[u].next;
            }
        }

        self.update_disruption_web();

        let mut i = self.dead_units.first;
        while i.is_some() {
            let u = i;
            i = self.unit_links[u].next;
            self.iscript_flingy = Some(FlingyId::Unit(u));
            self.iscript_unit = u;
            self.update_dead_unit(u);
        }

        let mut it = self.visible_units.first;
        while it.is_some() {
            let u = it;
            self.iscript_flingy = Some(FlingyId::Unit(u));
            self.iscript_unit = u;
            self.update_unit_movement(u);
            it = self.unit_links[u].next;
        }

        if self.update_tiles {
            let mut it = self.map_revealer_units.first;
            while it.is_some() {
                let u = it;
                self.refresh_unit_vision(u);
                it = self.unit_links[u].next;
            }
        }

        let mut it = self.visible_units.first;
        while it.is_some() {
            let u = it;
            self.update_unit_sprite(u);
            if self.u_cloaked(u) || self.u_requires_detector(u) {
                self.units[u].cloak_counter = 0;
                if self.units[u].secondary_order_timer != 0 {
                    self.units[u].secondary_order_timer -= 1;
                } else {
                    self.update_unit_detected_flags(u);
                    self.units[u].secondary_order_timer = 30;
                }
            }
            it = self.unit_links[u].next;
        }

        let mut i = self.visible_units.first;
        while i.is_some() {
            let u = i;
            i = self.unit_links[u].next;
            self.iscript_flingy = Some(FlingyId::Unit(u));
            self.iscript_unit = u;
            self.update_unit(u);
        }

        let mut i = self.hidden_units.first;
        while i.is_some() {
            let u = i;
            i = self.unit_links[u].next;
            if self.u_cloaked(u) || self.u_requires_detector(u) {
                self.units[u].cloak_counter = 0;
            }
            self.iscript_flingy = Some(FlingyId::Unit(u));
            self.iscript_unit = u;
            self.update_hidden_unit(u);
        }

        let mut i = self.cloaked_units.first;
        while i.is_some() {
            let u = i;
            i = self.cloaked_unit_links[u].next;
            if self.units[u].cloak_counter == 0 {
                self.cloaked_units.remove(&mut self.cloaked_unit_links, u);
                self.cloaked_unit_links[u] = Link::default();
                self.u_unset_status_flag(u, unit_status::PASSIVELY_CLOAKED);
                self.decloak_unit(u);
            } else {
                if !self.u_burrowed(u)
                    && self.units[u].secondary_order_type == Some(OrderId::Cloak)
                    && self.units[u].cloak_counter == 1
                    && self.u_passively_cloaked(u)
                {
                    self.u_unset_status_flag(u, unit_status::PASSIVELY_CLOAKED);
                }
                if !self.u_requires_detector(u) {
                    self.cloak_unit(u);
                }
            }
        }

        if self.update_psionic_matrix {
            self.update_psionic_matrix();
        }

        self.recent_lurker_hit_current_index =
            (self.recent_lurker_hit_current_index + 1) % self.recent_lurker_hits.len();
        let index = self.recent_lurker_hit_current_index;
        self.recent_lurker_hits[index].clear();

        let mut i = self.map_revealer_units.first;
        while i.is_some() {
            let u = i;
            i = self.unit_links[u].next;
            self.iscript_flingy = Some(FlingyId::Unit(u));
            self.iscript_unit = u;
            self.update_unit(u);
        }

        self.iscript_flingy = None;
        self.iscript_unit = UnitId::NONE;
    }

    pub fn unit_max_energy(&self, u: UnitId) -> Fp8 {
        let ut = self.units[u].unit_type;
        if self.ut_hero(ut) {
            return Fp8::integer(250);
        }
        let upg = match self.ut(ut).id {
            UnitTypeId::TerranGhost => Some(UpgradeTypeId::MoebiusReactor),
            UnitTypeId::TerranWraith => Some(UpgradeTypeId::ApolloReactor),
            UnitTypeId::TerranScienceVessel => Some(UpgradeTypeId::TitanReactor),
            UnitTypeId::TerranBattlecruiser => Some(UpgradeTypeId::ColossusReactor),
            UnitTypeId::TerranMedic => Some(UpgradeTypeId::CaduceusReactor),
            UnitTypeId::ZergQueen => Some(UpgradeTypeId::GameteMeiosis),
            UnitTypeId::ZergDefiler => Some(UpgradeTypeId::MetasynapticNode),
            UnitTypeId::ProtossCorsair => Some(UpgradeTypeId::ArgusJewel),
            UnitTypeId::ProtossDarkArchon => Some(UpgradeTypeId::ArgusTalisman),
            UnitTypeId::ProtossHighTemplar => Some(UpgradeTypeId::KhaydarinAmulet),
            UnitTypeId::ProtossArbiter => Some(UpgradeTypeId::KhaydarinCore),
            _ => None,
        };
        if let Some(upg) = upg
            && self.player_has_upgrade(self.units[u].owner, upg)
        {
            Fp8::integer(250)
        } else {
            Fp8::integer(200)
        }
    }

    pub(crate) fn update_unit(&mut self, u: UnitId) {
        self.update_unit_values(u);

        self.execute_main_order(u);
        self.execute_secondary_order(u);

        if self.units[u].subunit.is_some() && !self.ut_turret(self.units[u].unit_type) {
            let subunit = self.units[u].subunit;
            let old_iscript_unit = self.iscript_unit;
            self.iscript_unit = subunit;
            self.update_unit(subunit);
            self.iscript_unit = old_iscript_unit;
        }

        if self.units[u].sprite.is_some() {
            if !self.iscript_execute_sprite(self.units[u].sprite) {
                self.units[u].sprite = SpriteId::NONE;
            }
        }

        if self.units[u].sprite.is_none() && !self.unit_dead(u) {
            panic!("update_unit: unit has null sprite");
        }
    }

    pub fn unit_dead(&self, u: UnitId) -> bool {
        if !self.units[u].ever_created {
            return true;
        }
        self.units[u].order_type == OrderId::Die && self.units[u].order_state == 1
    }

    pub(crate) fn unit_dying(&self, u: UnitId) -> bool {
        if !self.units[u].ever_created {
            return true;
        }
        self.units[u].order_type == OrderId::Die
    }

    pub(crate) fn make_unit_neutral(&mut self, u: UnitId) {
        if self.units[u].secondary_order_type == Some(OrderId::BuildAddon)
            && self.u_grounded_building(u)
            && self.units[u].current_build_unit.is_some()
        {
            let build_unit = self.units[u].current_build_unit;
            if !self.u_completed(build_unit) {
                self.cancel_building_unit(build_unit);
            }
        }
        self.give_unit_to(u, 11);
        if !self.u_hallucination(u) {
            self.set_secondary_order(u, OrderId::Nothing);
        }
    }

    pub(crate) fn set_remove_timer(&mut self, u: UnitId, timer: i32) {
        if self.units[u].remove_timer == 0 || timer < self.units[u].remove_timer {
            self.units[u].remove_timer = timer;
        }
    }

    pub fn default_remove_timer(&self, u: UnitId) -> i32 {
        if self.u_hallucination(u) {
            return 1350;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergBroodling) {
            return 1800;
        }
        0
    }

    pub(crate) fn set_default_remove_timer(&mut self, u: UnitId) {
        let timer = self.default_remove_timer(u);
        self.set_remove_timer(u, timer);
    }

    pub(crate) fn refresh_unit_position(&mut self, u: UnitId) {
        let turret = self.unit_turret(u);
        if turret.is_some() {
            self.units[turret].exact_position = self.units[u].exact_position;
            self.units[turret].position = self.to_xy(self.units[turret].exact_position);
            let turret_sprite = self.units[turret].sprite;
            let turret_position = self.units[turret].position;
            self.move_sprite(turret_sprite, turret_position);
        }
        if self.us_hidden(ThingyRef::Unit(u)) {
            let sprite = self.units[u].sprite;
            self.sprites[sprite].flags &= !sprite_flags::HIDDEN;
            if turret.is_some() {
                let turret_sprite = self.units[turret].sprite;
                self.sprites[turret_sprite].flags &= !sprite_flags::HIDDEN;
            }
            self.hidden_units.remove(&mut self.unit_links, u);
            self.visible_units.bw_insert(&mut self.unit_links, u);
        }
        self.refresh_unit_vision(u);
        self.update_unit_sprite(u);
        self.unit_finder_insert(u);
        if self.u_grounded_building(u) {
            let unit_type = self.units[u].unit_type;
            let position = self.sprites[self.units[u].sprite].position;
            self.set_unit_tiles_occupied(unit_type, position);
        }
        self.check_unit_collision(u);
        if self.u_flying(u) {
            self.increment_repulse_field(u);
        }
        self.reset_movement_state(u);
        if turret.is_some() {
            self.reset_movement_state(turret);
        }
    }

    pub(crate) fn units_share_unions(&self, a: UnitTypeId, b: UnitTypeId) -> bool {
        if self.unit_is(a, UnitTypeId::ProtossInterceptor)
            != self.unit_is(b, UnitTypeId::ProtossInterceptor)
        {
            return false;
        }
        if self.unit_is(a, UnitTypeId::ProtossScarab) != self.unit_is(b, UnitTypeId::ProtossScarab)
        {
            return false;
        }
        if self.unit_is_carrier(a) != self.unit_is_carrier(b) {
            return false;
        }
        if self.unit_is_reaver(a) != self.unit_is_reaver(b) {
            return false;
        }
        if self.unit_is_ghost(a) != self.unit_is_ghost(b) {
            return false;
        }
        if self.ut_resource(a) != self.ut_resource(b) {
            return false;
        }
        if self.unit_is_nydus(a) != self.unit_is_nydus(b) {
            return false;
        }
        if self.unit_is(a, UnitTypeId::ProtossPylon) != self.unit_is(b, UnitTypeId::ProtossPylon) {
            return false;
        }
        if self.unit_is(a, UnitTypeId::TerranNuclearSilo)
            != self.unit_is(b, UnitTypeId::TerranNuclearSilo)
        {
            return false;
        }
        if self.ut_powerup(a) != self.ut_powerup(b) {
            return false;
        }
        if self.unit_is_hatchery(a) != self.unit_is_hatchery(b) {
            return false;
        }
        true
    }

    pub(crate) fn set_unit_owner(&mut self, u: UnitId, owner: i32, increment_score: bool) {
        if self.units[u].owner == owner {
            return;
        }
        let is_morphing = self.unit_is_morphing_building(u);
        if is_morphing {
            self.u_set_status_flag(u, unit_status::COMPLETED);
        }
        self.increment_unit_counts(u, -1);
        if self.u_completed(u) {
            self.add_completed_unit(u, -1, false);
        }
        let old_owner = self.units[u].owner as usize;
        self.player_units[old_owner].remove(&mut self.player_unit_links, u);
        self.units[u].owner = owner;
        self.player_units[owner as usize].push_front(&mut self.player_unit_links, u);
        self.increment_unit_counts(u, 1);
        if self.u_completed(u) {
            self.add_completed_unit(u, 1, increment_score);
        }
        if is_morphing {
            self.u_unset_status_flag(u, unit_status::COMPLETED);
        }

        if self.units[u].order_target.unit.is_some()
            && self.ordert(self.units[u].order_type).targets_enemies
            && !self.unit_target_is_enemy(u, self.units[u].order_target.unit)
        {
            self.units[u].order_target.unit = UnitId::NONE;
        }
        let mut it = self.visible_units.first;
        while it.is_some() {
            let n = self.unit_attacking_unit(it);
            if self.units[n].order_target.unit == u
                && self.ordert(self.units[n].order_type).targets_enemies
                && !self.unit_target_is_enemy(n, u)
            {
                self.units[n].order_target.unit = UnitId::NONE;
            }
            it = self.unit_links[it].next;
        }
        let mut it = self.hidden_units.first;
        while it.is_some() {
            let n = self.unit_attacking_unit(it);
            if self.units[n].order_target.unit == u
                && self.ordert(self.units[n].order_type).targets_enemies
                && !self.unit_target_is_enemy(n, u)
            {
                self.units[n].order_target.unit = UnitId::NONE;
            }
            it = self.unit_links[it].next;
        }
        if self.unit_race(self.units[u].unit_type) == RACE_PROTOSS && self.u_grounded_building(u) {
            self.update_psionic_matrix = true;
        }
        let turret = self.unit_turret(u);
        if turret.is_some() {
            self.set_unit_owner(self.units[u].subunit, owner, increment_score);
        }
        self.update_unit_speed_upgrades(u);
        if self.ut_worker(self.units[u].unit_type)
            && self.units[u].worker_gather_target.is_some()
            && self.unit_is(
                self.units[self.units[u].worker_gather_target].unit_type,
                UnitTypeId::PowerupFlag,
            )
        {
            if owner >= 8 || owner == self.units[self.units[u].worker_gather_target].owner {
                self.drop_carried_items(u);
            }
        }
    }

    pub(crate) fn reinitialize_unit_type(&mut self, u: UnitId, unit_type: UnitTypeId) {
        if self.ut_worker(self.units[u].unit_type) && self.units[u].worker_gather_target.is_some() {
            if self.units[u].worker_is_gathering {
                self.gather_queue_next(u, self.units[u].worker_gather_target);
            } else {
                let gather_target = self.units[u].worker_gather_target;
                self.resource_gather_queue[gather_target.idx()].remove(&mut self.gather_links, u);
                self.units[u].worker_gather_target = UnitId::NONE;
            }
        }
        let position = self.sprites[self.units[u].sprite].position;
        let prev_unit_type = self.units[u].unit_type;
        let prev_hp = self.units[u].hp;
        let prev_order_type = self.units[u].order_type;
        let prev_order_target = self.units[u].order_target;
        let prev_order_state = self.units[u].order_state;
        let prev_sprite_owner = self.sprites[self.units[u].sprite].owner;
        let prev_resources = if self.ut_resource(self.units[u].unit_type) {
            self.units[u].resource_count
        } else {
            0
        };
        let mut prev_larva_spawn_side_values = [0i32; 4];
        let was_hatchery = self.unit_is_hatchery(self.units[u].unit_type);
        if was_hatchery {
            prev_larva_spawn_side_values = self.units[u].hatchery_larva_spawn_side_values;
        }
        self.units[u].previous_unit_type = Some(prev_unit_type);
        self.units[u].previous_hp = std::cmp::max(prev_hp.integer_part(), 1);
        self.units[u].order_type = OrderId::Die;
        self.units[u].order_state = 1;
        self.destroy_sprite(self.units[u].sprite);
        self.units[u].sprite = SpriteId::NONE;
        self.free_unit_path(u);
        if !self.initialize_unit_type(u, unit_type, position, self.units[u].owner) {
            panic!("reinitialize_unit_type: initialize_unit_type failed");
        }
        let prev_max_hp = self.ut(prev_unit_type).hitpoints.integer_part();
        let hp = if prev_max_hp != 0 {
            prev_hp
                .integer_part()
                .wrapping_mul(self.ut(self.units[u].unit_type).hitpoints.integer_part())
                / prev_max_hp
        } else {
            1
        };
        if hp == 0 {
            self.units[u].hp = Fp8(1);
        } else {
            self.units[u].hp = Fp8::integer(hp);
        }
        self.units[u].air_strength = self.get_unit_strength(u, false);
        self.units[u].ground_strength = self.get_unit_strength(u, true);
        let sprite = self.units[u].sprite;
        self.sprites[sprite].owner = prev_sprite_owner;
        self.u_unset_status_flag(u, unit_status::DISABLED);
        self.u_unset_status_flag(u, unit_status::ISCRIPT_NOBRK);
        self.u_set_status_flag_to(
            u,
            unit_status::ORDER_NOT_INTERRUPTIBLE,
            !self.ordert(prev_order_type).can_be_interrupted,
        );
        self.units[u].order_type = prev_order_type;
        self.units[u].order_target = prev_order_target;
        self.units[u].order_state = prev_order_state;
        if self.u_grounded_building(u) && !self.units[u].build_queue.is_empty() {
            self.build_queue_clear_single(u);
        }
        if self.ut_resource(self.units[u].unit_type) {
            self.set_unit_resources(u, prev_resources);
        }
        if was_hatchery && self.unit_is_hatchery(self.units[u].unit_type) {
            self.units[u].hatchery_larva_spawn_side_values = prev_larva_spawn_side_values;
        }
    }

    pub(crate) fn morph_unit(&mut self, u: UnitId, unit_type: UnitTypeId) {
        let visibility = self.sprites[self.units[u].sprite].visibility_flags;
        if !self.us_hidden(ThingyRef::Unit(u)) {
            self.unit_finder_remove(u);
            if self.u_grounded_building(u) {
                let pos = self.sprites[self.units[u].sprite].position;
                self.set_unit_tiles_unoccupied(self.units[u].unit_type, pos);
            }
            if self.u_flying(u) {
                self.decrement_repulse_field(u);
            }
        }
        let mut requires_detector = self.u_requires_detector(u);
        let mut cloaked = self.u_cloaked(u);
        let mut data1 = 0;
        let mut data2 = 0;
        if requires_detector || cloaked {
            let main_image = self.sprites[self.units[u].sprite].main_image;
            data1 = self.images[main_image].modifier_data1;
            data2 = self.images[main_image].modifier_data2;
        }
        self.increment_unit_counts(u, -1);
        if self.u_completed(u) {
            self.add_completed_unit(u, -1, true);
        }
        self.reinitialize_unit_type(u, unit_type);
        self.increment_unit_counts(u, 1);
        if self.u_completed(u) {
            self.add_completed_unit(u, 1, true);
        }
        if requires_detector || cloaked {
            let burrowed = self.u_burrowed(u);
            self.set_sprite_cloak_modifier(
                self.units[u].sprite,
                requires_detector,
                cloaked,
                burrowed,
                data1,
                data2,
            );
        }
        self.set_sprite_visibility(self.units[u].sprite, visibility);
        if self.ut_building(self.units[u].unit_type) && (requires_detector || cloaked) {
            self.set_secondary_order(u, OrderId::Nothing);
            self.u_unset_status_flag(u, unit_status::REQUIRES_DETECTOR);
            self.u_unset_status_flag(u, unit_status::CLOAKED);
        }
        let new_pos = self.restrict_move_target_to_valid_bounds(
            self.units[u].unit_type,
            self.sprites[self.units[u].sprite].position,
        );
        if new_pos != self.sprites[self.units[u].sprite].position {
            self.move_unit(u, new_pos);
        }
        if !self.us_hidden(ThingyRef::Unit(u)) {
            self.unit_finder_insert(u);
            if self.u_grounded_building(u) {
                let pos = self.sprites[self.units[u].sprite].position;
                self.set_unit_tiles_occupied(self.units[u].unit_type, pos);
            }
            self.check_unit_collision(u);
            if self.u_flying(u) {
                self.increment_repulse_field(u);
            }
        }
        if self.units[u].subunit.is_some() {
            if self.ut_turret(unit_type) {
                panic!(
                    "unit type {} has a turret but is also flagged as a turret",
                    self.ut(unit_type).id as u16
                );
            }
            let turret_unit_type = self.ut(unit_type).turret_unit_type.unwrap();
            if !self.ut_turret(turret_unit_type) {
                panic!(
                    "unit type {} was created as a turret but is not flagged as one",
                    self.ut(turret_unit_type).id as u16
                );
            }

            let subunit = self.units[u].subunit;
            requires_detector = self.u_requires_detector(subunit);
            cloaked = self.u_cloaked(subunit);
            let mut data1 = 0;
            let mut data2 = 0;
            if requires_detector || cloaked {
                let main_image = self.sprites[self.units[subunit].sprite].main_image;
                data1 = self.images[main_image].modifier_data1;
                data2 = self.images[main_image].modifier_data2;
            }
            let prev_iscript_unit = self.iscript_unit;
            self.iscript_unit = subunit;
            self.reinitialize_unit_type(subunit, turret_unit_type);
            let subunit_sprite = self.units[subunit].sprite;
            self.sprites[subunit_sprite].flags |= sprite_flags::TURRET;
            if requires_detector || cloaked {
                let burrowed = self.u_burrowed(u);
                self.set_sprite_cloak_modifier(
                    subunit_sprite,
                    requires_detector,
                    cloaked,
                    burrowed,
                    data1,
                    data2,
                );
            }
            let subunit_main_image = self.sprites[subunit_sprite].main_image;
            let offset = self.get_image_lo_offset(
                self.sprites[self.units[u].sprite].main_image,
                2,
                0,
                false,
            );
            self.set_image_offset(subunit_main_image, offset);
            let visibility_flags = self.sprites[self.units[u].sprite].visibility_flags;
            self.set_sprite_visibility(subunit_sprite, visibility_flags);
            self.iscript_unit = prev_iscript_unit;
        }
        self.apply_unit_effects(u);
    }

    pub(crate) fn trigger_give_unit_to(&mut self, u: UnitId, new_owner: i32) -> bool {
        if self.u_hallucination(u) {
            return false;
        }
        if self.unit_is_mineral_field(self.units[u].unit_type) {
            return false;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ResourceVespeneGeyser) {
            return false;
        }
        if self.unit_is_fighter(self.units[u].unit_type) {
            return false;
        }
        if self.ut_addon(self.units[u].unit_type) {
            return false;
        }
        if self.units[u].owner == new_owner {
            return false;
        }
        if self.u_completed(u) && self.unit_is_refinery(self.units[u].unit_type) {
            let mut it = self.player_units[self.units[u].owner as usize].first;
            'walk: while it.is_some() {
                let n = it;
                'body: {
                    if !self.ut_worker(self.units[n].unit_type) {
                        break 'body;
                    }
                    if !self.us_hidden(ThingyRef::Unit(n)) {
                        break 'body;
                    }
                    if self.units[n].order_type != OrderId::HarvestGas {
                        break 'body;
                    }
                    if self.units[n].order_target.unit != u {
                        break 'body;
                    }
                    self.give_unit_to(n, new_owner);
                    break 'walk;
                }
                it = self.player_unit_links[n].next;
            }
        }
        self.give_unit_to(u, new_owner);
        if self.unit_provides_space(u) {
            // loaded_units(u): the C++ range reads each slot lazily, skipping empty ones.
            for i in 0..8 {
                let n = self.get_unit(self.units[u].loaded_units[i]);
                if n.is_some() {
                    self.give_unit_to(n, new_owner);
                }
            }
        }
        if self.unit_is_carrier(self.units[u].unit_type) {
            let mut it = self.carrier_inside_units[u.idx()].first;
            while it.is_some() {
                let n = it;
                self.give_unit_to(n, new_owner);
                it = self.fighter_links[n].next;
            }
            let mut it = self.carrier_outside_units[u.idx()].first;
            while it.is_some() {
                let n = it;
                self.give_unit_to(n, new_owner);
                it = self.fighter_links[n].next;
            }
        } else if self.unit_is_reaver(self.units[u].unit_type) {
            let mut it = self.carrier_inside_units[u.idx()].first;
            while it.is_some() {
                let n = it;
                self.give_unit_to(n, new_owner);
                it = self.fighter_links[n].next;
            }
            let mut it = self.carrier_outside_units[u.idx()].first;
            while it.is_some() {
                let n = it;
                self.give_unit_to(n, new_owner);
                it = self.fighter_links[n].next;
            }
        }
        if self.u_grounded_building(u) {
            if self.units[u].building_addon.is_some() {
                self.give_unit_to(self.units[u].building_addon, new_owner);
            }
            if self.unit_is_building_addon(u) {
                self.give_unit_to(self.units[u].current_build_unit, new_owner);
            }
            if self.unit_is_nydus(self.units[u].unit_type) && self.units[u].nydus_exit.is_some() {
                self.give_unit_to(self.units[u].nydus_exit, new_owner);
            }
        }
        true
    }

    pub(crate) fn give_unit_to(&mut self, u: UnitId, new_owner: i32) {
        let mut any_upgrades_granted = false;
        let grant_tech = |s: &mut Sim, id: TechTypeId| {
            if !s.player_has_researched(new_owner, id) {
                s.tech_researched[new_owner as usize][id as usize] = true;
            }
        };
        let mut grant_upgrade = |s: &mut Sim, id: UpgradeTypeId| {
            let level = s.player_upgrade_level(s.units[u].owner, id);
            if s.player_upgrade_level(new_owner, id) < level {
                any_upgrades_granted = true;
                s.upgrade_levels[new_owner as usize][id as usize] = level;
            }
        };
        match self.ut(self.units[u].unit_type).id {
            UnitTypeId::TerranMarine => {
                grant_upgrade(self, UpgradeTypeId::U238Shells);
                grant_tech(self, TechTypeId::StimPacks);
            }
            UnitTypeId::TerranGhost => {
                grant_upgrade(self, UpgradeTypeId::OcularImplants);
                grant_upgrade(self, UpgradeTypeId::MoebiusReactor);
                grant_tech(self, TechTypeId::Lockdown);
                grant_tech(self, TechTypeId::PersonnelCloaking);
            }
            UnitTypeId::TerranVulture => {
                grant_upgrade(self, UpgradeTypeId::IonThrusters);
                grant_tech(self, TechTypeId::SpiderMines);
            }
            UnitTypeId::TerranGoliath => {
                grant_upgrade(self, UpgradeTypeId::CharonBoosters);
            }
            UnitTypeId::TerranSiegeTankTankMode => {
                grant_tech(self, TechTypeId::TankSiegeMode);
            }
            UnitTypeId::TerranWraith => {
                grant_upgrade(self, UpgradeTypeId::ApolloReactor);
                grant_tech(self, TechTypeId::CloakingField);
            }
            UnitTypeId::TerranScienceVessel => {
                grant_upgrade(self, UpgradeTypeId::TitanReactor);
                grant_tech(self, TechTypeId::DefensiveMatrix);
                grant_tech(self, TechTypeId::Irradiate);
                grant_tech(self, TechTypeId::EMPShockwave);
            }
            UnitTypeId::TerranBattlecruiser => {
                grant_upgrade(self, UpgradeTypeId::ColossusReactor);
                grant_tech(self, TechTypeId::YamatoGun);
            }
            UnitTypeId::TerranSiegeTankSiegeMode => {
                grant_tech(self, TechTypeId::TankSiegeMode);
            }
            UnitTypeId::TerranFirebat => {
                grant_tech(self, TechTypeId::StimPacks);
            }
            UnitTypeId::TerranMedic => {
                grant_upgrade(self, UpgradeTypeId::CaduceusReactor);
                grant_tech(self, TechTypeId::Healing);
                grant_tech(self, TechTypeId::Restoration);
                grant_tech(self, TechTypeId::OpticalFlare);
            }
            UnitTypeId::ZergZergling => {
                grant_upgrade(self, UpgradeTypeId::MetabolicBoost);
                grant_upgrade(self, UpgradeTypeId::AdrenalGlands);
                grant_tech(self, TechTypeId::Burrowing);
            }
            UnitTypeId::ZergHydralisk => {
                grant_upgrade(self, UpgradeTypeId::MuscularAugments);
                grant_upgrade(self, UpgradeTypeId::GroovedSpines);
                grant_tech(self, TechTypeId::Burrowing);
                grant_tech(self, TechTypeId::LurkerAspect);
            }
            UnitTypeId::ZergUltralisk => {
                grant_upgrade(self, UpgradeTypeId::AnabolicSynthesis);
                grant_upgrade(self, UpgradeTypeId::ChitinousPlating);
            }
            UnitTypeId::ZergDrone => {
                grant_tech(self, TechTypeId::Burrowing);
            }
            UnitTypeId::ZergOverlord => {
                grant_upgrade(self, UpgradeTypeId::VentralSacs);
                grant_upgrade(self, UpgradeTypeId::Antennae);
                grant_upgrade(self, UpgradeTypeId::PneumatizedCarapace);
            }
            UnitTypeId::ZergQueen => {
                grant_upgrade(self, UpgradeTypeId::GameteMeiosis);
                grant_tech(self, TechTypeId::Infestation);
                grant_tech(self, TechTypeId::Parasite);
                grant_tech(self, TechTypeId::SpawnBroodlings);
                grant_tech(self, TechTypeId::Ensnare);
            }
            UnitTypeId::ZergDefiler => {
                grant_upgrade(self, UpgradeTypeId::MetasynapticNode);
                grant_tech(self, TechTypeId::Burrowing);
                grant_tech(self, TechTypeId::DarkSwarm);
                grant_tech(self, TechTypeId::Plague);
                grant_tech(self, TechTypeId::Consume);
            }
            UnitTypeId::ZergInfestedTerran => {
                grant_tech(self, TechTypeId::Burrowing);
            }
            UnitTypeId::ProtossCorsair => {
                grant_upgrade(self, UpgradeTypeId::ArgusJewel);
                grant_tech(self, TechTypeId::DisruptionWeb);
            }
            UnitTypeId::ProtossDarkTemplar => {
                grant_tech(self, TechTypeId::DarkArchonMeld);
            }
            UnitTypeId::ProtossDarkArchon => {
                grant_upgrade(self, UpgradeTypeId::ArgusTalisman);
                grant_tech(self, TechTypeId::MindControl);
                grant_tech(self, TechTypeId::Feedback);
                grant_tech(self, TechTypeId::Maelstrom);
            }
            UnitTypeId::ProtossZealot => {
                grant_upgrade(self, UpgradeTypeId::LegEnhancements);
            }
            UnitTypeId::ProtossDragoon => {
                grant_upgrade(self, UpgradeTypeId::SingularityCharge);
            }
            UnitTypeId::ProtossHighTemplar => {
                grant_upgrade(self, UpgradeTypeId::KhaydarinAmulet);
                grant_tech(self, TechTypeId::ArchonWarp);
                grant_tech(self, TechTypeId::PsionicStorm);
                grant_tech(self, TechTypeId::Hallucination);
            }
            UnitTypeId::ProtossShuttle => {
                grant_upgrade(self, UpgradeTypeId::GraviticDrive);
            }
            UnitTypeId::ProtossScout => {
                grant_upgrade(self, UpgradeTypeId::ApialSensors);
                grant_upgrade(self, UpgradeTypeId::GraviticThrusters);
            }
            UnitTypeId::ProtossArbiter => {
                grant_upgrade(self, UpgradeTypeId::KhaydarinCore);
                grant_tech(self, TechTypeId::Recall);
                grant_tech(self, TechTypeId::StasisField);
            }
            UnitTypeId::ProtossCarrier => {
                grant_upgrade(self, UpgradeTypeId::CarrierCapacity);
            }
            UnitTypeId::ProtossReaver => {
                grant_upgrade(self, UpgradeTypeId::ScarabDamage);
                grant_upgrade(self, UpgradeTypeId::ReaverCapacity);
            }
            UnitTypeId::ProtossObserver => {
                grant_upgrade(self, UpgradeTypeId::SensorArray);
                grant_upgrade(self, UpgradeTypeId::GraviticBoosters);
            }
            UnitTypeId::ZergLurker => {
                grant_tech(self, TechTypeId::LurkerAspect);
            }
            _ => {}
        }
        self.on_unit_deselect(u);
        if self.u_grounded_building(u) {
            if !self.units[u].build_queue.is_empty()
                && self.ut(self.units[u].build_queue[0]).id <= UnitTypeId::SpellDisruptionWeb
            {
                self.cancel_build_queue(u);
                self.sprite_run_anim(self.units[u].sprite, Anim::WorkingToIdle);
            }
            if self.unit_is_researching(u) {
                self.cancel_research(u, false);
            }
            if self.unit_is_upgrading(u) {
                self.cancel_upgrade(u, false);
            }
        }
        if self.unit_is_reaver(self.units[u].unit_type)
            || self.unit_is_carrier(self.units[u].unit_type)
        {
            self.cancel_build_queue(u);
            self.units[u].current_build_unit = UnitId::NONE;
            self.units[u].secondary_order_state = 0;
        }
        self.set_unit_owner(u, new_owner, true);
        if new_owner < 8 {
            self.set_sprite_owner(u, new_owner);
        }
        if any_upgrades_granted {
            self.apply_upgrades_to_player_units(new_owner);
        }
        let mut idle = self.u_completed(u);
        if self.u_loaded(u) {
            idle = false;
        } else if self.u_grounded_building(u)
            && self.units[u].secondary_order_type == Some(OrderId::BuildAddon)
            && self.units[u].current_build_unit.is_some()
            && !self.u_completed(self.units[u].current_build_unit)
        {
            idle = false;
        } else if self.ut_powerup(self.units[u].unit_type) {
            idle = false;
        } else if self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossInterceptor) {
            idle = false;
        } else if self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossScarab) {
            idle = false;
        } else if self.unit_is(self.units[u].unit_type, UnitTypeId::TerranNuclearMissile) {
            idle = false;
        }
        if idle {
            if self.players[new_owner as usize].controller == CONTROLLER_RESCUE_PASSIVE {
                self.set_unit_order(u, OrderId::RescuePassive);
            } else if self.players[new_owner as usize].controller == CONTROLLER_NEUTRAL {
                self.set_unit_order(u, OrderId::Neutral);
            } else {
                let human_ai_idle = self.ut(self.units[u].unit_type).human_ai_idle;
                self.set_unit_order(u, human_ai_idle);
            }
        }
    }

    pub(crate) fn increment_unit_counts(&mut self, u: UnitId, count: i32) {
        if self.u_hallucination(u) {
            return;
        }
        let ut = self.units[u].unit_type;
        if self.ut_turret(ut) {
            return;
        }

        let owner = self.units[u].owner as usize;
        let id = ut as usize;
        self.unit_counts[owner][id] += count;
        let mut supply_required = self.ut(ut).supply_required;
        let race = self.unit_race(ut);
        if race == RACE_ZERG {
            if self.unit_is_egg(ut) {
                if !self.units[u].build_queue.is_empty() {
                    let queued = self.units[u].build_queue[0];
                    supply_required = self.ut(queued).supply_required;
                    if self.ut_two_units_in_one_egg(queued) {
                        supply_required = Fp1(supply_required.0.wrapping_mul(2));
                    }
                }
            } else {
                if self.ut_two_units_in_one_egg(ut) && !self.u_completed(u) {
                    supply_required = Fp1(supply_required.0.wrapping_mul(2));
                }
            }
            self.supply_used[owner][0] =
                self.supply_used[owner][0] + Fp1(supply_required.0.wrapping_mul(count));
        } else if race == RACE_TERRAN {
            self.supply_used[owner][1] =
                self.supply_used[owner][1] + Fp1(supply_required.0.wrapping_mul(count));
        } else if race == RACE_PROTOSS {
            self.supply_used[owner][2] =
                self.supply_used[owner][2] + Fp1(supply_required.0.wrapping_mul(count));
        }
        let group = self.ut(ut).group_flags;
        if group & group_flags::FACTORY != 0 {
            self.factory_counts[owner] += count;
        }
        if group & group_flags::MEN != 0 {
            self.non_building_counts[owner] += count;
        } else if group & group_flags::BUILDING != 0 {
            self.building_counts[owner] += count;
        } else if self.unit_is_egg(ut) {
            self.non_building_counts[owner] += count;
        }
        if self.unit_counts[owner][id] < 0 {
            self.unit_counts[owner][id] = 0;
        }
    }

    pub(crate) fn set_unit_tiles_occupied(&mut self, ut: UnitTypeId, position: Xy) {
        let placement_size = self.ut(ut).placement_size;
        let size = Xy::new(
            (placement_size.x as u32 / 32) as i32,
            (placement_size.y as u32 / 32) as i32,
        );
        let pos = Xy::new(
            (position.x as u32 / 32) as i32,
            (position.y as u32 / 32) as i32,
        );
        self.tiles_flags_or(
            (pos.x - size.x / 2) as usize,
            (pos.y - size.y / 2) as usize,
            size.x as usize,
            size.y as usize,
            tile_flags::OCCUPIED as i32,
        );
    }

    pub(crate) fn set_unit_tiles_unoccupied(&mut self, ut: UnitTypeId, position: Xy) {
        let placement_size = self.ut(ut).placement_size;
        let size = Xy::new(
            (placement_size.x as u32 / 32) as i32,
            (placement_size.y as u32 / 32) as i32,
        );
        let pos = Xy::new(
            (position.x as u32 / 32) as i32,
            (position.y as u32 / 32) as i32,
        );
        self.tiles_flags_and(
            (pos.x - size.x / 2) as usize,
            (pos.y - size.y / 2) as usize,
            size.x as usize,
            size.y as usize,
            !(tile_flags::OCCUPIED as i32),
        );
    }

    pub(crate) fn initialize_unit_type(
        &mut self,
        u: UnitId,
        unit_type: UnitTypeId,
        pos: Xy,
        owner: i32,
    ) -> bool {
        let prev_iscript_unit = self.iscript_unit;
        self.iscript_unit = u;
        let flingy = self.ut(unit_type).flingy;
        if !self.initialize_flingy(FlingyId::Unit(u), flingy, pos, owner, Direction(0)) {
            self.iscript_unit = prev_iscript_unit;
            return false;
        }

        self.units[u].owner = owner;
        self.units[u].order_type = OrderId::Fatal;
        self.units[u].order_state = 0;
        self.units[u].order_signal = 0;
        self.units[u].order_unit_type = None;
        self.units[u].main_order_timer = 0;
        self.units[u].ground_weapon_cooldown = 0;
        self.units[u].air_weapon_cooldown = 0;
        self.units[u].spell_cooldown = 0;
        self.units[u].order_target = Target::default();
        self.units[u].unit_type = unit_type;
        self.units[u].carrying_flags = 0;
        self.units[u].secondary_order_timer = 0;

        if !self.iscript_execute_sprite(self.units[u].sprite) {
            self.units[u].sprite = SpriteId::NONE;
            self.iscript_unit = prev_iscript_unit;
            return false;
        }
        self.units[u].last_attacking_player = 8;
        self.units[u].shield_points = Fp8::integer(self.ut(unit_type).shield_points);
        if self.unit_is(unit_type, UnitTypeId::ProtossShieldBattery) {
            self.units[u].energy = Fp8::integer(100);
        } else {
            self.units[u].energy = self.unit_max_energy(u).div_int(4);
        }

        let sprite = self.units[u].sprite;
        self.sprites[sprite].elevation_level = self.ut(unit_type).elevation_level;
        self.u_set_status_flag_to(
            u,
            unit_status::GROUNDED_BUILDING,
            self.ut_building(unit_type),
        );
        self.u_set_status_flag_to(u, unit_status::FLYING, self.ut_flyer(unit_type));
        self.u_set_status_flag_to(u, unit_status::CAN_TURN, self.ut_can_turn(unit_type));
        self.u_set_status_flag_to(u, unit_status::CAN_MOVE, self.ut_can_move(unit_type));
        self.u_set_status_flag_to(u, unit_status::GROUND_UNIT, !self.ut_flyer(unit_type));
        if self.ut(unit_type).elevation_level < 12 {
            self.units[u].pathing_flags |= 1;
        } else {
            self.units[u].pathing_flags &= !1;
        }
        self.units[u].building_addon = UnitId::NONE;
        self.units[u].building_addon_build_type = None;
        self.units[u].building_upgrade_research_time = 0;
        self.units[u].building_researching_type = None;
        self.units[u].building_upgrading_type = None;
        self.units[u].building_larva_timer = 0;
        self.units[u].building_is_landing = false;
        self.units[u].building_creep_timer = 0;
        self.units[u].building_upgrading_level = 0;
        let mut building_union_used = false;
        if self.ut_resource(unit_type) {
            if building_union_used {
                panic!("building union already used");
            }
            building_union_used = true;
            self.units[u].resource_count = 0;
            self.units[u].resource_iscript = Anim::Init;
            self.units[u].resource_is_being_gathered = false;
            self.resource_gather_queue[u.idx()].clear();
        } else if self.unit_is_mineral_field(unit_type) {
            panic!("mineral field is not a resource");
        }
        if self.unit_is(unit_type, UnitTypeId::TerranNuclearSilo) {
            if building_union_used {
                panic!("building union already used");
            }
            building_union_used = true;
            self.units[u].silo_nuke = UnitId::NONE;
            self.units[u].silo_ready = false;
        }
        if self.unit_is_hatchery(unit_type) {
            if building_union_used {
                panic!("building union already used");
            }
            building_union_used = true;
            self.units[u].hatchery_larva_spawn_side_values = [0; 4];
        }
        if self.unit_is_nydus(unit_type) {
            if building_union_used {
                panic!("building union already used");
            }
            building_union_used = true;
            self.units[u].nydus_exit = UnitId::NONE;
        }
        if self.unit_is(unit_type, UnitTypeId::ProtossPylon) {
            if building_union_used {
                panic!("building union already used");
            }
            self.psionic_matrix_links[u] = Link::default();
            self.units[u].pylon_psi_field_sprite = SpriteId::NONE;
        }
        let mut unit_union_used = false;
        if self.unit_is_ghost(unit_type) {
            if unit_union_used {
                panic!("unit union already used");
            }
            unit_union_used = true;
            self.units[u].ghost_nuke_dot = ThingyId::NONE;
        }
        if self.unit_is_vulture(unit_type) {
            if unit_union_used {
                panic!("unit union already used");
            }
            unit_union_used = true;
            self.units[u].vulture_spider_mine_count = 0;
        }
        if self.unit_is_carrier(unit_type) {
            if unit_union_used {
                panic!("unit union already used");
            }
            unit_union_used = true;
            self.carrier_inside_units[u.idx()].clear();
            self.carrier_outside_units[u.idx()].clear();
            self.units[u].carrier_inside_count = 0;
            self.units[u].carrier_outside_count = 0;
        }
        if self.unit_is_reaver(unit_type) {
            if unit_union_used {
                panic!("unit union already used");
            }
            unit_union_used = true;
            self.carrier_inside_units[u.idx()].clear();
            self.carrier_outside_units[u.idx()].clear();
            self.units[u].carrier_inside_count = 0;
            self.units[u].carrier_outside_count = 0;
        }
        if self.unit_is_fighter(unit_type) {
            if unit_union_used {
                panic!("unit union already used");
            }
            self.units[u].fighter_parent = UnitId::NONE;
            self.fighter_links[u] = Link::default();
            self.units[u].fighter_is_outside = false;
        }

        if self.ut_worker(unit_type) {
            self.units[u].worker_powerup = UnitId::NONE;
            self.units[u].worker_target_resource_position = Xy::default();
            self.units[u].worker_target_resource_unit = UnitId::NONE;
            self.units[u].worker_repair_timer = 0;
            self.units[u].worker_is_gathering = false;
            self.units[u].worker_resources_carried = 0;
            self.units[u].worker_gather_target = UnitId::NONE;
        }

        self.units[u].path = PathId::NONE;
        // 0 is MovementState::Init, the first value of the original's enum.
        self.units[u].movement_state = MovementState::Init;
        self.units[u].move_target_timer = 0;
        self.u_set_status_flag_to(u, unit_status::INVINCIBLE, self.ut_invincible(unit_type));

        self.units[u].damage_overlay_state = self.damage_overlay_states(u);

        let build_time = self.ut(unit_type).build_time;
        if build_time == 0 {
            self.units[u].remaining_build_time = 1;
            self.units[u].hp_construction_rate = Fp8(1);
        } else {
            self.units[u].remaining_build_time = build_time;
            let hitpoints = self.ut(unit_type).hitpoints;
            self.units[u].hp_construction_rate =
                (hitpoints - hitpoints.div_int(10) + Fp8(build_time) - Fp8(1)).div_int(build_time);
            if self.units[u].hp_construction_rate == Fp8(0) {
                self.units[u].hp_construction_rate = Fp8(1);
            }
        }
        if self.ut(unit_type).has_shield && self.u_grounded_building(u) {
            let max_shields = Fp8::integer(self.ut(unit_type).shield_points);
            self.units[u].shield_points = max_shields.div_int(10);
            if build_time == 0 {
                self.units[u].shield_construction_rate = Fp8::integer(1);
            } else {
                self.units[u].shield_construction_rate =
                    (max_shields - self.units[u].shield_points).div_int(build_time);
                if self.units[u].shield_construction_rate == Fp8(0) {
                    self.units[u].shield_construction_rate = Fp8::integer(1);
                }
            }
        }
        self.update_unit_speed_upgrades(u);
        self.update_unit_speed(u);

        self.iscript_unit = prev_iscript_unit;
        true
    }

    pub(crate) fn destroy_unit_impl(&mut self, u: UnitId) {
        let ut = self.units[u].unit_type;
        if self.unit_is_carrier(ut) {
            self.kill_interceptors(u);
        } else if self.unit_is_reaver(ut) {
            let mut it = self.carrier_inside_units[u.idx()].first;
            while it.is_some() {
                let n = it;
                it = self.fighter_links[n].next;
                self.kill_unit(n);
            }
            let mut it = self.carrier_outside_units[u.idx()].first;
            while it.is_some() {
                let n = it;
                it = self.fighter_links[n].next;
                self.units[n].fighter_parent = UnitId::NONE;
                self.carrier_outside_units[u.idx()].remove(&mut self.fighter_links, n);
                self.units[u].carrier_outside_count =
                    self.units[u].carrier_outside_count.wrapping_sub(1);
                self.fighter_links[n] = Link::default();
            }
        } else if self.unit_is_ghost(ut) {
            let nuke_dot = self.units[u].ghost_nuke_dot;
            if nuke_dot.is_some() {
                let sprite = self.thingies[nuke_dot].sprite;
                self.sprite_run_anim(sprite, Anim::Death);
                self.units[u].ghost_nuke_dot = ThingyId::NONE;
            }
        } else if self.ut_resource(ut) {
            self.units[u].resource_is_being_gathered = false;
            while !self.resource_gather_queue[u.idx()].is_empty() {
                let gatherer = self.resource_gather_queue[u.idx()].first;
                self.units[gatherer].worker_gather_target = UnitId::NONE;
                self.resource_gather_queue[u.idx()].pop_front(&mut self.gather_links);
            }
        } else {
            if ut == UnitTypeId::ProtossInterceptor || ut == UnitTypeId::ProtossScarab {
                if self.u_completed(u) {
                    let parent = self.units[u].fighter_parent;
                    if parent.is_some() {
                        let parent_ut = self.units[parent].unit_type;
                        if self.units[u].fighter_is_outside {
                            if self.unit_is(parent_ut, UnitTypeId::ProtossCarrier) {
                                self.carrier_outside_units[parent.idx()]
                                    .remove(&mut self.fighter_links, u);
                                self.units[parent].carrier_outside_count =
                                    self.units[parent].carrier_outside_count.wrapping_sub(1);
                            } else if self.unit_is(parent_ut, UnitTypeId::ProtossReaver) {
                                self.carrier_outside_units[parent.idx()]
                                    .remove(&mut self.fighter_links, u);
                                self.units[parent].carrier_outside_count =
                                    self.units[parent].carrier_outside_count.wrapping_sub(1);
                            }
                        } else {
                            if self.unit_is(parent_ut, UnitTypeId::ProtossCarrier) {
                                self.carrier_inside_units[parent.idx()]
                                    .remove(&mut self.fighter_links, u);
                                self.units[parent].carrier_inside_count =
                                    self.units[parent].carrier_inside_count.wrapping_sub(1);
                            } else if self.unit_is(parent_ut, UnitTypeId::ProtossReaver) {
                                self.carrier_inside_units[parent.idx()]
                                    .remove(&mut self.fighter_links, u);
                                self.units[parent].carrier_inside_count =
                                    self.units[parent].carrier_inside_count.wrapping_sub(1);
                            }
                        }
                    }
                    self.units[u].fighter_parent = UnitId::NONE;
                    self.fighter_links[u] = Link::default();
                }
            } else if ut == UnitTypeId::TerranNuclearSilo {
                let nuke = self.units[u].silo_nuke;
                if nuke.is_some() {
                    self.kill_unit(nuke);
                    self.units[u].silo_nuke = UnitId::NONE;
                }
            } else if ut == UnitTypeId::TerranNuclearMissile {
                let connected = self.units[u].connected_unit;
                if connected.is_some()
                    && self.unit_is(
                        self.units[connected].unit_type,
                        UnitTypeId::TerranNuclearSilo,
                    )
                {
                    self.units[connected].silo_nuke = UnitId::NONE;
                    self.units[connected].silo_ready = false;
                    self.units[u].connected_unit = UnitId::NONE;
                }
            } else if ut == UnitTypeId::ProtossPylon {
                // The original tests whether the link is set; a set link means the unit is in the list.
                if self
                    .psionic_matrix_units
                    .to_vec(&self.psionic_matrix_links)
                    .contains(&u)
                {
                    self.psionic_matrix_units
                        .remove(&mut self.psionic_matrix_links, u);
                    self.psionic_matrix_links[u] = Link::default();
                }
                self.update_psionic_matrix = true;
                let psi_field_sprite = self.units[u].pylon_psi_field_sprite;
                if psi_field_sprite.is_some() {
                    self.destroy_sprite(psi_field_sprite);
                    self.units[u].pylon_psi_field_sprite = SpriteId::NONE;
                }
            } else if ut == UnitTypeId::ZergNydusCanal {
                let exit = self.units[u].nydus_exit;
                if exit.is_some() {
                    self.units[u].nydus_exit = UnitId::NONE;
                    self.units[exit].nydus_exit = UnitId::NONE;
                    self.kill_unit(exit);
                }
            }
        }
        if self.u_loaded(u) {
            self.unit_unload_impl(u, true);
        }
        // The original's filtered range reads the array lazily, so the body's changes to it count.
        for i in 0..8 {
            let n = self.get_unit(self.units[u].loaded_units[i]);
            if n.is_none() {
                continue;
            }
            if self.unit_is(self.units[u].unit_type, UnitTypeId::TerranBunker) {
                if !self.unit_unload(n) {
                    self.kill_unit(n);
                }
            } else {
                self.kill_unit(n);
            }
        }
        self.units[u].loaded_units = [UnitRef::default(); 8];
        let mut it = self.visible_units.first;
        while it.is_some() {
            let n = it;
            self.remove_unit_target_references(n, u);
            it = self.unit_links[n].next;
        }
        let mut it = self.hidden_units.first;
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
        if self.ut_worker(self.units[u].unit_type) {
            let gather_target = self.units[u].worker_gather_target;
            if gather_target.is_some() {
                if self.units[u].worker_is_gathering {
                    self.gather_queue_next(u, gather_target);
                } else {
                    self.resource_gather_queue[gather_target.idx()]
                        .remove(&mut self.gather_links, u);
                    self.units[u].worker_gather_target = UnitId::NONE;
                }
            }
        }
        if self.ut_turret(self.units[u].unit_type) {
            self.increment_unit_counts(u, -1);
            self.units[u].subunit = UnitId::NONE;
            let owner = self.units[u].owner as usize;
            self.player_units[owner].remove(&mut self.player_unit_links, u);
            self.dead_units.bw_insert(&mut self.unit_links, u);
        } else {
            let tid = self.units[u].unit_type;
            if tid == UnitTypeId::TerranRefinery
                || tid == UnitTypeId::ZergExtractor
                || tid == UnitTypeId::ProtossAssimilator
            {
                if tid == UnitTypeId::ZergExtractor {
                    let position = self.sprites[self.units[u].sprite].position;
                    self.remove_extractor_creep(tid, position, true);
                }
                if self.u_completed(u) {
                    self.add_completed_unit(u, -1, false);
                }
                self.u_unset_status_flag(u, unit_status::COMPLETED);
                self.morph_unit(u, UnitTypeId::ResourceVespeneGeyser);
                self.units[u].order_type = self.ut(self.units[u].unit_type).human_ai_idle;
                self.units[u].order_target = Target::default();
                self.units[u].order_state = 0;
                self.units[u].order_unit_type = None;
                self.units[u].hp = self.ut(self.units[u].unit_type).hitpoints;
                self.set_unit_owner(u, 11, false);
                self.set_sprite_owner(u, 11);
                self.u_set_status_flag(u, unit_status::COMPLETED);
                self.add_completed_unit(u, 1, true);
            } else {
                self.stop_unit(u);
                if !self.us_hidden(ThingyRef::Unit(u)) {
                    self.unit_finder_remove(u);
                    if self.u_grounded_building(u) {
                        let position = self.sprites[self.units[u].sprite].position;
                        self.set_unit_tiles_unoccupied(self.units[u].unit_type, position);
                    }
                    if self.u_flying(u) {
                        self.decrement_repulse_field(u);
                    }
                }
                if !self.ut_building(self.units[u].unit_type) {
                    if self.units[u].cloak_counter != 0 {
                        self.units[u].cloak_counter = 0;
                    }
                    // The original tests whether the link is set; a set link means the unit is in the list.
                    if self
                        .cloaked_units
                        .to_vec(&self.cloaked_unit_links)
                        .contains(&u)
                    {
                        self.cloaked_units.remove(&mut self.cloaked_unit_links, u);
                        self.cloaked_unit_links[u] = Link::default();
                    }
                    if self.u_passively_cloaked(u) {
                        self.u_unset_status_flag(u, unit_status::PASSIVELY_CLOAKED);
                    }
                }
                if self.u_grounded_building(u) {
                    if self.units[u].secondary_order_type == Some(OrderId::BuildAddon) {
                        let current_build_unit = self.units[u].current_build_unit;
                        if current_build_unit.is_some() && !self.u_completed(current_build_unit) {
                            self.cancel_building_unit(current_build_unit);
                        }
                    }
                    if self.units[u].building_addon.is_some() {
                        self.building_abandon_addon(u);
                    }
                    if self.units[u].building_researching_type.is_some() {
                        self.cancel_research(u, true);
                    }
                    if self.units[u].building_upgrading_type.is_some() {
                        self.cancel_upgrade(u, true);
                    }
                    if self.unit_race(self.units[u].unit_type) == RACE_ZERG {
                        if self.unit_is_morphing_building(u) {
                            self.u_set_status_flag(u, unit_status::COMPLETED);
                        }
                        if !self.remove_unit_creep_provider(u) {
                            self.u_set_status_flag(u, unit_status::FLAG_4000);
                        }
                    }
                    if !self.units[u].build_queue.is_empty() {
                        self.cancel_build_queue(u);
                    }
                }
                if self.ut_flying_building(self.units[u].unit_type)
                    && self.units[u].building_is_landing
                {
                    let target_pos = self.units[u].order_target.pos;
                    self.set_unit_tiles_unoccupied(self.units[u].unit_type, target_pos);
                }
                let path = self.units[u].path;
                if path.is_some() {
                    self.free_path(path);
                    self.units[u].path = PathId::NONE;
                }
                let current_build_unit = self.units[u].current_build_unit;
                if current_build_unit.is_some() {
                    let secondary = self.units[u].secondary_order_type;
                    if secondary == Some(OrderId::Train) || secondary == Some(OrderId::TrainFighter)
                    {
                        self.kill_unit(current_build_unit);
                    }
                }
                self.set_secondary_order(u, OrderId::Nothing);
                self.drop_carried_items(u);
                self.on_unit_deselect(u);
                self.increment_unit_counts(u, -1);
                if self.u_completed(u) {
                    self.add_completed_unit(u, -1, false);
                }
                let owner = self.units[u].owner as usize;
                self.player_units[owner].remove(&mut self.player_unit_links, u);
                if self.unit_is_map_revealer(self.units[u].unit_type) {
                    self.map_revealer_units.remove(&mut self.unit_links, u);
                } else if self.us_hidden(ThingyRef::Unit(u)) {
                    self.hidden_units.remove(&mut self.unit_links, u);
                } else {
                    self.visible_units.remove(&mut self.unit_links, u);
                }
                self.dead_units.bw_insert(&mut self.unit_links, u);
            }
        }
    }

    pub(crate) fn destroy_unit(&mut self, u: UnitId) {
        let turret = self.unit_turret(u);
        if turret.is_some() {
            self.destroy_unit(turret);
            self.units[u].subunit = UnitId::NONE;
        }
        self.destroy_unit_impl(u);
        self.units[u].order_type = OrderId::Die;
        self.units[u].order_state = 1;
        self.destroy_sprite(self.units[u].sprite);
        self.units[u].sprite = SpriteId::NONE;
    }

    pub(crate) fn initialize_unit(
        &mut self,
        u: UnitId,
        unit_type: UnitTypeId,
        pos: Xy,
        owner: i32,
    ) -> bool {
        self.unit_order_queue[u.idx()].clear();

        self.units[u].auto_target_unit = UnitId::NONE;
        self.units[u].connected_unit = UnitId::NONE;

        self.units[u].order_queue_count = 0;
        self.units[u].order_process_timer = 0;
        self.units[u].unknown_0x086 = 0;
        self.units[u].attack_notify_timer = 0;
        self.units[u].previous_unit_type = None;
        self.units[u].last_event_timer = 0;
        self.units[u].last_event_color = 0;
        self.units[u].rank_increase = 0;
        self.units[u].kill_count = 0;

        self.units[u].remove_timer = 0;
        self.units[u].defensive_matrix_hp = Fp8(0);
        self.units[u].defensive_matrix_timer = 0;
        self.units[u].stim_timer = 0;
        self.units[u].ensnare_timer = 0;
        self.units[u].lockdown_timer = 0;
        self.units[u].irradiate_timer = 0;
        self.units[u].stasis_timer = 0;
        self.units[u].plague_timer = 0;
        self.units[u].storm_timer = 0;
        self.units[u].irradiated_by = UnitId::NONE;
        self.units[u].irradiate_owner = 0;
        self.units[u].parasite_flags = 0;
        self.units[u].cycle_counter = 0;
        self.units[u].blinded_by = 0;
        self.units[u].maelstrom_timer = 0;
        self.units[u].acid_spore_count = 0;
        self.units[u].acid_spore_time = [0; 9];
        self.units[u].status_flags = 0;
        self.units[u].user_action_flags = 0;
        self.units[u].pathing_flags = 0;
        self.units[u].previous_hp = 1;

        self.units[u].building_rally = Target::default();

        if !self.initialize_unit_type(u, unit_type, pos, owner) {
            return false;
        }

        self.units[u].build_queue.clear();
        self.units[u].build_queue_limbo.clear();
        self.units[u].unit_id_generation = self.units[u].unit_id_generation.wrapping_add(1);
        self.units[u].wireframe_randomizer = self.lcg_rand(15) & 0xff;
        let ut = self.units[u].unit_type;
        if self.ut_turret(ut) {
            self.units[u].hp = Fp8(1);
        } else {
            self.units[u].hp = self.ut(ut).hitpoints.div_int(10);
        }
        if self.u_grounded_building(u) {
            self.units[u].order_type = self.ut(ut).human_ai_idle;
        } else {
            self.units[u].order_type = OrderId::Nothing;
        }
        self.set_secondary_order(u, OrderId::Nothing);
        self.units[u].unit_finder_bounding_box = Rect {
            from: Xy::new(-1, -1),
            to: Xy::new(-1, -1),
        };
        self.player_units[owner as usize].push_front(&mut self.player_unit_links, u);
        self.increment_unit_counts(u, 1);

        if self.u_grounded_building(u) {
            self.unit_finder_insert(u);
            let position = self.sprites[self.units[u].sprite].position;
            self.set_unit_tiles_occupied(ut, position);
            self.check_unit_collision(u);
            if self.u_flying(u) {
                self.increment_repulse_field(u);
            }
            self.set_construction_graphic(u, true);
            self.set_sprite_visibility(self.units[u].sprite, 0);
        } else {
            let sprite = self.units[u].sprite;
            self.sprites[sprite].flags |= sprite_flags::HIDDEN;
            self.set_sprite_visibility(sprite, 0);
        }
        self.units[u].detected_flags = 0xffffffff;
        if self.ut_turret(ut) {
            let sprite = self.units[u].sprite;
            self.sprites[sprite].flags |= sprite_flags::TURRET;
        } else {
            if !self.us_hidden(ThingyRef::Unit(u)) {
                self.refresh_unit_vision(u);
            }
        }

        if self.unit_is_vulture(ut) {
            self.units[u].vulture_spider_mine_count = 3;
        }

        true
    }

    pub(crate) fn create_unit(&mut self, unit_type: UnitTypeId, pos: Xy, owner: i32) -> UnitId {
        self.lcg_rand(14);
        let get_new = |this: &mut Sim, unit_type: UnitTypeId| -> UnitId {
            let u = this.units_pool.top(&mut this.unit_links);
            if u.is_none() {
                this.last_error = 61;
                return UnitId::NONE;
            }
            if !this.unit_type_is_in_map_bounds(unit_type, pos) {
                this.last_error = 0;
                return UnitId::NONE;
            }
            if !this.initialize_unit(u, unit_type, pos, owner) {
                this.last_error = 62;
                return UnitId::NONE;
            }
            this.units_pool.pop(&mut this.unit_links);
            this.units[u].ever_created = true;
            u
        };
        let u = get_new(self, unit_type);
        if u.is_none() {
            return UnitId::NONE;
        }
        if self.u_grounded_building(u) {
            self.visible_units.bw_insert(&mut self.unit_links, u);
        } else {
            self.hidden_units.bw_insert(&mut self.unit_links, u);
        }

        let turret_unit_type = self.ut(unit_type).turret_unit_type;
        if unit_type < UnitTypeId::TerranCommandCenter
            && let Some(turret_unit_type) = turret_unit_type
        {
            let su = get_new(self, turret_unit_type);
            if su.is_none() {
                self.destroy_unit(u);
                return UnitId::NONE;
            }
            self.units[u].subunit = su;
            self.units[su].subunit = u;
            let u_main_image = self.sprites[self.units[u].sprite].main_image;
            let offset = self.get_image_lo_offset(u_main_image, 2, 0, false);
            let su_main_image = self.sprites[self.units[su].sprite].main_image;
            self.set_image_offset(su_main_image, offset);
            if self.ut_turret(self.units[u].unit_type) {
                panic!(
                    "unit type {} has a turret but is also flagged as a turret",
                    self.units[u].unit_type as u16
                );
            }
            if !self.ut_turret(self.units[su].unit_type) {
                panic!(
                    "unit type {} was created as a turret but is not flagged as one",
                    self.units[su].unit_type as u16
                );
            }
        } else {
            self.units[u].subunit = UnitId::NONE;
        }
        u
    }

    pub(crate) fn finish_building_unit(&mut self, u: UnitId) {
        let ut = self.units[u].unit_type;
        if self.units[u].remaining_build_time != 0 {
            self.units[u].hp = self.ut(ut).hitpoints;
            self.units[u].shield_points = Fp8::integer(self.ut(ut).shield_points);
            self.units[u].remaining_build_time = 0;
        }
        if self.u_grounded_building(u) {
            self.units[u].parasite_flags = 0;
            self.units[u].blinded_by = 0;
            self.set_construction_graphic(u, false);
            self.sprite_run_anim(self.units[u].sprite, Anim::Built);
        } else {
            if self.u_can_turn(u) {
                let mut dir = self.ut(ut).unit_direction;
                if dir == 32 {
                    dir = self.lcg_rand(36) % 32;
                }
                self.set_unit_heading(u, Direction(8i32.wrapping_mul(dir) as i8));
            }
            if self.unit_is_trap(ut) {
                self.show_unit(u);
            }
        }
    }

    pub(crate) fn move_unit(&mut self, u: UnitId, pos: Xy) {
        let ut = self.units[u].unit_type;
        let pos = self.restrict_move_target_to_valid_bounds(ut, pos);
        self.units[u].position = pos;
        self.units[u].exact_position = self.to_xy_fp8(pos);
        self.move_sprite(self.units[u].sprite, pos);
        if self.units[u].order_type != OrderId::Die {
            self.set_unit_move_target(u, pos);
            self.set_next_target_waypoint(FlingyId::Unit(u), pos);
        }
        if !self.ut_turret(ut) {
            self.unit_finder_reinsert(u);
            if !self.us_hidden(ThingyRef::Unit(u)) {
                self.check_unit_collision(u);
            }
        }
    }

    pub(crate) fn place_completed_unit(&mut self, u: UnitId) -> bool {
        if !self.us_hidden(ThingyRef::Unit(u)) {
            return true;
        }
        let position = self.sprites[self.units[u].sprite].position;
        let (res, pos) = self.find_unit_placement(u, position, false);
        if !res {
            self.display_last_error_for_player(self.units[u].owner);
            return false;
        }
        self.move_unit(u, pos);
        let turret = self.unit_turret(u);
        if turret.is_some() {
            self.add_completed_unit(turret, 1, false);
            self.u_set_status_flag(turret, unit_status::COMPLETED);
            self.units[turret].hp = self.ut(self.units[turret].unit_type).hitpoints;
            self.move_unit(turret, pos);
        }
        true
    }

    pub(crate) fn add_completed_unit(&mut self, u: UnitId, count: i32, increment_score: bool) {
        if self.u_hallucination(u) {
            return;
        }
        let ut = self.units[u].unit_type;
        if self.ut_turret(ut) {
            return;
        }

        let owner = self.units[u].owner as usize;
        let id = ut as usize;
        self.completed_unit_counts[owner][id] += count;
        let race = self.unit_race(ut);
        if race != RACE_NONE {
            self.supply_available[owner][race as usize] = self.supply_available[owner]
                [race as usize]
                + Fp1(self.ut(ut).supply_provided.0.wrapping_mul(count));
        }

        let group = self.ut(ut).group_flags;
        if group & group_flags::FACTORY != 0 {
            self.completed_factory_counts[owner] += count;
        }
        if group & group_flags::MEN != 0 {
            self.completed_non_building_counts[owner] += count;
        } else if group & group_flags::BUILDING != 0 {
            self.completed_building_counts[owner] += count;
        }

        if increment_score {
            if owner != 11 {
                if group & group_flags::MEN != 0 {
                    let mut morphed = false;
                    if self.unit_is(ut, UnitTypeId::ZergGuardian) {
                        morphed = true;
                    }
                    if self.unit_is(ut, UnitTypeId::ZergDevourer) {
                        morphed = true;
                    }
                    if self.unit_is(ut, UnitTypeId::ProtossDarkArchon) {
                        morphed = true;
                    }
                    if self.unit_is(ut, UnitTypeId::ProtossArchon) {
                        morphed = true;
                    }
                    if self.unit_is(ut, UnitTypeId::ZergLurker) {
                        morphed = true;
                    }
                    if !morphed {
                        self.total_non_buildings_ever_completed[owner] += count;
                    }
                    self.unit_score[owner] += self.ut(ut).build_score * count;
                } else if group & group_flags::BUILDING != 0 {
                    if !self.unit_type_is_morphing_building(ut) {
                        self.total_buildings_ever_completed[owner] += count;
                    }
                    self.building_score[owner] += self.ut(ut).build_score * count;
                }
            }
        }

        if self.completed_unit_counts[owner][id] < 0 {
            self.completed_unit_counts[owner][id] = 0;
        }
    }

    pub(crate) fn get_unit_by_index(&self, index: usize) -> UnitId {
        let u = self.units_pool.try_get(index);
        if u.is_none() {
            return UnitId::NONE;
        }
        if self.unit_dead(u) {
            return UnitId::NONE;
        }
        u
    }

    pub(crate) fn get_unit(&self, id: UnitRef) -> UnitId {
        let bits = self.unit_ref_index_bits;
        let idx = id.index(bits);
        if idx == 0 {
            return UnitId::NONE;
        }
        let u = self.get_unit_by_index(idx - 1);
        if u.is_none() {
            return UnitId::NONE;
        }
        if self.units[u].unit_id_generation % (1u32 << (16 - bits)) != id.generation(bits) {
            return UnitId::NONE;
        }
        u
    }

    pub fn get_unit_id(&self, u: UnitId) -> UnitRef {
        if u.is_none() {
            return UnitRef::default();
        }
        let bits = self.unit_ref_index_bits;
        UnitRef::new(
            u.idx() + 1,
            self.units[u].unit_id_generation % (1u32 << (16 - bits)),
            bits,
        )
    }

    pub(crate) fn set_unit_energy(&mut self, u: UnitId, energy: Fp8) {
        let max = self.unit_max_energy(u);
        self.units[u].energy = energy.min(max);
    }

    pub(crate) fn set_unit_resources(&mut self, u: UnitId, resources: i32) {
        if !self.ut_resource(self.units[u].unit_type) {
            return;
        }
        self.units[u].resource_count = resources;
        if self.unit_is_mineral_field(self.units[u].unit_type) {
            let mut anim = Anim::WorkingToIdle;
            if resources < 250 {
                anim = Anim::SpecialState1;
            } else if resources < 500 {
                anim = Anim::SpecialState2;
            } else if resources < 750 {
                anim = Anim::AlmostBuilt;
            }
            if self.units[u].resource_iscript != anim {
                self.units[u].resource_iscript = anim;
                let sprite = self.units[u].sprite;
                self.sprite_run_anim(sprite, anim);
            }
        }
    }

    pub(crate) fn unit_is_disabled(&self, u: UnitId) -> bool {
        if self.u_disabled(u) {
            return true;
        }
        if self.units[u].lockdown_timer != 0 {
            return true;
        }
        if self.units[u].stasis_timer != 0 {
            return true;
        }
        if self.units[u].maelstrom_timer != 0 {
            return true;
        }
        false
    }

    pub(crate) fn update_unit_energy(&mut self, u: UnitId) {
        if !self.ut_has_energy(self.units[u].unit_type) {
            return;
        }
        if self.u_hallucination(u) {
            return;
        }
        if !self.u_completed(u) {
            return;
        }
        if (self.u_cloaked(u) || self.u_requires_detector(u)) && !self.u_passively_cloaked(u) {
            let cost = self.unit_cloak_energy_cost(u);
            if self.units[u].energy < cost {
                if self.units[u].secondary_order_type == Some(OrderId::Cloak) {
                    self.set_secondary_order(u, OrderId::Nothing);
                }
            } else {
                self.units[u].energy -= cost;
            }
        } else {
            let mut max_energy = self.unit_max_energy(u);
            if self.unit_is(self.units[u].unit_type, UnitTypeId::ProtossDarkArchon)
                && self.units[u].order_type == OrderId::CompletingArchonSummon
                && self.units[u].order_state == 0
            {
                max_energy = Fp8::integer(50);
            }
            self.units[u].energy = (self.units[u].energy + Fp8(8)).min(max_energy);
        }
    }

    pub(crate) fn update_unit_values(&mut self, u: UnitId) {
        if self.units[u].main_order_timer != 0 {
            self.units[u].main_order_timer -= 1;
        }
        if self.units[u].ground_weapon_cooldown != 0 {
            self.units[u].ground_weapon_cooldown -= 1;
        }
        if self.units[u].air_weapon_cooldown != 0 {
            self.units[u].air_weapon_cooldown -= 1;
        }
        if self.units[u].spell_cooldown != 0 {
            self.units[u].spell_cooldown -= 1;
        }
        if self.ut(self.units[u].unit_type).has_shield {
            let max_shields = Fp8::integer(self.ut(self.units[u].unit_type).shield_points);
            if self.units[u].shield_points != max_shields {
                self.units[u].shield_points += Fp8(7);
                if self.units[u].shield_points > max_shields {
                    self.units[u].shield_points = max_shields;
                }
            }
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergZergling)
            || self.unit_is(self.units[u].unit_type, UnitTypeId::HeroDevouringOne)
        {
            if self.units[u].ground_weapon_cooldown == 0 {
                self.units[u].order_process_timer = 0;
            }
        }
        if self.units[u].is_being_healed {
            self.units[u].is_being_healed = false;
        }
        if self.u_completed(u) || !self.us_hidden(ThingyRef::Unit(u)) {
            self.units[u].cycle_counter += 1;
            if self.units[u].cycle_counter >= 8 {
                self.units[u].cycle_counter = 0;
                self.update_unit_status_timers(u);
            }
        }
        if self.u_completed(u) {
            if self.ut_regens_hp(self.units[u].unit_type) {
                if self.units[u].hp > Fp8(0)
                    && self.units[u].hp != self.ut(self.units[u].unit_type).hitpoints
                {
                    let hp = self.units[u].hp + Fp8(4);
                    self.set_unit_hp(u, hp);
                }
            }
            self.update_unit_energy(u);
            if self.units[u].move_target_timer != 0 {
                self.units[u].move_target_timer -= 1;
            }
            let expired = if self.units[u].remove_timer != 0 {
                self.units[u].remove_timer -= 1;
                self.units[u].remove_timer == 0
            } else {
                false
            };
            if expired {
                self.kill_unit(u);
            } else {
                if self.unit_race(self.units[u].unit_type) == RACE_TERRAN {
                    if self.u_grounded_building(u)
                        || self.ut_flying_building(self.units[u].unit_type)
                    {
                        if self.unit_hp_percent(u) <= 33 {
                            let last_attacking_player = self.units[u].last_attacking_player;
                            self.unit_deal_damage(
                                u,
                                Fp8(20),
                                UnitId::NONE,
                                last_attacking_player,
                                true,
                            );
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn unit_race(&self, ut: UnitTypeId) -> i32 {
        let group_flags = self.ut(ut).group_flags;
        if group_flags & group_flags::ZERG != 0 {
            return RACE_ZERG;
        }
        if group_flags & group_flags::TERRAN != 0 {
            return RACE_TERRAN;
        }
        if group_flags & group_flags::PROTOSS != 0 {
            return RACE_PROTOSS;
        }
        RACE_NONE
    }

    pub(crate) fn complete_unit(&mut self, u: UnitId) {
        let ty = self.units[u].unit_type;
        if self.ut_two_units_in_one_egg(ty) {
            self.increment_unit_counts(u, -1);
            self.u_set_status_flag(u, unit_status::COMPLETED);
            self.increment_unit_counts(u, 1);
        } else {
            self.u_set_status_flag(u, unit_status::COMPLETED);
        }
        self.add_completed_unit(u, 1, true);
        if self.ut_initially_cloaked(ty) {
            self.cloak_unit(u);
        }
        if self.unit_is_map_revealer(ty) {
            self.hidden_units.remove(&mut self.unit_links, u);
            self.map_revealer_units.bw_insert(&mut self.unit_links, u);
            self.refresh_unit_vision(u);
        } else {
            if self.us_hidden(ThingyRef::Unit(u)) {
                if !self.unit_is(ty, UnitTypeId::ProtossInterceptor)
                    && !self.unit_is(ty, UnitTypeId::ProtossScarab)
                {
                    self.show_unit(u);
                }
            }
        }
        if self.unit_is_trap(ty) {
            self.u_set_status_flag(u, unit_status::CLOAKED);
            self.u_set_status_flag(u, unit_status::REQUIRES_DETECTOR);
            self.units[u].detected_flags = 0x80000000;
            self.units[u].secondary_order_timer = 0;
        }
        let owner = self.units[u].owner as usize;
        if self.players[owner].controller == CONTROLLER_RESCUE_PASSIVE {
            panic!("fixme rescue passive");
        } else {
            if self.players[owner].controller == CONTROLLER_NEUTRAL {
                self.set_unit_order(u, OrderId::Neutral);
            } else if self.players[owner].controller == CONTROLLER_COMPUTER_GAME {
                let order = self.ut(ty).computer_ai_idle;
                self.set_unit_order(u, order);
            } else {
                let order = self.ut(ty).human_ai_idle;
                self.set_unit_order(u, order);
            }
        }
        // Single entities are the pick-up items; a dropped flag goes back to where it started.
        if self.ut_flag(self.units[u].unit_type, 0x800u32) {
            self.units[u].powerup_origin = self.units[u].position;
        }
        let air_strength = self.get_unit_strength(u, false);
        self.units[u].air_strength = air_strength;
        let ground_strength = self.get_unit_strength(u, true);
        self.units[u].ground_strength = ground_strength;
    }

    pub(crate) fn create_initial_unit(
        &mut self,
        unit_type: UnitTypeId,
        pos: Xy,
        owner: i32,
    ) -> UnitId {
        let u = self.create_unit(unit_type, pos, owner);
        if u.is_none() {
            self.display_last_error_for_player(owner);
            return UnitId::NONE;
        }
        if self.unit_type_spreads_creep(unit_type, true) || self.ut_requires_creep(unit_type) {
            let position = self.sprites[self.units[u].sprite].position;
            self.spread_creep_completely(self.units[u].unit_type, position);
        }
        self.finish_building_unit(u);
        if !self.place_completed_unit(u) {
            panic!("place_completed_unit failed");
        }

        self.complete_unit(u);

        u
    }
}
