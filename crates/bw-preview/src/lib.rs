//! Plays a classic replay, draws its minimap and counts the players' units. The page's worker calls these functions directly.
mod army;

use army::{Rows, army};
use bw_formats::game_data::{DataFiles, TILESET_NAMES, load_game_data};
use bw_render::{COMMAND_ICON_SIZE, MinimapColors, draw_minimap};
use bw_sim::state::Sim;
use bw_types::ids::UnitTypeId;
use bw_types::map::{CONTROLLER_OCCUPIED, ReplayFormat};
use std::cell::RefCell;

static PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/preview.pack"));

/// By race: Zerg, Terran, Protoss.
const WORKERS: [UnitTypeId; 3] = [
    UnitTypeId::ZergDrone,
    UnitTypeId::TerranSCV,
    UnitTypeId::ProtossProbe,
];

struct Preview {
    files: DataFiles,
    sim: Sim,
    colors: MinimapColors,
    palette: Vec<u8>,
    /// For each player: red, green, blue, the length of the name, and the name as the replay has it.
    players: Vec<u8>,
    /// The slots of the players in `players`, and the unit rows last reported for them.
    armies: Vec<(usize, Rows)>,
    /// What `units` returned last.
    units: Vec<i32>,
    /// What `icon` returned last.
    icon: Vec<u8>,
    /// What `name` returned last.
    name: Vec<u8>,
    indexed: Vec<u8>,
    rgba: Vec<u8>,
}

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static PREVIEW: RefCell<Option<Preview>> = const { RefCell::new(None) };
    static ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

fn start(replay: &[u8]) -> Result<Preview, String> {
    if PACK.is_empty() {
        return Err("built without preview.pack".into());
    }
    let text = |e: bw_formats::Error| e.0;
    let replay = bw_formats::replay::parse_replay(replay).map_err(text)?;
    if replay.version.format == ReplayFormat::Remastered {
        return Err("Remastered replays are not supported".into());
    }
    let files = DataFiles::from_pack(PACK).map_err(text)?;
    let data = load_game_data(&files).map_err(text)?;
    let melee = bw_formats::chk::parse_triggers(&data.melee_triggers).map_err(text)?;
    let map = bw_formats::chk::parse_map(&replay.map).map_err(text)?;
    let sim = bw_sim::map_load::start_replay(std::rc::Rc::new(data), &replay, &map, &melee)?;
    let tileset = TILESET_NAMES[sim.tileset_index % 8];
    let colors = files.read(&format!("minimap/{tileset}")).map_err(text)?;
    let colors = MinimapColors::from_bytes(&colors).ok_or("bad minimap colours")?;
    let palette = files
        .read(&format!("Tileset/{tileset}.wpe"))
        .map_err(text)?;
    let mut players = Vec::new();
    let mut armies = Vec::new();
    for (p, (player, name)) in sim.players.iter().zip(&replay.player_names).enumerate() {
        if player.controller == CONTROLLER_OCCUPIED {
            let c = 4 * colors.players[player.color as usize % 16] as usize;
            players.extend_from_slice(&palette[c..c + 3]);
            players.push(name.len() as u8);
            players.extend_from_slice(name);
            armies.push((p, Rows::default()));
        }
    }
    let tiles = sim.map_tile_width * sim.map_tile_height;
    Ok(Preview {
        files,
        colors,
        palette,
        players,
        armies,
        units: Vec::new(),
        icon: Vec::new(),
        name: Vec::new(),
        indexed: vec![0; tiles],
        rgba: vec![255; 4 * tiles],
        sim,
    })
}

fn with<T>(f: impl FnOnce(&mut Preview) -> T) -> T {
    PREVIEW.with_borrow_mut(|p| f(p.as_mut().expect("no replay loaded")))
}

/// Room for a replay file of `len` bytes; the caller fills it before `load`.
#[unsafe(no_mangle)]
pub extern "C" fn input(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|i| {
        *i = vec![0; len];
        i.as_mut_ptr()
    })
}

/// Starts the replay in `input`. On failure returns false, and `error` holds the reason.
#[unsafe(no_mangle)]
pub extern "C" fn load() -> bool {
    match start(&INPUT.take()) {
        Ok(preview) => {
            PREVIEW.set(Some(preview));
            true
        }
        Err(e) => {
            ERROR.set(e);
            false
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn error() -> *const u8 {
    ERROR.with_borrow(|e| e.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn error_len() -> usize {
    ERROR.with_borrow(|e| e.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn width() -> usize {
    with(|p| p.sim.map_tile_width)
}

#[unsafe(no_mangle)]
pub extern "C" fn height() -> usize {
    with(|p| p.sim.map_tile_height)
}

#[unsafe(no_mangle)]
pub extern "C" fn players() -> *const u8 {
    with(|p| p.players.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn players_len() -> usize {
    with(|p| p.players.len())
}

/// Plays up to `frames` frames and returns the current one.
#[unsafe(no_mangle)]
pub extern "C" fn step(frames: u32) -> i32 {
    with(|p| {
        for _ in 0..frames {
            if p.sim.replay_is_done() {
                break;
            }
            p.sim.replay_next_frame();
        }
        p.sim.current_frame
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn is_done() -> bool {
    with(|p| p.sim.replay_is_done())
}

/// Draws the whole map without fog, as `width * height` RGBA pixels.
#[unsafe(no_mangle)]
pub extern "C" fn draw() -> *const u8 {
    with(|p| {
        draw_minimap(&p.sim, &p.colors, 0, &mut p.indexed);
        for (pixel, &c) in p.rgba.chunks_exact_mut(4).zip(&p.indexed) {
            let c = 4 * c as usize;
            pixel[..3].copy_from_slice(&p.palette[c..c + 3]);
        }
        p.rgba.as_ptr()
    })
}

/// For each player: used supply, the race's worker type, the number of workers, and for each
/// row the unit type (-1 if empty) and its count.
#[unsafe(no_mangle)]
pub extern "C" fn units() -> *const i32 {
    with(|p| {
        p.units.clear();
        for (slot, rows) in &mut p.armies {
            let army = army(&p.sim, *slot, rows);
            *rows = army.rows;
            // Supply is counted in halves, as zerglings take half a unit.
            let supply = p.sim.supply_used[*slot].iter().map(|s| s.0).sum::<i32>() / 2;
            let race = p.sim.players[*slot].race as usize;
            p.units
                .extend([supply, WORKERS[race.min(2)] as i32, army.workers]);
            for row in rows {
                let (ut, count) = row.map_or((-1, 0), |(ut, count)| (ut as i32, count));
                p.units.extend([ut, count]);
            }
        }
        p.units.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn units_len() -> usize {
    with(|p| p.units.len())
}

/// The picture of a unit type that `units` named, as `icon_width * icon_height` RGBA pixels.
#[unsafe(no_mangle)]
pub extern "C" fn icon(unit_type: usize) -> *const u8 {
    with(|p| {
        let pixels = p.files.read(&format!("icon/{unit_type}"));
        p.icon.clear();
        for c in pixels.expect("pack without this icon") {
            let rgb = 4 * c as usize;
            p.icon.extend_from_slice(&p.palette[rgb..rgb + 3]);
            p.icon.push(if c == 0 { 0 } else { 255 });
        }
        p.icon.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn icon_width() -> usize {
    COMMAND_ICON_SIZE[0]
}

#[unsafe(no_mangle)]
pub extern "C" fn icon_height() -> usize {
    COMMAND_ICON_SIZE[1]
}

/// The name of a unit type that `units` named.
#[unsafe(no_mangle)]
pub extern "C" fn name(unit_type: usize) -> *const u8 {
    with(|p| {
        let name = p.files.read(&format!("name/{unit_type}"));
        p.name = name.expect("pack without this name");
        p.name.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn name_len() -> usize {
    with(|p| p.name.len())
}
