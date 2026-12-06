use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Xy};
use std::rc::Rc;

fn read_u8(code: &[u8], p: &mut usize) -> i32 {
    let v = code[*p];
    *p += 1;
    v as i32
}

fn read_i8(code: &[u8], p: &mut usize) -> i32 {
    let v = code[*p] as i8;
    *p += 1;
    v as i32
}

fn read_u16(code: &[u8], p: &mut usize) -> i32 {
    let v = u16::from_le_bytes([code[*p], code[*p + 1]]);
    *p += 2;
    v as i32
}

impl Sim {
    pub(crate) fn iscript_play_frame(&mut self, image: ImageId, frame_index: usize) {
        if self.images[image].frame_index_base == frame_index {
            return;
        }
        self.images[image].frame_index_base = frame_index;
        self.update_image_frame_index(image);
    }

    pub(crate) fn iscript_add_image(
        &mut self,
        script_image: ImageId,
        image_id: ImageTypeId,
        offset: Xy,
        order: ImageOrder,
    ) -> ImageId {
        let image = self.create_image(
            image_id,
            self.images[script_image].sprite,
            offset,
            order,
            script_image,
        );
        if image.is_none() {
            return ImageId::NONE;
        }

        if (self.images[image].flags & image_flags::HAS_DIRECTIONAL_FRAMES) != 0 {
            let index =
                if (self.images[script_image].flags & image_flags::HORIZONTALLY_FLIPPED) != 0 {
                    32usize.wrapping_sub(self.images[script_image].frame_index_offset)
                } else {
                    self.images[script_image].frame_index_offset
                };
            self.set_image_heading_by_index(image, index);
        }
        self.update_image_frame_index(image);
        let iscript_unit = self.iscript_unit;
        if iscript_unit.is_some()
            && (self.u_burrowed(iscript_unit) || self.u_in_bunker(iscript_unit))
        {
            if !self.imaget(image_id).always_visible {
                self.hide_image(image);
            } else if self.images[image].modifier == 0 {
                let modifier = self.images[script_image].modifier;
                if modifier >= 2 && modifier <= 7 {
                    self.set_image_modifier(image, modifier);
                    self.images[image].modifier_data1 = self.images[script_image].modifier_data1;
                    self.images[image].modifier_data2 = self.images[script_image].modifier_data2;
                }
            }
        }
        image
    }

    pub(crate) fn iscript_use_weapon(&mut self, u: UnitId, weapon_type: WeaponTypeId) {
        if self.wt(weapon_type).flingy == FlingyTypeId::None {
            return;
        }
        self.create_bullet(
            weapon_type,
            u,
            self.units[u].order_target.pos,
            self.units[u].owner,
            self.units[u].heading,
        );
        if self.wt(weapon_type).bullet_count == 2 {
            self.create_bullet(
                weapon_type,
                u,
                self.units[u].order_target.pos,
                self.units[u].owner,
                self.units[u].heading,
            );
        }
    }

    pub(crate) fn iscript_attack_with_weapon(&mut self, weapon: WeaponTypeId) {
        self.fire_weapon(self.iscript_unit, weapon, -1);
        if self.wt(weapon).bullet_count == 2 {
            self.fire_weapon(self.iscript_unit, weapon, -1);
        }
    }

    pub(crate) fn iscript_attack_with(&mut self, weapon_n: i32) {
        if self.units[self.iscript_unit].order_target.unit.is_none() {
            return;
        }
        let weapon = if weapon_n == 1 {
            self.unit_ground_weapon(self.iscript_unit)
        } else {
            self.unit_air_weapon(self.iscript_unit)
        };
        let Some(weapon) = weapon else {
            panic!("attack_with {}: null weapon", weapon_n);
        };
        self.iscript_attack_with_weapon(weapon);
    }

    pub(crate) fn iscript_attack_with_forward_offset(
        &mut self,
        weapon_n: i32,
        forward_offset: i32,
    ) {
        if self.units[self.iscript_unit].order_target.unit.is_none() {
            return;
        }
        let weapon = if weapon_n == 1 {
            self.unit_ground_weapon(self.iscript_unit)
        } else {
            self.unit_air_weapon(self.iscript_unit)
        };
        let Some(weapon) = weapon else {
            panic!("attack_with {}: null weapon", weapon_n);
        };
        self.fire_weapon(self.iscript_unit, weapon, forward_offset);
        if self.wt(weapon).bullet_count == 2 {
            self.fire_weapon(self.iscript_unit, weapon, forward_offset);
        }
    }

    pub(crate) fn iscript_playsndrand(
        &mut self,
        image: ImageId,
        code: &[u8],
        p: &mut usize,
        noop: bool,
    ) {
        let n = read_u8(code, p);
        if !noop {
            let index = (self.lcg_rand(4) % n) as usize;
            let mut at = *p + 2 * index;
            let id = read_u16(code, &mut at);
            let position = self.sprites[self.images[image].sprite].position;
            self.play_sound(id, Some(position), UnitId::NONE, false);
        }
        *p += 2 * n as usize;
    }

    /// For a state that is not the image's own, as the unit speed calculation uses.
    pub(crate) fn iscript_execute(
        &mut self,
        image: ImageId,
        state: &mut IscriptState,
        noop: bool,
        distance_moved: Option<&mut Fp8>,
        allow_main_image_destruction: bool,
    ) -> bool {
        self.iscript_execute_impl(
            image,
            Some(state),
            noop,
            distance_moved,
            allow_main_image_destruction,
        )
    }

    /// The original's `iscript_execute(image, image->iscript_state, ...)`. Callers must not copy the
    /// state out and back, because script steps can start a new animation on this same image.
    pub(crate) fn iscript_execute_own_state(
        &mut self,
        image: ImageId,
        noop: bool,
        distance_moved: Option<&mut Fp8>,
        allow_main_image_destruction: bool,
    ) -> bool {
        self.iscript_execute_impl(
            image,
            None,
            noop,
            distance_moved,
            allow_main_image_destruction,
        )
    }

    pub(crate) fn iscript_execute_impl(
        &mut self,
        image: ImageId,
        mut state: Option<&mut IscriptState>,
        noop: bool,
        mut distance_moved: Option<&mut Fp8>,
        allow_main_image_destruction: bool,
    ) -> bool {
        macro_rules! state {
            () => {
                match state.as_deref_mut() {
                    Some(s) => s,
                    None => &mut self.images[image].iscript_state,
                }
            };
        }

        if state!().wait != 0 {
            state!().wait -= 1;
            return true;
        }

        let data = Rc::clone(&self.data);
        let code: &[u8] = &data.iscript.data;
        let mut p = state!().program_counter;

        loop {
            if p == 0 {
                panic!("iscript: program counter is null");
            }
            let opc = Opcode::from_raw(code[p] as i32)
                .unwrap_or_else(|| panic!("iscript: unknown command {}", code[p]));
            p += 1;
            // A C++ `break` out of this switch is `continue` here, as nothing follows the match.
            match opc {
                Opcode::Playfram => {
                    let a = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    self.iscript_play_frame(image, a as usize);
                }
                Opcode::Playframtile => {
                    let a = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    if (a as usize) + self.tileset_index
                        < self.data.grps[self.images[image].grp as usize].frames.len()
                    {
                        self.iscript_play_frame(image, a as usize + self.tileset_index);
                    }
                }
                Opcode::Sethorpos => {
                    let a = read_i8(code, &mut p);
                    if noop {
                        continue;
                    }
                    if self.images[image].offset.x != a {
                        self.images[image].offset.x = a;
                        self.images[image].flags |= image_flags::REDRAW;
                    }
                }
                Opcode::Setvertpos => {
                    let a = read_i8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_none()
                        || (!self.u_requires_detector(iscript_unit)
                            && !self.u_cloaked(iscript_unit))
                    {
                        if self.images[image].offset.y != a {
                            self.images[image].offset.y = a;
                            self.images[image].flags |= image_flags::REDRAW;
                        }
                    }
                }
                Opcode::Setpos => {
                    let a = read_i8(code, &mut p);
                    let b = read_i8(code, &mut p);
                    if noop {
                        continue;
                    }
                    self.set_image_offset(image, Xy::new(a, b));
                }
                Opcode::Wait => {
                    let a = read_u8(code, &mut p);
                    state!().wait = a - 1;
                    state!().program_counter = p;
                    return true;
                }
                Opcode::Waitrand => {
                    let a = read_u8(code, &mut p);
                    let b = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let wait = a + ((self.lcg_rand(3) & 0xff) % (b - a + 1)) - 1;
                    state!().wait = wait;
                    state!().program_counter = p;
                    return true;
                }
                Opcode::Goto => {
                    let a = read_u16(code, &mut p);
                    p = a as usize;
                }
                Opcode::Imgol | Opcode::Imgul => {
                    let a = read_u16(code, &mut p);
                    let b = read_u8(code, &mut p);
                    let c = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let offset = self.images[image].offset + Xy::new(b, c);
                    let order = if opc == Opcode::Imgol {
                        ImageOrder::Above
                    } else {
                        ImageOrder::Below
                    };
                    self.iscript_add_image(image, ImageTypeId(a as u16), offset, order);
                }
                Opcode::Imgolorig | Opcode::Switchul => {
                    let a = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    let order = if opc == Opcode::Imgolorig {
                        ImageOrder::Above
                    } else {
                        ImageOrder::Below
                    };
                    let new_image =
                        self.iscript_add_image(image, ImageTypeId(a as u16), Xy::default(), order);
                    if new_image.is_some() {
                        if !self.i_flag(new_image, image_flags::USES_SPECIAL_OFFSET) {
                            self.i_set_flag(new_image, image_flags::USES_SPECIAL_OFFSET);
                            self.update_image_special_offset(new_image);
                        }
                    }
                }
                Opcode::Imgoluselo => {
                    let a = read_u16(code, &mut p);
                    let b = read_u8(code, &mut p);
                    let c = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let offset = self.get_image_lo_offset(image, b as usize, c as usize, false);
                    self.iscript_add_image(image, ImageTypeId(a as u16), offset, ImageOrder::Above);
                }
                Opcode::Sprol => {
                    let a = read_u16(code, &mut p);
                    let b = read_i8(code, &mut p);
                    let c = read_i8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let iscript_bullet = self.iscript_bullet;
                    let elevation = self.sprites[self.images[image].sprite].elevation_level + 1;
                    if iscript_bullet.is_some()
                        && self.bullets[iscript_bullet].bullet_owner_unit.is_some()
                        && self.unit_is_goliath(
                            self.units[self.bullets[iscript_bullet].bullet_owner_unit].unit_type,
                        )
                        && self.player_has_upgrade(
                            self.units[self.bullets[iscript_bullet].bullet_owner_unit].owner,
                            UpgradeTypeId::CharonBoosters,
                        )
                    {
                        self.create_thingy_at_image(
                            image,
                            SpriteTypeId::SPRITEID_Halo_Rockets_Trail,
                            Xy::new(b, c),
                            elevation,
                        );
                    } else {
                        self.create_thingy_at_image(
                            image,
                            SpriteTypeId(a as u16),
                            Xy::new(b, c),
                            elevation,
                        );
                    }
                }
                Opcode::Lowsprul => {
                    let a = read_u16(code, &mut p);
                    let b = read_u8(code, &mut p);
                    let c = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    self.create_thingy_at_image(image, SpriteTypeId(a as u16), Xy::new(b, c), 1);
                }
                Opcode::Spruluselo => {
                    let a = read_u16(code, &mut p);
                    let b = read_u8(code, &mut p);
                    let c = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let sprite = SpriteTypeId(a as u16);
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some()
                        && (self.u_requires_detector(iscript_unit) || self.u_cloaked(iscript_unit))
                        && !self.imaget(self.spritet(sprite).image).always_visible
                    {
                        continue;
                    }
                    let elevation = self.sprites[self.images[image].sprite].elevation_level;
                    let t = self.create_thingy_at_image(image, sprite, Xy::new(b, c), elevation);
                    if t.is_some() {
                        self.set_sprite_images_heading_by_image_index(
                            self.thingies[t].sprite,
                            image,
                        );
                    }
                }
                Opcode::Sprul => {
                    let a = read_u16(code, &mut p);
                    let b = read_u8(code, &mut p);
                    let c = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let sprite = SpriteTypeId(a as u16);
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some()
                        && (self.u_requires_detector(iscript_unit) || self.u_cloaked(iscript_unit))
                        && !self.imaget(self.spritet(sprite).image).always_visible
                    {
                        continue;
                    }
                    let elevation = self.sprites[self.images[image].sprite].elevation_level - 1;
                    let t = self.create_thingy_at_image(image, sprite, Xy::new(b, c), elevation);
                    if t.is_some() {
                        self.set_sprite_images_heading_by_image_index(
                            self.thingies[t].sprite,
                            image,
                        );
                    }
                }
                Opcode::Sproluselo => {
                    let a = read_u16(code, &mut p);
                    let b = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let sprite = SpriteTypeId(a as u16);
                    let offset = self.get_image_lo_offset(image, b as usize, 0, false);
                    let elevation = self.sprites[self.images[image].sprite].elevation_level + 1;
                    let t = self.create_thingy_at_image(image, sprite, offset, elevation);
                    if t.is_some() {
                        self.set_sprite_images_heading_by_image_index(
                            self.thingies[t].sprite,
                            image,
                        );
                    }
                }
                Opcode::End => {
                    if noop {
                        continue;
                    }
                    if image == self.sprites[self.images[image].sprite].main_image
                        && !allow_main_image_destruction
                    {
                        panic!("iscript_execute: main image not allowed to be destroyed here");
                    }
                    state!().program_counter = 0;
                    self.destroy_image(image);
                    return false;
                }
                Opcode::Setflipstate => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    if self.i_flag(image, image_flags::HORIZONTALLY_FLIPPED) != (a != 0) {
                        self.i_set_flag_to(image, image_flags::HORIZONTALLY_FLIPPED, a != 0);
                        self.set_image_modifier(image, self.images[image].modifier);
                        if (self.images[image].flags & image_flags::USES_SPECIAL_OFFSET) != 0 {
                            self.update_image_special_offset(image);
                        }
                    }
                }
                Opcode::Playsnd => {
                    let a = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    let position = self.sprites[self.images[image].sprite].position;
                    self.play_sound(a, Some(position), UnitId::NONE, false);
                }
                Opcode::Playsndrand => {
                    self.iscript_playsndrand(image, code, &mut p, noop);
                }
                Opcode::Playsndbtwn => {
                    let a = read_u16(code, &mut p);
                    let b = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    let id = a + self.lcg_rand(5) % (b - a + 1);
                    let position = self.sprites[self.images[image].sprite].position;
                    self.play_sound(id, Some(position), UnitId::NONE, false);
                }
                Opcode::Domissiledmg | Opcode::Dogrddamage => {
                    if noop {
                        continue;
                    }
                    if self.iscript_bullet.is_some() {
                        self.bullet_hit(self.iscript_bullet);
                    }
                }
                Opcode::Attackmelee => {
                    if !noop && self.iscript_unit.is_some() {
                        self.melee_deal_damage(self.iscript_unit);
                    }
                    self.iscript_playsndrand(image, code, &mut p, noop);
                }
                Opcode::Followmaingraphic => {
                    if noop {
                        continue;
                    }
                    let main_image = self.sprites[self.images[image].sprite].main_image;
                    if main_image.is_some() {
                        let frame_index = self.images[main_image].frame_index;
                        let flipped = self.i_flag(main_image, image_flags::HORIZONTALLY_FLIPPED);
                        if self.images[image].frame_index != frame_index
                            || self.i_flag(image, image_flags::HORIZONTALLY_FLIPPED) != flipped
                        {
                            self.images[image].frame_index_base =
                                self.images[main_image].frame_index_base;
                            self.set_image_frame_index_offset(
                                image,
                                self.images[main_image].frame_index_offset,
                                flipped,
                            );
                        }
                    }
                }
                Opcode::Randcondjmp => {
                    let a = read_u8(code, &mut p);
                    let b = read_u16(code, &mut p);
                    if (self.lcg_rand(7) & 0xff) <= a {
                        p = b as usize;
                    }
                }
                Opcode::Turnccwise => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some() {
                        self.set_unit_heading(
                            iscript_unit,
                            self.units[iscript_unit].heading - Direction((8 * a) as i8),
                        );
                    }
                }
                Opcode::Turncwise => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some() {
                        self.set_unit_heading(
                            iscript_unit,
                            self.units[iscript_unit].heading + Direction((8 * a) as i8),
                        );
                    }
                }
                Opcode::Turn1cwise => {
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some()
                        && self.units[iscript_unit].order_target.unit.is_none()
                    {
                        self.set_unit_heading(
                            iscript_unit,
                            self.units[iscript_unit].heading + Direction(8),
                        );
                    }
                }
                Opcode::Turnrand => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if self.lcg_rand(6) % 4 == 1 {
                        if iscript_unit.is_some() {
                            self.set_unit_heading(
                                iscript_unit,
                                self.units[iscript_unit].heading - Direction((8 * a) as i8),
                            );
                        }
                    } else {
                        if iscript_unit.is_some() {
                            self.set_unit_heading(
                                iscript_unit,
                                self.units[iscript_unit].heading + Direction((8 * a) as i8),
                            );
                        }
                    }
                }
                Opcode::Sigorder => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    if let Some(f) = self.iscript_flingy {
                        self.fl_mut(f).order_signal |= a;
                    }
                }
                Opcode::Attackwith => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    if self.iscript_unit.is_some() {
                        self.iscript_attack_with(a);
                    }
                }
                Opcode::Attack => {
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some()
                        && self.units[iscript_unit].order_target.unit.is_some()
                    {
                        if !self.u_flying(self.units[iscript_unit].order_target.unit) {
                            self.iscript_attack_with(1);
                        } else {
                            self.iscript_attack_with(2);
                        }
                    }
                }
                Opcode::Castspell => {
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some()
                        && let Some(weapon) =
                            self.ordert(self.units[iscript_unit].order_type).weapon
                    {
                        if self.spell_order_valid(iscript_unit) {
                            self.iscript_attack_with_weapon(weapon);
                        }
                    }
                }
                Opcode::Useweapon => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    if self.iscript_unit.is_some() {
                        self.iscript_use_weapon(
                            self.iscript_unit,
                            WeaponTypeId::from_raw(a)
                                .unwrap_or_else(|| panic!("invalid weapon id {a}")),
                        );
                    }
                }
                Opcode::Move => {
                    let a = read_u8(code, &mut p);
                    if let Some(distance) = distance_moved.as_deref_mut() {
                        if self.iscript_unit.is_some() {
                            *distance =
                                self.get_modified_unit_speed(self.iscript_unit, Fp8::integer(a));
                        }
                    }
                    if noop {
                        continue;
                    }
                    if self.iscript_unit.is_some() {
                        let speed =
                            self.get_modified_unit_speed(self.iscript_unit, Fp8::integer(a));
                        self.set_next_speed(FlingyId::Unit(self.iscript_unit), speed);
                    }
                }
                Opcode::Gotorepeatattk => {
                    if noop {
                        continue;
                    }
                    if self.iscript_unit.is_some() {
                        self.u_unset_movement_flag(FlingyId::Unit(self.iscript_unit), 8);
                    }
                }
                Opcode::Engframe => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    self.images[image].frame_index_base = a as usize;
                    let main_image = self.sprites[self.images[image].sprite].main_image;
                    let flipped = self.i_flag(main_image, image_flags::HORIZONTALLY_FLIPPED);
                    self.set_image_frame_index_offset(
                        image,
                        self.images[main_image].frame_index_offset,
                        flipped,
                    );
                }
                Opcode::Engset => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let main_image = self.sprites[self.images[image].sprite].main_image;
                    let frames = self.data.grps[self.images[main_image].grp as usize]
                        .frames
                        .len();
                    self.images[image].frame_index_base = self.images[main_image]
                        .frame_index_base
                        .wrapping_add((frames & 0x7fff).wrapping_mul(a as usize));
                    let flipped = self.i_flag(main_image, image_flags::HORIZONTALLY_FLIPPED);
                    self.set_image_frame_index_offset(
                        image,
                        self.images[main_image].frame_index_offset,
                        flipped,
                    );
                }
                Opcode::Nobrkcodestart => {
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some() {
                        self.u_set_status_flag(iscript_unit, unit_status::ISCRIPT_NOBRK);
                        self.sprites[self.units[iscript_unit].sprite].flags |=
                            sprite_flags::ISCRIPT_NOBRK;
                    }
                }
                Opcode::Nobrkcodeend => {
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some() {
                        self.u_unset_status_flag(iscript_unit, unit_status::ISCRIPT_NOBRK);
                        self.sprites[self.units[iscript_unit].sprite].flags &=
                            !sprite_flags::ISCRIPT_NOBRK;
                        if !self.unit_order_queue[iscript_unit.idx()].is_empty()
                            && (self.units[iscript_unit].user_action_flags & 1) != 0
                        {
                            self.iscript_run_to_idle(iscript_unit);
                            self.activate_next_order(iscript_unit);
                        }
                    }
                }
                Opcode::Ignorerest => {
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some()
                        && self.units[iscript_unit].order_target.unit.is_none()
                    {
                        self.iscript_run_to_idle(iscript_unit);
                        continue;
                    }
                    state!().wait = 10;
                    state!().program_counter = p - 1;
                    return true;
                }
                Opcode::Attkshiftproj => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    if self.iscript_unit.is_some() {
                        self.iscript_attack_with_forward_offset(1, a);
                    }
                }
                Opcode::Tmprmgraphicstart => {
                    if noop {
                        continue;
                    }
                    self.hide_image(image);
                }
                Opcode::Tmprmgraphicend => {
                    if noop {
                        continue;
                    }
                    self.show_image(image);
                }
                Opcode::Setfldirect => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    if self.iscript_unit.is_some() {
                        self.set_unit_heading(self.iscript_unit, Direction((8 * a) as i8));
                    }
                }
                Opcode::Setflspeed => {
                    let a = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some() {
                        self.units[iscript_unit].flingy_top_speed = Fp8(a);
                    }
                }
                Opcode::Call => {
                    let a = read_u16(code, &mut p);
                    state!().return_address = p;
                    p = a as usize;
                }
                Opcode::Return => {
                    p = state!().return_address;
                }
                Opcode::Creategasoverlays => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some()
                        && self.ut_resource(self.units[iscript_unit].unit_type)
                    {
                        let image_id = if self.units[iscript_unit].resource_count != 0 {
                            ImageTypeId::IMAGEID_Vespene_Geyser_Smoke1
                        } else {
                            ImageTypeId::IMAGEID_Vespene_Geyser_Smoke1_Overlay
                        };
                        let image_id = ImageTypeId((image_id.0 as usize + a as usize) as u16);
                        let offset = self.images[image].offset
                            + self.get_image_lo_offset(image, 2, a as usize, false);
                        self.create_image(
                            image_id,
                            self.images[image].sprite,
                            offset,
                            ImageOrder::Above,
                            image,
                        );
                    }
                }
                Opcode::Pwrupcondjmp => {
                    let a = read_u16(code, &mut p);
                    let sprite = self.images[image].sprite;
                    if sprite.is_some() && self.sprites[sprite].main_image != image {
                        p = a as usize;
                    }
                }
                Opcode::Trgtrangecondjmp => {
                    let a = read_u16(code, &mut p);
                    let b = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some()
                        && self.units[iscript_unit].order_target.unit.is_some()
                    {
                        let pos = self.get_bullet_appear_at_target_pos(
                            iscript_unit,
                            self.units[iscript_unit].order_target.unit,
                        );
                        let v = self.to_xy_fp8(pos) - self.units[iscript_unit].exact_position;
                        if self.xy_fp8_length(v).integer_part() <= a {
                            p = b as usize;
                        }
                    }
                }
                Opcode::Trgtarccondjmp => {
                    let a = read_u16(code, &mut p);
                    let b = read_u16(code, &mut p);
                    let c = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some()
                        && self.units[iscript_unit].order_target.unit.is_some()
                    {
                        let target = self.units[iscript_unit].order_target.unit;
                        let delta = self.sprites[self.units[target].sprite].position
                            - self.sprites[self.units[iscript_unit].sprite].position;
                        let dir = Direction(a as i8) - self.xy_direction(delta);
                        if Fp8(dir.0 as i32).abs() < Fp8(b) {
                            p = c as usize;
                        }
                    }
                }
                Opcode::Curdirectcondjmp => {
                    let a = read_u16(code, &mut p);
                    let b = read_u16(code, &mut p);
                    let c = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    let iscript_unit = self.iscript_unit;
                    if iscript_unit.is_some() {
                        let dir = self.units[iscript_unit].heading - Direction(a as i8);
                        if Fp8(dir.0 as i32).abs() < Fp8(b) {
                            p = c as usize;
                        }
                    }
                }
                Opcode::Imgulnextid => {
                    let a = read_u8(code, &mut p);
                    let b = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let image_id = ImageTypeId((self.images[image].image_type.0 as i32 + 1) as u16);
                    let offset = self.images[image].offset + Xy::new(a, b);
                    self.iscript_add_image(image, image_id, offset, ImageOrder::Below);
                }
                Opcode::Liftoffcondjmp => {
                    let a = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    if self.iscript_unit.is_some() && self.u_flying(self.iscript_unit) {
                        p = a as usize;
                    }
                }
                Opcode::Warpoverlay => {
                    let a = read_u16(code, &mut p);
                    if noop {
                        continue;
                    }
                    self.images[image].modifier_data1 = a & 0xff;
                    self.images[image].modifier_data2 = (a >> 8) & 0xff;
                }
                Opcode::Orderdone => {
                    let a = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    if let Some(f) = self.iscript_flingy {
                        self.fl_mut(f).order_signal &= !a;
                    }
                }
                Opcode::Grdsprol => {
                    let a = read_u16(code, &mut p);
                    let b = read_u8(code, &mut p);
                    let c = read_u8(code, &mut p);
                    if noop {
                        continue;
                    }
                    let pos = self.sprites[self.images[image].sprite].position
                        + self.images[image].offset
                        + Xy::new(b, c);
                    if self.unit_type_can_fit_at(UnitTypeId::TerranMarine, pos) {
                        let elevation = self.sprites[self.images[image].sprite].elevation_level + 1;
                        self.create_thingy_at_image(
                            image,
                            SpriteTypeId(a as u16),
                            Xy::new(b, c),
                            elevation,
                        );
                    }
                }
                other => panic!("iscript: unhandled opcode {:?}", other),
            }
        }
    }

    pub(crate) fn iscript_run_anim(&mut self, image: ImageId, new_anim: Anim) -> bool {
        let mut new_anim = new_anim;
        let init = Anim::Init;
        let death = Anim::Death;
        let walking = Anim::Walking;
        let is_working = Anim::IsWorking;
        let gnd_attk_rpt = Anim::GndAttkRpt;
        let gnd_attk_init = Anim::GndAttkInit;
        let air_attk_rpt = Anim::AirAttkRpt;
        let air_attk_init = Anim::AirAttkInit;
        let old_anim = self.images[image].iscript_state.animation;
        if new_anim == death && old_anim == death {
            return true;
        }
        if (!self.images[image].flags & image_flags::HAS_ISCRIPT_ANIMATIONS) != 0
            && new_anim != init
            && new_anim != death
        {
            return true;
        }
        if (new_anim == walking || new_anim == is_working) && new_anim == old_anim {
            return true;
        }
        if new_anim == gnd_attk_rpt && old_anim != gnd_attk_rpt {
            if old_anim != gnd_attk_init {
                new_anim = gnd_attk_init;
            }
        }
        if new_anim == air_attk_rpt && old_anim != air_attk_rpt {
            if old_anim != air_attk_init {
                new_anim = air_attk_init;
            }
        }
        let script = self.images[image].iscript_state.current_script;
        if script == -1 {
            panic!("attempt to start animation without a script");
        }
        let anims_pc = &self.data.iscript.scripts[&script];
        if (new_anim as usize) >= anims_pc.len() {
            panic!("script {} does not have animation {:?}", script, new_anim);
        }
        let program_counter = anims_pc[new_anim as usize] as usize;
        // Unused units, such as the independent jump gate, lack some animations.
        if program_counter == 0 {
            return true;
        }
        self.images[image].iscript_state.animation = new_anim;
        self.images[image].iscript_state.program_counter = program_counter;
        self.images[image].iscript_state.return_address = 0;
        self.images[image].iscript_state.wait = 0;
        self.iscript_execute_own_state(image, false, None, false)
    }

    pub(crate) fn image_update_warpin(&mut self, image: ImageId) {
        if self.images[image].modifier_data2 != 0 {
            self.images[image].modifier_data2 -= 1;
        } else {
            self.images[image].modifier_data2 = 2;
            if self.images[image].modifier_data1 < 63 {
                self.images[image].modifier_data1 += 1;
            } else {
                self.iscript_run_anim(image, Anim::Death);
                if let Some(f) = self.iscript_flingy {
                    self.fl_mut(f).order_signal |= 1;
                }
            }
        }
    }

    pub(crate) fn iscript_execute_sprite(&mut self, sprite: SpriteId) -> bool {
        let mut it = self.sprites[sprite].images.first;
        while it.is_some() {
            // Unlike a range-for walk, the original steps forward before the body runs.
            let image = it;
            it = self.image_links[image].next;
            let modifier = self.images[image].modifier;
            if modifier == 2 || modifier == 5 {
                self.image_update_cloak(image);
            } else if modifier == 4 || modifier == 7 {
                self.image_update_decloak(image);
            } else if modifier == 17 {
                self.image_update_warpin(image);
            }
            let is_main_image = image == self.sprites[sprite].main_image;
            let destroyed = !self.iscript_execute_own_state(image, false, None, true);
            if is_main_image && destroyed && !self.sprites[sprite].images.is_empty() {
                self.sprites[sprite].main_image = self.sprites[sprite].images.first;
            }
        }
        if !self.sprites[sprite].images.is_empty() {
            return true;
        }

        self.remove_sprite_from_tile_line(sprite);
        self.sprites_pool.push(&mut self.sprite_links, sprite);

        false
    }

    pub(crate) fn sprite_run_anim(&mut self, sprite: SpriteId, anim: Anim) {
        let mut it = self.sprites[sprite].images.first;
        while it.is_some() {
            let image = it;
            it = self.image_links[image].next;
            self.iscript_run_anim(image, anim);
        }
    }

    pub(crate) fn iscript_set_script(&mut self, image: ImageId, script_id: i32) {
        if !self.data.iscript.scripts.contains_key(&script_id) {
            panic!("script {} does not exist", script_id);
        }
        self.images[image].iscript_state.current_script = script_id;
    }
}
