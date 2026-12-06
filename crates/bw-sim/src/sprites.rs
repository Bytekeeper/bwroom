use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp8, Xy};

impl Sim {
    pub(crate) fn new_thingy(&mut self) -> ThingyId {
        if !self.free_thingies.is_empty() {
            let r = self.free_thingies.first;
            self.free_thingies.pop_front(&mut self.thingy_links);
            return r;
        }
        if self.thingies.len() >= 500 {
            return ThingyId::NONE;
        }
        self.thingy_links.push(Link::default());
        self.thingies.push(Thingy::default())
    }

    pub(crate) fn initialize_thingy(
        &mut self,
        t: ThingyId,
        sprite_type: SpriteTypeId,
        pos: Xy,
        owner: i32,
    ) -> bool {
        self.thingies[t].hp = Fp8(1);
        self.thingies[t].sprite = self.create_sprite(sprite_type, pos, owner);
        if self.thingies[t].sprite.is_none() {
            return false;
        }
        true
    }

    pub(crate) fn create_thingy(
        &mut self,
        sprite_type: SpriteTypeId,
        pos: Xy,
        owner: i32,
    ) -> ThingyId {
        let t = self.new_thingy();
        if t.is_none() {
            return ThingyId::NONE;
        }
        if !self.initialize_thingy(t, sprite_type, pos, owner) {
            self.free_thingies.push_front(&mut self.thingy_links, t);
            return ThingyId::NONE;
        }
        self.active_thingies_size += 1;
        self.active_thingies.bw_insert(&mut self.thingy_links, t);
        t
    }

    pub(crate) fn create_thingy_at_image(
        &mut self,
        parent_image: ImageId,
        sprite_type: SpriteTypeId,
        offset: Xy,
        elevation_level: i32,
    ) -> ThingyId {
        let pos = self.sprites[self.images[parent_image].sprite].position
            + self.images[parent_image].offset
            + offset;
        let t = self.create_thingy(sprite_type, pos, 0);
        if t.is_none() {
            return ThingyId::NONE;
        }
        let sprite = self.thingies[t].sprite;
        self.sprites[sprite].elevation_level = elevation_level;
        if !self.us_hidden(ThingyRef::Thingy(t)) {
            let visibility = self.tile_visibility(self.sprites[sprite].position) as i32;
            self.set_sprite_visibility(sprite, visibility);
        }
        t
    }

    pub(crate) fn initialize_image(
        &mut self,
        image: ImageId,
        image_type: ImageTypeId,
        sprite: SpriteId,
        offset: Xy,
    ) {
        self.images[image].image_type = image_type;
        self.images[image].grp = self.data.image_grp[self.imaget(image_type).id.0 as usize];
        let mut flags = 0;
        if self.imaget(image_type).has_directional_frames {
            flags |= image_flags::HAS_DIRECTIONAL_FRAMES;
        }
        if self.imaget(image_type).is_clickable {
            flags |= image_flags::CLICKABLE;
        }
        self.images[image].flags = flags;
        self.images[image].frame_index_base = 0;
        self.images[image].frame_index_offset = 0;
        self.images[image].frame_index = 0;
        self.images[image].sprite = sprite;
        self.images[image].offset = offset;
        self.images[image].modifier_data1 = 0;
        self.images[image].modifier_data2 = 0;
        self.images[image].iscript_state.current_script = -1;
        self.images[image].iscript_state.program_counter = 0;
        self.images[image].iscript_state.return_address = 0;
        self.images[image].iscript_state.animation = Anim::Init;
        self.images[image].iscript_state.wait = 0;
        let modifier = self.imaget(image_type).modifier;
        if modifier == 14 {
            self.images[image].modifier_data1 = self.sprites[sprite].owner;
            self.images[image].modifier_data2 = 0;
        } else if modifier == 9 {
        }
    }

    pub(crate) fn destroy_image(&mut self, image: ImageId) {
        self.images[image].grp = 0;
        let sprite = self.images[image].sprite;
        self.sprites[sprite]
            .images
            .remove(&mut self.image_links, image);
        self.images_pool.push(&mut self.image_links, image);
    }

    pub(crate) fn create_image(
        &mut self,
        image_type: ImageTypeId,
        sprite: SpriteId,
        offset: Xy,
        order: ImageOrder,
        relimg: ImageId,
    ) -> ImageId {
        if image_type == ImageTypeId::None {
            panic!("attempt to create image of null type");
        }

        let image = self.images_pool.top(&mut self.image_links);
        if image.is_none() {
            return ImageId::NONE;
        }
        self.images_pool.pop(&mut self.image_links);

        if self.sprites[sprite].images.is_empty() {
            self.sprites[sprite].main_image = image;
            self.sprites[sprite]
                .images
                .push_front(&mut self.image_links, image);
        } else {
            if order == ImageOrder::Top {
                self.sprites[sprite]
                    .images
                    .push_front(&mut self.image_links, image);
            } else if order == ImageOrder::Bottom {
                self.sprites[sprite]
                    .images
                    .push_back(&mut self.image_links, image);
            } else {
                let mut relimg = relimg;
                if relimg.is_none() {
                    relimg = self.sprites[sprite].main_image;
                }
                if order == ImageOrder::Above {
                    self.sprites[sprite]
                        .images
                        .insert(&mut self.image_links, relimg, image);
                } else {
                    let pos = self.image_links[relimg].next;
                    self.sprites[sprite]
                        .images
                        .insert(&mut self.image_links, pos, image);
                }
            }
        }
        self.initialize_image(image, image_type, sprite, offset);
        self.set_image_modifier(image, self.imaget(self.images[image].image_type).modifier);
        self.i_set_flag_to(
            image,
            image_flags::HAS_ISCRIPT_ANIMATIONS,
            self.imaget(self.images[image].image_type)
                .has_iscript_animations,
        );
        self.iscript_set_script(image, self.imaget(self.images[image].image_type).iscript_id);
        if !self.iscript_run_anim(image, Anim::Init) {
            panic!("create_image: image destroyed");
        }
        image
    }

    pub(crate) fn destroy_sprite(&mut self, sprite: SpriteId) {
        let mut it = self.sprites[sprite].images.first;
        while it.is_some() {
            let image = it;
            it = self.image_links[image].next;
            self.destroy_image(image);
        }
        self.remove_sprite_from_tile_line(sprite);
        self.sprites_pool.push(&mut self.sprite_links, sprite);
    }

    pub(crate) fn create_sprite(
        &mut self,
        sprite_type: SpriteTypeId,
        pos: Xy,
        owner: i32,
    ) -> SpriteId {
        if sprite_type == SpriteTypeId::None {
            panic!("attempt to create sprite of null type");
        }

        let sprite = self.sprites_pool.top(&mut self.sprite_links);
        if sprite.is_none() {
            return SpriteId::NONE;
        }
        self.sprites_pool.pop(&mut self.sprite_links);

        let initialized = 'initialize_sprite: {
            if (pos.x as usize) >= self.map_width || (pos.y as usize) >= self.map_height {
                break 'initialize_sprite false;
            }
            self.sprites[sprite].owner = owner;
            self.sprites[sprite].sprite_type = sprite_type;
            self.sprites[sprite].flags = 0;
            self.sprites[sprite].position = pos;
            self.sprites[sprite].visibility_flags = !0;
            self.sprites[sprite].elevation_level = 4;
            self.sprites[sprite].selection_timer = 0;
            self.sprites[sprite].images.clear();
            if !self.spritet(sprite_type).visible {
                self.sprites[sprite].flags |= sprite_flags::HIDDEN;
                self.set_sprite_visibility(sprite, 0);
            }
            if self
                .create_image(
                    self.spritet(sprite_type).image,
                    sprite,
                    Xy::new(0, 0),
                    ImageOrder::Above,
                    ImageId::NONE,
                )
                .is_none()
            {
                break 'initialize_sprite false;
            }
            let grp = &self.data.grps[self.images[self.sprites[sprite].main_image].grp as usize];
            let width = (grp.width as usize).min(0xff);
            let height = (grp.height as usize).min(0xff);
            self.sprites[sprite].width = width;
            self.sprites[sprite].height = height;
            true
        };

        if !initialized {
            self.sprites_pool.push(&mut self.sprite_links, sprite);
            return SpriteId::NONE;
        }
        self.add_sprite_to_tile_line(sprite);

        sprite
    }

    pub(crate) fn update_unit_sprite(&mut self, u: UnitId) {
        let placement_size = self.ut(self.units[u].unit_type).placement_size;
        if self.update_thingy_visibility(ThingyRef::Unit(u), placement_size) {
            let subunit = self.units[u].subunit;
            if subunit.is_some() && !self.us_hidden(ThingyRef::Unit(subunit)) {
                let visibility_flags = self.sprites[self.units[u].sprite].visibility_flags;
                self.set_sprite_visibility(self.units[subunit].sprite, visibility_flags);
            }
        }
    }

    pub(crate) fn sprite_is_doodad(&mut self, sprite_type: SpriteTypeId) -> bool {
        let id = self.spritet(sprite_type).id;
        if id <= SpriteTypeId::SPRITEID_1_6_Badlands11 {
            return true;
        }
        if id >= SpriteTypeId::SPRITEID_7_13_Twilight && id <= SpriteTypeId::SPRITEID_11_3_Desert {
            return true;
        }
        false
    }

    pub(crate) fn update_thingy(&mut self, t: ThingyId) {
        let sprite = self.thingies[t].sprite;
        if self.sprite_is_doodad(self.sprites[sprite].sprite_type) {
            self.set_sprite_visibility(sprite, !0);
        } else if !self.us_hidden(ThingyRef::Thingy(t)) {
            let visibility = self.tile_visibility(self.sprites[sprite].position) as i32;
            self.set_sprite_visibility(sprite, visibility);
        }
        if !self.iscript_execute_sprite(self.thingies[t].sprite) {
            self.thingies[t].sprite = SpriteId::NONE;
            self.active_thingies_size -= 1;
            self.active_thingies.remove(&mut self.thingy_links, t);
            self.free_thingies.bw_insert(&mut self.thingy_links, t);
        }
    }

    pub(crate) fn update_thingies(&mut self) {
        let mut i = self.active_thingies.first;
        while i.is_some() {
            let t = i;
            i = self.thingy_links[t].next;
            self.update_thingy(t);
        }
    }

    pub(crate) fn get_sprite_tile_line_index(&mut self, y: i32) -> usize {
        if y < 0 {
            return 0;
        }
        let r = (y as u32 / 32) as usize;
        if r >= self.map_tile_height {
            return self.map_tile_height - 1;
        }
        r
    }

    pub(crate) fn add_sprite_to_tile_line(&mut self, sprite: SpriteId) {
        let index = self.get_sprite_tile_line_index(self.sprites[sprite].position.y);
        self.sprites_on_tile_line[index].bw_insert(&mut self.sprite_links, sprite);
    }

    pub(crate) fn remove_sprite_from_tile_line(&mut self, sprite: SpriteId) {
        let index = self.get_sprite_tile_line_index(self.sprites[sprite].position.y);
        self.sprites_on_tile_line[index].remove(&mut self.sprite_links, sprite);
    }

    pub(crate) fn move_sprite(&mut self, sprite: SpriteId, new_position: Xy) {
        if self.sprites[sprite].position == new_position {
            return;
        }
        let old_index = self.get_sprite_tile_line_index(self.sprites[sprite].position.y);
        let new_index = self.get_sprite_tile_line_index(new_position.y);
        self.sprites[sprite].position = new_position;
        if old_index != new_index {
            self.sprites_on_tile_line[old_index].remove(&mut self.sprite_links, sprite);
            self.sprites_on_tile_line[new_index].bw_insert(&mut self.sprite_links, sprite);
        }
    }

    pub(crate) fn set_sprite_visibility(&mut self, sprite: SpriteId, visibility_flags: i32) {
        if self.sprites[sprite].visibility_flags == visibility_flags {
            return;
        }
        self.sprites[sprite].visibility_flags = visibility_flags;
    }

    pub(crate) fn set_image_offset(&mut self, image: ImageId, offset: Xy) {
        if self.images[image].offset == offset {
            return;
        }
        self.images[image].offset = offset;
        self.images[image].flags |= image_flags::REDRAW;
    }

    pub(crate) fn set_image_modifier(&mut self, image: ImageId, modifier: i32) {
        self.images[image].modifier = modifier;
        if modifier == 17 {
            self.images[image].modifier_data1 = 48;
            self.images[image].modifier_data2 = 2;
        }
        self.images[image].flags |= image_flags::REDRAW;
    }

    pub(crate) fn show_image(&mut self, image: ImageId) {
        if !self.images[image].flags & image_flags::HIDDEN != 0 {
            return;
        }
        self.images[image].flags &= !image_flags::HIDDEN;
        self.images[image].flags |= image_flags::REDRAW;
    }

    pub(crate) fn hide_image(&mut self, image: ImageId) {
        if self.images[image].flags & image_flags::HIDDEN != 0 {
            return;
        }
        self.images[image].flags |= image_flags::HIDDEN;
    }

    pub(crate) fn update_image_special_offset(&mut self, image: ImageId) {
        let offset = self.get_image_lo_offset(
            self.sprites[self.images[image].sprite].main_image,
            2,
            0,
            false,
        );
        self.set_image_offset(image, offset);
    }

    pub(crate) fn update_image_frame_index(&mut self, image: ImageId) {
        let frame_index = self.images[image]
            .frame_index_base
            .wrapping_add(self.images[image].frame_index_offset);
        if self.images[image].frame_index != frame_index {
            self.images[image].frame_index = frame_index;
            self.images[image].flags |= image_flags::REDRAW;
        }
    }

    pub(crate) fn set_image_frame_index_offset(
        &mut self,
        image: ImageId,
        frame_index_offset: usize,
        flipped: bool,
    ) {
        self.images[image].frame_index_offset = frame_index_offset;
        self.i_set_flag_to(image, image_flags::HORIZONTALLY_FLIPPED, flipped);
        self.set_image_modifier(image, self.images[image].modifier);
        self.update_image_frame_index(image);
    }

    pub(crate) fn set_image_heading(&mut self, image: ImageId, heading: Direction) {
        if self.images[image].flags & image_flags::USES_SPECIAL_OFFSET != 0 {
            self.update_image_special_offset(image);
        }
        if self.images[image].flags & image_flags::HAS_DIRECTIONAL_FRAMES != 0 {
            let mut frame_index_offset = (self.direction_index(heading) + 4) / 8;
            let mut flipped = false;
            if frame_index_offset > 16 {
                frame_index_offset = 32 - frame_index_offset;
                flipped = true;
            }
            if self.images[image].frame_index_offset != frame_index_offset
                || self.i_flag(image, image_flags::HORIZONTALLY_FLIPPED) != flipped
            {
                self.set_image_frame_index_offset(image, frame_index_offset, flipped);
            }
        }
    }

    pub(crate) fn set_image_heading_by_index(
        &mut self,
        image: ImageId,
        mut frame_index_offset: usize,
    ) {
        if self.images[image].flags & image_flags::HAS_DIRECTIONAL_FRAMES != 0 {
            let mut flipped = false;
            if frame_index_offset > 16 {
                frame_index_offset = 32usize.wrapping_sub(frame_index_offset);
                flipped = true;
            }
            if self.images[image].frame_index_offset != frame_index_offset
                || self.i_flag(image, image_flags::HORIZONTALLY_FLIPPED) != flipped
            {
                self.set_image_frame_index_offset(image, frame_index_offset, flipped);
                if self.images[image].flags & image_flags::USES_SPECIAL_OFFSET != 0 {
                    self.update_image_special_offset(image);
                }
            }
        }
    }

    pub(crate) fn set_sprite_images_heading_by_index(
        &mut self,
        sprite: SpriteId,
        frame_index_offset: usize,
    ) {
        let mut it = self.sprites[sprite].images.first;
        while it.is_some() {
            let i = it;
            self.set_image_heading_by_index(i, frame_index_offset);
            it = self.image_links[i].next;
        }
    }

    pub(crate) fn set_sprite_images_heading_by_image_index(
        &mut self,
        sprite: SpriteId,
        image: ImageId,
    ) {
        let mut index = self.images[image].frame_index_offset;
        if self.i_flag(image, image_flags::HORIZONTALLY_FLIPPED) {
            index = 32usize.wrapping_sub(index);
        }
        let mut it = self.sprites[sprite].images.first;
        while it.is_some() {
            let i = it;
            self.set_image_heading_by_index(i, index);
            it = self.image_links[i].next;
        }
    }

    pub fn get_image_map_position(&self, image: ImageId) -> Xy {
        let img = &self.images[image];
        let mut map_pos = self.sprites[img.sprite].position + img.offset;
        let grp = &self.data.grps[img.grp as usize];
        let frame = &grp.frames[img.frame_index];
        if img.flags & image_flags::HORIZONTALLY_FLIPPED != 0 {
            map_pos.x = map_pos.x.wrapping_add(
                (grp.width / 2).wrapping_sub(frame.offset.x.wrapping_add(frame.size.x)),
            );
        } else {
            map_pos.x = map_pos
                .x
                .wrapping_add(frame.offset.x.wrapping_sub(grp.width / 2));
        }
        if img.flags & image_flags::Y_FROZEN != 0 {
            map_pos.y = img.frozen_y_value;
        } else {
            map_pos.y = map_pos
                .y
                .wrapping_add(frame.offset.y.wrapping_sub(grp.height / 2));
        }
        map_pos
    }

    pub(crate) fn get_image_lo_offset(
        &self,
        image: ImageId,
        lo_index: usize,
        offset_index: usize,
        use_frame_index_offset: bool,
    ) -> Xy {
        let img = &self.images[image];
        let frame = if use_frame_index_offset {
            img.frame_index_offset
        } else {
            img.frame_index
        };
        let image_type_id = img.image_type.0 as usize;
        let lo_offsets = &self.data.image_lo[image_type_id];
        if lo_index >= lo_offsets.len() {
            panic!("invalid lo index {}", lo_index);
        }
        let frame_offsets = &self.data.lo_files[lo_offsets[lo_index] as usize];
        if frame >= frame_offsets.len() {
            panic!(
                "image {} lo_index {} does not have offsets for frame {} (frame_offsets.size() is {})",
                image_type_id,
                lo_index,
                frame,
                frame_offsets.len()
            );
        }
        if offset_index >= frame_offsets[frame].len() {
            panic!(
                "image {} lo_index {} frame {} does not contain an offset at index {}",
                image_type_id, lo_index, frame, offset_index
            );
        }
        let mut r = frame_offsets[frame][offset_index];
        if img.flags & image_flags::HORIZONTALLY_FLIPPED != 0 {
            r.x = r.x.wrapping_neg();
        }
        r
    }

    pub(crate) fn unit_sprite_size(&self, ut: UnitTypeId) -> i32 {
        if self.ut_flag(ut, unit_flags::SPRITE_SIZE_MEDIUM) {
            return 1;
        }
        if self.ut_flag(ut, unit_flags::SPRITE_SIZE_LARGE) {
            return 2;
        }
        0
    }

    pub(crate) fn create_sized_image(
        &mut self,
        u: UnitId,
        small_image: ImageTypeId,
        on_subunit: bool,
        image_order: ImageOrder,
    ) -> ImageId {
        let image = ImageTypeId(
            (small_image.0 as i32 + self.unit_sprite_size(self.units[u].unit_type)) as u16,
        );
        let source = if on_subunit {
            if self.units[u].subunit.is_some() {
                self.units[u].subunit
            } else {
                u
            }
        } else {
            u
        };
        self.create_image(
            image,
            self.units[source].sprite,
            Xy::default(),
            image_order,
            ImageId::NONE,
        )
    }

    pub(crate) fn set_sprite_owner(&mut self, u: UnitId, owner: i32) {
        let sprite = self.units[u].sprite;
        if self.sprites[sprite].owner != owner {
            self.sprites[sprite].owner = owner;
        }
        let subunit = self.units[u].subunit;
        if subunit.is_some() && self.sprites[self.units[subunit].sprite].owner != owner {
            let subunit_sprite = self.units[subunit].sprite;
            self.sprites[subunit_sprite].owner = owner;
        }
    }

    pub(crate) fn replace_sprite_images(
        &mut self,
        sprite: SpriteId,
        new_image_type: ImageTypeId,
        heading: Direction,
    ) {
        let mut it = self.sprites[sprite].images.first;
        while it.is_some() {
            let image = it;
            it = self.image_links[image].next;
            self.destroy_image(image);
        }

        self.create_image(
            new_image_type,
            sprite,
            Xy::default(),
            ImageOrder::Above,
            ImageId::NONE,
        );

        let mut it = self.sprites[sprite].images.first;
        while it.is_some() {
            let img = it;
            self.set_image_heading(img, heading);
            it = self.image_links[img].next;
        }
    }

    pub(crate) fn set_construction_graphic(&mut self, u: UnitId, animated: bool) {
        let requires_detector_or_cloaked = self.u_requires_detector(u) || self.u_cloaked(u);
        let mut modifier_data1 = 0;
        let mut modifier_data2 = 0;
        if requires_detector_or_cloaked {
            let main_image = self.sprites[self.units[u].sprite].main_image;
            modifier_data1 = self.images[main_image].modifier_data1;
            modifier_data2 = self.images[main_image].modifier_data2;
        }
        let prev_iscript_unit = self.iscript_unit;
        self.iscript_unit = u;
        let mut construction_image = self.ut(self.units[u].unit_type).construction_animation;
        if !animated || construction_image == ImageTypeId::None || construction_image.0 == 0 {
            construction_image = self
                .spritet(self.sprites[self.units[u].sprite].sprite_type)
                .image;
        }
        let sprite = self.units[u].sprite;
        let heading = self.units[u].heading;
        self.replace_sprite_images(sprite, construction_image, heading);

        if requires_detector_or_cloaked {
            let requires_detector = self.u_requires_detector(u);
            let cloaked = self.u_cloaked(u);
            let burrowed = self.u_burrowed(u);
            self.set_sprite_cloak_modifier(
                sprite,
                requires_detector,
                cloaked,
                burrowed,
                modifier_data1,
                modifier_data2,
            );
        }

        self.apply_unit_effects(u);
        self.units[u].damage_overlay_state = self.damage_overlay_states(u);
        self.iscript_unit = prev_iscript_unit;
    }

    pub(crate) fn find_sprite_image_in_range(
        &self,
        sprite: SpriteId,
        first_id: ImageTypeId,
        last_id: ImageTypeId,
    ) -> ImageId {
        let mut it = self.sprites[sprite].images.first;
        while it.is_some() {
            let id = self.images[it].image_type;
            if id >= first_id && id <= last_id {
                return it;
            }
            it = self.image_links[it].next;
        }
        ImageId::NONE
    }

    pub(crate) fn find_unit_image_in_range(
        &self,
        u: UnitId,
        first_id: ImageTypeId,
        last_id: ImageTypeId,
    ) -> ImageId {
        let mut r = self.find_sprite_image_in_range(self.units[u].sprite, first_id, last_id);
        if r.is_none() && self.units[u].subunit.is_some() {
            r = self.find_sprite_image_in_range(
                self.units[self.units[u].subunit].sprite,
                first_id,
                last_id,
            );
        }
        r
    }

    pub(crate) fn destroy_sprite_images_in_range(
        &mut self,
        sprite: SpriteId,
        first_id: ImageTypeId,
        last_id: ImageTypeId,
    ) {
        let image = self.find_sprite_image_in_range(sprite, first_id, last_id);
        if image.is_some() {
            self.destroy_image(image);
        }
    }

    pub(crate) fn destroy_unit_images_in_range(
        &mut self,
        u: UnitId,
        first_id: ImageTypeId,
        last_id: ImageTypeId,
    ) {
        let sprite = self.units[u].sprite;
        self.destroy_sprite_images_in_range(sprite, first_id, last_id);
        if self.units[u].subunit.is_some() {
            let sprite = self.units[self.units[u].subunit].sprite;
            self.destroy_sprite_images_in_range(sprite, first_id, last_id);
        }
    }
}
