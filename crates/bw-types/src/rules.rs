//! The fixed game rules, as stored in the game's .dat files. They never change during a game.
use crate::ids::*;
use crate::{Direction, Fp1, Fp8, Rect, Xy};

crate::raw_enum! {
    /// How a weapon's projectile travels.
    BulletType {
        Fly = 0,
        FollowTarget = 1,
        AppearAtTargetUnit = 2,
        PersistAtTargetPos = 3,
        AppearAtTargetPos = 4,
        AppearAtSourceUnit = 5,
        SelfDestruct = 6,
        Bounce = 7,
        AttackTargetPos = 8,
        ExtendToMaxRange = 9,
    }
}

crate::raw_enum! {
    /// What a weapon does when it hits.
    HitType {
        None = 0,
        Normal = 1,
        RadialSplash = 2,
        EnemySplash = 3,
        Lockdown = 4,
        NuclearMissile = 5,
        Parasite = 6,
        Broodlings = 7,
        EmpShockwave = 8,
        Irradiate = 9,
        Ensnare = 10,
        Plague = 11,
        StasisField = 12,
        DarkSwarm = 13,
        Consume = 14,
        YamatoGun = 15,
        Restoration = 16,
        DisruptionWeb = 17,
        CorrosiveAcid = 18,
        MindControl = 19,
        Feedback = 20,
        OpticalFlare = 21,
        Maelstrom = 22,
        Hit23 = 23,
        AirSplash = 24,
    }
}

crate::raw_enum! {
    DamageType {
        None = 0,
        Explosive = 1,
        Concussive = 2,
        Normal = 3,
        IgnoreArmor = 4,
    }
}

crate::raw_enum! {
    /// An animation script command.
    Opcode {
        Playfram = 0,
        Playframtile = 1,
        Sethorpos = 2,
        Setvertpos = 3,
        Setpos = 4,
        Wait = 5,
        Waitrand = 6,
        Goto = 7,
        Imgol = 8,
        Imgul = 9,
        Imgolorig = 10,
        Switchul = 11,
        Unknown0C = 12,
        Imgoluselo = 13,
        Imguluselo = 14,
        Sprol = 15,
        Highsprol = 16,
        Lowsprul = 17,
        Uflunstable = 18,
        Spruluselo = 19,
        Sprul = 20,
        Sproluselo = 21,
        End = 22,
        Setflipstate = 23,
        Playsnd = 24,
        Playsndrand = 25,
        Playsndbtwn = 26,
        Domissiledmg = 27,
        Attackmelee = 28,
        Followmaingraphic = 29,
        Randcondjmp = 30,
        Turnccwise = 31,
        Turncwise = 32,
        Turn1cwise = 33,
        Turnrand = 34,
        Setspawnframe = 35,
        Sigorder = 36,
        Attackwith = 37,
        Attack = 38,
        Castspell = 39,
        Useweapon = 40,
        Move = 41,
        Gotorepeatattk = 42,
        Engframe = 43,
        Engset = 44,
        Unknown2D = 45,
        Nobrkcodestart = 46,
        Nobrkcodeend = 47,
        Ignorerest = 48,
        Attkshiftproj = 49,
        Tmprmgraphicstart = 50,
        Tmprmgraphicend = 51,
        Setfldirect = 52,
        Call = 53,
        Return = 54,
        Setflspeed = 55,
        Creategasoverlays = 56,
        Pwrupcondjmp = 57,
        Trgtrangecondjmp = 58,
        Trgtarccondjmp = 59,
        Curdirectcondjmp = 60,
        Imgulnextid = 61,
        Unknown3E = 62,
        Liftoffcondjmp = 63,
        Warpoverlay = 64,
        Orderdone = 65,
        Grdsprol = 66,
        Unknown43 = 67,
        Dogrddamage = 68,
    }
}

crate::raw_enum! {
    /// The animation a script can be asked to play.
    Anim {
        Init = 0,
        Death = 1,
        GndAttkInit = 2,
        AirAttkInit = 3,
        Unused1 = 4,
        GndAttkRpt = 5,
        AirAttkRpt = 6,
        CastSpell = 7,
        GndAttkToIdle = 8,
        AirAttkToIdle = 9,
        Unused2 = 10,
        Walking = 11,
        WalkingToIdle = 12,
        SpecialState1 = 13,
        SpecialState2 = 14,
        AlmostBuilt = 15,
        Built = 16,
        Landing = 17,
        LiftOff = 18,
        IsWorking = 19,
        WorkingToIdle = 20,
        WarpIn = 21,
        Unused3 = 22,
        StarEditInit = 23,
        Disable = 24,
        Burrow = 25,
        UnBurrow = 26,
        Enable = 27,
    }
}

pub mod unit_flags {
    pub const BUILDING: u32 = 1;
    pub const ADDON: u32 = 2;
    pub const FLYER: u32 = 4;
    pub const WORKER: u32 = 8;
    pub const TURRET: u32 = 0x10;
    pub const FLYING_BUILDING: u32 = 0x20;
    pub const HERO: u32 = 0x40;
    pub const REGENS_HP: u32 = 0x80;
    pub const FLAG_100: u32 = 0x100;
    pub const TWO_UNITS_IN_ONE_EGG: u32 = 0x400;
    pub const POWERUP: u32 = 0x800;
    pub const RESOURCE_DEPOT: u32 = 0x1000;
    pub const RESOURCE: u32 = 0x2000;
    pub const ROBOTIC: u32 = 0x4000;
    pub const DETECTOR: u32 = 0x8000;
    pub const ORGANIC: u32 = 0x10000;
    pub const REQUIRES_CREEP: u32 = 0x20000;
    pub const REQUIRES_PSIONIC_MATRIX: u32 = 0x80000;
    pub const CAN_BURROW: u32 = 0x100000;
    pub const HAS_ENERGY: u32 = 0x200000;
    pub const INITIALLY_CLOAKED: u32 = 0x400000;
    pub const SPRITE_SIZE_MEDIUM: u32 = 0x2000000;
    pub const SPRITE_SIZE_LARGE: u32 = 0x4000000;
    pub const CAN_MOVE: u32 = 0x8000000;
    pub const CAN_TURN: u32 = 0x10000000;
    pub const INVINCIBLE: u32 = 0x20000000;
    pub const MECHANICAL: u32 = 0x40000000;
    pub const FLAG_80000000: u32 = 0x80000000;
}

#[derive(Clone, Default, Debug)]
pub struct UnitType {
    pub id: UnitTypeId,
    pub flingy: FlingyTypeId,
    pub turret_unit_type: Option<UnitTypeId>,
    pub subunit2: Option<UnitTypeId>,
    pub infestation_unit: Option<UnitTypeId>,
    pub construction_animation: ImageTypeId,
    pub unit_direction: i32,
    pub has_shield: bool,
    pub shield_points: i32,
    pub hitpoints: Fp8,
    pub elevation_level: i32,
    pub unknown1: i32,
    pub sublabel: i32,
    pub computer_ai_idle: OrderId,
    pub human_ai_idle: OrderId,
    pub return_to_idle: OrderId,
    pub attack_unit: OrderId,
    pub attack_move: OrderId,
    pub ground_weapon: Option<WeaponTypeId>,
    pub max_ground_hits: i32,
    pub air_weapon: Option<WeaponTypeId>,
    pub max_air_hits: i32,
    pub ai_internal: i32,
    pub flags: u32,
    pub target_acquisition_range: i32,
    pub sight_range: i32,
    pub armor_upgrade: Option<UpgradeTypeId>,
    pub unit_size: i32,
    pub armor: i32,
    pub right_click_action: u32,
    pub ready_sound: i32,
    pub first_what_sound: i32,
    pub last_what_sound: i32,
    pub first_pissed_sound: i32,
    pub last_pissed_sound: i32,
    pub first_yes_sound: i32,
    pub last_yes_sound: i32,
    pub placement_size: Xy,
    pub addon_position: Xy,
    pub dimensions: Rect,
    pub portrait: i32,
    pub mineral_cost: i32,
    pub gas_cost: i32,
    pub build_time: i32,
    pub unknown2: i32,
    pub group_flags: i32,
    pub supply_provided: Fp1,
    pub supply_required: Fp1,
    pub space_required: u32,
    pub space_provided: u32,
    pub build_score: i32,
    pub destroy_score: i32,
    pub unit_map_string_index: u32,
    pub is_broodwar: bool,
    pub staredit_availability_flags: i32,
}

#[derive(Clone, Default, Debug)]
pub struct WeaponType {
    pub id: WeaponTypeId,
    pub label: i32,
    pub flingy: FlingyTypeId,
    pub unused: i32,
    pub target_flags: i32,
    pub min_range: i32,
    pub max_range: i32,
    pub damage_upgrade: Option<UpgradeTypeId>,
    pub damage_type: DamageType,
    pub bullet_type: BulletType,
    pub lifetime: i32,
    pub hit_type: HitType,
    pub inner_splash_radius: i32,
    pub medium_splash_radius: i32,
    pub outer_splash_radius: i32,
    pub damage_amount: i32,
    pub damage_bonus: i32,
    pub cooldown: i32,
    pub bullet_count: i32,
    pub attack_angle: Fp8,
    pub bullet_heading_offset: Direction,
    pub forward_offset: i32,
    pub upward_offset: i32,
    pub target_error_message: i32,
    pub icon: i32,
}

#[derive(Clone, Default, Debug)]
pub struct UpgradeType {
    pub id: UpgradeTypeId,
    pub mineral_cost_base: i32,
    pub mineral_cost_factor: i32,
    pub gas_cost_base: i32,
    pub gas_cost_factor: i32,
    pub time_cost_base: i32,
    pub time_cost_factor: i32,
    pub unknown: i32,
    pub icon: i32,
    pub label: i32,
    pub race: i32,
    pub max_level: i32,
    pub is_broodwar: bool,
}

#[derive(Clone, Default, Debug)]
pub struct TechType {
    pub id: TechTypeId,
    pub mineral_cost: i32,
    pub gas_cost: i32,
    pub research_time: i32,
    pub energy_cost: i32,
    pub unknown: i32,
    pub icon: i32,
    pub label: i32,
    pub race: i32,
    pub flags: i32,
}

#[derive(Clone, Default, Debug)]
pub struct FlingyType {
    pub id: FlingyTypeId,
    pub sprite: SpriteTypeId,
    pub top_speed: Fp8,
    pub acceleration: Fp8,
    pub halt_distance: Fp8,
    pub turn_rate: Fp8,
    pub unused: i32,
    pub movement_type: i32,
}

#[derive(Clone, Default, Debug)]
pub struct SpriteType {
    pub id: SpriteTypeId,
    pub image: ImageTypeId,
    pub health_bar_size: i32,
    pub unk0: i32,
    pub visible: bool,
    pub selection_circle: i32,
    pub selection_circle_vpos: i32,
}

#[derive(Clone, Default, Debug)]
pub struct ImageType {
    pub id: ImageTypeId,
    pub grp_filename_index: i32,
    pub has_directional_frames: bool,
    pub is_clickable: bool,
    pub has_iscript_animations: bool,
    pub always_visible: bool,
    pub modifier: i32,
    pub color_shift: i32,
    pub iscript_id: i32,
    pub shield_filename_index: i32,
    pub attack_filename_index: i32,
    pub damage_filename_index: i32,
    pub special_filename_index: i32,
    pub landing_dust_filename_index: i32,
    pub lift_off_filename_index: i32,
}

#[derive(Clone, Default, Debug)]
pub struct OrderType {
    pub id: OrderId,
    pub label: i32,
    pub targets_enemies: bool,
    pub background: i32,
    pub unused3: i32,
    pub valid_for_turret: bool,
    pub unused5: i32,
    pub can_be_interrupted: bool,
    pub unk7: bool,
    pub can_be_queued: bool,
    pub unk9: i32,
    pub can_be_obstructed: bool,
    pub unk11: i32,
    pub unused12: i32,
    pub weapon: Option<WeaponTypeId>,
    pub tech_type: Option<TechTypeId>,
    pub animation: i32,
    pub highlight: i32,
    pub dep_index: i32,
    pub target_order: OrderId,
}

#[derive(Clone, Default, Debug)]
pub struct SoundType {
    pub id: SoundId,
    pub filename_index: i32,
    pub priority: i32,
    pub flags: i32,
    pub race: i32,
    pub min_volume: i32,
}

/// The animation scripts. The interpreter runs directly on the file's bytes, so a program
/// position is simply a file offset and 0 means "no script".
#[derive(Clone, Default, Debug)]
pub struct Iscript {
    pub data: Vec<u8>,
    /// Script id to the file offset of each animation.
    pub scripts: std::collections::HashMap<i32, Vec<u16>>,
}

/// A frame's size and position within its image. Pixels are left out because nothing needs them without graphics.
#[derive(Clone, Copy, Default, Debug)]
pub struct GrpFrame {
    pub offset: Xy,
    pub size: Xy,
}

#[derive(Clone, Default, Debug)]
pub struct Grp {
    pub width: i32,
    pub height: i32,
    pub frames: Vec<GrpFrame>,
}

/// One frame's list of attachment points, relative to the image.
pub type LoFrame = Vec<Xy>;

pub const LO_ATTACK: usize = 0;
pub const LO_DAMAGE: usize = 1;
pub const LO_SPECIAL: usize = 2;
pub const LO_LANDING_DUST: usize = 3;
pub const LO_LIFT_OFF: usize = 4;
pub const LO_SHIELD: usize = 5;

#[derive(Clone, Copy, Debug)]
pub struct Cv5Entry {
    pub flags: u16,
    pub mega_tile_index: [u16; 16],
}

pub type Vf4Entry = [u16; 16];

/// Terrain data, indexed by tileset number.
#[derive(Clone, Default)]
pub struct Tilesets {
    pub vf4: Vec<Vec<Vf4Entry>>,
    pub cv5: Vec<Vec<Cv5Entry>>,
}

/// Everything read from the game's archives before any map is loaded.
#[derive(Clone, Default)]
pub struct GameData {
    pub units: Vec<UnitType>,
    pub weapons: Vec<WeaponType>,
    pub upgrades: Vec<UpgradeType>,
    pub techs: Vec<TechType>,
    pub flingies: Vec<FlingyType>,
    pub sprites: Vec<SpriteType>,
    pub images: Vec<ImageType>,
    pub orders: Vec<OrderType>,
    pub iscript: Iscript,
    /// Entry 0 is empty, for images that have no graphic.
    pub grps: Vec<Grp>,
    /// Index into `grps`, for each image type.
    pub image_grp: Vec<u32>,
    /// Entry 0 is empty, for images that have no attachment points.
    pub lo_files: Vec<Vec<LoFrame>>,
    /// Index into `lo_files`, for each image type and LO_ kind.
    pub image_lo: Vec<[u32; 6]>,
    pub melee_triggers: Vec<u8>,
    pub tilesets: Tilesets,
    /// The remastered game's tilesets, needed only for replays recorded with it.
    pub remastered_tilesets: Option<Tilesets>,
}

pub mod group_flags {
    pub const ZERG: i32 = 1;
    pub const TERRAN: i32 = 2;
    pub const PROTOSS: i32 = 4;
    pub const MEN: i32 = 8;
    pub const BUILDING: i32 = 0x10;
    pub const FACTORY: i32 = 0x20;
    pub const INDEPENDENT: i32 = 0x40;
    pub const NEUTRAL: i32 = 0x80;
}
