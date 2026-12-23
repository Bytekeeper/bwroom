use std::process::ExitCode;

mod preview_pack;
mod scenarios;
mod trace;

fn compare(a_path: &str, b_path: &str) -> ExitCode {
    let read = |path: &str| {
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
    };
    let (a, b) = (read(a_path), read(b_path));
    let (a_lines, b_lines): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());

    for (line_a, line_b) in a_lines.iter().zip(&b_lines) {
        if line_a != line_b {
            println!(
                "DIFFERENT first at frame {}",
                line_a.split(' ').next().unwrap_or("?")
            );
            println!("  a: {line_a}");
            println!("  b: {line_b}");
            return ExitCode::FAILURE;
        }
    }
    if a_lines.len() != b_lines.len() {
        println!(
            "DIFFERENT length: a has {} lines, b has {} lines; the shared part matches",
            a_lines.len(),
            b_lines.len()
        );
        return ExitCode::FAILURE;
    }
    println!("MATCH: {} lines", a_lines.len());
    ExitCode::SUCCESS
}

/// Prints the same lines as tools/reference/mpq_crc.cpp, so the two outputs can be compared.
fn mpq_crc(mpq_path: &str, list_path: &str) -> ExitCode {
    let archive = bw_formats::mpq::Archive::open(mpq_path).expect("cannot open archive");
    let list = std::fs::read_to_string(list_path).expect("cannot read list");
    for name in list.lines() {
        if !archive.contains(name) {
            println!("{name} missing");
            continue;
        }
        match archive.read(name) {
            Ok(data) => println!("{name} {} {:08x}", data.len(), bw_formats::crc32(&data)),
            Err(_) => println!("{name} error"),
        }
    }
    ExitCode::SUCCESS
}

/// Writes an archive's own file list, one name per line.
fn mpq_list(mpq_path: &str) -> ExitCode {
    let archive = bw_formats::mpq::Archive::open(mpq_path).expect("cannot open archive");
    let list = archive
        .read("(listfile)")
        .expect("archive has no file list");
    print!("{}", String::from_utf8_lossy(&list).replace('\r', ""));
    ExitCode::SUCCESS
}

fn mpq_cat(mpq_path: &str, name: &str) -> ExitCode {
    use std::io::Write;
    let archive = bw_formats::mpq::Archive::open(mpq_path).expect("cannot open archive");
    let data = archive.read(name).expect("cannot read file");
    std::io::stdout().write_all(&data).expect("cannot write");
    ExitCode::SUCCESS
}

/// Prints all parsed rule tables, for comparison with openbw's values.
fn data_dump(dir: &str) -> ExitCode {
    let files = bw_formats::game_data::DataFiles::open(dir).expect("cannot open archives");
    let d = bw_formats::game_data::load_game_data(&files).expect("cannot load game data");
    for v in &d.units {
        println!("unit {v:?}");
    }
    for v in &d.weapons {
        println!("weapon {v:?}");
    }
    for v in &d.upgrades {
        println!("upgrade {v:?}");
    }
    for v in &d.techs {
        println!("tech {v:?}");
    }
    for v in &d.flingies {
        println!("flingy {v:?}");
    }
    for v in &d.sprites {
        println!("sprite {v:?}");
    }
    for v in &d.images {
        println!("image {v:?}");
    }
    for v in &d.orders {
        println!("order {v:?}");
    }
    for (i, image) in d.image_grp.iter().enumerate() {
        let grp = &d.grps[*image as usize];
        let frames: Vec<i32> = grp
            .frames
            .iter()
            .flat_map(|f| [f.offset.x, f.offset.y, f.size.x, f.size.y])
            .collect();
        println!(
            "grp {i} {} {} {} {frames:?}",
            grp.width,
            grp.height,
            grp.frames.len()
        );
    }
    for (i, lo) in d.image_lo.iter().enumerate() {
        for (slot, &file) in lo.iter().enumerate().take(6) {
            let points: Vec<i32> = d.lo_files[file as usize]
                .iter()
                .flatten()
                .flat_map(|p| [p.x, p.y])
                .collect();
            println!(
                "lo {i} {slot} {} {points:?}",
                d.lo_files[file as usize].len()
            );
        }
    }
    let mut ids: Vec<_> = d.iscript.scripts.iter().collect();
    ids.sort();
    for (id, anims) in ids {
        let present: Vec<i32> = anims.iter().map(|&a| (a != 0) as i32).collect();
        println!("script {id} {present:?}");
    }
    for t in 0..8 {
        println!("vf4 {t} {}", d.tilesets.vf4[t].len());
        let sum: u64 = d.tilesets.vf4[t].iter().flatten().map(|&v| v as u64).sum();
        println!("vf4sum {t} {sum}");
        println!("cv5 {t} {}", d.tilesets.cv5[t].len());
        let sum: u64 = d.tilesets.cv5[t]
            .iter()
            .map(|e| e.flags as u64 + e.mega_tile_index.iter().map(|&v| v as u64).sum::<u64>())
            .sum();
        println!("cv5sum {t} {sum}");
    }
    ExitCode::SUCCESS
}

/// Parses a replay and prints its frame count. The checksums inside the file prove the data decoded correctly.
/// Prints each command block of the given frames as `<frame> <hex bytes>`, the way the replay stores it.
fn replay_actions(path: &str, from: i32, to: i32) -> ExitCode {
    let data = std::fs::read(path).expect("cannot read replay");
    let r = bw_formats::replay::parse_replay(&data).expect("cannot parse replay");
    let a = &r.actions;
    let mut p = 0;
    while p + 5 <= a.len() {
        let frame = i32::from_le_bytes(a[p..p + 4].try_into().unwrap());
        let size = a[p + 4] as usize;
        let block = &a[p + 5..p + 5 + size];
        if frame > to {
            break;
        }
        if frame >= from {
            let hex: Vec<String> = block.iter().map(|b| format!("{b:02x}")).collect();
            println!("{frame} {}", hex.join(""));
        }
        p += 5 + size;
    }
    ExitCode::SUCCESS
}

/// Writes a copy of a classic replay whose actions come from a file in `replay-actions` format.
fn splice_replay(path: &str, actions_path: &str, out: &str) -> ExitCode {
    let data = std::fs::read(path).expect("cannot read replay");
    let info = bw_formats::replay::classic_replay_info(&data).expect("cannot read game info");
    let map = bw_formats::replay::parse_replay(&data)
        .expect("cannot parse replay")
        .map;
    let mut actions = Vec::new();
    for line in std::fs::read_to_string(actions_path)
        .expect("cannot read actions")
        .lines()
    {
        let (frame, hex) = line.split_once(' ').expect("bad line");
        let bytes: Vec<u8> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("bad hex"))
            .collect();
        assert!(bytes.len() <= 255, "a block holds at most 255 bytes");
        actions.extend_from_slice(&frame.parse::<i32>().expect("bad frame").to_le_bytes());
        actions.push(bytes.len() as u8);
        actions.extend_from_slice(&bytes);
    }
    std::fs::write(
        out,
        bw_formats::write::write_classic_replay(&info, &actions, &map),
    )
    .expect("cannot write replay");
    ExitCode::SUCCESS
}

/// Writes a replay again with bwroom's own writer, to check what the real game needs.
fn rewrite_replay(path: &str, out: &str) -> ExitCode {
    let data = std::fs::read(path).expect("cannot read replay");
    let r = bw_formats::replay::parse_replay(&data).expect("cannot parse replay");
    std::fs::write(out, bw_formats::write::write_replay(&r)).expect("cannot write replay");
    ExitCode::SUCCESS
}

/// Plays a replay to a frame and draws the whole map as a PNG. `vision` is a player bit mask; 0
/// shows everything.
fn render(dir: &str, replay_path: &str, frame: i32, vision: u8, out: &str, bars: bool) -> ExitCode {
    let (data, melee) = load_data(dir);
    let replay = bw_formats::replay::parse_replay(&std::fs::read(replay_path).unwrap()).unwrap();
    let mut sim = start_sim(std::rc::Rc::new(data), &replay, &melee);
    while sim.current_frame < frame && !sim.replay_is_done() {
        sim.replay_next_frame();
    }
    let files = bw_formats::game_data::DataFiles::open(dir).expect("cannot open archives");
    let gfx = bw_render::Graphics::load(&files, &sim).expect("cannot load graphics");
    let (width, height) = (sim.map_tile_width * 32, sim.map_tile_height * 32);
    let view = bw_render::View {
        x: 0,
        y: 0,
        width,
        height,
        vision,
    };
    let started = std::time::Instant::now();
    let mut indexed = vec![0; width * height];
    let overlay = bw_render::Overlay {
        all_health_bars: bars,
        ..Default::default()
    };
    bw_render::draw(&sim, &gfx, &view, &overlay, &mut indexed);
    eprintln!("drew {width}x{height} in {:?}", started.elapsed());
    let mut rgba = vec![0; width * height * 4];
    bw_render::to_rgba(&gfx, &indexed, &mut rgba);
    std::fs::write(out, png(width, height, &rgba)).expect("cannot write picture");
    ExitCode::SUCCESS
}

/// A minimal PNG: one zlib stream of RGBA rows, each with filter type 0.
fn png(width: usize, height: usize, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((width * 4 + 1) * height);
    for row in rgba.chunks(width * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let chunk = |out: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]| {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(tag);
        out.extend_from_slice(body);
        // The replay checksum skips the final inversion that PNG uses.
        let crc = !bw_formats::crc32(&out[start..]);
        out.extend_from_slice(&crc.to_be_bytes());
    };
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend_from_slice(&(width as u32).to_be_bytes());
    header.extend_from_slice(&(height as u32).to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(
        &mut out,
        b"IDAT",
        &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6),
    );
    chunk(&mut out, b"IEND", &[]);
    out
}

fn replay_info(path: &str) -> ExitCode {
    let data = std::fs::read(path).expect("cannot read replay");
    match bw_formats::replay::parse_replay(&data) {
        Ok(r) => {
            let map = bw_formats::chk::parse_map(&r.map);
            let map = match &map {
                Ok(m) => format!(
                    "map {}x{} version {} units {}",
                    m.tile_width,
                    m.tile_height,
                    m.version,
                    m.units.len()
                ),
                Err(e) => format!("map error: {e}"),
            };
            println!(
                "frames {} seed {} actions {} {map} game {:?}",
                r.frame_count,
                r.random_seed,
                r.actions.len(),
                r.version
            );
            if let Ok(info) = bw_formats::replay::classic_replay_info(&data) {
                let text = |b: &[u8]| {
                    String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap()).to_string()
                };
                let word = |at: usize| u16::from_le_bytes([info[at], info[at + 1]]);
                println!(
                    "game type {} subtype {} (template {} {})",
                    word(60),
                    word(62),
                    word(129),
                    word(131)
                );
                println!(
                    "recorded by {:?} game name {:?}",
                    text(&info[24..48]),
                    text(&info[72..96])
                );
            }
            println!("slot controllers {:?}", r.controllers);
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Loads a replay's map into a new simulation, ready for frame 0.
pub(crate) fn start_sim(
    data: std::rc::Rc<bw_types::rules::GameData>,
    replay: &bw_types::map::Replay,
    melee_triggers: &[bw_types::map::Trigger],
) -> bw_sim::state::Sim {
    let map = bw_formats::chk::parse_map(&replay.map).expect("cannot parse map");
    bw_sim::map_load::start_replay(data, replay, &map, melee_triggers).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1)
    })
}

/// Where the remastered tilesets are kept, inside the folder that holds the MPQ files.
const REMASTERED_TILESETS_DIR: &str = "remastered-tilesets";

fn load_data(dir: &str) -> (bw_types::rules::GameData, Vec<bw_types::map::Trigger>) {
    let files = bw_formats::game_data::DataFiles::open(dir).expect("cannot open archives");
    let data = bw_formats::game_data::load_game_data(&files).expect("cannot load game data");
    let melee = bw_formats::chk::parse_triggers(&data.melee_triggers).expect("bad melee triggers");
    (data, melee)
}

/// Remastered replays need the terrain data of the remastered game, copied by `export-tilesets`.
fn add_remastered_tilesets(data: &mut bw_types::rules::GameData, dir: &str) {
    let tilesets_dir = std::path::Path::new(dir).join(REMASTERED_TILESETS_DIR);
    data.remastered_tilesets = Some(
        bw_formats::game_data::load_remastered_tilesets(tilesets_dir)
            .expect("this replay needs the remastered tilesets: run bw-tools export-tilesets once"),
    );
}

fn export_tilesets(install_dir: &str, data_dir: &str) -> ExitCode {
    let out = std::path::Path::new(data_dir).join(REMASTERED_TILESETS_DIR);
    match bw_formats::game_data::export_remastered_tilesets(install_dir, &out) {
        Ok(()) => {
            println!("wrote the remastered tilesets to {}", out.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Plays a replay and writes one trace line per frame, in the same format as tools/reference/trace.cpp.
fn trace_replay(
    dir: &str,
    replay_path: &str,
    out_path: &str,
    dump: Option<(i32, &str)>,
) -> ExitCode {
    use std::io::Write;
    let (mut data, melee) = load_data(dir);
    let bytes = std::fs::read(replay_path).expect("cannot read replay");
    let replay = bw_formats::replay::parse_replay(&bytes).expect("cannot parse replay");
    if replay.version.format == bw_types::map::ReplayFormat::Remastered {
        add_remastered_tilesets(&mut data, dir);
    }
    let mut sim = start_sim(std::rc::Rc::new(data), &replay, &melee);
    let mut out =
        std::io::BufWriter::new(std::fs::File::create(out_path).expect("cannot create trace"));
    loop {
        let dump_path = dump.filter(|d| d.0 == sim.current_frame).map(|d| d.1);
        trace::write_frame(&sim, &mut out, dump_path);
        out.flush().unwrap();
        if sim.replay_is_done() {
            return ExitCode::SUCCESS;
        }
        sim.replay_next_frame();
    }
}

/// Writes the units and bullets of a range of frames, to compare with the real game's records.
fn write_records(dir: &str, replay_path: &str, out_path: &str, from: i32, to: i32) -> ExitCode {
    let (mut data, melee) = load_data(dir);
    let bytes = std::fs::read(replay_path).expect("cannot read replay");
    let replay = bw_formats::replay::parse_replay(&bytes).expect("cannot parse replay");
    if replay.version.format == bw_types::map::ReplayFormat::Remastered {
        add_remastered_tilesets(&mut data, dir);
    }
    let mut sim = start_sim(std::rc::Rc::new(data), &replay, &melee);
    let mut out =
        std::io::BufWriter::new(std::fs::File::create(out_path).expect("cannot create records"));
    while sim.current_frame <= to && !sim.replay_is_done() {
        if sim.current_frame >= from {
            trace::write_records(&sim, &mut out);
        }
        sim.replay_next_frame();
    }
    ExitCode::SUCCESS
}

/// Writes each change to the scores and kill counters, to compare with the real game's log.
fn write_stats(dir: &str, replay_path: &str, out_path: &str) -> ExitCode {
    let (mut data, melee) = load_data(dir);
    let bytes = std::fs::read(replay_path).expect("cannot read replay");
    let replay = bw_formats::replay::parse_replay(&bytes).expect("cannot parse replay");
    if replay.version.format == bw_types::map::ReplayFormat::Remastered {
        add_remastered_tilesets(&mut data, dir);
    }
    let mut sim = start_sim(std::rc::Rc::new(data), &replay, &melee);
    let mut out =
        std::io::BufWriter::new(std::fs::File::create(out_path).expect("cannot create stats"));
    let mut seen = std::collections::HashMap::new();
    while !sim.replay_is_done() {
        // The real game's log starts after its first frame has run.
        if sim.current_frame > 0 {
            trace::write_stats(&sim, &mut seen, &mut out);
        }
        sim.replay_next_frame();
    }
    ExitCode::SUCCESS
}

fn gen_scenarios(dir: &str, out_dir: &str) -> ExitCode {
    let (data, melee) = load_data(dir);
    let n = scenarios::generate(&std::rc::Rc::new(data), &melee, out_dir);
    println!("wrote {n} scenarios to {out_dir}");
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["compare", a, b] => compare(a, b),
        ["mpq-crc", mpq, list] => mpq_crc(mpq, list),
        ["mpq-list", mpq] => mpq_list(mpq),
        ["mpq-cat", mpq, name] => mpq_cat(mpq, name),
        ["data-dump", dir] => data_dump(dir),
        ["replay-info", path] => replay_info(path),
        ["splice-replay", path, actions, out] => splice_replay(path, actions, out),
        ["rewrite-replay", path, out] => rewrite_replay(path, out),
        ["render", dir, replay, frame, vision, out, rest @ ..] if rest.len() <= 1 => render(
            dir,
            replay,
            frame.parse().expect("bad frame"),
            vision.parse().expect("bad vision mask"),
            out,
            rest.first() == Some(&"bars"),
        ),
        ["replay-actions", path, from, to] => replay_actions(
            path,
            from.parse().expect("bad frame"),
            to.parse().expect("bad frame"),
        ),
        ["gen-scenarios", dir, out] => gen_scenarios(dir, out),
        ["export-tilesets", install_dir, dir] => export_tilesets(install_dir, dir),
        ["pack-preview", dir, out] => preview_pack::pack_preview(dir, out),
        ["trace", dir, replay, out] => trace_replay(dir, replay, out, None),
        ["trace", dir, replay, out, frame, dump] => trace_replay(
            dir,
            replay,
            out,
            Some((frame.parse().expect("bad frame"), dump)),
        ),
        ["records", dir, replay, out, from, to] => write_records(
            dir,
            replay,
            out,
            from.parse().expect("bad frame"),
            to.parse().expect("bad frame"),
        ),
        ["stats", dir, replay, out] => write_stats(dir, replay, out),
        _ => {
            eprintln!("usage: bw-tools compare <trace-a> <trace-b>");
            eprintln!("       bw-tools mpq-crc <mpq> <list-file>");
            eprintln!("       bw-tools mpq-list <mpq>");
            eprintln!("       bw-tools mpq-cat <mpq> <name>");
            eprintln!("       bw-tools data-dump <data-dir>");
            eprintln!("       bw-tools replay-info <replay>");
            eprintln!("       bw-tools replay-actions <replay> <from-frame> <to-frame>");
            eprintln!("       bw-tools splice-replay <replay> <actions-file> <out>");
            eprintln!("       bw-tools rewrite-replay <replay> <out>");
            eprintln!(
                "       bw-tools render <data-dir> <replay> <frame> <vision-mask> <out.png> [bars]"
            );
            eprintln!("       bw-tools gen-scenarios <data-dir> <out-dir>");
            eprintln!("       bw-tools export-tilesets <remastered-install-dir> <data-dir>");
            eprintln!("       bw-tools pack-preview <data-dir> <out.pack>");
            eprintln!("       bw-tools trace <data-dir> <replay> <out> [<dump-frame> <dump-file>]");
            eprintln!("       bw-tools records <data-dir> <replay> <out> <from-frame> <to-frame>");
            eprintln!("       bw-tools stats <data-dir> <replay> <out>");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The viewer seeks by copying the game state; a copy must play on exactly like the original.
    /// Needs the game data and a replay in ~/Downloads, and is skipped without them.
    #[test]
    fn a_copied_game_plays_on_the_same() {
        let dir = std::env::var("HOME").unwrap() + "/Downloads";
        let replay_path = dir.clone() + "/Styx_vs_Bana.rep";
        if !std::path::Path::new(&replay_path).exists() {
            eprintln!("skipped: no {replay_path}");
            return;
        }
        let (data, melee) = load_data(&dir);
        let replay =
            bw_formats::replay::parse_replay(&std::fs::read(&replay_path).unwrap()).unwrap();
        let mut sim = start_sim(std::rc::Rc::new(data), &replay, &melee);
        for _ in 0..5000 {
            sim.replay_next_frame();
        }
        let started = std::time::Instant::now();
        let mut copy = sim.clone();
        eprintln!("copying the game state took {:?}", started.elapsed());
        while !sim.replay_is_done() {
            sim.replay_next_frame();
            copy.replay_next_frame();
            let (mut a, mut b) = (Vec::new(), Vec::new());
            trace::write_frame(&sim, &mut a, None);
            trace::write_frame(&copy, &mut b, None);
            assert!(a == b, "the copy differs at frame {}", sim.current_frame);
        }
    }

    /// Random states from real StarCraft 1.16.1, a little after where each replay used to split:
    /// an "exactly" comparison, elapsed time in game seconds, location elevation flags, allied
    /// forces, waits, and a dead building retrying its creep.
    #[test]
    fn map_triggers_match_1_16() {
        let dir = std::env::var("HOME").unwrap() + "/Downloads";
        let replays = dir.clone() + "/original_replays/stardata_original_replays";
        let samples = [
            ("13/bwrep_v4ss7.rep", 20, 1635794479),
            ("9/bwrep_d9mzf.rep", 5100, 746165675),
            ("12/bwrep_mirfq.rep", 20, 2910530517),
            ("9/TL_PvT_TL565.rep", 30, 2507600405),
            ("0/bwrep_pjxvd.rep", 300, 3531650779),
            ("16/bwrep_nqqfq.rep", 25700, 1931232509),
        ];
        if !std::path::Path::new(&replays).exists() {
            eprintln!("skipped: no {replays}");
            return;
        }
        let (data, melee) = load_data(&dir);
        let data = std::rc::Rc::new(data);
        for (name, frame, random) in samples {
            let bytes = std::fs::read(format!("{replays}/{name}")).unwrap();
            let replay = bw_formats::replay::parse_replay(&bytes).unwrap();
            let mut sim = start_sim(data.clone(), &replay, &melee);
            while sim.current_frame < frame {
                sim.replay_next_frame();
            }
            assert_eq!(sim.lcg_rand_state, random, "{name} at frame {frame}");
        }
    }
}
