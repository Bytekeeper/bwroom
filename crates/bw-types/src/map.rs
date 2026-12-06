//! The contents of a map file and a replay file, before any game logic has touched them.

pub const CONTROLLER_INACTIVE: i32 = 0;
pub const CONTROLLER_COMPUTER_GAME: i32 = 1;
pub const CONTROLLER_OCCUPIED: i32 = 2;
pub const CONTROLLER_RESCUE_PASSIVE: i32 = 3;
pub const CONTROLLER_UNUSED_RESCUE_ACTIVE: i32 = 4;
pub const CONTROLLER_COMPUTER: i32 = 5;
pub const CONTROLLER_OPEN: i32 = 6;
pub const CONTROLLER_NEUTRAL: i32 = 7;
pub const CONTROLLER_CLOSED: i32 = 8;
pub const CONTROLLER_UNUSED_OBSERVER: i32 = 9;
pub const CONTROLLER_USER_LEFT: i32 = 10;
pub const CONTROLLER_COMPUTER_DEFEATED: i32 = 11;

#[derive(Clone, Copy, Debug, Default)]
pub struct TriggerCondition {
    pub location: i32,
    pub group: i32,
    pub count_n: i32,
    pub unit_id: i32,
    pub num_n: i32,
    pub kind: i32,
    pub extra_n: i32,
    pub flags: i32,
    pub unk: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TriggerAction {
    pub location: i32,
    pub string_index: i32,
    pub sound_index: i32,
    pub time_n: i32,
    pub group_n: i32,
    pub group2_n: i32,
    pub extra_n: i32,
    pub kind: i32,
    pub num_n: i32,
    pub flags: i32,
    pub unk: i32,
}

#[derive(Clone, Debug)]
pub struct Trigger {
    pub conditions: [TriggerCondition; 16],
    pub actions: [TriggerAction; 64],
    pub execution_flags: i32,
    pub enabled: [bool; 28],
}

/// An entry in the THG2 section: a decoration sprite or a unit.
#[derive(Clone, Copy, Debug)]
pub struct MapThing {
    pub id: u16,
    pub x: i32,
    pub y: i32,
    pub owner: i32,
    pub flags: u8,
}

/// An entry in the UNIT section.
#[derive(Clone, Copy, Debug)]
pub struct MapUnit {
    pub x: i32,
    pub y: i32,
    pub unit_type: u16,
    pub valid_flags: u16,
    pub valid_properties: u16,
    pub owner: i32,
    pub hp_percent: i32,
    pub shield_percent: i32,
    pub energy_percent: i32,
    pub resources: i32,
    pub flags: u16,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MapLocation {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub elevation_flags: i32,
}

/// Unit stat overrides from the UNIS or UNIx section.
#[derive(Clone, Debug)]
pub struct UnitSettings {
    pub uses_default: Vec<u8>,
    pub hp: Vec<u32>,
    pub shield_points: Vec<u16>,
    pub armor: Vec<u8>,
    pub build_time: Vec<u16>,
    pub mineral_cost: Vec<u16>,
    pub gas_cost: Vec<u16>,
    pub string_index: Vec<u16>,
    pub weapon_damage: Vec<u16>,
    pub weapon_bonus_damage: Vec<u16>,
}

/// Upgrade cost overrides from the UPGS or UPGx section.
#[derive(Clone, Debug)]
pub struct UpgradeSettings {
    pub uses_default: Vec<u8>,
    pub mineral_cost: Vec<u16>,
    pub mineral_cost_factor: Vec<u16>,
    pub gas_cost: Vec<u16>,
    pub gas_cost_factor: Vec<u16>,
    pub time_cost: Vec<u16>,
    pub time_cost_factor: Vec<u16>,
}

/// Tech cost overrides from the TECS or TECx section.
#[derive(Clone, Debug)]
pub struct TechSettings {
    pub uses_default: Vec<u8>,
    pub mineral_cost: Vec<u16>,
    pub gas_cost: Vec<u16>,
    pub build_time: Vec<u16>,
    pub energy_cost: Vec<u16>,
}

/// Which upgrades each player may have, from the UPGR or PUPx section.
#[derive(Clone, Debug)]
pub struct UpgradeRestrictions {
    pub count: usize,
    pub player_max_level: Vec<u8>,
    pub player_cur_level: Vec<u8>,
    pub global_max_level: Vec<u8>,
    pub global_cur_level: Vec<u8>,
    pub player_uses_global_default: Vec<u8>,
}

/// Which techs each player may have, from the PTEC or PTEx section.
#[derive(Clone, Debug)]
pub struct TechRestrictions {
    pub count: usize,
    pub player_available: Vec<u8>,
    pub player_researched: Vec<u8>,
    pub global_available: Vec<u8>,
    pub global_researched: Vec<u8>,
    pub player_uses_global_default: Vec<u8>,
}

/// Which units each player may build, from the PUNI section.
#[derive(Clone, Debug)]
pub struct UnitRestrictions {
    pub player_available: Vec<u8>,
    pub global_available: Vec<u8>,
    pub player_uses_global_default: Vec<u8>,
}

/// A parsed map file. A section stays empty or `None` when the map does not have it.
/// A list can hold several settings because the game applies repeated sections in order.
#[derive(Clone, Default)]
pub struct Map {
    pub version: i32,
    pub tile_width: i32,
    pub tile_height: i32,
    pub tileset: i32,
    pub controllers: [i32; 12],
    pub races: [i32; 12],
    pub player_forces: [i32; 8],
    pub force_flags: [u8; 4],
    pub tiles: Vec<u16>,
    pub things: Vec<MapThing>,
    pub mask_sections: Vec<Vec<u8>>,
    pub units: Vec<MapUnit>,
    pub locations: Vec<MapLocation>,
    pub trigger_sections: Vec<Vec<Trigger>>,
    pub colors: Option<[i32; 8]>,
    pub unit_settings_vanilla: Vec<UnitSettings>,
    pub unit_settings_broodwar: Vec<UnitSettings>,
    pub upgrade_settings_vanilla: Vec<UpgradeSettings>,
    pub upgrade_settings_broodwar: Vec<UpgradeSettings>,
    pub tech_settings_vanilla: Vec<TechSettings>,
    pub tech_settings_broodwar: Vec<TechSettings>,
    pub upgrade_restrictions_vanilla: Vec<UpgradeRestrictions>,
    pub upgrade_restrictions_broodwar: Vec<UpgradeRestrictions>,
    pub tech_restrictions_vanilla: Vec<TechRestrictions>,
    pub tech_restrictions_broodwar: Vec<TechRestrictions>,
    pub unit_restrictions: Vec<UnitRestrictions>,
    /// Names of the sections present, because the rules for a missing section depend on the game mode.
    pub sections: Vec<[u8; 4]>,
    /// Sections that failed to parse. Protected maps often break sections their game mode never reads,
    /// so this becomes an error only when the game actually needs one of them.
    pub broken_sections: Vec<[u8; 4]>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ReplayFormat {
    /// "reRS": PKWARE compression, 16-bit unit numbers in commands.
    #[default]
    Classic,
    /// "seRS": zlib compression, wider commands and extra sections.
    Remastered,
}

/// Table sizes for game objects. The default is what classic games and openbw use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ObjectLimits {
    pub images: usize,
    pub sprites: usize,
    pub thingies: usize,
    pub units: usize,
    pub bullets: usize,
    pub orders: usize,
    pub fog_sprites: usize,
}

impl Default for ObjectLimits {
    fn default() -> Self {
        ObjectLimits {
            images: 5000,
            sprites: 2500,
            thingies: 0,
            units: 1700,
            bullets: 100,
            orders: 2000,
            fog_sprites: 0,
        }
    }
}

/// What a replay says about the game that recorded it. Game logic should depend on the
/// limits and bug-fix values, which state the behaviour directly, and not on the build number.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct GameVersion {
    pub format: ReplayFormat,
    /// None for classic replays, which do not record it.
    pub build: Option<u32>,
    pub limits: ObjectLimits,
    /// The BFIX section as stored; the meaning of its values is not known yet.
    pub bug_fixes: Vec<u32>,
}

#[derive(Clone, Default)]
pub struct Replay {
    pub version: GameVersion,
    pub frame_count: i32,
    pub random_seed: u32,
    pub game_type: i32,
    pub map_name: Vec<u8>,
    pub victory_condition: i32,
    pub resource_type: i32,
    pub create_initial_units: i32,
    pub tournament_mode: i32,
    pub starting_minerals: i32,
    pub player_id: [i32; 12],
    pub controllers: [i32; 12],
    pub races: [i32; 12],
    pub forces: [i32; 12],
    pub player_names: Vec<Vec<u8>>,
    pub player_colors: [u32; 8],
    pub create_melee_units: [bool; 8],
    pub actions: Vec<u8>,
    pub map: Vec<u8>,
    /// Header fields only for other tools: the simulation takes these from the map itself.
    pub map_tile_width: i32,
    pub map_tile_height: i32,
    pub tileset: i32,
    pub slot_count: i32,
    /// 1 in real melee and use-map-settings games; the remastered game refuses a replay with 0.
    pub game_subtype: i32,
    pub recording_player: Vec<u8>,
    pub game_name: Vec<u8>,
}
