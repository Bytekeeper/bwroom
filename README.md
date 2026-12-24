# bwroom

A reimplementation of the StarCraft: Brood War game engine in Rust, based on
[OpenBW](https://github.com/OpenBW/openbw).

**[Open the replay viewer](https://www.bytekeeper.org/bwroom/)** in your browser.
Your game files and replays stay in your browser; nothing is uploaded.

The goal is a game state that matches the real game on every frame, so that
replays play out exactly as they did and bots can play full games without
the original game. Where OpenBW differs from the original game (1.16.1 or
Remastered), the original game is the reference.

This repository contains no game data. You need your own copy of StarCraft. Only
the released replay preview embeds the rule tables, terrain data, and unit names and
icons it needs.

## What works

- Classic (1.16.1) and Remastered replays, including custom maps with triggers.
- Headless bot games through BWAPI 4.4.0, with module bots (`.so`) and client bots.
  bwroom writes replays of these games, and the real game can play them.
- A replay viewer that runs in the browser.

Not supported:

- The game's built-in computer player. Replays with a computer player are rejected.
- Some rare trigger conditions and actions in custom maps.

## Crates

| Crate | Purpose |
|---|---|
| `bw-types` | Shared types: unit and order IDs, fixed-point numbers, map positions |
| `bw-formats` | Reads and writes the game's files: MPQ and CASC archives, `.dat` tables, maps, replays |
| `bw-sim` | The game simulation |
| `bw-render` | Draws the game: terrain, sprites, minimap |
| `bw-viewer` | The browser replay viewer |
| `bw-preview` | Minimap time-lapse of a replay, for embedding in other pages |
| `bw-capi` | C interface to the simulation, used by BWAPI |
| `bw-tools` | Command-line tools: play, trace, compare and render replays |

## Game data

The simulation needs `StarDat.mpq`, `BrooDat.mpq` and `patch_rt.mpq` from
StarCraft 1.16.1 in one folder. Remastered replays also need the Remastered
tilesets. Copy them once from a Remastered install:

```
cargo run --release -p bw-tools -- export-tilesets <remastered-install> <data-dir>
```

## Usage

Build everything:

```
cargo build --release
```

Play a replay and write the game state of every frame:

```
target/release/bw-tools trace <data-dir> <replay> <out>
```

Draw one frame of a replay as a picture:

```
target/release/bw-tools render <data-dir> <replay> <frame> <vision-mask> <out.png>
```

Run `target/release/bw-tools` without arguments for all commands.

### Replay viewer

The viewer is online (link at the top). To build it yourself, you need [trunk](https://trunkrs.dev/) and the `wasm32-unknown-unknown` target:

```
cd crates/bw-viewer
trunk serve --release
```

Open the page and give it the three classic archives or your Remastered install
folder, then a replay. Remastered replays need the install folder. The viewer
also builds as a desktop program with `cargo run --release -p bw-viewer`.

### Replay preview

`bw-preview` plays a classic replay as a minimap time-lapse in a canvas of any page:

```
import { playPreview } from "./preview/preview.js";
const stop = playPreview(canvas, replayUrl, { speed: 60, onStart, onUnits, onTime });
```

It draws only the minimap. The page gets the rest through these functions and shows it
as it likes: names and colours (`onStart`), supply, workers and the main army units with
their icons (`onUnits`), and the game time (`onTime`). `preview.js` describes them, and
`crates/bw-preview/web/index.html` is an example.

Unpack `bw-preview.zip` from the [releases](https://github.com/Bytekeeper/bwroom/releases)
into your site; keep its files in one folder. The server that holds the replay must
allow requests from that page. To build it yourself,
make the data it embeds from the classic archives, then run the build script:

```
cargo run --release -p bw-tools -- pack-preview <data-dir> crates/bw-preview/preview.pack
crates/bw-preview/build.sh
```

Serve `crates/bw-preview/dist` with any web server; its page plays a replay you pick.

### Bot games

`bwapi/` holds a BWAPI 4.4.0 that runs on bwroom instead of the original game.
Build it with CMake; this also builds `bw-capi`:

```
cmake -S bwapi -B target/bwapi -DCMAKE_BUILD_TYPE=Release
cmake --build target/bwapi -j
```

Play one game between two bots:

```
bwapi/work/play_game.py --map <map> --output <dir> \
    --module-a <bot-a.so> --race-a Zerg \
    --client-b "<command that starts bot b>" --race-b Terran
```

The output folder gets the result and the replay. See `--help` for all options.

## Checking against the reference

`tools/reference/build.sh` builds small C++ tools on OpenBW's headers. With
them, `tools/compare_all.sh` plays a folder of replays in OpenBW and in bwroom,
and reports the first frame where the game states differ.

## License

bwroom has no license yet. It is based on OpenBW, which has no license, and
will get one if OpenBW does. The `bwapi/` folder is a modified copy of BWAPI
and is under the LGPL-3.0, see [bwapi/LICENSE](bwapi/LICENSE).

StarCraft and Brood War are trademarks of Blizzard Entertainment. This project
is not affiliated with Blizzard.
