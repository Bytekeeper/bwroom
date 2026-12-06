use crate::arena::*;
use crate::flingy::ExecuteMovementStruct;
use crate::state::*;
use crate::tables::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Rect, Xy};

impl Sim {
    pub(crate) fn bullet_hit(&mut self, b: BulletId) {
        let weapon_type = self.bullets[b].weapon_type;
        match self.wt(weapon_type).hit_type {
            HitType::None => {}
            HitType::Normal => {
                let target = self.bullets[b].bullet_target;
                if target.is_some() && (!self.bullets[b].hit_flags & 1) != 0 {
                    let mut div = 1;
                    if self.wt(weapon_type).bullet_type == BulletType::Bounce {
                        let bounces = 2 - self.bullets[b].remaining_bounces;
                        for _i in 0..bounces {
                            div *= 3;
                        }
                    }
                    self.bullet_deal_divided_damage(b, target, div);
                }
            }
            HitType::RadialSplash | HitType::EnemySplash | HitType::NuclearMissile => {
                if self.wt(weapon_type).id == WeaponTypeId::SubterraneanSpines {
                    let area = self.square_at(
                        self.sprites[self.bullets[b].sprite].position,
                        self.wt(weapon_type).outer_splash_radius,
                    );
                    let mut f = self.finder_begin(area, true);
                    loop {
                        let target = self.finder_next(&mut f);
                        if target.is_none() {
                            break;
                        }
                        if target == self.bullets[b].bullet_owner_unit {
                            continue;
                        }
                        if self.units[target].owner == self.bullets[b].owner {
                            continue;
                        }
                        if !self.weapon_can_target_unit(weapon_type, target) {
                            continue;
                        }
                        if self
                            .unit_distance_to(target, self.sprites[self.bullets[b].sprite].position)
                            > self.wt(weapon_type).inner_splash_radius
                        {
                            continue;
                        }
                        let owner_unit = self.bullets[b].bullet_owner_unit;
                        if owner_unit.is_some() {
                            let pair = (owner_unit.idx(), target.idx());
                            let mut found = false;
                            for arr in &self.recent_lurker_hits {
                                if arr.contains(&pair) {
                                    found = true;
                                    break;
                                }
                            }
                            if found {
                                continue;
                            }
                            let arr =
                                &mut self.recent_lurker_hits[self.recent_lurker_hit_current_index];
                            if arr.len() != 16 {
                                arr.push(pair);
                            }
                        }
                        self.bullet_deal_damage(b, target);
                    }
                    self.finder_end(f);
                } else {
                    self.bullet_deal_splash_damage::<false>(b);
                }
            }
            HitType::Lockdown => {
                let target = self.bullets[b].bullet_target;
                if target.is_some() && !self.unit_dying(target) {
                    self.lockdown_unit(target);
                }
            }
            HitType::Parasite => {
                let target = self.bullets[b].bullet_target;
                if target.is_some() && !self.unit_dying(target) {
                    self.play_sound(921, None, target, false);
                    self.parasite_unit(target, self.bullets[b].owner);
                }
            }
            HitType::Broodlings => {
                let target = self.bullets[b].bullet_target;
                let owner_unit = self.bullets[b].bullet_owner_unit;
                if target.is_some() && owner_unit.is_some() && !self.unit_dying(target) {
                    self.spawn_broodlings(target, owner_unit);
                }
            }
            HitType::EmpShockwave => {
                self.emp_shockwave(
                    self.sprites[self.bullets[b].sprite].position,
                    self.bullets[b].bullet_owner_unit,
                );
            }
            HitType::Irradiate => {
                let target = self.bullets[b].bullet_target;
                if target.is_some() && !self.unit_dying(target) {
                    self.play_sound(351, None, target, false);
                    self.irradiate_unit(
                        target,
                        self.bullets[b].bullet_owner_unit,
                        self.bullets[b].owner,
                    );
                }
            }
            HitType::Ensnare => {
                self.ensnare(
                    self.sprites[self.bullets[b].sprite].position,
                    self.bullets[b].bullet_owner_unit,
                );
            }
            HitType::Plague => {
                self.plague(
                    self.bullets[b].bullet_target_pos,
                    self.bullets[b].bullet_owner_unit,
                );
            }
            HitType::StasisField => {
                if self.bullets[b].bullet_target_pos != Xy::default() {
                    self.stasis_field(
                        self.bullets[b].bullet_target_pos,
                        self.bullets[b].bullet_owner_unit,
                    );
                }
            }
            HitType::DarkSwarm => {
                self.dark_swarm(self.bullets[b].bullet_target_pos, self.bullets[b].owner);
            }
            HitType::YamatoGun => {
                let target = self.bullets[b].bullet_target;
                if target.is_some() {
                    self.bullet_deal_damage(b, target);
                }
            }
            HitType::Restoration => {
                let target = self.bullets[b].bullet_target;
                if target.is_some() {
                    self.play_sound(998, None, target, false);
                    self.restore_unit(target);
                }
            }
            HitType::OpticalFlare => {
                let target = self.bullets[b].bullet_target;
                if target.is_some() && !self.unit_dying(target) {
                    self.blind_unit(target, self.bullets[b].owner);
                }
            }
            HitType::AirSplash => {
                self.bullet_deal_splash_damage::<true>(b);
            }
            HitType::Consume => {
                let target = self.bullets[b].bullet_target;
                let owner_unit = self.bullets[b].bullet_owner_unit;
                if target.is_some() && owner_unit.is_some() && !self.unit_dying(target) {
                    self.consume_unit(target, owner_unit);
                }
            }
            HitType::DisruptionWeb => {
                self.disruption_web(self.bullets[b].bullet_target_pos, self.bullets[b].owner);
            }
            HitType::CorrosiveAcid => {
                let target = self.bullets[b].bullet_target;
                if target.is_some() && (!self.bullets[b].hit_flags & 1) != 0 {
                    self.bullet_deal_damage(b, target);
                    if (!self.bullets[b].hit_flags & 2) != 0 {
                        self.add_acid_spore_at(
                            self.sprites[self.bullets[b].sprite].position,
                            self.bullets[b].owner,
                        );
                    }
                }
            }
            HitType::Maelstrom => {
                if self.bullets[b].bullet_target_pos != Xy::default() {
                    self.maelstrom(
                        self.bullets[b].bullet_target_pos,
                        self.bullets[b].bullet_owner_unit,
                    );
                }
            }
            other => panic!("unknown bullet hit type {:?}", other),
        }
    }

    pub(crate) fn bullet_kill(&mut self, b: BulletId) {
        self.bullets[b].bullet_state = BulletState::Dying;
        self.sprite_run_anim(self.bullets[b].sprite, Anim::Death);
    }

    pub(crate) fn bullet_move(&mut self, b: BulletId, ems: &mut ExecuteMovementStruct) {
        self.update_unit_movement_values(FlingyId::Bullet(b), ems);
        self.finish_flingy_movement(FlingyId::Bullet(b), ems);
        if !self.is_in_bounds(self.bullets[b].position, self.map_bounds()) {
            self.bullets[b].remaining_time = 0;
        }
        let pos = self.restrict_pos_to_map_bounds(self.bullets[b].position);
        self.move_sprite(self.bullets[b].sprite, pos);
        if self.bullets[b].position != pos {
            self.bullets[b].position = pos;
            self.bullets[b].exact_position = self.to_xy_fp8(pos);
        }
    }

    pub(crate) fn set_bullet_move_target(&mut self, b: BulletId, target: Xy) {
        self.set_next_target_waypoint(FlingyId::Bullet(b), target);
        self.set_flingy_move_target(FlingyId::Bullet(b), target, UnitId::NONE);
    }

    pub(crate) fn bullet_state_init(
        &mut self,
        b: BulletId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        if (!self.bullets[b].order_signal & 1) != 0 {
            return false;
        }
        self.bullets[b].order_signal &= !1;
        match self.wt(self.bullets[b].weapon_type).bullet_type {
            BulletType::Fly | BulletType::ExtendToMaxRange => {
                self.bullets[b].bullet_state = BulletState::Move;
                self.sprite_run_anim(self.bullets[b].sprite, Anim::GndAttkInit);
            }
            BulletType::AppearAtTargetUnit
            | BulletType::AppearAtTargetPos
            | BulletType::AppearAtSourceUnit
            | BulletType::SelfDestruct => {
                self.bullet_kill(b);
            }
            BulletType::FollowTarget => {
                self.bullets[b].bullet_state = BulletState::Follow;
                self.sprite_run_anim(self.bullets[b].sprite, Anim::GndAttkInit);
            }
            BulletType::PersistAtTargetPos => {
                self.bullets[b].bullet_state = BulletState::DamageOverTime;
                self.sprite_run_anim(self.bullets[b].sprite, Anim::SpecialState2);
            }
            BulletType::Bounce => {
                self.bullets[b].bullet_state = BulletState::Bounce;
                self.sprite_run_anim(self.bullets[b].sprite, Anim::GndAttkInit);
            }
            BulletType::AttackTargetPos => {
                self.bullets[b].bullet_state = BulletState::HitNearTarget;
                self.sprite_run_anim(self.bullets[b].sprite, Anim::GndAttkInit);
            }
        }
        true
    }

    pub(crate) fn bullet_state_dying(
        &mut self,
        b: BulletId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        if self.bullets[b].sprite.is_some() {
            return false;
        }
        self.active_bullets_size -= 1;
        self.active_bullets.remove(&mut self.bullet_links, b);
        self.bullets_pool.push(&mut self.bullet_links, b);
        false
    }

    pub(crate) fn bullet_state_move(
        &mut self,
        b: BulletId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        self.bullet_move(b, ems);
        let remaining_time = self.bullets[b].remaining_time;
        self.bullets[b].remaining_time -= 1;
        if remaining_time == 0 || self.bullets[b].position == self.bullets[b].move_target.pos {
            self.bullet_kill(b);
        }
        false
    }

    pub(crate) fn bullet_state_follow(
        &mut self,
        b: BulletId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let target = self.bullets[b].bullet_target;
        if target.is_some() {
            if (!self.bullets[b].hit_flags & 1) != 0 {
                let pos = self.sprites[self.units[target].sprite].position;
                self.set_bullet_move_target(b, pos);
            } else {
                self.bullets[b].bullet_state = BulletState::Move;
            }
        } else {
            self.bullets[b].bullet_state = BulletState::Move;
            self.bullets[b].bullet_target = UnitId::NONE;
        }
        self.bullet_state_move(b, ems)
    }

    pub(crate) fn bullet_state_hit_near_target(
        &mut self,
        b: BulletId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let target = self.bullets[b].bullet_target;
        if target.is_some() {
            if (!self.bullets[b].hit_flags & 1) != 0 {
                let pos = self.sprites[self.units[target].sprite].position
                    + HIT_NEAR_TARGET_POSITIONS[self.bullets[b].hit_near_target_position_index];
                let pos = self.restrict_pos_to_map_bounds(pos);
                self.set_flingy_move_target(FlingyId::Bullet(b), pos, UnitId::NONE);
                self.set_next_target_waypoint(FlingyId::Bullet(b), self.bullets[b].move_target.pos);
            } else {
                self.bullets[b].bullet_state = BulletState::Move;
            }
        } else {
            self.bullets[b].bullet_state = BulletState::Move;
            self.bullets[b].bullet_target = UnitId::NONE;
        }
        self.bullet_state_move(b, ems)
    }

    pub(crate) fn bullet_state_bounce(
        &mut self,
        b: BulletId,
        ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let target = self.bullets[b].bullet_target;
        if target.is_some() && (!self.bullets[b].hit_flags & 1) != 0 {
            let pos = self.sprites[self.units[target].sprite].position;
            self.set_flingy_move_target(FlingyId::Bullet(b), pos, UnitId::NONE);
            self.set_next_target_waypoint(FlingyId::Bullet(b), self.bullets[b].move_target.pos);
        }
        self.bullet_move(b, ems);
        if self.unit_is_at_move_target(FlingyId::Bullet(b)) {
            self.bullets[b].remaining_bounces -= 1;
            let mut new_target = UnitId::NONE;
            if self.bullets[b].remaining_bounces != 0 {
                let owner_unit = self.bullets[b].bullet_owner_unit;
                if owner_unit.is_some() {
                    let area = self.square_at(self.sprites[self.bullets[b].sprite].position, 96);
                    let prev_bounce_unit = self.bullets[b].prev_bounce_unit;
                    new_target = self.find_unit_noexpand(area, |u| {
                        if !self.unit_can_attack_target(owner_unit, u) {
                            return false;
                        }
                        if !self.unit_target_is_enemy(owner_unit, u) {
                            return false;
                        }
                        if u == target || u == prev_bounce_unit {
                            return false;
                        }
                        true
                    });
                }
                self.bullets[b].prev_bounce_unit = target;
            }
            if new_target.is_some() {
                self.sprite_run_anim(self.bullets[b].sprite, Anim::SpecialState1);
                self.bullets[b].bullet_target = new_target;
            } else {
                self.bullet_kill(b);
            }
        }
        false
    }

    pub(crate) fn bullet_state_damage_over_time(
        &mut self,
        b: BulletId,
        _ems: &mut ExecuteMovementStruct,
    ) -> bool {
        let remaining_time = self.bullets[b].remaining_time;
        self.bullets[b].remaining_time -= 1;
        if remaining_time == 0 {
            self.bullet_kill(b);
        } else if self.bullets[b].remaining_time % 7 == 0 {
            self.bullet_hit(b);
        }
        false
    }

    pub(crate) fn bullet_execute(&mut self, b: BulletId) {
        let mut ems = ExecuteMovementStruct::default();
        loop {
            let cont;
            match self.bullets[b].bullet_state {
                BulletState::Init => cont = self.bullet_state_init(b, &mut ems),
                BulletState::Move => cont = self.bullet_state_move(b, &mut ems),
                BulletState::Follow => cont = self.bullet_state_follow(b, &mut ems),
                BulletState::Bounce => cont = self.bullet_state_bounce(b, &mut ems),
                BulletState::DamageOverTime => {
                    cont = self.bullet_state_damage_over_time(b, &mut ems)
                }
                BulletState::Dying => cont = self.bullet_state_dying(b, &mut ems),
                BulletState::HitNearTarget => cont = self.bullet_state_hit_near_target(b, &mut ems),
            }
            if !cont {
                break;
            }
        }
    }

    pub(crate) fn unit_dodge_chance(&self, u: UnitId) -> Fp8 {
        if self.u_flying(u) {
            return Fp8(0);
        }
        if self.unit_is_under_dark_swarm(u) {
            return Fp8(255);
        }
        if self.tiles[self.tile_index(self.sprites[self.units[u].sprite].position)].flags
            & tile_flags::PROVIDES_COVER
            != 0
        {
            return Fp8(119);
        }
        Fp8(0)
    }

    pub(crate) fn unit_target_miss_chance(&self, u: UnitId, target: UnitId) -> Fp8 {
        let mut r = self.unit_dodge_chance(target);
        if !self.u_flying(u) && !self.u_flying(target) {
            if self.get_ground_height_at(self.sprites[self.units[target].sprite].position)
                > self.get_ground_height_at(self.sprites[self.units[u].sprite].position)
            {
                if r < Fp8(119) {
                    r = Fp8(119);
                }
            }
        }
        r
    }

    pub(crate) fn initialize_bullet(
        &mut self,
        b: BulletId,
        weapon_type: WeaponTypeId,
        source_unit: UnitId,
        pos: Xy,
        owner: i32,
        heading: Direction,
    ) -> bool {
        let flingy_type = self.wt(weapon_type).flingy;
        if flingy_type == FlingyTypeId::None {
            panic!("attempt to create bullet with null flingy");
        }
        if !self.initialize_flingy(FlingyId::Bullet(b), flingy_type, pos, owner, heading) {
            return false;
        }

        self.bullets[b].movement_flags |= 8;
        self.bullets[b].bullet_state = BulletState::Init;
        self.bullets[b].bullet_target = UnitId::NONE;
        self.bullets[b].order_signal = 0;
        self.bullets[b].weapon_type = weapon_type;
        self.bullets[b].remaining_time = self.wt(weapon_type).lifetime;
        self.bullets[b].hit_flags = 0;
        self.bullets[b].remaining_bounces = 0;
        self.bullets[b].owner = owner;

        if self.wt(weapon_type).bullet_heading_offset != Direction(0) {
            let clockwise;
            if source_unit == self.prev_bullet_source_unit {
                clockwise = !self.prev_bullet_heading_offset_clockwise;
            } else {
                clockwise = (self.lcg_rand(0) & 1) != 0;
            }
            let mut heading_offset = self.wt(weapon_type).bullet_heading_offset;
            if !clockwise {
                heading_offset = -heading_offset;
            }
            self.bullets[b].next_velocity_direction =
                self.bullets[b].next_velocity_direction + heading_offset;
            self.bullets[b].heading = self.bullets[b].next_velocity_direction;
            self.prev_bullet_source_unit = source_unit;
            self.prev_bullet_heading_offset_clockwise = clockwise;
        }

        let mut bullet_owner_unit = source_unit;
        if self.ut_turret(self.units[source_unit].unit_type) {
            bullet_owner_unit = self.units[source_unit].subunit;
        }
        if self.unit_is(self.units[source_unit].unit_type, UnitTypeId::ProtossScarab) {
            bullet_owner_unit = self.units[source_unit].fighter_parent;
        }
        self.bullets[b].bullet_owner_unit = bullet_owner_unit;

        if self.u_hallucination(source_unit) {
            self.bullets[b].hit_flags |= 2;
        }
        self.bullets[b].prev_bounce_unit = UnitId::NONE;

        let target_unit = self.units[source_unit].order_target.unit;
        let mut target_pos;
        let bullet_sprite = self.bullets[b].sprite;
        if target_unit.is_some() {
            self.sprites[bullet_sprite].elevation_level =
                self.sprites[self.units[target_unit].sprite].elevation_level + 1;
            self.bullets[b].bullet_target = target_unit;
            target_pos = self.sprites[self.units[target_unit].sprite].position;
        } else {
            self.sprites[bullet_sprite].elevation_level =
                self.sprites[self.units[source_unit].sprite].elevation_level + 1;
            self.bullets[b].bullet_target = UnitId::NONE;
            target_pos = self.units[source_unit].order_target.pos;
        }
        match self.wt(weapon_type).bullet_type {
            BulletType::Fly | BulletType::FollowTarget | BulletType::Bounce => {
                if self.wt(weapon_type).bullet_type == BulletType::Bounce {
                    self.bullets[b].remaining_bounces = 3;
                }
                if target_unit.is_some()
                    && bullet_owner_unit.is_some()
                    && Fp8(self.lcg_rand(1) & 0xff)
                        <= self.unit_target_miss_chance(bullet_owner_unit, target_unit)
                {
                    self.bullets[b].hit_flags |= 1;
                    target_pos -= self.to_xy(self.direction_xy_int(heading, 30));
                }
                self.set_flingy_move_target(FlingyId::Bullet(b), target_pos, UnitId::NONE);
            }
            BulletType::AppearAtTargetUnit | BulletType::AppearAtTargetPos => {
                if target_unit.is_some()
                    && bullet_owner_unit.is_some()
                    && Fp8(self.lcg_rand(1) & 0xff)
                        <= self.unit_target_miss_chance(bullet_owner_unit, target_unit)
                {
                    self.bullets[b].hit_flags |= 1;
                    let pos = self.sprites[self.bullets[b].sprite].position
                        - self.to_xy(self.direction_xy_int(self.bullets[b].heading, 30));
                    self.bullets[b].exact_position = self.to_xy_fp8(pos);
                    self.bullets[b].position = pos;
                    self.move_sprite(self.bullets[b].sprite, pos);
                }
            }
            BulletType::PersistAtTargetPos => {
                self.bullets[b].exact_position = self.to_xy_fp8(target_pos);
                self.bullets[b].position = target_pos;
                self.move_sprite(self.bullets[b].sprite, target_pos);
            }
            BulletType::AppearAtSourceUnit => {}
            BulletType::SelfDestruct => {
                let owner_unit = self.bullets[b].bullet_owner_unit;
                if owner_unit.is_some() {
                    self.u_set_status_flag(owner_unit, unit_status::LIFETIME_EXPIRED);
                    self.units[owner_unit].user_action_flags |= 4;
                    self.kill_unit(owner_unit);
                }
            }
            BulletType::AttackTargetPos => {
                self.bullets[b].hit_near_target_position_index =
                    self.units[source_unit].next_hit_near_target_position_index as usize;
                if self.units[source_unit].next_hit_near_target_position_index == 13 {
                    self.units[source_unit].next_hit_near_target_position_index = 0;
                } else {
                    self.units[source_unit].next_hit_near_target_position_index += 1;
                }
                let pos = target_pos
                    + HIT_NEAR_TARGET_POSITIONS[self.bullets[b].hit_near_target_position_index];
                self.set_flingy_move_target(FlingyId::Bullet(b), pos, UnitId::NONE);
            }
            BulletType::ExtendToMaxRange => {
                let length = self.wt(self.bullets[b].weapon_type).max_range + 20;
                target_pos = self.sprites[self.units[source_unit].sprite].position
                    + self.to_xy(self.direction_xy_int(self.bullets[b].heading, length));
                self.set_flingy_move_target(FlingyId::Bullet(b), target_pos, UnitId::NONE);
            }
        }
        self.bullets[b].bullet_target_pos = target_pos;
        true
    }

    pub(crate) fn create_bullet(
        &mut self,
        weapon_type: WeaponTypeId,
        source_unit: UnitId,
        pos: Xy,
        owner: i32,
        heading: Direction,
    ) -> BulletId {
        if self.wt(weapon_type).id == WeaponTypeId::HaloRockets && self.active_bullets_size >= 80 {
            return BulletId::NONE;
        }
        if self.u_cannot_attack(source_unit) && !self.is_spell(weapon_type) {
            return BulletId::NONE;
        }
        let b = self.bullets_pool.top(&mut self.bullet_links);
        if b.is_none() {
            return BulletId::NONE;
        }
        if !self.initialize_bullet(b, weapon_type, source_unit, pos, owner, heading) {
            return BulletId::NONE;
        }
        self.bullets_pool.pop(&mut self.bullet_links);
        self.active_bullets_size += 1;
        self.active_bullets.bw_insert(&mut self.bullet_links, b);
        b
    }

    pub(crate) fn get_bullet_appear_at_target_pos(&self, u: UnitId, _target: UnitId) -> Xy {
        let target_bb = self.unit_sprite_inner_bounding_box(self.units[u].order_target.unit);
        let margin_w = (target_bb.to.x - target_bb.from.x) / 4;
        let margin_h = (target_bb.to.y - target_bb.from.y) / 4;
        let bb = Rect {
            from: target_bb.from + Xy::new(margin_w, margin_h),
            to: target_bb.to + Xy::new(-margin_w, -margin_h),
        };
        let mut a = bb.from + Xy::new((bb.to.x - bb.from.x) / 2, (bb.to.y - bb.from.y) / 2);
        let mut b = self.sprites[self.units[u].sprite].position;
        if self.get_unique_sided_positions_within_bounds(&mut a, &mut b, bb) {
            b
        } else {
            a
        }
    }

    pub(crate) fn fire_weapon(
        &mut self,
        u: UnitId,
        weapon_type: WeaponTypeId,
        forward_offset: i32,
    ) {
        if self.wt(weapon_type).flingy == FlingyTypeId::None {
            return;
        }
        let mut pos;
        if self.wt(weapon_type).bullet_type == BulletType::AppearAtTargetUnit {
            if self.units[u].order_target.unit.is_none() {
                return;
            }
            pos = self.get_bullet_appear_at_target_pos(u, self.units[u].order_target.unit);
        } else {
            if self.wt(weapon_type).bullet_type == BulletType::AppearAtTargetPos {
                pos = self.units[u].order_target.pos;
            } else {
                let length = if forward_offset == -1 {
                    self.wt(weapon_type).forward_offset
                } else {
                    forward_offset
                };
                pos = self.sprites[self.units[u].sprite].position
                    + self.to_xy(self.direction_xy_int(self.units[u].heading, length));
                pos.y -= self.wt(weapon_type).upward_offset;
            }
        }
        self.create_bullet(
            weapon_type,
            u,
            pos,
            self.units[u].owner,
            self.units[u].heading,
        );
    }

    pub(crate) fn update_bullets(&mut self) {
        let mut i = self.active_bullets.first;
        while i.is_some() {
            let b = i;
            i = self.bullet_links[b].next;
            self.iscript_bullet = b;
            self.iscript_flingy = Some(FlingyId::Bullet(b));
            if self.bullets[b].sprite.is_some() {
                if !self.us_hidden(ThingyRef::Bullet(b)) {
                    let visibility =
                        self.tile_visibility(self.sprites[self.bullets[b].sprite].position) as i32;
                    self.set_sprite_visibility(self.bullets[b].sprite, visibility);
                }
                if !self.iscript_execute_sprite(self.bullets[b].sprite) {
                    self.bullets[b].sprite = SpriteId::NONE;
                }
            }
            if self.bullets[b].sprite.is_none()
                && self.bullets[b].bullet_state != BulletState::Dying
            {
                panic!("non-dying bullet has null sprite");
            }
            self.bullet_execute(b);
        }
        self.iscript_bullet = BulletId::NONE;
        self.iscript_flingy = None;
    }
}
