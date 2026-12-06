//! The complete live game state. `Sim` flattens the original's global, per-map and per-game state into one struct.
use crate::arena::*;
use bw_types::ids::*;
use bw_types::map::{GameVersion, Trigger};
use bw_types::raw_enum;
use bw_types::rules::*;
use bw_types::{Direction, Fp1, Fp8, Rect, Xy, XyFp8};
use std::cell::Cell;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

pub mod unit_status {
    pub const COMPLETED: i32 = 1;
    pub const GROUNDED_BUILDING: i32 = 2;
    pub const FLYING: i32 = 4;
    pub const FLAG_8: i32 = 8;
    pub const BURROWED: i32 = 0x10;
    pub const IN_BUNKER: i32 = 0x20;
    pub const LOADED: i32 = 0x40;
    pub const REQUIRES_DETECTOR: i32 = 0x100;
    pub const CLOAKED: i32 = 0x200;
    pub const DISABLED: i32 = 0x400;
    pub const PASSIVELY_CLOAKED: i32 = 0x800;
    pub const ORDER_NOT_INTERRUPTIBLE: i32 = 0x1000;
    pub const ISCRIPT_NOBRK: i32 = 0x2000;
    pub const FLAG_4000: i32 = 0x4000;
    pub const CANNOT_ATTACK: i32 = 0x8000;
    pub const CAN_TURN: i32 = 0x10000;
    pub const CAN_MOVE: i32 = 0x20000;
    pub const COLLISION: i32 = 0x40000;
    pub const IMMOVABLE: i32 = 0x80000;
    pub const GROUND_UNIT: i32 = 0x100000;
    pub const NO_COLLIDE: i32 = 0x200000;
    pub const FLAG_400000: i32 = 0x400000;
    pub const GATHERING: i32 = 0x800000;
    pub const TURRET_WALKING: i32 = 0x1000000;
    pub const INVINCIBLE: i32 = 0x4000000;
    pub const READY_TO_ATTACK: i32 = 0x8000000;
    pub const SPEED_UPGRADE: i32 = 0x10000000;
    pub const COOLDOWN_UPGRADE: i32 = 0x20000000;
    pub const HALLUCINATION: i32 = 0x40000000;
    pub const LIFETIME_EXPIRED: i32 = 0x80000000u32 as i32;
}

pub mod image_flags {
    pub const REDRAW: i32 = 1;
    pub const HORIZONTALLY_FLIPPED: i32 = 2;
    pub const Y_FROZEN: i32 = 4;
    pub const HAS_DIRECTIONAL_FRAMES: i32 = 8;
    pub const HAS_ISCRIPT_ANIMATIONS: i32 = 0x10;
    pub const CLICKABLE: i32 = 0x20;
    pub const HIDDEN: i32 = 0x40;
    pub const USES_SPECIAL_OFFSET: i32 = 0x80;
}

pub mod sprite_flags {
    pub const SELECTED: i32 = 0x8;
    pub const TURRET: i32 = 0x10;
    pub const HIDDEN: i32 = 0x20;
    pub const BURROWED: i32 = 0x40;
    pub const ISCRIPT_NOBRK: i32 = 0x80;
}

pub mod tile_flags {
    pub const WALKABLE: u16 = 1;
    pub const UNK0: u16 = 2;
    pub const UNWALKABLE: u16 = 4;
    pub const UNK1: u16 = 8;
    pub const PROVIDES_COVER: u16 = 0x10;
    pub const UNK3: u16 = 0x20;
    pub const HAS_CREEP: u16 = 0x40;
    pub const UNBUILDABLE: u16 = 0x80;
    pub const VERY_HIGH: u16 = 0x100;
    pub const MIDDLE: u16 = 0x200;
    pub const HIGH: u16 = 0x400;
    pub const OCCUPIED: u16 = 0x800;
    pub const CREEP_RECEDING: u16 = 0x1000;
    pub const PARTIALLY_WALKABLE: u16 = 0x2000;
    pub const TEMPORARY_CREEP: u16 = 0x4000;
    pub const UNK4: u16 = 0x8000;
}

pub mod vf4_flags {
    pub const WALKABLE: u16 = 1;
    pub const MIDDLE: u16 = 2;
    pub const HIGH: u16 = 4;
    pub const VERY_HIGH: u16 = 8;
}

raw_enum! {
    BulletState {
        Init = 0,
        Move = 1,
        Follow = 2,
        Bounce = 3,
        DamageOverTime = 4,
        Dying = 5,
        HitNearTarget = 6,
    }
}

raw_enum! {
/// The steps of a unit's movement logic.
    MovementState {
        Init = 0,
        InitSeq = 1,
        Lump = 2,
        Turret = 3,
        Bunker = 4,
        BldgTurret = 5,
        Hidden = 6,
        Flyer = 7,
        FakeFlyer = 8,
        AtRest = 9,
        Dormant = 10,
        AtMoveTarget = 11,
        CheckIllegal = 12,
        MoveToLegal = 13,
        LumpWannabe = 14,
        FailedPath = 15,
        RetryPath = 16,
        StartPath = 17,
        UIOrderDelay = 18,
        TurnAndStart = 19,
        FaceTarget = 20,
        NewMoveTarget = 21,
        AnotherPath = 22,
        Repath = 23,
        RepathMovers = 24,
        FollowPath = 25,
        ScoutPath = 26,
        ScoutFree = 27,
        FixCollision = 28,
        WaitFree = 29,
        GetFree = 30,
        SlidePrep = 31,
        SlideFree = 32,
        ForceMoveFree = 33,
        FixTerrain = 34,
        TerrainSlide = 35,
    }
}

raw_enum! {
    /// Where a new image goes among a sprite's images.
    ImageOrder {
        Top = 0,
        Bottom = 1,
        Above = 2,
        Below = 3,
    }
}

pub const RACE_ZERG: i32 = 0;
pub const RACE_TERRAN: i32 = 1;
pub const RACE_PROTOSS: i32 = 2;
pub const RACE_NONE: i32 = 3;

/// A unit's generation-tagged number, as replay commands and transports store it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct UnitRef(pub u16);

const CLASSIC_UNIT_REF_SLOTS: usize = 2047;

impl UnitRef {
    /// `index_bits` depends on the game: slot numbers need more bits with a bigger unit table.
    pub fn new(index: usize, generation: u32, index_bits: u32) -> UnitRef {
        UnitRef((index as u32 | generation << index_bits) as u16)
    }
    pub fn index(self, index_bits: u32) -> usize {
        (self.0 as usize) & ((1 << index_bits) - 1)
    }
    pub fn generation(self, index_bits: u32) -> u32 {
        (self.0 >> index_bits) as u32
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Target {
    pub pos: Xy,
    pub unit: UnitId,
}

#[derive(Clone, Copy, Debug)]
pub struct OrderTarget {
    pub position: Xy,
    pub unit: UnitId,
    pub unit_type: Option<UnitTypeId>,
}

impl Default for OrderTarget {
    fn default() -> Self {
        OrderTarget {
            position: Xy::default(),
            unit: UnitId::NONE,
            unit_type: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct IscriptState {
    /// Script id, or -1 for none.
    pub current_script: i32,
    pub program_counter: usize,
    pub return_address: usize,
    pub animation: Anim,
    pub wait: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Image {
    pub image_type: ImageTypeId,
    pub modifier: i32,
    pub frame_index_offset: usize,
    pub flags: i32,
    pub offset: Xy,
    pub iscript_state: IscriptState,
    pub frame_index_base: usize,
    pub frame_index: usize,
    /// Index into `GameData::grps`.
    pub grp: u32,
    pub modifier_data1: i32,
    pub modifier_data2: i32,
    pub sprite: SpriteId,
    pub frozen_y_value: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Sprite {
    pub sprite_type: SpriteTypeId,
    pub owner: i32,
    pub selection_index: i32,
    pub visibility_flags: i32,
    pub elevation_level: i32,
    pub flags: i32,
    pub selection_timer: i32,
    pub width: usize,
    pub height: usize,
    pub position: Xy,
    pub main_image: ImageId,
    pub images: List<ImageId>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Thingy {
    pub hp: Fp8,
    pub sprite: SpriteId,
}

#[derive(Clone, Debug, Default)]
pub struct Flingy {
    pub thingy: Thingy,
    pub move_target: Target,
    pub next_movement_waypoint: Xy,
    pub next_target_waypoint: Xy,
    pub movement_flags: i32,
    pub heading: Direction,
    pub flingy_turn_rate: Fp8,
    pub next_velocity_direction: Direction,
    pub flingy_type: FlingyTypeId,
    pub flingy_movement_type: i32,
    pub position: Xy,
    pub exact_position: XyFp8,
    pub flingy_top_speed: Fp8,
    pub current_speed: Fp8,
    pub next_speed: Fp8,
    pub velocity: XyFp8,
    pub flingy_acceleration: Fp8,
    pub current_velocity_direction: Direction,
    pub desired_velocity_direction: Direction,
    pub order_signal: i32,
}

impl Deref for Flingy {
    type Target = Thingy;
    fn deref(&self) -> &Thingy {
        &self.thingy
    }
}
impl DerefMut for Flingy {
    fn deref_mut(&mut self) -> &mut Thingy {
        &mut self.thingy
    }
}

#[derive(Clone, Debug, Default)]
pub struct Bullet {
    pub flingy: Flingy,
    pub bullet_state: BulletState,
    pub bullet_target: UnitId,
    pub bullet_target_pos: Xy,
    pub weapon_type: WeaponTypeId,
    pub remaining_time: i32,
    pub hit_flags: i32,
    pub remaining_bounces: i32,
    pub owner: i32,
    pub bullet_owner_unit: UnitId,
    pub prev_bounce_unit: UnitId,
    pub hit_near_target_position_index: usize,
}

impl Deref for Bullet {
    type Target = Flingy;
    fn deref(&self) -> &Flingy {
        &self.flingy
    }
}
impl DerefMut for Bullet {
    fn deref_mut(&mut self) -> &mut Flingy {
        &mut self.flingy
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OrderNode {
    pub order_type: OrderId,
    pub target: OrderTarget,
}

#[derive(Clone, Debug, Default)]
pub struct Path {
    pub delay: i32,
    pub creation_frame: i32,
    pub state_flags: i32,
    pub long_path: std::collections::VecDeque<RegionId>,
    pub full_long_path_size: usize,
    pub short_path: std::collections::VecDeque<Xy>,
    pub current_long_path_index: usize,
    pub current_short_path_index: usize,
    pub source: Xy,
    pub destination: Xy,
    pub next: Xy,
    pub last_collision_unit: UnitRef,
    pub last_collision_speed: Fp8,
    pub slide_free_direction: Direction,
}

/// A unit. The original's unions of per-unit-type fields are flattened, so a field name such as
/// `carrier_inside_count` also serves the reaver, which shares the same variant in the original.
#[derive(Clone, Debug, Default)]
pub struct Unit {
    /// False for a table entry no unit has ever used. The original tells these apart by a null order.
    pub ever_created: bool,
    pub flingy: Flingy,
    pub owner: i32,
    pub order_type: OrderId,
    pub order_state: i32,
    pub order_unit_type: Option<UnitTypeId>,
    pub main_order_timer: i32,
    pub ground_weapon_cooldown: i32,
    pub air_weapon_cooldown: i32,
    pub spell_cooldown: i32,
    pub order_target: Target,
    pub shield_points: Fp8,
    pub unit_type: UnitTypeId,
    pub subunit: UnitId,
    pub auto_target_unit: UnitId,
    pub connected_unit: UnitId,
    pub order_queue_count: i32,
    pub order_process_timer: i32,
    pub unknown_0x086: i32,
    pub attack_notify_timer: i32,
    pub previous_unit_type: Option<UnitTypeId>,
    pub last_event_timer: i32,
    pub last_event_color: i32,
    pub rank_increase: i32,
    pub kill_count: i32,
    pub last_attacking_player: i32,
    pub secondary_order_timer: i32,
    pub user_action_flags: i32,
    pub cloak_counter: i32,
    pub movement_state: MovementState,
    /// At most 5 entries.
    pub build_queue: Vec<UnitTypeId>,
    /// What stays after the front entry is done; the next push puts it back behind the new entry.
    pub build_queue_limbo: Vec<UnitTypeId>,
    pub energy: Fp8,
    pub unit_id_generation: u32,
    pub secondary_order_type: Option<OrderId>,
    pub damage_overlay_state: i32,
    pub hp_construction_rate: Fp8,
    pub shield_construction_rate: Fp8,
    pub remaining_build_time: i32,
    pub previous_hp: i32,
    pub loaded_units: [UnitRef; 8],

    // Per-type fields: vulture
    pub vulture_spider_mine_count: usize,
    // fighter (interceptor, scarab)
    pub fighter_parent: UnitId,
    pub fighter_is_outside: bool,
    // carrier and reaver
    pub carrier_inside_count: usize,
    pub carrier_outside_count: usize,
    // beacon
    pub beacon_flag_spawn_frame: i32,
    // ghost: the nuke dot is a free-standing thingy
    pub ghost_nuke_dot: ThingyId,

    pub worker_powerup: UnitId,
    pub worker_target_resource_position: Xy,
    pub worker_target_resource_unit: UnitId,
    pub worker_repair_timer: i32,
    pub worker_is_gathering: bool,
    pub worker_resources_carried: i32,
    pub worker_gather_target: UnitId,

    pub building_addon: UnitId,
    pub building_addon_build_type: Option<UnitTypeId>,
    pub building_upgrade_research_time: i32,
    pub building_researching_type: Option<TechTypeId>,
    pub building_upgrading_type: Option<UpgradeTypeId>,
    pub building_larva_timer: i32,
    pub building_is_landing: bool,
    pub building_creep_timer: i32,
    pub building_upgrading_level: i32,
    pub building_rally: Target,
    // resource
    pub resource_count: i32,
    pub resource_iscript: Anim,
    pub resource_is_being_gathered: bool,
    // nydus
    pub nydus_exit: UnitId,
    // pylon
    pub pylon_psi_field_sprite: SpriteId,
    // silo
    pub silo_nuke: UnitId,
    pub silo_ready: bool,
    // powerup
    pub powerup_origin: Xy,
    // hatchery
    pub hatchery_larva_spawn_side_values: [i32; 4],

    pub status_flags: i32,
    pub carrying_flags: i32,
    pub wireframe_randomizer: i32,
    pub secondary_order_state: i32,
    pub move_target_timer: i32,
    pub detected_flags: u32,
    pub current_build_unit: UnitId,
    pub path: PathId,
    pub pathing_collision_counter: i32,
    pub pathing_flags: i32,
    pub unused_0x106: i32,
    pub is_being_healed: bool,
    pub terrain_no_collision_bounds: Rect,
    pub remove_timer: i32,
    pub defensive_matrix_hp: Fp8,
    pub defensive_matrix_timer: i32,
    pub stim_timer: i32,
    pub ensnare_timer: i32,
    pub lockdown_timer: i32,
    pub irradiate_timer: i32,
    pub stasis_timer: i32,
    pub plague_timer: i32,
    pub storm_timer: i32,
    pub irradiated_by: UnitId,
    pub irradiate_owner: i32,
    pub parasite_flags: i32,
    pub cycle_counter: i32,
    pub blinded_by: i32,
    pub maelstrom_timer: i32,
    pub acid_spore_count: i32,
    pub acid_spore_time: [i32; 9],
    pub next_hit_near_target_position_index: i32,
    pub air_strength: i32,
    pub ground_strength: i32,
    pub repulse_flags: i32,
    pub repulse_direction: Direction,
    pub repulse_index: usize,
    pub unit_finder_bounding_box: Rect,
    pub unit_finder_visited: [Cell<bool>; 4],
    pub unit_finder_index_from: usize,
    pub unit_finder_index_to: usize,
}

impl Deref for Unit {
    type Target = Flingy;
    fn deref(&self) -> &Flingy {
        &self.flingy
    }
}
impl DerefMut for Unit {
    fn deref_mut(&mut self) -> &mut Flingy {
        &mut self.flingy
    }
}

/// Something that moves: a unit or a bullet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlingyId {
    Unit(UnitId),
    Bullet(BulletId),
}

/// Something with a sprite: a unit, a bullet, or a free-standing decoration.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThingyRef {
    Unit(UnitId),
    Bullet(BulletId),
    Thingy(ThingyId),
}

/// A sound the game asked to play, for a viewer. The simulation itself never needs it.
#[derive(Clone, Copy, Debug)]
pub struct SoundEvent {
    pub id: i32,
    /// Map position, or None for sounds heard everywhere at their minimum volume.
    pub position: Option<Xy>,
    pub unit_type: Option<UnitTypeId>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Tile {
    pub visible: u8,
    pub explored: u8,
    pub flags: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TileId(pub u16);

impl TileId {
    pub fn new(group_index: usize, subtile_index: usize) -> TileId {
        TileId((group_index << 4 | subtile_index) as u16)
    }
    pub(crate) fn has_creep(self) -> bool {
        (self.0 >> 4) & 0x8000 != 0
    }
    pub(crate) fn group_index(self) -> usize {
        ((self.0 >> 4) & 0x7ff) as usize
    }
    pub(crate) fn subtile_index(self) -> usize {
        (self.0 & 0xf) as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Xyu {
    pub x: usize,
    pub y: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rectu {
    pub from: Xyu,
    pub to: Xyu,
}

pub const REGION_UNWALKABLE_FLAGS: u16 = 0x1ffd;

#[derive(Clone, Debug)]
pub struct Region {
    pub flags: u16,
    pub tile_center: Xyu,
    pub tile_area: Rectu,
    pub center: XyFp8,
    pub area: Rect,
    pub tile_count: usize,
    pub group_index: usize,
    pub walkable_neighbors: Vec<RegionId>,
    pub non_walkable_neighbors: Vec<RegionId>,
    pub pathfinder_flag: Cell<i32>,
    /// The pathfinder's per-search node number; the meaning belongs to the pathfinder.
    pub pathfinder_node: Cell<usize>,
}

impl Default for Region {
    fn default() -> Self {
        Region {
            flags: REGION_UNWALKABLE_FLAGS,
            tile_center: Xyu::default(),
            tile_area: Rectu::default(),
            center: XyFp8::default(),
            area: Rect::default(),
            tile_count: 0,
            group_index: 0,
            walkable_neighbors: Vec::new(),
            non_walkable_neighbors: Vec::new(),
            pathfinder_flag: Cell::new(0),
            pathfinder_node: Cell::new(0),
        }
    }
}

impl Region {
    pub(crate) fn walkable(&self) -> bool {
        self.flags != REGION_UNWALKABLE_FLAGS
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SplitRegion {
    pub mask: u16,
    pub a: RegionId,
    pub b: RegionId,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Contour {
    pub v: [i32; 3],
    pub dir: usize,
    pub flags: u8,
}

/// Values of `tile_region_index`: below 5000 a region number; 5000 up to 0x2000 unmapped
/// (0x1ffd unwalkable, otherwise walkable); from 0x2000 up, a split-region number plus 0x2000.
#[derive(Clone, Default)]
pub struct Regions {
    pub tile_region_index: Vec<usize>,
    pub tile_bounding_box: Rectu,
    pub regions: Vec<Region>,
    pub split_regions: Vec<SplitRegion>,
    pub contours: [Vec<Contour>; 4],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MaskdatNode {
    pub prev: usize,
    pub prev2: usize,
    pub relative_tile_index: i32,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, Default)]
pub struct SightValues {
    pub max_width: i32,
    pub max_height: i32,
    pub min_width: i32,
    pub min_height: i32,
    pub min_mask_size: i32,
    pub ext_masked_count: i32,
    pub maskdat: Vec<MaskdatNode>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CreepEntry {
    pub tile_pos: Xyu,
    pub n_neighboring_creep_tiles: usize,
}

pub const CREEP_BUCKETS: usize = 0x200;
pub const CREEP_ENTRIES: usize = 1024;

#[derive(Clone)]
pub struct CreepLife {
    pub recede_timer: i32,
    pub check_dead_unit_timer: i32,
    pub entries: Arena<CreepEntry, CreepEntryId>,
    pub hash_links: Links<CreepEntryId>,
    pub list_links: Links<CreepEntryId>,
    pub lists: [List<CreepEntryId>; 9],
    pub lists_size: [usize; 9],
    pub free_list: List<CreepEntryId>,
    pub free_list_size: usize,
    pub buckets: Vec<List<CreepEntryId>>,
}

impl Default for CreepLife {
    fn default() -> Self {
        let mut c = CreepLife {
            recede_timer: 0,
            check_dead_unit_timer: 0,
            entries: Arena::with_size(CREEP_ENTRIES),
            hash_links: Arena::with_size(CREEP_ENTRIES),
            list_links: Arena::with_size(CREEP_ENTRIES),
            lists: [List::default(); 9],
            lists_size: [0; 9],
            free_list: List::default(),
            free_list_size: 0,
            buckets: vec![List::default(); CREEP_BUCKETS],
        };
        for i in 0..CREEP_ENTRIES {
            c.free_list
                .push_back(&mut c.list_links, CreepEntryId(i as u32));
            c.free_list_size += 1;
        }
        c
    }
}

impl CreepLife {
    pub(crate) fn find(&self, tile_pos: Xyu) -> CreepEntryId {
        let bucket = (tile_pos.y * 7 + tile_pos.x) % CREEP_BUCKETS;
        let mut it = self.buckets[bucket].first;
        while it.is_some() {
            if self.entries[it].tile_pos == tile_pos {
                return it;
            }
            it = self.hash_links[it].next;
        }
        CreepEntryId::NONE
    }
    pub(crate) fn remove_from_table(&mut self, v: CreepEntryId) {
        let p = self.entries[v].tile_pos;
        let bucket = (p.y * 7 + p.x) % CREEP_BUCKETS;
        self.buckets[bucket].remove(&mut self.hash_links, v);
    }
    pub(crate) fn insert_into_table(&mut self, v: CreepEntryId) {
        let p = self.entries[v].tile_pos;
        let bucket = (p.y * 7 + p.x) % CREEP_BUCKETS;
        self.buckets[bucket].push_front(&mut self.hash_links, v);
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Player {
    pub controller: i32,
    pub race: i32,
    pub force: i32,
    pub color: i32,
    pub initially_active: bool,
    pub victory_state: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Location {
    pub area: Rect,
    pub elevation_flags: i32,
}

#[derive(Clone, Debug)]
pub struct RunningTrigger {
    pub action_flags: [i32; 64],
    /// Index into `Sim::triggers`.
    pub trigger: usize,
    pub flags: i32,
    pub current_action_index: usize,
}

/// BWAPI walks these tables directly through the C interface, so the layout is fixed.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct UnitFinderEntry {
    pub u: UnitId,
    pub value: i32,
}

#[derive(Clone)]
pub struct Sim {
    pub data: Rc<GameData>,
    pub version: GameVersion,
    /// Bits of a unit number that hold the slot; the rest hold the generation.
    pub unit_ref_index_bits: u32,

    // Rules, which a map can change.
    pub unit_types: Vec<UnitType>,
    pub weapon_types: Vec<WeaponType>,
    pub upgrade_types: Vec<UpgradeType>,
    pub tech_types: Vec<TechType>,

    // Per-map values that never change during a game.
    pub map_tile_width: usize,
    pub map_tile_height: usize,
    pub map_walk_width: usize,
    pub map_walk_height: usize,
    pub map_width: usize,
    pub map_height: usize,
    pub unit_air_strength: Vec<i32>,
    pub unit_ground_strength: Vec<i32>,
    pub force_flags: [u8; 4],
    pub sight_values: Vec<SightValues>,
    pub tileset_index: usize,
    pub gfx_tiles: Vec<TileId>,
    pub cv5: Vec<Cv5Entry>,
    pub vf4: Vec<Vf4Entry>,
    pub mega_tile_flags: Vec<u16>,
    /// Indexed by player, then type number.
    pub unit_type_allowed: Vec<Vec<bool>>,
    pub max_upgrade_levels: Vec<Vec<i32>>,
    pub tech_available: Vec<Vec<bool>>,
    pub start_locations: [Xy; 12],
    pub max_unit_width: i32,
    pub max_unit_height: i32,
    pub repulse_field_width: usize,
    pub repulse_field_height: usize,
    pub regions: Regions,
    pub triggers: Vec<Trigger>,

    // Live state.
    pub update_tiles_countdown: i32,
    pub order_timer_counter: i32,
    pub secondary_order_timer_counter: i32,
    pub current_frame: i32,
    pub players: [Player; 12],
    pub alliances: [[i32; 12]; 12],
    /// The map triggers' 256 switches.
    pub switches: [bool; 256],
    pub upgrade_levels: Vec<Vec<i32>>,
    pub upgrade_upgrading: Vec<Vec<bool>>,
    pub tech_researched: Vec<Vec<bool>>,
    pub tech_researching: Vec<Vec<bool>>,
    pub unit_counts: Vec<Vec<i32>>,
    pub completed_unit_counts: Vec<Vec<i32>>,
    pub factory_counts: [i32; 12],
    pub building_counts: [i32; 12],
    pub non_building_counts: [i32; 12],
    pub completed_factory_counts: [i32; 12],
    pub completed_building_counts: [i32; 12],
    pub completed_non_building_counts: [i32; 12],
    pub total_buildings_ever_completed: [i32; 12],
    pub total_non_buildings_ever_completed: [i32; 12],
    pub unit_score: [i32; 12],
    pub building_score: [i32; 12],
    pub kill_score: [i32; 12],
    pub razing_score: [i32; 12],
    pub units_lost: [i32; 12],
    pub units_killed: [i32; 12],
    pub buildings_lost: [i32; 12],
    pub buildings_razed: [i32; 12],
    pub factories_lost: [i32; 12],
    pub factories_razed: [i32; 12],
    /// Indexed by player, then unit type.
    pub unit_deaths: [[i32; 228]; 12],
    pub unit_kills: [[i32; 228]; 12],
    /// Indexed by player, then race.
    pub supply_used: [[Fp1; 3]; 12],
    pub supply_available: [[Fp1; 3]; 12],
    pub shared_vision: [u32; 12],
    pub tiles: Vec<Tile>,
    pub tiles_mega_tile_index: Vec<u16>,
    pub random_counts: [i32; 256],
    pub total_random_counts: i32,
    pub lcg_rand_state: u32,
    /// Off unless a viewer wants sounds; then `sounds` collects them until the viewer takes them.
    pub record_sounds: bool,
    pub sounds: Vec<SoundEvent>,
    pub last_error: i32,
    pub trigger_timer: i32,
    pub running_triggers: [Vec<RunningTrigger>; 8],
    pub trigger_wait_timers: [i32; 12],
    pub trigger_waiting: [bool; 12],
    /// The trigger a player's waiting trigger pass goes on with.
    pub trigger_resume: [usize; 12],
    pub active_orders_size: usize,
    pub active_bullets_size: usize,
    pub active_thingies_size: usize,
    pub repulse_field: Vec<u8>,
    pub prev_bullet_heading_offset_clockwise: bool,
    pub current_minerals: [i32; 12],
    pub current_gas: [i32; 12],
    pub total_minerals_gathered: [i32; 12],
    pub total_gas_gathered: [i32; 12],
    /// 32 slots of at most 16 entries each.
    pub recent_lurker_hits: Vec<Vec<(usize, usize)>>,
    pub recent_lurker_hit_current_index: usize,
    pub creep_life: CreepLife,
    pub update_psionic_matrix: bool,
    pub disruption_webbed_units: i32,
    pub cheats_enabled: bool,
    pub cheat_operation_cwal: bool,
    pub locations: Vec<Location>,

    // Objects.
    pub units: Arena<Unit, UnitId>,
    pub bullets: Arena<Bullet, BulletId>,
    pub sprites: Arena<Sprite, SpriteId>,
    pub images: Arena<Image, ImageId>,
    pub orders: Arena<OrderNode, OrderNodeId>,
    pub paths: Arena<Path, PathId>,
    pub thingies: Arena<Thingy, ThingyId>,

    // Link tables: one per kind of list an object can be in.
    /// visible_units, hidden_units, map_revealer_units, dead_units and the units' free list.
    pub unit_links: Links<UnitId>,
    pub player_unit_links: Links<UnitId>,
    pub cloaked_unit_links: Links<UnitId>,
    pub psionic_matrix_links: Links<UnitId>,
    /// A fighter's place in its carrier's inside or outside list.
    pub fighter_links: Links<UnitId>,
    /// A worker's place in a resource's gather queue.
    pub gather_links: Links<UnitId>,
    pub bullet_links: Links<BulletId>,
    pub sprite_links: Links<SpriteId>,
    pub image_links: Links<ImageId>,
    pub order_links: Links<OrderNodeId>,
    pub path_links: Links<PathId>,
    pub thingy_links: Links<ThingyId>,

    // List heads.
    pub visible_units: List<UnitId>,
    pub hidden_units: List<UnitId>,
    pub map_revealer_units: List<UnitId>,
    pub dead_units: List<UnitId>,
    pub player_units: [List<UnitId>; 12],
    pub cloaked_units: List<UnitId>,
    pub psionic_matrix_units: List<UnitId>,
    pub active_bullets: List<BulletId>,
    pub sprites_on_tile_line: Vec<List<SpriteId>>,
    pub free_paths: List<PathId>,
    pub active_thingies: List<ThingyId>,
    pub free_thingies: List<ThingyId>,
    /// Per unit: the order queue.
    pub unit_order_queue: Vec<List<OrderNodeId>>,
    /// Per unit: a carrier's or reaver's fighters.
    pub carrier_inside_units: Vec<List<UnitId>>,
    pub carrier_outside_units: Vec<List<UnitId>>,
    /// Per unit: the workers queued at a resource.
    pub resource_gather_queue: Vec<List<UnitId>>,

    // Object allocators.
    pub units_pool: Pool<UnitId>,
    pub bullets_pool: Pool<BulletId>,
    pub sprites_pool: Pool<SpriteId>,
    pub images_pool: Pool<ImageId>,
    pub orders_pool: Pool<OrderNodeId>,

    pub unit_finder_x: Vec<UnitFinderEntry>,
    pub unit_finder_y: Vec<UnitFinderEntry>,
    pub unit_finder_search_index: Cell<usize>,

    pub consider_collision_with_unit_bug: UnitId,
    pub prev_bullet_source_unit: UnitId,

    pub action_st: crate::actions::ActionState,
    pub replay_actions: Vec<u8>,
    pub replay_end_frame: i32,

    // Scratch values the original keeps on its functions object.
    pub update_tiles: bool,
    pub iscript_flingy: Option<FlingyId>,
    pub iscript_bullet: BulletId,
    pub iscript_unit: UnitId,
}

impl Sim {
    pub fn new(data: Rc<GameData>, version: GameVersion) -> Sim {
        let limits = version.limits;
        let unit_ref_index_bits = if limits.units <= CLASSIC_UNIT_REF_SLOTS {
            11
        } else {
            13
        };
        let per_player = |n: usize| vec![vec![0i32; n]; 12];
        let flags = |n: usize| vec![vec![false; n]; 12];
        Sim {
            unit_types: data.units.clone(),
            weapon_types: data.weapons.clone(),
            upgrade_types: data.upgrades.clone(),
            tech_types: data.techs.clone(),
            data,
            version,
            unit_ref_index_bits,
            map_tile_width: 0,
            map_tile_height: 0,
            map_walk_width: 0,
            map_walk_height: 0,
            map_width: 0,
            map_height: 0,
            unit_air_strength: vec![0; 228],
            unit_ground_strength: vec![0; 228],
            force_flags: [0; 4],
            sight_values: vec![SightValues::default(); 12],
            tileset_index: 0,
            gfx_tiles: Vec::new(),
            cv5: Vec::new(),
            vf4: Vec::new(),
            mega_tile_flags: Vec::new(),
            unit_type_allowed: vec![vec![true; 228]; 12],
            max_upgrade_levels: per_player(61),
            tech_available: vec![vec![true; 44]; 12],
            start_locations: [Xy::default(); 12],
            max_unit_width: 0,
            max_unit_height: 0,
            repulse_field_width: 0,
            repulse_field_height: 0,
            regions: Regions {
                tile_region_index: vec![0; 256 * 256],
                ..Regions::default()
            },
            triggers: Vec::new(),
            update_tiles_countdown: 0,
            order_timer_counter: 0,
            secondary_order_timer_counter: 0,
            current_frame: 0,
            players: [Player::default(); 12],
            alliances: [[0; 12]; 12],
            switches: [false; 256],
            upgrade_levels: per_player(61),
            upgrade_upgrading: flags(61),
            tech_researched: flags(44),
            tech_researching: flags(44),
            unit_counts: per_player(228),
            completed_unit_counts: per_player(228),
            factory_counts: [0; 12],
            building_counts: [0; 12],
            non_building_counts: [0; 12],
            completed_factory_counts: [0; 12],
            completed_building_counts: [0; 12],
            completed_non_building_counts: [0; 12],
            total_buildings_ever_completed: [0; 12],
            total_non_buildings_ever_completed: [0; 12],
            unit_score: [0; 12],
            building_score: [0; 12],
            kill_score: [0; 12],
            razing_score: [0; 12],
            units_lost: [0; 12],
            units_killed: [0; 12],
            buildings_lost: [0; 12],
            buildings_razed: [0; 12],
            factories_lost: [0; 12],
            factories_razed: [0; 12],
            unit_deaths: [[0; 228]; 12],
            unit_kills: [[0; 228]; 12],
            supply_used: [[Fp1(0); 3]; 12],
            supply_available: [[Fp1(0); 3]; 12],
            shared_vision: [0; 12],
            tiles: Vec::new(),
            tiles_mega_tile_index: Vec::new(),
            random_counts: [0; 256],
            total_random_counts: 0,
            lcg_rand_state: 0,
            record_sounds: false,
            sounds: Vec::new(),
            last_error: 0,
            trigger_timer: 0,
            running_triggers: Default::default(),
            trigger_wait_timers: [0; 12],
            trigger_waiting: [false; 12],
            trigger_resume: [0; 12],
            active_orders_size: 0,
            active_bullets_size: 0,
            active_thingies_size: 0,
            repulse_field: Vec::new(),
            prev_bullet_heading_offset_clockwise: false,
            current_minerals: [0; 12],
            current_gas: [0; 12],
            total_minerals_gathered: [0; 12],
            total_gas_gathered: [0; 12],
            recent_lurker_hits: vec![Vec::new(); 32],
            recent_lurker_hit_current_index: 0,
            creep_life: CreepLife::default(),
            update_psionic_matrix: false,
            disruption_webbed_units: 0,
            cheats_enabled: false,
            cheat_operation_cwal: false,
            locations: Vec::new(),
            units: Arena::with_size(limits.units),
            bullets: Arena::with_size(limits.bullets),
            sprites: Arena::with_size(limits.sprites),
            images: Arena::with_size(limits.images),
            orders: Arena::with_size(limits.orders),
            paths: Arena::new(),
            thingies: Arena::new(),
            unit_links: Arena::with_size(limits.units),
            player_unit_links: Arena::with_size(limits.units),
            cloaked_unit_links: Arena::with_size(limits.units),
            psionic_matrix_links: Arena::with_size(limits.units),
            fighter_links: Arena::with_size(limits.units),
            gather_links: Arena::with_size(limits.units),
            bullet_links: Arena::with_size(limits.bullets),
            sprite_links: Arena::with_size(limits.sprites),
            image_links: Arena::with_size(limits.images),
            order_links: Arena::with_size(limits.orders),
            path_links: Arena::new(),
            thingy_links: Arena::new(),
            visible_units: List::default(),
            hidden_units: List::default(),
            map_revealer_units: List::default(),
            dead_units: List::default(),
            player_units: [List::default(); 12],
            cloaked_units: List::default(),
            psionic_matrix_units: List::default(),
            active_bullets: List::default(),
            sprites_on_tile_line: Vec::new(),
            free_paths: List::default(),
            active_thingies: List::default(),
            free_thingies: List::default(),
            unit_order_queue: vec![List::default(); limits.units],
            carrier_inside_units: vec![List::default(); limits.units],
            carrier_outside_units: vec![List::default(); limits.units],
            resource_gather_queue: vec![List::default(); limits.units],
            units_pool: Pool::new(limits.units, 17),
            bullets_pool: Pool::new(limits.bullets, 10),
            sprites_pool: Pool::new(limits.sprites, 25),
            images_pool: Pool::new(limits.images, 50),
            orders_pool: Pool::new(limits.orders, 20),
            unit_finder_x: Vec::new(),
            unit_finder_y: Vec::new(),
            unit_finder_search_index: Cell::new(0),
            consider_collision_with_unit_bug: UnitId::NONE,
            prev_bullet_source_unit: UnitId::NONE,
            action_st: Default::default(),
            replay_actions: Vec::new(),
            replay_end_frame: 0,
            update_tiles: false,
            iscript_flingy: None,
            iscript_bullet: BulletId::NONE,
            iscript_unit: UnitId::NONE,
        }
    }

    /// `source` gives the position and unit type; `position` is used when there is no source.
    pub(crate) fn play_sound(
        &mut self,
        id: i32,
        position: Option<Xy>,
        source: UnitId,
        add_race_index: bool,
    ) {
        if !self.record_sounds {
            return;
        }
        let (position, unit_type) = if source.is_some() {
            let sprite = self.units[source].sprite;
            let at = sprite.is_some().then(|| self.sprites[sprite].position);
            (at.or(position), Some(self.units[source].unit_type))
        } else {
            (position, None)
        };
        let id = id + add_race_index as i32;
        self.sounds.push(SoundEvent {
            id,
            position,
            unit_type,
        });
    }

    pub(crate) fn ut(&self, id: UnitTypeId) -> &UnitType {
        &self.unit_types[id as usize]
    }
    pub(crate) fn wt(&self, id: WeaponTypeId) -> &WeaponType {
        &self.weapon_types[id as usize]
    }
    pub(crate) fn upgt(&self, id: UpgradeTypeId) -> &UpgradeType {
        &self.upgrade_types[id as usize]
    }
    pub(crate) fn techt(&self, id: TechTypeId) -> &TechType {
        &self.tech_types[id as usize]
    }
    pub(crate) fn flingyt(&self, id: FlingyTypeId) -> &FlingyType {
        &self.data.flingies[id.0 as usize]
    }
    pub(crate) fn spritet(&self, id: SpriteTypeId) -> &SpriteType {
        &self.data.sprites[id.0 as usize]
    }
    pub(crate) fn imaget(&self, id: ImageTypeId) -> &ImageType {
        &self.data.images[id.0 as usize]
    }
    pub(crate) fn ordert(&self, id: OrderId) -> &OrderType {
        &self.data.orders[id as usize]
    }

    pub(crate) fn fl(&self, f: FlingyId) -> &Flingy {
        match f {
            FlingyId::Unit(u) => &self.units[u].flingy,
            FlingyId::Bullet(b) => &self.bullets[b].flingy,
        }
    }
    pub(crate) fn fl_mut(&mut self, f: FlingyId) -> &mut Flingy {
        match f {
            FlingyId::Unit(u) => &mut self.units[u].flingy,
            FlingyId::Bullet(b) => &mut self.bullets[b].flingy,
        }
    }
    pub(crate) fn th(&self, t: ThingyRef) -> &Thingy {
        match t {
            ThingyRef::Unit(u) => &self.units[u].flingy.thingy,
            ThingyRef::Bullet(b) => &self.bullets[b].flingy.thingy,
            ThingyRef::Thingy(t) => &self.thingies[t],
        }
    }

    /// The original's `lcg_rand(source)`. `source` only feeds a statistics table.
    pub(crate) fn lcg_rand(&mut self, source: usize) -> i32 {
        self.random_counts[source] += 1;
        self.total_random_counts += 1;
        self.lcg_rand_state = self.lcg_rand_state.wrapping_mul(22695477).wrapping_add(1);
        ((self.lcg_rand_state >> 16) & 0x7fff) as i32
    }
    pub(crate) fn lcg_rand_range(&mut self, source: usize, from: i32, to: i32) -> i32 {
        from + ((self.lcg_rand(source) * (to - from + 1)) >> 15)
    }

    /// Starts a walk over the units touching `area`. Step with `finder_next` and always finish
    /// with `finder_end`, also when leaving early. Up to 4 walks may be open at once.
    pub(crate) fn finder_begin(&self, area: Rect, expand: bool) -> UnitFinder {
        let search_index = self.unit_finder_search_index.get();
        assert!(search_index != 4, "unit search nested too deep");
        self.unit_finder_search_index.set(search_index + 1);
        let mut search_area = area;
        let begin_x = area.from.x;
        let mut end_x = area.to.x;
        if expand {
            if end_x - begin_x + 1 < self.max_unit_width {
                end_x = begin_x + self.max_unit_width - 1;
                search_area.to.x += 1;
            }
            if area.to.y - area.from.y + 1 < self.max_unit_height {
                search_area.to.y += 1;
            }
        }
        let i_begin = self.unit_finder_x.partition_point(|e| e.value < begin_x);
        let i_end = self.unit_finder_x.partition_point(|e| e.value < end_x);
        UnitFinder {
            area: search_area,
            search_index,
            i_begin,
            i_end,
            i: i_begin,
            started: false,
        }
    }

    fn finder_in_bounds(&self, f: &UnitFinder, u: UnitId) -> bool {
        let bb = self.units[u].unit_finder_bounding_box;
        bb.from.x < f.area.to.x && bb.from.y < f.area.to.y && bb.to.y >= f.area.from.y
    }

    /// The next unit, or NONE at the end.
    pub(crate) fn finder_next(&self, f: &mut UnitFinder) -> UnitId {
        if !f.started {
            f.started = true;
            if f.i == f.i_end {
                return UnitId::NONE;
            }
            let u = self.unit_finder_x[f.i].u;
            if self.finder_in_bounds(f, u) {
                self.units[u].unit_finder_visited[f.search_index].set(true);
                return u;
            }
        } else if f.i == f.i_end {
            return UnitId::NONE;
        }
        loop {
            f.i += 1;
            if f.i == f.i_end {
                return UnitId::NONE;
            }
            let u = self.unit_finder_x[f.i].u;
            if self.finder_in_bounds(f, u)
                && !self.units[u].unit_finder_visited[f.search_index].get()
            {
                self.units[u].unit_finder_visited[f.search_index].set(true);
                return u;
            }
        }
    }

    pub(crate) fn finder_end(&self, f: UnitFinder) {
        self.unit_finder_search_index
            .set(self.unit_finder_search_index.get() - 1);
        for i in f.i_begin..f.i_end {
            let u = self.unit_finder_x[i].u;
            self.units[u].unit_finder_visited[f.search_index].set(false);
        }
    }

    /// The first unit in `area` that passes `predicate`.
    pub(crate) fn find_unit(
        &self,
        area: Rect,
        mut predicate: impl FnMut(UnitId) -> bool,
    ) -> UnitId {
        self.find_unit_impl(area, true, &mut predicate)
    }
    pub(crate) fn find_unit_noexpand(
        &self,
        area: Rect,
        mut predicate: impl FnMut(UnitId) -> bool,
    ) -> UnitId {
        self.find_unit_impl(area, false, &mut predicate)
    }
    fn find_unit_impl(
        &self,
        area: Rect,
        expand: bool,
        predicate: &mut dyn FnMut(UnitId) -> bool,
    ) -> UnitId {
        let mut f = self.finder_begin(area, expand);
        loop {
            let u = self.finder_next(&mut f);
            if u.is_none() || predicate(u) {
                self.finder_end(f);
                return u;
            }
        }
    }
}

pub struct UnitFinder {
    area: Rect,
    search_index: usize,
    i_begin: usize,
    i_end: usize,
    i: usize,
    started: bool,
}
