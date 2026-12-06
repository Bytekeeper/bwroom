#!/bin/bash
# usage: run_dump.sh <build-dir> <replay> <out> [from to]
export OPENBW_MPQ_PATH="$(dirname "$(realpath "$0")")/mpq" BWAPI_CONFIG_AUTO_MENU__AUTO_MENU=SINGLE_PLAYER BWAPI_CONFIG_AUTO_MENU__MAP="$2" BWAPI_CONFIG_AUTO_MENU__GAME_TYPE=MELEE BWAPI_CONFIG_AI__AI=_NULL
export STATE_DUMP_OUT="$3" OPENBW_GAME_SPEED=0
[ -n "$4" ] && export STATE_DUMP_FROM="$4" STATE_DUMP_TO="$5"
exec "$1/bin/StateDump"
