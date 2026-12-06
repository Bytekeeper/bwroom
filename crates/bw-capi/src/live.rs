//! Games that bots play: a lobby, then one simulation per process kept equal by exchanging every
//! frame's commands over a local socket. Only bwroom processes talk to each other here, so this
//! is not openbw's network protocol. A game plays exactly like a replay holding its commands.
use crate::{BwGame, c_text, game, player_name};
use bw_formats::write::write_replay;
use bw_sim::map_load::MapSetup;
use bw_sim::state::Sim;
use bw_types::map::*;
use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char};
use std::io::ErrorKind;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::rc::Rc;
use std::time::Duration;

const PROTOCOL_VERSION: u32 = 1;
/// How many frames pass before a command takes effect, as in openbw.
const SINGLE_PLAYER_LATENCY: i32 = 2;
const MULTI_PLAYER_LATENCY: i32 = 3;
const INSYNC_CHECK_INTERVAL: i32 = 32;
const PLAYER_LEAVE_ACTION: u8 = 87;
const LEAVE_REASON_LEFT: u8 = 0;
const LEAVE_REASON_DROPPED: u8 = 6;
const RACE_RANDOM_THRESHOLD: i32 = 2;
const RACE_SELECT: i32 = 5;

struct Command {
    frame: i32,
    data: Vec<u8>,
}

pub struct Live {
    data: Rc<bw_types::rules::GameData>,
    melee_triggers: Vec<Trigger>,
    parsed_map: Map,
    peer: Option<UnixStream>,
    is_host: bool,
    local_slot: i32,
    peer_slot: i32,
    local_name: Vec<u8>,
    peer_name: Vec<u8>,
    initial_controllers: [i32; 12],
    initial_races: [i32; 12],
    picked_races: [i32; 12],
    latency: i32,
    started: bool,
    left: bool,
    synced_once: bool,
    frame_limit: i32,
    /// Commands this process has queued since it last told the peer.
    unsent: Vec<Command>,
    local_commands: VecDeque<Command>,
    peer_commands: VecDeque<Command>,
    replay: Replay,
    last_action_frame: i32,
    last_action_size_at: usize,
}

/// Sent in place of a frame number. Frame numbers never get this high.
const YOU_TIMED_OUT: u32 = u32::MAX;

/// Bots do their map analysis on frame 0, so it gets far longer than the frames after it.
const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(30);

fn set_hang_timeout(stream: &UnixStream, timeout: Option<Duration>) {
    let _ = stream.set_read_timeout(timeout);
    let _ = stream.set_write_timeout(timeout);
}

fn hang_timeout() -> Option<Duration> {
    let millis = std::env::var("BWROOM_HANG_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2000);
    (millis != 0).then(|| Duration::from_millis(millis))
}

fn fail(message: String) -> ! {
    eprintln!("bwroom: {message}");
    std::process::abort();
}

fn write_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_u32(s: &mut UnixStream) -> std::io::Result<u32> {
    let mut b = [0; 4];
    s.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_bytes(s: &mut UnixStream, size: usize) -> std::io::Result<Vec<u8>> {
    let mut b = vec![0; size];
    s.read_exact(&mut b)?;
    Ok(b)
}

/// The first process to arrive listens; a socket that already exists means the other one did.
fn connect(path: &str) -> (UnixStream, bool) {
    match UnixListener::bind(path) {
        Ok(listener) => {
            let (stream, _) = listener
                .accept()
                .unwrap_or_else(|e| fail(format!("waiting for the other player: {e}")));
            let _ = std::fs::remove_file(path);
            (stream, true)
        }
        Err(_) => {
            let stream = UnixStream::connect(path)
                .unwrap_or_else(|e| fail(format!("connecting to {path}: {e}")));
            (stream, false)
        }
    }
}

fn load_map_bytes(map_path: &str) -> Result<Vec<u8>, String> {
    let archive = bw_formats::mpq::Archive::open(map_path).map_err(|e| e.to_string())?;
    archive
        .read("staredit\\scenario.chk")
        .map_err(|e| e.to_string())
}

fn create(
    data_dir: &str,
    map_path: &str,
    melee: bool,
    name: &[u8],
    peer_socket: Option<&str>,
) -> Result<BwGame, String> {
    let files = bw_formats::game_data::DataFiles::open(data_dir).map_err(|e| e.to_string())?;
    let data = bw_formats::game_data::load_game_data(&files).map_err(|e| e.to_string())?;
    let melee_triggers =
        bw_formats::chk::parse_triggers(&data.melee_triggers).map_err(|e| e.to_string())?;
    let map_bytes = load_map_bytes(map_path)?;
    let parsed_map = bw_formats::chk::parse_map(&map_bytes).map_err(|e| e.to_string())?;
    let strings = bw_formats::chk::parse_map_strings(&map_bytes).map_err(|e| e.to_string())?;
    let data = Rc::new(data);

    let (mut peer, mut is_host) = (None, true);
    if let Some(path) = peer_socket {
        let (stream, host) = connect(path);
        peer = Some(stream);
        is_host = host;
    }

    let mut sim = Sim::new(data.clone(), GameVersion::default());
    let mut initial_controllers = [0; 12];
    let mut initial_races = [0; 12];
    for i in 0..12 {
        let mut race = parsed_map.races[i];
        let controller = parsed_map.controllers[i];
        // Before the setup step every playable slot lets its player choose, as in openbw.
        if controller == CONTROLLER_OPEN || controller == CONTROLLER_COMPUTER {
            race = RACE_SELECT;
        }
        sim.players[i].controller = controller;
        sim.players[i].race = race;
        sim.players[i].force = if i < 8 {
            parsed_map.player_forces[i]
        } else {
            0
        };
        sim.players[i].color = i as i32;
        initial_controllers[i] = controller;
        initial_races[i] = race;
    }

    let open: Vec<i32> = (0..8)
        .filter(|&i| initial_controllers[i as usize] == CONTROLLER_OPEN)
        .collect();
    let (local_slot, peer_slot, peer_name, latency);
    if let Some(stream) = &mut peer {
        if open.len() < 2 {
            fail(format!(
                "{map_path} has {} open slots, 2 are needed",
                open.len()
            ));
        }
        let mut hello = Vec::new();
        write_u32(&mut hello, PROTOCOL_VERSION);
        write_u32(&mut hello, bw_formats::crc32(&map_bytes));
        write_u32(&mut hello, name.len() as u32);
        hello.extend_from_slice(name);
        stream
            .write_all(&hello)
            .map_err(|e| format!("greeting the other player: {e}"))?;
        let (their_version, their_map, their_name) = (|| {
            let v = read_u32(stream)?;
            let m = read_u32(stream)?;
            let n = read_u32(stream)?;
            Ok::<_, std::io::Error>((v, m, read_bytes(stream, n as usize)?))
        })()
        .map_err(|e| format!("reading the other player's greeting: {e}"))?;
        if their_version != PROTOCOL_VERSION {
            fail(format!("the other player speaks version {their_version}"));
        }
        if their_map != bw_formats::crc32(&map_bytes) {
            fail("the other player has a different map".to_string());
        }
        let (mine, theirs) = if is_host { (0, 1) } else { (1, 0) };
        local_slot = open[mine];
        peer_slot = open[theirs];
        peer_name = their_name;
        latency = MULTI_PLAYER_LATENCY;
        sim.players[local_slot as usize].controller = CONTROLLER_OCCUPIED;
        sim.players[peer_slot as usize].controller = CONTROLLER_OCCUPIED;
    } else {
        local_slot = *open
            .first()
            .unwrap_or_else(|| fail(format!("{map_path} has no open slot")));
        peer_slot = -1;
        peer_name = Vec::new();
        latency = SINGLE_PLAYER_LATENCY;
        sim.players[local_slot as usize].controller = CONTROLLER_OCCUPIED;
        // With no other process, the remaining slots are empty computer players, as in openbw.
        for &i in &open[1..] {
            sim.players[i as usize].controller = CONTROLLER_COMPUTER;
        }
    }

    let frame_limit = std::env::var("BWROOM_FRAME_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let game_type = if melee { 2 } else { 10 };
    let scenario_name = c_text(&strings.scenario_name);
    let replay = Replay {
        game_type,
        map_name: scenario_name.as_bytes().to_vec(),
        map: map_bytes.clone(),
        map_tile_width: parsed_map.tile_width as i32,
        map_tile_height: parsed_map.tile_height as i32,
        tileset: parsed_map.tileset as i32,
        recording_player: name.to_vec(),
        game_name: b"bwroom game".to_vec(),
        ..Replay::default()
    };
    Ok(BwGame {
        sim,
        game_type,
        map: map_bytes,
        player_names: vec![CString::default(); 12],
        scenario_name,
        force_names: strings.force_names.iter().map(|n| c_text(n)).collect(),
        live: Some(Live {
            data,
            melee_triggers,
            parsed_map,
            peer,
            is_host,
            local_slot,
            peer_slot,
            local_name: name.to_vec(),
            peer_name,
            initial_controllers,
            initial_races,
            picked_races: initial_races,
            latency,
            started: false,
            left: false,
            synced_once: false,
            frame_limit,
            unsent: Vec::new(),
            local_commands: VecDeque::new(),
            peer_commands: VecDeque::new(),
            replay,
            last_action_frame: -1,
            last_action_size_at: 0,
        }),
    })
}

fn c_str<'a>(p: *const c_char) -> std::borrow::Cow<'a, str> {
    unsafe { CStr::from_ptr(p) }.to_string_lossy()
}

/// Prints the reason and returns null when the map cannot be loaded.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bw_live_create(
    data_dir: *const c_char,
    map_path: *const c_char,
    melee: bool,
    name: *const c_char,
    peer_socket: *const c_char,
) -> *mut BwGame {
    let name = unsafe { CStr::from_ptr(name) }.to_bytes().to_vec();
    let peer = (!peer_socket.is_null()).then(|| c_str(peer_socket));
    let map = c_str(map_path);
    match create(&c_str(data_dir), &map, melee, &name, peer.as_deref()) {
        Ok(g) => Box::into_raw(Box::new(g)),
        Err(e) => {
            eprintln!("cannot start a game on {map}: {e}");
            std::ptr::null_mut()
        }
    }
}

fn live<'a>(g: *mut BwGame) -> &'a mut Live {
    game(g)
        .live
        .as_mut()
        .expect("BWAPI asked to change a replay as if it were a live game")
}

/// The host decides the seed; each side then runs openbw's start of game with the same draws.
fn exchange_start(game: &mut BwGame) -> u32 {
    let local_race = {
        let l = game.live.as_ref().unwrap();
        game.sim.players[l.local_slot as usize].race
    };
    let host_seed = || -> u32 {
        if let Some(seed) = std::env::var("OPENBW_SEED")
            .ok()
            .and_then(|v| v.parse().ok())
        {
            return seed;
        }
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |t| t.subsec_nanos() ^ t.as_secs() as u32)
    };
    let l = game.live.as_mut().unwrap();
    let Some(stream) = &mut l.peer else {
        return host_seed();
    };
    let mut out = Vec::new();
    write_u32(&mut out, local_race as u32);
    write_u32(&mut out, if l.is_host { host_seed() } else { 0 });
    let mine = u32::from_le_bytes(out[4..8].try_into().unwrap());
    stream
        .write_all(&out)
        .unwrap_or_else(|e| fail(format!("starting the game: {e}")));
    let peer_race = read_u32(stream).unwrap_or_else(|e| fail(format!("starting the game: {e}")));
    let theirs = read_u32(stream).unwrap_or_else(|e| fail(format!("starting the game: {e}")));
    let peer_slot = l.peer_slot as usize;
    if l.initial_races[peer_slot] == RACE_SELECT {
        game.sim.players[peer_slot].race = peer_race as i32;
    }
    // Only from here: waiting for the other player to start up is not a hang.
    set_hang_timeout(stream, hang_timeout().map(|_| FIRST_FRAME_TIMEOUT));
    if l.is_host { mine } else { theirs }
}

fn start(game: &mut BwGame) {
    let seed = exchange_start(game);
    let mut rand_state = seed;
    let mut rand_range = |from: i32, to: i32| {
        rand_state = rand_state.wrapping_mul(22695477).wrapping_add(1);
        from + ((((rand_state >> 16) & 0x7fff) as i32 * (to - from + 1)) >> 15)
    };

    let l = game.live.as_mut().unwrap();
    let mut players = game.sim.players;
    let mut picked = [0; 12];
    for i in 0..12 {
        if players[i].controller == CONTROLLER_COMPUTER {
            players[i].controller = CONTROLLER_OCCUPIED;
        }
        picked[i] = players[i].race;
        let c = players[i].controller;
        let active = i < 8
            && (c == CONTROLLER_OCCUPIED
                || c == CONTROLLER_COMPUTER_GAME
                || c == CONTROLLER_NEUTRAL
                || c == CONTROLLER_RESCUE_PASSIVE
                || c == CONTROLLER_UNUSED_RESCUE_ACTIVE);
        if !active {
            players[i].controller = CONTROLLER_INACTIVE;
        } else if players[i].race > RACE_RANDOM_THRESHOLD {
            players[i].race = rand_range(0, 2);
        }
    }

    let initial = l.initial_controllers;
    let slot_available = |i: usize| {
        let c = initial[i];
        c == CONTROLLER_OPEN
            || c == CONTROLLER_COMPUTER
            || c == CONTROLLER_RESCUE_PASSIVE
            || c == CONTROLLER_UNUSED_RESCUE_ACTIVE
            || c == CONTROLLER_NEUTRAL
    };
    let melee = game.game_type == 2;
    // Melee shuffles every slot; use-map-settings only shuffles within each force.
    let groups: Vec<Option<i32>> = if melee {
        vec![None]
    } else {
        (1..=4).map(Some).collect()
    };
    for force in groups {
        let available: Vec<usize> = (0..8)
            .filter(|&i| slot_available(i) && force.is_none_or(|f| players[i].force == f))
            .collect();
        let mut i = available.len();
        while i > 1 {
            i -= 1;
            let old_index = available[i];
            let new_index = available[rand_range(0, i as i32) as usize];
            if old_index == new_index {
                continue;
            }
            players.swap(old_index, new_index);
            picked.swap(old_index, new_index);
            for slot in [&mut l.local_slot, &mut l.peer_slot] {
                if *slot == old_index as i32 {
                    *slot = new_index as i32;
                } else if *slot == new_index as i32 {
                    *slot = old_index as i32;
                }
            }
        }
    }
    l.picked_races = picked;

    let mut names = vec![Vec::new(); 12];
    names[l.local_slot as usize] = l.local_name.clone();
    if l.peer_slot != -1 {
        names[l.peer_slot as usize] = l.peer_name.clone();
    }
    game.player_names = names.iter().map(|n| player_name(n)).collect();

    let setup = MapSetup {
        create_melee_units_for_player: [false; 12],
        victory_condition: if melee { 1 } else { 0 },
        tournament_mode: 0,
        starting_units: if melee { 2 } else { 0 },
        resource_type: if melee { 1 } else { 0 },
        starting_minerals: 50,
        create_no_units: false,
        controllers: std::array::from_fn(|i| players[i].controller),
        races: std::array::from_fn(|i| players[i].race),
        forces: std::array::from_fn(|i| players[i].force),
        random_seed: rand_state,
        player_colors: std::array::from_fn(|i| players[i].color as u32),
        melee_triggers: &l.melee_triggers,
    };

    let cheats_enabled = game.sim.cheats_enabled;
    let mut sim = Sim::new(l.data.clone(), GameVersion::default());
    sim.action_st.player_id = std::array::from_fn(|i| i as i32);
    sim.load_map(&l.parsed_map, &setup);
    sim.cheats_enabled = cheats_enabled;

    let r = &mut l.replay;
    r.random_seed = setup.random_seed;
    r.game_subtype = 1;
    r.victory_condition = setup.victory_condition;
    r.resource_type = setup.resource_type;
    r.create_initial_units = setup.starting_units;
    r.tournament_mode = setup.tournament_mode;
    r.starting_minerals = setup.starting_minerals;
    // As in real replays: occupied slots keep their own number as player id, the rest have none.
    r.player_id = std::array::from_fn(|i| {
        if setup.controllers[i] == CONTROLLER_OCCUPIED {
            i as i32
        } else {
            -1
        }
    });
    r.controllers = setup.controllers;
    r.races = setup.races;
    r.forces = setup.forces;
    r.player_colors = setup.player_colors;
    r.player_names = names;
    r.slot_count = (0..12)
        .filter(|&i| setup.controllers[i] != CONTROLLER_INACTIVE)
        .count() as i32;

    game.sim = sim;
    l.started = true;
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_live_start(g: *mut BwGame) {
    if !live(g).started {
        start(game(g));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_live_started(g: *mut BwGame) -> bool {
    live(g).started
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_live_local_slot(g: *mut BwGame) -> i32 {
    live(g).local_slot
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_live_latency(g: *mut BwGame) -> i32 {
    live(g).latency
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_live_connected_players(g: *mut BwGame) -> i32 {
    if live(g).peer.is_some() { 2 } else { 1 }
}

/// In a game with another process, a player can only choose its own race, as in openbw.
#[unsafe(no_mangle)]
pub extern "C" fn bw_live_set_race(g: *mut BwGame, owner: i32, race: i32) {
    let l = live(g);
    if l.peer.is_some() && owner != l.local_slot {
        return;
    }
    if l.initial_races[owner as usize] == RACE_SELECT {
        game(g).sim.players[owner as usize].race = race;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_live_close_slot(g: *mut BwGame, owner: i32) {
    let player = &mut game(g).sim.players[owner as usize];
    if matches!(
        player.controller,
        CONTROLLER_OCCUPIED | CONTROLLER_COMPUTER | CONTROLLER_OPEN
    ) {
        player.controller = CONTROLLER_CLOSED;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_live_open_slot(g: *mut BwGame, owner: i32) {
    let player = &mut game(g).sim.players[owner as usize];
    if player.controller == CONTROLLER_CLOSED {
        player.controller = CONTROLLER_OPEN;
    }
}

/// BWAPI's update comes after the frame's exchange, so a command waits `latency` further frames.
/// The update before the first exchange counts as one frame earlier, as in openbw.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bw_live_queue(g: *mut BwGame, data: *const u8, size: usize) {
    let frame = game(g).sim.current_frame;
    let l = live(g);
    if l.left || !l.started {
        return;
    }
    let data = unsafe { std::slice::from_raw_parts(data, size) }.to_vec();
    // BWAPI's restartGame, pauseGame and resumeGame: a headless game cannot honour them, and the
    // simulation and the replay format have no such commands.
    if matches!(data.first(), Some(8 | 16 | 17)) {
        eprintln!(
            "bwroom: ignoring BWAPI command {} (restart, pause or resume)",
            data[0]
        );
        return;
    }
    let base = if l.synced_once { frame } else { frame - 1 };
    l.unsent.push(Command {
        frame: base + l.latency,
        data,
    });
}

fn insync_hash(sim: &Sim) -> u32 {
    let mut hash = 2166136261u32;
    let mut add = |v: u32| {
        hash ^= v;
        hash = hash.wrapping_mul(16777619);
    };
    add(sim.lcg_rand_state);
    for i in 0..12 {
        add(sim.current_minerals[i] as u32);
        add(sim.current_gas[i] as u32);
        add(sim.total_minerals_gathered[i] as u32);
        add(sim.total_gas_gathered[i] as u32);
    }
    add(sim.active_orders_size as u32);
    add(sim.active_bullets_size as u32);
    add(sim.active_thingies_size as u32);
    let mut it = sim.visible_units.first;
    while it.is_some() {
        let u = &sim.units[it];
        add((u.shield_points.0 + u.hp.0) as u32);
        add(u.exact_position.x.0 as u32);
        add(u.exact_position.y.0 as u32);
        it = sim.unit_links[it].next;
    }
    hash
}

/// Sends this frame's commands and returns the peer's, or None once the peer has gone.
fn exchange_frame(
    stream: &mut UnixStream,
    frame: i32,
    hash: Option<u32>,
    commands: &[Command],
) -> std::io::Result<(Option<u32>, Vec<Command>)> {
    let mut out = Vec::new();
    write_u32(&mut out, frame as u32);
    write_u32(&mut out, hash.is_some() as u32);
    write_u32(&mut out, hash.unwrap_or(0));
    write_u32(&mut out, commands.len() as u32);
    for c in commands {
        write_u32(&mut out, c.frame as u32);
        write_u32(&mut out, c.data.len() as u32);
        out.extend_from_slice(&c.data);
    }
    stream.write_all(&out)?;

    let their_frame = read_u32(stream)?;
    if their_frame == YOU_TIMED_OUT {
        fail("this player did not respond in time, and the other player dropped it".to_string());
    }
    let their_frame = their_frame as i32;
    if their_frame != frame {
        fail(format!(
            "frames differ: here {frame}, other player {their_frame}"
        ));
    }
    let has_hash = read_u32(stream)? != 0;
    let their_hash = read_u32(stream)?;
    let count = read_u32(stream)?;
    let mut theirs = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let frame = read_u32(stream)? as i32;
        let size = read_u32(stream)?;
        theirs.push(Command {
            frame,
            data: read_bytes(stream, size as usize)?,
        });
    }
    Ok((has_hash.then_some(their_hash), theirs))
}

/// Records an applied command in the replay's layout: frame, size of the frame's commands, then
/// each command with its owner. A frame's commands continue in a new group past 255 bytes.
fn record(l: &mut Live, frame: i32, owner: i32, data: &[u8]) {
    let actions = &mut l.replay.actions;
    let size = 1 + data.len();
    if size > 255 {
        fail(format!(
            "a command of {} bytes does not fit a replay",
            data.len()
        ));
    }
    let same_group =
        l.last_action_frame == frame && actions[l.last_action_size_at] as usize + size <= 255;
    if same_group {
        actions[l.last_action_size_at] += size as u8;
    } else {
        actions.extend_from_slice(&frame.to_le_bytes());
        l.last_action_size_at = actions.len();
        actions.push(size as u8);
        l.last_action_frame = frame;
    }
    actions.push(owner as u8);
    actions.extend_from_slice(data);
}

fn apply(game: &mut BwGame, owner: i32, data: &[u8]) {
    let frame = game.sim.current_frame;
    record(game.live.as_mut().unwrap(), frame, owner, data);
    game.sim.apply_live_action(owner, data);
}

fn sync(game: &mut BwGame) {
    let frame = game.sim.current_frame;
    let local_hash = (frame % INSYNC_CHECK_INTERVAL == 0).then(|| insync_hash(&game.sim));
    let l = game.live.as_mut().unwrap();
    let unsent = std::mem::take(&mut l.unsent);
    let mut peer_gone = false;
    if let Some(stream) = &mut l.peer {
        // The exchange on frame 1 is the one that waits for the other bot's frame 0.
        if frame == 2 {
            set_hang_timeout(stream, hang_timeout());
        }
        match exchange_frame(stream, frame, local_hash, &unsent) {
            Ok((their_hash, theirs)) => {
                if let (Some(a), Some(b)) = (local_hash, their_hash)
                    && a != b
                {
                    fail(format!(
                        "the two simulations differ at frame {frame}: {a:08x} here, {b:08x} there"
                    ));
                }
                l.peer_commands.extend(theirs);
            }
            Err(e) => {
                peer_gone = true;
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) {
                    eprintln!("BWROOM_HUNG frame={frame} other player did not respond");
                    // If it ever wakes up, it must not read this as the other player leaving.
                    let _ = stream.write_all(&YOU_TIMED_OUT.to_le_bytes());
                }
            }
        }
    }
    l.local_commands.extend(unsent);
    l.synced_once = true;
    if peer_gone {
        drop_peer(game);
    }

    // Lower slots go first, the order openbw uses, so that both sides apply the same sequence.
    let l = game.live.as_ref().unwrap();
    let local_first = l.peer_slot == -1 || l.local_slot < l.peer_slot;
    for local_turn in [local_first, !local_first] {
        loop {
            let l = game.live.as_mut().unwrap();
            let queue = if local_turn {
                &mut l.local_commands
            } else {
                &mut l.peer_commands
            };
            if queue.front().is_none_or(|c| c.frame != frame) {
                break;
            }
            let command = queue.pop_front().unwrap();
            let owner = if local_turn {
                l.local_slot
            } else {
                l.peer_slot
            };
            if owner == -1 {
                continue;
            }
            apply(game, owner, &command.data);
            let l = game.live.as_mut().unwrap();
            // A player that has left sends nothing more, so stop waiting for it.
            if !local_turn && command.data.first() == Some(&PLAYER_LEAVE_ACTION) {
                l.peer = None;
                l.peer_slot = -1;
                l.peer_commands.clear();
            }
        }
    }
}

/// The other process vanished without saying so: it counts as dropped now, on this frame.
fn drop_peer(game: &mut BwGame) {
    let l = game.live.as_mut().unwrap();
    l.peer = None;
    l.peer_commands.clear();
    let owner = l.peer_slot;
    l.peer_slot = -1;
    if owner != -1 {
        eprintln!("bwroom: the other player disconnected");
        apply(game, owner, &[PLAYER_LEAVE_ACTION, LEAVE_REASON_DROPPED]);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_live_next_frame(g: *mut BwGame) {
    let game = game(g);
    let l = game.live.as_ref().unwrap();
    if l.left {
        return;
    }
    if l.synced_once {
        game.sim.next_frame();
    }
    sync(game);
}

/// Tells the peer and keeps exchanging, without playing on, until the leave has reached its frame
/// there. This process's simulation stops where it is, and so does its replay.
#[unsafe(no_mangle)]
pub extern "C" fn bw_live_leave(g: *mut BwGame) {
    let game = game(g);
    let frame = game.sim.current_frame;
    let l = game.live.as_mut().unwrap();
    if l.left {
        return;
    }
    l.left = true;
    if !l.started {
        return;
    }
    let exec_frame = frame + l.latency;
    let mut unsent = std::mem::take(&mut l.unsent);
    unsent.push(Command {
        frame: exec_frame,
        data: vec![PLAYER_LEAVE_ACTION, LEAVE_REASON_LEFT],
    });
    if let Some(stream) = &mut l.peer {
        for f in frame + 1..=exec_frame {
            if exchange_frame(stream, f, None, &unsent).is_err() {
                break;
            }
            unsent.clear();
        }
    }
    l.peer = None;
}

/// True once this player has won or lost, or the game has reached the frame limit.
#[unsafe(no_mangle)]
pub extern "C" fn bw_live_local_finished(g: *mut BwGame) -> bool {
    let game = game(g);
    let Some(l) = game.live.as_ref() else {
        return false;
    };
    if !l.started {
        return false;
    }
    (l.frame_limit != 0 && game.sim.current_frame >= l.frame_limit)
        || game.sim.player_won(l.local_slot)
        || game.sim.player_defeated(l.local_slot)
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_live_save_replay(g: *mut BwGame, path: *const c_char) {
    let game = game(g);
    let frame = game.sim.current_frame;
    let l = game.live.as_mut().unwrap();
    l.replay.frame_count = frame;
    let path = c_str(path);
    if let Err(e) = std::fs::write(&*path, write_replay(&l.replay)) {
        eprintln!("bwroom: cannot save the replay to {path}: {e}");
    }
}

/// A replay leaves this unset in openbw too, and BWAPI only uses it to hide a random race.
#[unsafe(no_mangle)]
pub extern "C" fn bw_player_picked_race(g: *mut BwGame, owner: i32) -> i32 {
    let game = game(g);
    match &game.live {
        Some(l) => l.picked_races[owner as usize],
        None => game.sim.players[owner as usize].race,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bw_random_state(g: *mut BwGame) -> u32 {
    game(g).sim.lcg_rand_state
}
