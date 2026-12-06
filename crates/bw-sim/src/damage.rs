use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Rect, Xy, XyFp8};

impl Sim {
    pub(crate) fn weapon_damage_amount(&self, w: WeaponTypeId, owner: i32) -> Fp8 {
        let weapon = self.wt(w);
        Fp8::integer(
            weapon.damage_amount
                + weapon.damage_bonus
                    * self.player_upgrade_level(owner, weapon.damage_upgrade.unwrap()),
        )
    }

    pub(crate) fn bullet_damage_amount(&self, b: BulletId, target: UnitId) -> Fp8 {
        if self.wt(self.bullets[b].weapon_type).hit_type == HitType::NuclearMissile {
            let mut damage = self.max_visible_hp_plus_shields(target) * 2 / 3;
            if damage < 500 {
                damage = 500;
            }
            Fp8::integer(damage)
        } else {
            self.weapon_damage_amount(self.bullets[b].weapon_type, self.bullets[b].owner)
        }
    }

    pub(crate) fn unit_armor(&self, u: UnitId) -> Fp8 {
        let unit_type = self.ut(self.units[u].unit_type);
        let mut r = Fp8::integer(unit_type.armor);
        if self.unit_is_ultralisk(self.units[u].unit_type)
            && self.player_has_upgrade(self.units[u].owner, UpgradeTypeId::ChitinousPlating)
        {
            r += Fp8::integer(2);
        }
        r += Fp8::integer(
            self.player_upgrade_level(self.units[u].owner, unit_type.armor_upgrade.unwrap()),
        );
        r
    }

    pub(crate) fn on_hit_should_change_target(
        &self,
        u: UnitId,
        old_target: UnitId,
        new_target: UnitId,
    ) -> bool {
        if old_target == new_target {
            return false;
        }
        if !self.unit_target_is_enemy(u, new_target) {
            return false;
        }

        if old_target.is_none() {
            return true;
        }
        if !self.unit_can_attack_target(u, old_target) {
            return true;
        }
        if !self.unit_target_is_enemy(u, old_target) {
            return true;
        }
        if self.unit_target_in_weapon_movement_range(u, new_target)
            && !self.unit_target_in_weapon_movement_range(u, old_target)
        {
            return true;
        }
        false
    }

    pub(crate) fn on_hit_change_target(&mut self, mut u: UnitId, target: UnitId) {
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLarva) {
            return;
        }
        if self.u_burrowed(u)
            && !self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker)
            && self.units[u].irradiate_timer == 0
        {
            if self.ut_can_burrow(self.units[u].unit_type) {
                self.unburrow_unit(u);
            }
            return;
        }
        if self.ut_building(self.units[u].unit_type)
            || (!self.ut_worker(self.units[u].unit_type) && self.unit_can_attack_target(u, target))
        {
            self.units[u].auto_target_unit = target;
            let turret = self.unit_turret(u);
            if turret.is_some() {
                let last_attacking_player = self.units[u].last_attacking_player;
                self.units[turret].last_attacking_player = last_attacking_player;
                self.units[turret].auto_target_unit = target;
            }
        } else if !self.u_burrowed(u)
            || !self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker)
        {
            u = self.unit_main_unit(u);
            if self.ordert(self.units[u].order_type).unk11 != 0 && self.u_can_move(u) {
                if self.unit_dodge_chance(u) < Fp8(255) {
                    let position = self.sprites[self.units[u].sprite].position;
                    let target_position = self.sprites[self.units[target].sprite].position;
                    let flee_dir = self.direction_xy(self.xy_direction(position - target_position));
                    let mut flee_pos = position;
                    let length: [i32; 5] = [192, 128, 64, 32, 16];
                    let r = self.get_region_at(position);
                    for v in length {
                        let moved =
                            self.to_xy(XyFp8::new(flee_dir.x.mul_int(v), flee_dir.y.mul_int(v)));
                        let pos = self.restrict_pos_to_map_bounds(position + moved);
                        if !self.units[u].pathing_flags & 1 != 0 || {
                            let to = self.get_region_at(pos);
                            self.unit_can_move_from_to_region(self.units[u].owner, r, to)
                        } {
                            flee_pos = pos;
                            break;
                        }
                    }
                    self.set_unit_order_at(u, OrderId::Move, flee_pos);
                }
            }
        }
    }

    pub(crate) fn on_hit_aoe_change_target(&mut self, u: UnitId, target: UnitId) {
        if self.unit_is_arbiter(self.units[u].unit_type) {
            return;
        }
        if self.ut_worker(self.units[u].unit_type) {
            return;
        }
        if self.u_burrowed(u) {
            return;
        }
        if !self.unit_can_attack(u) {
            return;
        }
        if self.on_hit_should_change_target(u, self.units[u].auto_target_unit, target) {
            self.units[u].auto_target_unit = target;
            let turret = self.unit_turret(u);
            if turret.is_some() {
                let last_attacking_player = self.units[u].last_attacking_player;
                self.units[turret].last_attacking_player = last_attacking_player;
                self.units[turret].auto_target_unit = target;
            }
        }
    }

    pub(crate) fn on_unit_damage(
        &mut self,
        u: UnitId,
        mut source_unit: UnitId,
        reveal_source: bool,
    ) {
        if source_unit.is_none() || self.units[source_unit].owner == self.units[u].owner {
            return;
        }
        self.units[u].last_attacking_player = self.units[source_unit].owner;
        if reveal_source
            && !self.unit_target_is_undetected(u, source_unit)
            && self.units[u].owner < 8
        {
            let position = self.sprites[self.units[source_unit].sprite].position;
            let reveal_to = 1 << self.units[u].owner;
            let in_air = self.u_flying(source_unit);
            self.reveal_sight_at(position, 1, reveal_to, in_air);
        }
        if self.u_in_bunker(source_unit) {
            source_unit = self.units[source_unit].connected_unit;
        }
        if self.on_hit_should_change_target(u, self.units[u].auto_target_unit, source_unit) {
            self.on_hit_change_target(u, source_unit);
        }
        let position = self.sprites[self.units[u].sprite].position;
        let bb = Rect {
            from: position - Xy::new(96, 96),
            to: position + Xy::new(96, 96),
        };
        let mut f = self.finder_begin(bb, false);
        loop {
            let n = self.finder_next(&mut f);
            if n.is_none() {
                break;
            }
            if n != u && self.units[n].owner == self.units[u].owner {
                self.on_hit_aoe_change_target(n, source_unit);
            }
        }
        self.finder_end(f);
    }

    pub(crate) fn unit_deal_damage(
        &mut self,
        u: UnitId,
        damage: Fp8,
        source_unit: UnitId,
        source_owner: i32,
        reveal_source: bool,
    ) {
        if self.units[u].hp == Fp8(0) {
            return;
        }
        self.on_unit_damage(u, source_unit, reveal_source);
        if damage < self.units[u].hp {
            self.units[u].hp -= damage;
            let air_strength = self.get_unit_strength(u, false);
            self.units[u].air_strength = air_strength;
            let ground_strength = self.get_unit_strength(u, true);
            self.units[u].ground_strength = ground_strength;
            if self.u_completed(u) {
                self.update_unit_damage_overlay(u);
            }
        } else {
            if self.unit_provides_space(u) && !self.ut_building(self.units[u].unit_type) {
                for i in 0..8 {
                    let n = self.get_unit(self.units[u].loaded_units[i]);
                    if n.is_none() {
                        continue;
                    }
                    // The killer's player gets the credit, the killing unit does not.
                    self.count_destroyed(n, UnitId::NONE, source_owner);
                    self.kill_unit(n);
                }
            }
            self.units[u].hp = Fp8(0);
            self.count_destroyed(u, source_unit, source_owner);
            self.kill_unit(u);
        }
    }

    /// Updates the end-of-game statistics and the killer's kill count. Nothing in the game reads them.
    pub(crate) fn count_destroyed(&mut self, u: UnitId, source_unit: UnitId, source_owner: i32) {
        let unit_type = self.units[u].unit_type;
        let type_index = unit_type as usize;
        let owner = self.units[u].owner as usize;
        let group = self.ut(unit_type).group_flags;
        let is_building = group & group_flags::BUILDING != 0;
        let is_factory = group & group_flags::FACTORY != 0;
        self.unit_deaths[owner][type_index] += 1;
        // Larvae and eggs belong to neither group, so their owner does not count them as lost.
        if is_building {
            self.buildings_lost[owner] += 1;
        } else if group & group_flags::MEN != 0 {
            self.units_lost[owner] += 1;
        }
        if is_factory {
            self.factories_lost[owner] += 1;
        }
        if !(0..12).contains(&source_owner) || source_owner as usize == owner {
            return;
        }
        let killer = source_owner as usize;
        self.unit_kills[killer][type_index] += 1;
        // Neutral units are judged by their sprite's owner, as in targeting.
        let mut target_owner = owner;
        if target_owner == 11 {
            target_owner = self.sprites[self.units[u].sprite].owner as usize;
        }
        if self.alliances[killer][target_owner] != 0 {
            return;
        }
        if is_building {
            self.buildings_razed[killer] += 1;
            self.razing_score[killer] += self.ut(unit_type).destroy_score;
        } else if unit_type != UnitTypeId::ZergLurkerEgg {
            // The real game gave no kill score for an enemy's Lurker egg, though it did for larvae
            // and eggs. Only one such kill was in the replays checked.
            self.units_killed[killer] += 1;
            self.kill_score[killer] += self.ut(unit_type).destroy_score;
        }
        if is_factory {
            self.factories_razed[killer] += 1;
        }
        if source_unit.is_some() {
            self.units[source_unit].kill_count += 1;
        }
    }

    pub(crate) fn create_shield_damage_effect(&mut self, target: UnitId, heading: Direction) {
        let index = self.direction_index(heading).wrapping_sub(124) / 8 % 32;
        let offset = self.get_image_lo_offset(
            self.sprites[self.units[target].sprite].main_image,
            5,
            index,
            true,
        );
        let image = self.create_image(
            ImageTypeId::IMAGEID_Shield_Overlay,
            self.units[target].sprite,
            offset,
            ImageOrder::Above,
            ImageId::NONE,
        );
        if image.is_some() {
            self.set_image_heading_by_index(image, index);
        }
    }

    pub(crate) fn weapon_deal_damage(
        &mut self,
        weapon: WeaponTypeId,
        mut damage: Fp8,
        damage_divisor: i32,
        target: UnitId,
        heading: Direction,
        source_unit: UnitId,
        source_owner: i32,
    ) {
        if self.units[target].hp == Fp8(0) {
            return;
        }
        if self.u_invincible(target) {
            return;
        }
        if self.u_hallucination(target) {
            damage = damage.mul_int(2);
        }
        damage = damage.div_int(damage_divisor);
        damage += Fp8::integer(self.units[target].acid_spore_count);
        if damage < Fp8(128) {
            damage = Fp8(128);
        }
        if self.units[target].defensive_matrix_hp != Fp8(0) {
            let mut defensive_matrix_damage = damage;
            if damage > self.units[target].defensive_matrix_hp {
                defensive_matrix_damage = self.units[target].defensive_matrix_hp;
            }
            self.deal_defensive_matrix_damage(target, defensive_matrix_damage);
            damage -= defensive_matrix_damage;
        }
        let weapon_damage_type = self.wt(weapon).damage_type;
        let mut shield_damage = Fp8(0);
        if self.ut(self.units[target].unit_type).has_shield {
            if self.units[target].shield_points >= Fp8(256) {
                if weapon_damage_type != DamageType::IgnoreArmor {
                    let shield_armor = Fp8::integer(self.player_upgrade_level(
                        self.units[target].owner,
                        UpgradeTypeId::ProtossPlasmaShields,
                    ));
                    if damage > shield_armor {
                        damage -= shield_armor;
                    } else {
                        damage = Fp8(128);
                    }
                }
                shield_damage = damage;
                if shield_damage > self.units[target].shield_points {
                    shield_damage = self.units[target].shield_points;
                }
                damage -= shield_damage;
            }
        }
        if weapon_damage_type != DamageType::IgnoreArmor {
            let armor = self.unit_armor(target);
            if damage > armor {
                damage -= armor;
            } else {
                damage = Fp8(0);
            }
        }
        let unit_size = self.ut(self.units[target].unit_type).unit_size;
        match weapon_damage_type {
            DamageType::None => {
                damage = Fp8(0);
            }
            DamageType::Explosive => {
                if unit_size == 0 {
                    damage = Fp8(0);
                } else if unit_size == 1 {
                    damage = damage.mul(Fp8(128));
                } else if unit_size == 2 {
                    damage = damage.mul(Fp8(192));
                }
            }
            DamageType::Concussive => {
                if unit_size == 0 {
                    damage = Fp8(0);
                } else if unit_size == 2 {
                    damage = damage.mul(Fp8(128));
                } else if unit_size == 3 {
                    damage = damage.mul(Fp8(64));
                }
            }
            DamageType::Normal => {}
            DamageType::IgnoreArmor => {}
        }
        if shield_damage == Fp8(0) && damage < Fp8(128) {
            damage = Fp8(128);
        }
        let reveal_source = self.wt(weapon).id != WeaponTypeId::Irradiate;
        self.unit_deal_damage(target, damage, source_unit, source_owner, reveal_source);
        if shield_damage != Fp8(0) {
            self.units[target].shield_points -= shield_damage;
            if weapon_damage_type != DamageType::None && self.units[target].shield_points != Fp8(0)
            {
                self.create_shield_damage_effect(target, heading);
            }
        }
        let air_strength = self.get_unit_strength(target, false);
        self.units[target].air_strength = air_strength;
        let ground_strength = self.get_unit_strength(target, true);
        self.units[target].ground_strength = ground_strength;
    }

    pub(crate) fn hallucinated_weapon_hit(
        &mut self,
        weapon: Option<WeaponTypeId>,
        target: UnitId,
        heading: Direction,
        source_unit: UnitId,
    ) {
        if self.units[target].hp == Fp8(0) || self.u_invincible(target) {
            return;
        }
        if source_unit.is_some() {
            // A melee attacker may have no weapon; the original only crashes if it reaches this point.
            let weapon = weapon.unwrap();
            let reveal_source = self.wt(weapon).id != WeaponTypeId::Irradiate;
            self.on_unit_damage(target, source_unit, reveal_source);
            if self.wt(weapon).damage_type != DamageType::None {
                if self.ut(self.units[target].unit_type).has_shield
                    && self.units[target].shield_points >= Fp8::integer(1)
                {
                    self.create_shield_damage_effect(target, heading);
                }
            }
        }
    }

    pub(crate) fn bullet_deal_divided_damage(
        &mut self,
        b: BulletId,
        target: UnitId,
        damage_divisor: i32,
    ) {
        let weapon_type = self.bullets[b].weapon_type;
        let heading = self.bullets[b].heading;
        let bullet_owner_unit = self.bullets[b].bullet_owner_unit;
        if self.bullets[b].hit_flags & 2 != 0 {
            self.hallucinated_weapon_hit(Some(weapon_type), target, heading, bullet_owner_unit);
        } else {
            let damage = self.bullet_damage_amount(b, target);
            let owner = self.bullets[b].owner;
            self.weapon_deal_damage(
                weapon_type,
                damage,
                damage_divisor,
                target,
                heading,
                bullet_owner_unit,
                owner,
            );
        }
    }

    pub(crate) fn bullet_deal_damage(&mut self, b: BulletId, target: UnitId) {
        self.bullet_deal_divided_damage(b, target, 1);
    }

    pub(crate) fn melee_deal_damage(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none() {
            return;
        }
        let w = self.unit_ground_weapon(u);
        let heading = self.units[u].heading;
        if self.u_hallucination(u) {
            self.hallucinated_weapon_hit(w, target, heading, u);
        } else {
            let w = w.unwrap();
            let owner = self.units[u].owner;
            let damage = self.weapon_damage_amount(w, owner);
            self.weapon_deal_damage(w, damage, 1, target, heading, u, owner);
        }
    }

    pub(crate) fn bullet_deal_splash_damage<const IS_AIR_SPLASH: bool>(&mut self, b: BulletId) {
        let bb = self.square_at(
            self.sprites[self.bullets[b].sprite].position,
            self.wt(self.bullets[b].weapon_type).outer_splash_radius,
        );
        if IS_AIR_SPLASH {
            let mut targets: Vec<UnitId> = Vec::new();
            let mut f = self.finder_begin(bb, true);
            loop {
                let target = self.finder_next(&mut f);
                if target.is_none() {
                    break;
                }
                if target == self.bullets[b].bullet_owner_unit {
                    continue;
                }
                if self.units[target].owner == self.bullets[b].owner
                    && target != self.bullets[b].bullet_target
                {
                    continue;
                }
                if !self.weapon_can_target_unit(self.bullets[b].weapon_type, target) {
                    continue;
                }
                let distance =
                    self.unit_distance_to(target, self.sprites[self.bullets[b].sprite].position);
                if distance > self.wt(self.bullets[b].weapon_type).outer_splash_radius {
                    continue;
                }
                if target == self.bullets[b].bullet_target
                    && distance <= self.wt(self.bullets[b].weapon_type).inner_splash_radius
                {
                    targets = vec![target];
                    break;
                }
                targets.push(target);
            }
            self.finder_end(f);
            if !targets.is_empty() {
                let mut random_index = 0usize;
                if targets.len() != 1 {
                    random_index = self.lcg_rand(58) as usize % targets.len();
                }
                self.bullet_deal_damage(b, targets[random_index]);
            }
        }
        let damages_allies =
            !IS_AIR_SPLASH && self.wt(self.bullets[b].weapon_type).hit_type != HitType::EnemySplash;
        let mut f = self.finder_begin(bb, true);
        loop {
            let target = self.finder_next(&mut f);
            if target.is_none() {
                break;
            }
            let weapon_type = self.bullets[b].weapon_type;
            if target == self.bullets[b].bullet_owner_unit
                && self.wt(weapon_type).id != WeaponTypeId::PsionicStorm
            {
                continue;
            }
            if !damages_allies
                && self.units[target].owner == self.bullets[b].owner
                && target != self.bullets[b].bullet_target
            {
                continue;
            }
            if !self.weapon_can_target_unit(weapon_type, target) {
                continue;
            }
            let distance =
                self.unit_distance_to(target, self.sprites[self.bullets[b].sprite].position);
            if distance > self.wt(weapon_type).outer_splash_radius {
                continue;
            }
            if self.wt(weapon_type).id == WeaponTypeId::PsionicStorm {
                if self.units[target].storm_timer != 0 {
                    continue;
                }
                self.units[target].storm_timer = 1;
            }
            if IS_AIR_SPLASH {
                if target == self.bullets[b].bullet_target {
                    continue;
                }
                if self.unit_is(self.units[target].unit_type, UnitTypeId::ProtossInterceptor) {
                    continue;
                }
            }
            if !IS_AIR_SPLASH && distance <= self.wt(weapon_type).inner_splash_radius {
                self.bullet_deal_divided_damage(b, target, 1);
            } else if !self.u_burrowed(target) {
                if distance <= self.wt(weapon_type).medium_splash_radius {
                    self.bullet_deal_divided_damage(b, target, 2);
                } else {
                    self.bullet_deal_divided_damage(b, target, 4);
                }
            }
        }
        self.finder_end(f);
    }

    pub(crate) fn kill_unit(&mut self, u: UnitId) {
        self.drop_carried_items(u);
        while !self.unit_order_queue[u.idx()].is_empty() {
            let front = self.unit_order_queue[u.idx()].first;
            self.remove_queued_order(u, front);
        }
        self.set_unit_order_at(u, OrderId::Die, self.units[u].order_target.pos);
    }

    pub(crate) fn damage_overlay_states(&self, u: UnitId) -> i32 {
        let main_image = self.sprites[self.units[u].sprite].main_image;
        let image_type = self.images[main_image].image_type;
        if self.imaget(image_type).damage_filename_index == 0 {
            return 0;
        }
        let mut n = 0;
        let lo_file = self.data.image_lo[image_type.0 as usize][1] as usize;
        for v in &self.data.lo_files[lo_file][0] {
            if *v != Xy::new(127, 127) {
                n += 1;
            }
        }
        2 * n
    }

    pub(crate) fn visible_hp_plus_shields(&self, u: UnitId) -> i32 {
        let mut r = 0;
        if self.ut(self.units[u].unit_type).has_shield {
            r += self.units[u].shield_points.integer_part();
        }
        r += self.units[u].hp.ceil().integer_part();
        r
    }

    pub(crate) fn max_visible_hp(&self, u: UnitId) -> i32 {
        let mut hp = self.ut(self.units[u].unit_type).hitpoints.integer_part();
        if hp == 0 {
            hp = self.units[u].hp.ceil().integer_part();
        }
        if hp == 0 {
            hp = 1;
        }
        hp
    }

    pub(crate) fn max_visible_hp_plus_shields(&self, u: UnitId) -> i32 {
        let mut shields = 0;
        if self.ut(self.units[u].unit_type).has_shield {
            shields += self.ut(self.units[u].unit_type).shield_points;
        }
        self.max_visible_hp(u) + shields
    }

    pub(crate) fn update_unit_damage_overlay(&mut self, u: UnitId) {
        let sprite = self.units[u].sprite;
        if self
            .imaget(self.images[self.sprites[sprite].main_image].image_type)
            .damage_filename_index
            == 0
        {
            return;
        }
        let states = self.damage_overlay_states(u);
        let max_hp = self.ut(self.units[u].unit_type).hitpoints;
        let two_thirds_max_hp = max_hp - max_hp.div_int(3);
        let mut hp_per_state = two_thirds_max_hp.div_int(states + 1);
        if hp_per_state == Fp8(0) {
            hp_per_state = Fp8(1);
        }
        let mut damage_state =
            (self.units[u].hp.0 - two_thirds_max_hp.0 % hp_per_state.0 - max_hp.0 / 3 - 1)
                / hp_per_state.0;
        if damage_state < 0 {
            damage_state = 0;
        }
        while self.units[u].damage_overlay_state < damage_state {
            let sprite = self.units[u].sprite;
            let large_flames = self.find_sprite_image_in_range(
                sprite,
                ImageTypeId::IMAGEID_Flames1_Type1_Large,
                ImageTypeId::IMAGEID_Flames8_Type3_Large,
            );
            if large_flames.is_some() {
                let index = (self.images[large_flames].image_type.0 as usize)
                    .wrapping_sub(ImageTypeId::IMAGEID_Flames1_Type1_Large.0 as usize);
                self.destroy_image(large_flames);
                let offset =
                    self.get_image_lo_offset(self.sprites[sprite].main_image, 1, index, false);
                let image_type = ImageTypeId(
                    (ImageTypeId::IMAGEID_Flames1_Type1_Small.0 as usize + index) as u16,
                );
                self.create_image(image_type, sprite, offset, ImageOrder::Top, ImageId::NONE);
            } else {
                self.destroy_sprite_images_in_range(
                    sprite,
                    ImageTypeId::IMAGEID_Flames1_Type1_Small,
                    ImageTypeId::IMAGEID_Flames8_Type3_Small,
                );
            }
            self.units[u].damage_overlay_state += 1;
        }
        while self.units[u].damage_overlay_state > damage_state {
            let sprite = self.units[u].sprite;
            let small_flames = self.find_sprite_image_in_range(
                sprite,
                ImageTypeId::IMAGEID_Flames1_Type1_Small,
                ImageTypeId::IMAGEID_Flames8_Type3_Small,
            );
            if small_flames.is_some() {
                let index = (self.images[small_flames].image_type.0 as usize)
                    .wrapping_sub(ImageTypeId::IMAGEID_Flames1_Type1_Small.0 as usize);
                self.destroy_image(small_flames);
                let offset =
                    self.get_image_lo_offset(self.sprites[sprite].main_image, 1, index, false);
                let image_type = ImageTypeId(
                    (ImageTypeId::IMAGEID_Flames1_Type1_Large.0 as usize + index) as u16,
                );
                self.create_image(image_type, sprite, offset, ImageOrder::Top, ImageId::NONE);
            } else {
                let index = (self.lcg_rand(8) % (states / 2) + 1) as usize;
                let mut n: usize = 0;
                let data = self.data.clone();
                let main_image = self.sprites[sprite].main_image;
                let offsets = &data.lo_files
                    [data.image_lo[self.images[main_image].image_type.0 as usize][1] as usize]
                    [self.images[main_image].frame_index];
                let mut i: usize = 0;
                while i != offsets.len() {
                    let mut offset = offsets[i];
                    if offset != Xy::new(127, 127) {
                        n += 1;
                        let image_id = ImageTypeId(
                            (ImageTypeId::IMAGEID_Flames1_Type1_Large.0 as usize + i) as u16,
                        );
                        let image = self.find_sprite_image_in_range(sprite, image_id, image_id);
                        if image.is_none() && n >= index {
                            let new_image_id = ImageTypeId(
                                (ImageTypeId::IMAGEID_Flames1_Type1_Small.0 as usize + i) as u16,
                            );
                            if self.i_flag(
                                self.sprites[sprite].main_image,
                                image_flags::HORIZONTALLY_FLIPPED,
                            ) {
                                offset.x = -offset.x;
                            }
                            self.create_image(
                                new_image_id,
                                sprite,
                                offset,
                                ImageOrder::Top,
                                ImageId::NONE,
                            );
                            break;
                        }
                    }
                    i += 1;
                    if i == offsets.len() {
                        i = 0;
                        if n == 0 {
                            panic!("missing damage overlay offset");
                        }
                    }
                }
            }
            self.units[u].damage_overlay_state -= 1;
        }
    }

    pub(crate) fn set_unit_hp(&mut self, u: UnitId, hitpoints: Fp8) {
        let max = self.ut(self.units[u].unit_type).hitpoints;
        self.units[u].hp = hitpoints.min(max);
        if self.u_completed(u) {
            self.update_unit_damage_overlay(u);

            self.units[u].air_strength = self.get_unit_strength(u, false);
            self.units[u].ground_strength = self.get_unit_strength(u, true);
        }
    }

    pub(crate) fn set_unit_shield_points(&mut self, u: UnitId, shield_points: Fp8) {
        let max = Fp8::integer(self.ut(self.units[u].unit_type).shield_points);
        self.units[u].shield_points = shield_points.min(max);
    }

    pub fn unit_hp_percent(&self, u: UnitId) -> i32 {
        let max_hp = self.max_visible_hp(u);
        let hp = self.units[u].hp.ceil().integer_part();
        hp * 100 / max_hp
    }
}
