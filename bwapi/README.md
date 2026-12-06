# BWAPI on bwroom

A modified copy of the [OpenBW fork of BWAPI](https://github.com/OpenBW/bwapi)
(BWAPI 4.4.0, upstream commit d2a68e5c). It runs bots on the bwroom
simulation instead of the original game.

Changes from upstream:

- `bwapi/OpenBWData/BW/BWData_bwroom.cpp` connects BWAPI to bwroom through
  `crates/bw-capi`. The CMake option `USE_BWROOM` (on by default) selects it.
- Client bots work, and a bot that stops responding loses the game.
- `StateDump` writes what BWAPI sees on each frame, for comparison with OpenBW.
- Kill, loss and score counts match the real game.
- Windows, installer, network and test projects are removed.

`work/play_game.py` plays one game between two bots. See the main
[README](../README.md) for how to build and run it.

This folder is under the GNU Lesser General Public License 3.0, see [LICENSE](LICENSE).
