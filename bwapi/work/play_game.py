#!/usr/bin/env python3
"""Plays one headless game between two bot modules on bwroom, and collects the result and replay.

A side is a bot `.so` (--module-a) or a client bot's command (--client-a). Without a second side
the game has one bot and empty opponents."""
import argparse
import json
import os
import re
import shlex
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROW_SIZE = 12
GAME_TABLE = Path("/dev/shm/bwapi_shared_memory_game_list")


def enter_private_shared_memory():
    """Clients pick any unconnected server from a table in /dev/shm, with a name fixed in every client
    library, so games on one machine would attach to each other's servers. A private /dev/shm keeps
    each game apart without changing any client, and disappears with the game even after a crash."""
    if os.environ.get("BWROOM_PRIVATE_SHM") != "1":
        env = dict(os.environ, BWROOM_PRIVATE_SHM="1")
        os.execvpe("unshare", ["unshare", "--user", "--map-root-user", "--mount", sys.executable, *sys.argv], env)
    subprocess.run(["mount", "-t", "tmpfs", "tmpfs", "/dev/shm"], check=True)


def table_rows():
    """Yields (offset, server pid, connected) for each used row of the game table."""
    if not GAME_TABLE.exists():
        return []
    data = GAME_TABLE.read_bytes()
    rows = []
    for offset in range(0, len(data) - ROW_SIZE + 1, ROW_SIZE):
        pid, connected = struct.unpack_from("<I?", data, offset)
        if pid:
            rows.append((offset, pid, connected))
    return rows


def wait_for_client(launcher, client, side, deadline):
    while time.monotonic() < deadline:
        if launcher.poll() is not None or client.poll() is not None:
            raise RuntimeError(f"side {side}: launcher or client stopped before they connected")
        if any(pid == launcher.pid and connected for _, pid, connected in table_rows()):
            return
        time.sleep(0.05)
    raise RuntimeError(f"side {side}: client did not connect in time")


def start_side(args, side, module, client, data, race, name, socket_path, output):
    workdir = output / side
    (workdir / "bwapi-data/read").mkdir(parents=True)
    (workdir / "bwapi-data/write").mkdir(parents=True)
    ai_dir = workdir / "bwapi-data/AI"
    if data:
        shutil.copytree(data, ai_dir)
    else:
        ai_dir.mkdir()
    build = args.build.resolve()
    env = dict(os.environ)
    env.update(
        LD_LIBRARY_PATH=str(build / "lib"),
        OPENBW_MPQ_PATH=str(args.mpq.resolve()),
        OPENBW_ENABLE_UI="0",
        BWAPI_CONFIG_CONFIG__SHARED_MEMORY="ON" if client else "OFF",
        BWAPI_CONFIG_AUTO_MENU__AUTO_MENU="LAN" if socket_path else "SINGLE_PLAYER",
        BWAPI_CONFIG_AUTO_MENU__MAP=str(args.map.resolve()),
        BWAPI_CONFIG_AUTO_MENU__RACE=race,
        BWAPI_CONFIG_AUTO_MENU__CHARACTER_NAME=name,
        BWAPI_CONFIG_AUTO_MENU__SAVE_REPLAY="replays/game.rep",
        BWAPI_UNIT_ID_LOG=str(workdir / "unit_ids.txt"),
    )
    if module:
        env["BWAPI_CONFIG_AI__AI"] = str(module.resolve())
    if socket_path:
        env.update(OPENBW_LAN_MODE="LOCAL", OPENBW_LOCAL_PATH=str(socket_path))
    if args.frame_limit:
        env["BWROOM_FRAME_LIMIT"] = str(args.frame_limit)
    if args.seed is not None:
        env["OPENBW_SEED"] = str(args.seed)
    log = (workdir / "launcher.log").open("w")
    process = subprocess.Popen(
        [str(build / "bin/BWAPILauncher")], cwd=workdir, env=env, stdout=log, stderr=subprocess.STDOUT
    )
    client_process = None
    if client:
        client_log = (workdir / "client.log").open("w")
        logs = [log, client_log]
        client_process = subprocess.Popen(
            shlex.split(client), cwd=workdir, stdout=client_log, stderr=subprocess.STDOUT,
            env=dict(os.environ, RSBWAPI_SERVER_PID=str(process.pid)),
        )
    else:
        logs = [log]
    return process, client_process, logs


def side_log(output, side):
    return (output / side / "launcher.log").read_text(errors="replace")


def side_result(output, side, process):
    workdir = output / side
    log = side_log(output, side)
    found = re.findall(r"BWROOM_RESULT frame=(\d+) random_state=(\d+) slot=(\d+)((?: victory\d=\d+)*)", log)
    replay = workdir / "replays/game.rep"
    result = {"exit": process.returncode, "replay": str(replay) if replay.is_file() else None}
    if found:
        frame, state, slot, victories = found[-1]
        victory = dict(re.findall(r"victory(\d)=(\d+)", victories))
        result.update(frame=int(frame), random_state=int(state), slot=int(slot),
                      victory=int(victory.get(slot, 0)))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build", type=Path, default=HERE.parents[1] / "target" / "bwapi")
    parser.add_argument("--mpq", type=Path, default=Path.home() / "Downloads")
    parser.add_argument("--map", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--module-a", type=Path)
    parser.add_argument("--client-a", help="command that runs a client bot")
    parser.add_argument("--module-data-a", type=Path)
    parser.add_argument("--race-a", default="RANDOM")
    parser.add_argument("--name-a", default="BotA")
    parser.add_argument("--module-b", type=Path)
    parser.add_argument("--client-b", help="command that runs a client bot")
    parser.add_argument("--module-data-b", type=Path)
    parser.add_argument("--race-b", default="RANDOM")
    parser.add_argument("--name-b", default="BotB")
    parser.add_argument("--frame-limit", type=int, default=0)
    parser.add_argument("--seed", type=int)
    parser.add_argument("--timeout", type=int, default=600)
    args = parser.parse_args()
    enter_private_shared_memory()
    if bool(args.module_a) == bool(args.client_a):
        parser.error("side a needs exactly one of --module-a and --client-a")
    if args.module_b and args.client_b:
        parser.error("side b takes only one of --module-b and --client-b")

    output = args.output.resolve()
    output.mkdir(parents=True)
    socket_dir = Path(tempfile.mkdtemp(prefix="bwroom-"))
    two_sides = args.module_b or args.client_b
    socket_path = socket_dir / "game.socket" if two_sides else None
    sides = [("a", args.module_a, args.client_a, args.module_data_a, args.race_a, args.name_a)]
    if two_sides:
        sides.append(("b", args.module_b, args.client_b, args.module_data_b, args.race_b, args.name_b))

    started = time.monotonic()
    running = {}
    clients = {}
    client_died = set()
    logs = []
    timed_out = False
    failure = None
    deadline = started + args.timeout
    try:
        for side, module, client, data, race, name in sides:
            process, client_process, side_logs = start_side(
                args, side, module, client, data, race, name, socket_path, output)
            running[side] = process
            logs += side_logs
            if client_process:
                clients[side] = client_process
                # A client takes the first free server, so the next server must wait for this one.
                wait_for_client(process, client_process, side, deadline)
            # The first side must be listening before the second looks for it.
            time.sleep(1)
        while time.monotonic() < deadline and any(p.poll() is None for p in running.values()):
            time.sleep(0.2)
            for side, process in clients.items():
                if process.poll() is not None and running[side].poll() is None:
                    client_died.add(side)
            # A survivor that dropped a hung player has finished, and the hung one never will.
            if any(p.poll() is not None and "BWROOM_HUNG" in side_log(output, side)
                   for side, p in running.items()):
                break
        timed_out = time.monotonic() >= deadline and any(p.poll() is None for p in running.values())
    except RuntimeError as e:
        failure = str(e)
    finally:
        everything = list(running.values()) + list(clients.values())
        for process in everything:
            if process.poll() is None:
                process.terminate()
        for process in everything:
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
        for log in logs:
            log.close()
        shutil.rmtree(socket_dir, ignore_errors=True)

    results = {side: side_result(output, side, process) for side, process in running.items()}
    for side, process in clients.items():
        results[side]["client_exit"] = process.returncode
    for side in results:
        other_side_log = [side_log(output, other) for other in results if other != side]
        if any("BWROOM_HUNG" in log for log in other_side_log):
            results[side]["outcome"] = "hung"
        elif results[side]["exit"] not in (0, -15):
            results[side]["outcome"] = "crashed"
        elif side in client_died:
            results[side]["outcome"] = "client_died"
    wins = [side for side, r in results.items() if r.get("victory", 0) >= 3]
    match = {
        "seconds": round(time.monotonic() - started, 1),
        "timed_out": timed_out,
        "winner": wins[0] if len(wins) == 1 else None,
        "sides": results,
    }
    if failure:
        match["failure"] = failure
    (output / "match.json").write_text(json.dumps(match, indent=1))
    print(json.dumps(match, indent=1))


if __name__ == "__main__":
    main()
