//! The game's .dat files. Each stores one column at a time, in a fixed order.
use crate::reader::{Reader, Result, err};
use bw_types::ids::*;
use bw_types::rules::*;
use bw_types::{Direction, Fp1, Fp8, Rect, Xy};

const UNIT_COUNT: usize = 228;
const NORMAL_UNIT_COUNT: usize = 106;
const BUILDINGS: std::ops::Range<usize> = 106..202;
const WEAPON_COUNT: usize = 130;
const UPGRADE_COUNT: usize = 61;
const TECH_COUNT: usize = 44;
const FLINGY_COUNT: usize = 209;
const SPRITE_COUNT: usize = 517;
const NON_SELECTABLE_SPRITE_COUNT: usize = 130;
const IMAGE_COUNT: usize = 999;
const ORDER_COUNT: usize = 189;
const SOUND_COUNT: usize = 1144;

fn boolean(v: u8) -> Result<bool> {
    match v {
        0 => Ok(false),
        1 => Ok(true),
        _ => err(format!("value {v:#x} is not a boolean")),
    }
}

fn finish(r: &Reader, name: &str) -> Result<()> {
    if r.left() != 0 {
        return err(format!("{name}: {} bytes left (wrong version?)", r.left()));
    }
    Ok(())
}

/// Reads one column: `read` turns the reader into a value, `$field` receives it.
macro_rules! col {
    ($r:ident, $rows:expr, $field:ident, $read:ident) => {
        for row in $rows.iter_mut() {
            row.$field = $r.$read()?.into();
        }
    };
    ($r:ident, $rows:expr, $field:ident, $read:ident, $convert:expr) => {
        for row in $rows.iter_mut() {
            row.$field = $convert($r.$read()? as _);
        }
    };
}
/// Reads a column of IDs, where a number with no matching ID means the file is damaged.
macro_rules! id_col {
    ($r:ident, $rows:expr, $field:ident, $read:ident, $id:ident) => {
        for row in $rows.iter_mut() {
            let raw = $r.$read()? as i32;
            match $id::from_raw(raw) {
                Some(v) => row.$field = v,
                None => return err(format!("invalid {} {raw}", stringify!($field))),
            }
        }
    };
}
/// Like `id_col!`, for a column where one number means "none".
macro_rules! opt_id_col {
    ($r:ident, $rows:expr, $field:ident, $read:ident, $id:ident, $none:literal) => {
        for row in $rows.iter_mut() {
            let raw = $r.$read()? as i32;
            row.$field = match $id::from_raw(raw) {
                Some(v) => Some(v),
                None if raw == $none => None,
                None => return err(format!("invalid {} {raw}", stringify!($field))),
            };
        }
    };
}
macro_rules! enum_col {
    ($r:ident, $rows:expr, $field:ident, $enum:ident) => {
        for row in $rows.iter_mut() {
            let raw = $r.u8()? as i32;
            match $enum::from_raw(raw) {
                Some(v) => row.$field = v,
                None => return err(format!("invalid {} {raw}", stringify!($field))),
            }
        }
    };
}
macro_rules! bool_col {
    ($r:ident, $rows:expr, $field:ident) => {
        for row in $rows.iter_mut() {
            row.$field = boolean($r.u8()?)?;
        }
    };
}

pub fn load_units(data: &[u8]) -> Result<Vec<UnitType>> {
    let mut a = vec![UnitType::default(); UNIT_COUNT];
    for (i, v) in a.iter_mut().enumerate() {
        v.id = UnitTypeId::from_raw(i as i32).unwrap();
        v.infestation_unit = Some(UnitTypeId::TerranMarine); // unset entries read as type 0 in the original
    }
    let r = &mut Reader::new(data);
    col!(r, a, flingy, u8, FlingyTypeId);
    opt_id_col!(r, a, turret_unit_type, u16, UnitTypeId, 228);
    opt_id_col!(r, a, subunit2, u16, UnitTypeId, 228);
    opt_id_col!(r, a[BUILDINGS], infestation_unit, u16, UnitTypeId, 228);
    col!(r, a, construction_animation, u32, ImageTypeId);
    col!(r, a, unit_direction, u8);
    bool_col!(r, a, has_shield);
    col!(r, a, shield_points, u16);
    col!(r, a, hitpoints, i32, Fp8);
    col!(r, a, elevation_level, u8);
    col!(r, a, unknown1, u8);
    col!(r, a, sublabel, u8);
    id_col!(r, a, computer_ai_idle, u8, OrderId);
    id_col!(r, a, human_ai_idle, u8, OrderId);
    id_col!(r, a, return_to_idle, u8, OrderId);
    id_col!(r, a, attack_unit, u8, OrderId);
    id_col!(r, a, attack_move, u8, OrderId);
    opt_id_col!(r, a, ground_weapon, u8, WeaponTypeId, 130);
    col!(r, a, max_ground_hits, u8);
    opt_id_col!(r, a, air_weapon, u8, WeaponTypeId, 130);
    col!(r, a, max_air_hits, u8);
    col!(r, a, ai_internal, u8);
    col!(r, a, flags, u32);
    col!(r, a, target_acquisition_range, u8);
    col!(r, a, sight_range, u8);
    opt_id_col!(r, a, armor_upgrade, u8, UpgradeTypeId, 61);
    col!(r, a, unit_size, u8);
    col!(r, a, armor, u8);
    col!(r, a, right_click_action, u8);
    col!(r, a[..NORMAL_UNIT_COUNT], ready_sound, u16);
    col!(r, a, first_what_sound, u16);
    col!(r, a, last_what_sound, u16);
    col!(r, a[..NORMAL_UNIT_COUNT], first_pissed_sound, u16);
    col!(r, a[..NORMAL_UNIT_COUNT], last_pissed_sound, u16);
    col!(r, a[..NORMAL_UNIT_COUNT], first_yes_sound, u16);
    col!(r, a[..NORMAL_UNIT_COUNT], last_yes_sound, u16);
    for row in a.iter_mut() {
        row.placement_size = Xy::new(r.i16()? as i32, r.i16()? as i32);
    }
    for row in a[BUILDINGS].iter_mut() {
        row.addon_position = Xy::new(r.i16()? as i32, r.i16()? as i32);
    }
    for row in a.iter_mut() {
        let from = Xy::new(r.i16()? as i32, r.i16()? as i32);
        row.dimensions = Rect {
            from,
            to: Xy::new(r.i16()? as i32, r.i16()? as i32),
        };
    }
    col!(r, a, portrait, u16);
    col!(r, a, mineral_cost, u16);
    col!(r, a, gas_cost, u16);
    col!(r, a, build_time, u16);
    col!(r, a, unknown2, u16);
    col!(r, a, group_flags, u8);
    col!(r, a, supply_provided, u8, Fp1);
    col!(r, a, supply_required, u8, Fp1);
    col!(r, a, space_required, u8);
    col!(r, a, space_provided, u8);
    col!(r, a, build_score, u16);
    col!(r, a, destroy_score, u16);
    col!(r, a, unit_map_string_index, u16);
    bool_col!(r, a, is_broodwar);
    col!(r, a, staredit_availability_flags, u16);
    finish(r, "units.dat")?;
    Ok(a)
}

pub fn load_weapons(data: &[u8]) -> Result<Vec<WeaponType>> {
    let mut a = vec![WeaponType::default(); WEAPON_COUNT];
    for (i, v) in a.iter_mut().enumerate() {
        v.id = WeaponTypeId::from_raw(i as i32).unwrap();
    }
    let r = &mut Reader::new(data);
    col!(r, a, label, u16);
    col!(r, a, flingy, u32, FlingyTypeId);
    col!(r, a, unused, u8);
    col!(r, a, target_flags, u16);
    col!(r, a, min_range, u32, |v: u32| v as i32);
    col!(r, a, max_range, u32, |v: u32| v as i32);
    opt_id_col!(r, a, damage_upgrade, u8, UpgradeTypeId, 61);
    enum_col!(r, a, damage_type, DamageType);
    enum_col!(r, a, bullet_type, BulletType);
    col!(r, a, lifetime, u8);
    enum_col!(r, a, hit_type, HitType);
    col!(r, a, inner_splash_radius, u16);
    col!(r, a, medium_splash_radius, u16);
    col!(r, a, outer_splash_radius, u16);
    col!(r, a, damage_amount, u16);
    col!(r, a, damage_bonus, u16);
    col!(r, a, cooldown, u8);
    col!(r, a, bullet_count, u8);
    col!(r, a, attack_angle, u8, Fp8);
    col!(r, a, bullet_heading_offset, i8, Direction);
    col!(r, a, forward_offset, i8);
    col!(r, a, upward_offset, i8);
    col!(r, a, target_error_message, u16);
    col!(r, a, icon, u16);
    finish(r, "weapons.dat")?;
    Ok(a)
}

pub fn load_upgrades(data: &[u8]) -> Result<Vec<UpgradeType>> {
    let mut a = vec![UpgradeType::default(); UPGRADE_COUNT];
    for (i, v) in a.iter_mut().enumerate() {
        v.id = UpgradeTypeId::from_raw(i as i32).unwrap();
    }
    let r = &mut Reader::new(data);
    col!(r, a, mineral_cost_base, u16);
    col!(r, a, mineral_cost_factor, u16);
    col!(r, a, gas_cost_base, u16);
    col!(r, a, gas_cost_factor, u16);
    col!(r, a, time_cost_base, u16);
    col!(r, a, time_cost_factor, u16);
    col!(r, a, unknown, u16);
    col!(r, a, icon, u16);
    col!(r, a, label, u16);
    col!(r, a, race, u8);
    col!(r, a, max_level, u8);
    bool_col!(r, a, is_broodwar);
    finish(r, "upgrades.dat")?;
    Ok(a)
}

pub fn load_techs(data: &[u8]) -> Result<Vec<TechType>> {
    let mut a = vec![TechType::default(); TECH_COUNT];
    for (i, v) in a.iter_mut().enumerate() {
        v.id = TechTypeId::from_raw(i as i32).unwrap();
    }
    let r = &mut Reader::new(data);
    col!(r, a, mineral_cost, u16);
    col!(r, a, gas_cost, u16);
    col!(r, a, research_time, u16);
    col!(r, a, energy_cost, u16);
    col!(r, a, unknown, u32, |v: u32| v as i32);
    col!(r, a, icon, u16);
    col!(r, a, label, u16);
    col!(r, a, race, u8);
    col!(r, a, flags, u16);
    finish(r, "techdata.dat")?;
    Ok(a)
}

pub fn load_flingies(data: &[u8]) -> Result<Vec<FlingyType>> {
    let mut a = vec![FlingyType::default(); FLINGY_COUNT];
    for (i, v) in a.iter_mut().enumerate() {
        v.id = FlingyTypeId(i as u16);
    }
    let r = &mut Reader::new(data);
    col!(r, a, sprite, u16, SpriteTypeId);
    col!(r, a, top_speed, i32, Fp8);
    col!(r, a, acceleration, i16, Fp8);
    col!(r, a, halt_distance, i32, Fp8);
    col!(r, a, turn_rate, u8, Fp8);
    col!(r, a, unused, u8);
    col!(r, a, movement_type, u8);
    finish(r, "flingy.dat")?;
    Ok(a)
}

pub fn load_sprites(data: &[u8]) -> Result<Vec<SpriteType>> {
    let mut a = vec![SpriteType::default(); SPRITE_COUNT];
    for (i, v) in a.iter_mut().enumerate() {
        v.id = SpriteTypeId(i as u16);
    }
    let r = &mut Reader::new(data);
    col!(r, a, image, u16, ImageTypeId);
    col!(r, a[NON_SELECTABLE_SPRITE_COUNT..], health_bar_size, u8);
    col!(r, a, unk0, u8);
    bool_col!(r, a, visible);
    col!(r, a[NON_SELECTABLE_SPRITE_COUNT..], selection_circle, u8);
    col!(
        r,
        a[NON_SELECTABLE_SPRITE_COUNT..],
        selection_circle_vpos,
        u8
    );
    finish(r, "sprites.dat")?;
    Ok(a)
}

pub fn load_images(data: &[u8]) -> Result<Vec<ImageType>> {
    let mut a = vec![ImageType::default(); IMAGE_COUNT];
    for (i, v) in a.iter_mut().enumerate() {
        v.id = ImageTypeId(i as u16);
    }
    let r = &mut Reader::new(data);
    col!(r, a, grp_filename_index, u32, |v: u32| v as i32);
    bool_col!(r, a, has_directional_frames);
    bool_col!(r, a, is_clickable);
    bool_col!(r, a, has_iscript_animations);
    bool_col!(r, a, always_visible);
    col!(r, a, modifier, u8);
    col!(r, a, color_shift, u8);
    col!(r, a, iscript_id, u32, |v: u32| v as i32);
    col!(r, a, shield_filename_index, u32, |v: u32| v as i32);
    col!(r, a, attack_filename_index, u32, |v: u32| v as i32);
    col!(r, a, damage_filename_index, u32, |v: u32| v as i32);
    col!(r, a, special_filename_index, u32, |v: u32| v as i32);
    col!(r, a, landing_dust_filename_index, u32, |v: u32| v as i32);
    col!(r, a, lift_off_filename_index, u32, |v: u32| v as i32);
    finish(r, "images.dat")?;
    Ok(a)
}

pub fn load_orders(data: &[u8]) -> Result<Vec<OrderType>> {
    let mut a = vec![OrderType::default(); ORDER_COUNT];
    for (i, v) in a.iter_mut().enumerate() {
        v.id = OrderId::from_raw(i as i32).unwrap();
    }
    let r = &mut Reader::new(data);
    col!(r, a, label, u16);
    bool_col!(r, a, targets_enemies);
    col!(r, a, background, u8);
    col!(r, a, unused3, u8);
    bool_col!(r, a, valid_for_turret);
    col!(r, a, unused5, u8);
    bool_col!(r, a, can_be_interrupted);
    bool_col!(r, a, unk7);
    bool_col!(r, a, can_be_queued);
    col!(r, a, unk9, u8);
    bool_col!(r, a, can_be_obstructed);
    col!(r, a, unk11, u8);
    col!(r, a, unused12, u8);
    opt_id_col!(r, a, weapon, u8, WeaponTypeId, 130);
    opt_id_col!(r, a, tech_type, u8, TechTypeId, 44);
    col!(r, a, animation, u8);
    col!(r, a, highlight, i16);
    col!(r, a, dep_index, u16);
    id_col!(r, a, target_order, u8, OrderId);
    finish(r, "orders.dat")?;
    Ok(a)
}

pub fn load_sounds(data: &[u8]) -> Result<Vec<SoundType>> {
    let mut a = vec![SoundType::default(); SOUND_COUNT];
    for (i, v) in a.iter_mut().enumerate() {
        v.id = SoundId(i as u16);
    }
    let r = &mut Reader::new(data);
    col!(r, a, filename_index, u32, |v: u32| v as i32);
    col!(r, a, priority, u8);
    col!(r, a, flags, u8);
    col!(r, a, race, u16);
    col!(r, a, min_volume, u8);
    finish(r, "sfxdata.dat")?;
    Ok(a)
}
