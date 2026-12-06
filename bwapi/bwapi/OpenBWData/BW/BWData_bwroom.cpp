// BWData on the Rust simulation, through crates/bw-capi of bwroom. A bwgame::unit_t* here holds a
// unit's slot number plus one and is never dereferenced, so the rest of BWAPI needs no change.
#include "BWData.h"

#include <bw_capi.h>

#include <csignal>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <stdexcept>
#include <string>
#include <unordered_map>

namespace BW {

static const uint32_t NO_ID = UINT32_MAX;

static bwgame::unit_t* unit_ptr(uint32_t id) {
  return id == NO_ID ? nullptr : (bwgame::unit_t*)((uintptr_t)id + 1);
}
static uint32_t unit_id(const bwgame::unit_t* u) {
  // openbw crashes on these calls too; a wrapped number would hide the mistake instead.
  if (!u) {
    fprintf(stderr, "BWAPI on bwroom: asked about a unit that does not exist\n");
    fflush(stderr);
    std::abort();
  }
  return (uint32_t)((uintptr_t)u - 1);
}
static bwgame::bullet_t* bullet_ptr(uint32_t id) {
  return id == NO_ID ? nullptr : (bwgame::bullet_t*)((uintptr_t)id + 1);
}
static uint32_t bullet_id(const bwgame::bullet_t* b) {
  return (uint32_t)((uintptr_t)b - 1);
}

[[noreturn]] static void not_ported(const char* what) {
  fprintf(stderr, "BWAPI on bwroom: %s is not ported yet\n", what);
  fflush(stderr);
  std::abort();
}

struct openbwapi_impl {
  BwGame* game = nullptr;

  bool is_replay = false;
  bool left_game = false;
  bool game_type_melee = false;
  bool ui_enabled = false;
  bool ui_created = false;
  u32 replay_vision = 0;
  std::array<int, 7> game_speeds_frame_times{{167, 111, 83, 67, 56, 48, 42}};
  int game_speed = 6;
  std::string map_filename;
  std::string set_map_filename;
  std::string character_name;
  std::array<int, 12> map_player_races{};
  std::array<int, 12> map_player_controllers{};
  std::unordered_map<std::string, std::string> override_env_var;
  std::function<void(const char*)> print_text_callback;
  std::function<void(uint8_t*, size_t)> on_draw;

  ~openbwapi_impl() { bw_game_free(game); }

  std::string env(const std::string& name, const std::string& def) {
    auto i = override_env_var.find(name);
    if (i != override_env_var.end()) return i->second;
    const char* s = std::getenv(name.c_str());
    return s ? s : def;
  }
};

struct GameOwner_impl {
  openbwapi_impl impl;
};

void sacrificeThreadForUI(std::function<void()> f) {
  f();
}

GameOwner::GameOwner() {
  impl = std::make_unique<GameOwner_impl>();
}
GameOwner::~GameOwner() {}

Game GameOwner::getGame() {
  return {&impl->impl};
}

void GameOwner::setPrintTextCallback(std::function<void(const char*)> func) {
  impl->impl.print_text_callback = func;
}

struct snapshot_impl {};

Snapshot::Snapshot() {}
Snapshot::Snapshot(Snapshot&& n) {
  impl = std::move(n.impl);
}
Snapshot::~Snapshot() {}
Snapshot& Snapshot::operator=(Snapshot&& n) {
  impl = std::move(n.impl);
  return *this;
}

void Game::overrideEnvVar(std::string var, std::string value) {
  impl->override_env_var[std::move(var)] = std::move(value);
}

// A replay has no local player, as in openbw.
int Game::g_LocalHumanID() const { return impl->is_replay || !impl->game ? -1 : bw_live_local_slot(impl->game); }

Player Game::getPlayer(int n) const { return {n, impl}; }
int Game::gameType() const { return bw_game_type(impl->game); }
int Game::Latency() const { return 0; }
int Game::ReplayHead_frameCount() const { return impl->is_replay ? bw_replay_end_frame(impl->game) : 0; }
int Game::MouseX() const { return 0; }
int Game::MouseY() const { return 0; }
int Game::ScreenX() const { return 0; }
int Game::ScreenY() const { return 0; }
int Game::screenWidth() const { return 0; }
int Game::screenHeight() const { return 0; }
void Game::setScreenPosition(int, int) {}
int Game::NetMode() const { return 0; }
bool Game::isGamePaused() const { return false; }
bool Game::InReplay() const { return impl->is_replay; }
int Game::getInstanceNumber() const { return 0; }

bool Game::getScenarioChk(std::vector<char>& data) const {
  size_t size = 0;
  const uint8_t* chk = impl->game ? bw_scenario_chk(impl->game, &size) : nullptr;
  data.assign((const char*)chk, (const char*)chk + size);
  return !data.empty();
}

bool Game::gameOver() const { return impl->left_game || (!impl->is_replay && bw_live_local_finished(impl->game)); }

void Game::printText(const char* str) const {
  if (impl->print_text_callback) impl->print_text_callback(str);
}

void Game::nextFrame() {
  if (impl->ui_enabled) impl->ui_created = true;
  if (!impl->is_replay) bw_live_next_frame(impl->game);
  else if (bw_replay_is_done(impl->game)) impl->left_game = true;
  else bw_replay_next_frame(impl->game);
}

void Game::setGUI(bool enabled) {
  impl->ui_enabled = enabled;
  if (!enabled) impl->ui_created = false;
}

void Game::enableCheats() const { bw_enable_cheats(impl->game); }
void Game::saveReplay(const std::string& filename) {
  if (!impl->is_replay) bw_live_save_replay(impl->game, filename.c_str());
}
std::tuple<int, int, void*> Game::GameScreenBuffer() { return std::make_tuple(0, 0, nullptr); }
void Game::setOnDraw(std::function<void(uint8_t*, size_t)> onDraw) { impl->on_draw = onDraw; }
std::tuple<int, int, uint32_t*> Game::drawGameScreen(int, int, int, int) { not_ported("drawing the game screen"); }

// Replays ignore commands, as in openbw.
void Game::QueueCommand(const void* buf, size_t size) {
  if (!impl->is_replay) bw_live_queue(impl->game, (const uint8_t*)buf, size);
}

// The runner reads this line for the result of the game.
static void print_result(openbwapi_impl* impl) {
  int slot = bw_live_local_slot(impl->game);
  printf("BWROOM_RESULT frame=%d random_state=%u slot=%d", bw_current_frame(impl->game), bw_random_state(impl->game), slot);
  for (int i = 0; i != 8; ++i) printf(" victory%d=%d", i, bw_player_victory_state(impl->game, i));
  printf("\n");
  fflush(stdout);
}

void Game::leaveGame() {
  if (impl->left_game) return;
  impl->left_game = true;
  if (!impl->is_replay && impl->game) {
    print_result(impl);
    bw_live_leave(impl->game);
  }
}
bool Game::gameClosed() const { return false; }

u32 Game::ReplayVision() const { return impl->ui_created ? impl->replay_vision : 255; }
void Game::setReplayVision(u32 vision) {
  if (impl->ui_created) impl->replay_vision = vision;
}

void Game::setGameSpeedModifiers(int n, int value) { impl->game_speeds_frame_times.at(n) = value; }
void Game::setAltSpeedModifiers(int, int) {}
void Game::setFrameSkip(int) {}
int Game::getLatencyFrames() const { return impl->is_replay || !impl->game ? 0 : bw_live_latency(impl->game); }
int Game::GameSpeed() const { return impl->game_speed; }
int Game::gameSpeedModifiers(int speed) const { return impl->game_speeds_frame_times.at(speed); }
int Game::lastTurnFrame() const { return bw_current_frame(impl->game); }

bool Game::setMapFileName(const std::string& filename) {
  impl->set_map_filename = filename;
  return true;
}

int Game::elapsedTime() const { return bw_current_frame(impl->game); }
int Game::countdownTimer() const { throw std::runtime_error("countdownTimer?"); }
void Game::setReplayRevealAll(bool) { throw std::runtime_error("setReplayRevealAll"); }
u32 Game::ReplayHead_gameSeed_randSeed() const { throw std::runtime_error("ReplayHead_gameSeed_randSeed"); }

int Game::mapTileSize_x() const { return bw_map_tile_width(impl->game); }
int Game::mapTileSize_y() const { return bw_map_tile_height(impl->game); }
const char* Game::mapFileName() const { return impl->map_filename.c_str(); }
const char* Game::mapTitle() const { return bw_map_title(impl->game); }

static const uint32_t TILE_HAS_CREEP = 0x40 << 16;
static const uint32_t TILE_UNBUILDABLE = 0x80 << 16;
static const uint32_t TILE_VERY_HIGH = 0x100 << 16;
static const uint32_t TILE_MIDDLE = 0x200 << 16;
static const uint32_t TILE_HIGH = 0x400 << 16;
static const uint32_t TILE_OCCUPIED = 0x800 << 16;
static const uint32_t TILE_TEMPORARY_CREEP = 0x4000 << 16;

activeTile Game::getActiveTile(int tile_x, int tile_y) const {
  uint32_t tile = bw_tile(impl->game, tile_x, tile_y);
  activeTile r;
  r.bVisibilityFlags = tile & 0xff;
  r.bExploredFlags = (tile >> 8) & 0xff;
  r.bTemporaryCreep = tile & TILE_TEMPORARY_CREEP;
  r.bCurrentlyOccupied = tile & TILE_OCCUPIED;
  r.bHasCreep = tile & TILE_HAS_CREEP;
  return r;
}

bool Game::buildable(int tile_x, int tile_y) const { return !(bw_tile(impl->game, tile_x, tile_y) & TILE_UNBUILDABLE); }
bool Game::walkable(int walk_x, int walk_y) const { return bw_is_walkable(impl->game, walk_x, walk_y); }
bool Game::hasCreep(int tile_x, int tile_y) const { return bw_tile_has_creep(impl->game, tile_x, tile_y); }
bool Game::isOccupied(int tile_x, int tile_y) const { return bw_tile(impl->game, tile_x, tile_y) & TILE_OCCUPIED; }

int Game::groundHeight(int tile_x, int tile_y) const {
  uint32_t tile = bw_tile(impl->game, tile_x, tile_y);
  int r = 0;
  if (tile & TILE_VERY_HIGH) r += 1;
  if (tile & TILE_MIDDLE) r += 2;
  if (tile & TILE_HIGH) r += 4;
  return r;
}

u8 Game::bVisibilityFlags(int tile_x, int tile_y) const { return bw_tile(impl->game, tile_x, tile_y) & 0xff; }
u8 Game::bExploredFlags(int tile_x, int tile_y) const { return (bw_tile(impl->game, tile_x, tile_y) >> 8) & 0xff; }

// BWAPI builds its tables before any game exists, and openbw's are empty then too.
Unit Game::getUnit(size_t index) const {
  if (!impl->game) return {nullptr, impl};
  return {unit_ptr(bw_get_unit(impl->game, index)), impl};
}
Bullet Game::getBullet(size_t index) const {
  if (!impl->game) return {nullptr, impl};
  return {bullet_ptr(bw_get_bullet(impl->game, index)), impl};
}

bool Game::triggersCanAllowGameplayForPlayer(int player) const {
  return bw_triggers_can_allow_gameplay(impl->game, player);
}

std::array<int, 12> Game::bRaceInfo() const { return impl->map_player_races; }
std::array<int, 12> Game::bOwnerInfo() const { return impl->map_player_controllers; }
const char* Game::forceNames(size_t n) const { return bw_force_name(impl->game, n); }

static UnitIterator unit_iterator(openbwapi_impl* impl, uint32_t id) {
  UnitIterator r;
  r.obj.as<uintptr_t>() = (uintptr_t)unit_ptr(id);
  r.impl = impl;
  return r;
}
static BulletIterator bullet_iterator(openbwapi_impl* impl, uint32_t id) {
  BulletIterator r;
  r.obj.as<uintptr_t>() = (uintptr_t)bullet_ptr(id);
  r.impl = impl;
  return r;
}

BulletIterator Game::BulletNodeTable_begin() const { return bullet_iterator(impl, bw_first_bullet(impl->game)); }
BulletIterator Game::BulletNodeTable_end() const { return bullet_iterator(impl, NO_ID); }
UnitIterator Game::UnitNodeList_VisibleUnit_begin() const { return unit_iterator(impl, bw_first_visible_unit(impl->game)); }
UnitIterator Game::UnitNodeList_VisibleUnit_end() const { return unit_iterator(impl, NO_ID); }
UnitIterator Game::UnitNodeList_HiddenUnit_begin() const { return unit_iterator(impl, bw_first_hidden_unit(impl->game)); }
UnitIterator Game::UnitNodeList_HiddenUnit_end() const { return unit_iterator(impl, NO_ID); }
UnitIterator Game::UnitNodeList_ScannerSweep_begin() const { return unit_iterator(impl, bw_first_scanner_sweep(impl->game)); }
UnitIterator Game::UnitNodeList_ScannerSweep_end() const { return unit_iterator(impl, NO_ID); }

void Game::setCharacterName(const std::string& name) { impl->character_name = name; }
void Game::setGameTypeMelee() { impl->game_type_melee = true; }
void Game::setGameTypeUseMapSettings() { impl->game_type_melee = false; }

static bool is_replay_file(const std::string& filename) {
  size_t dot = filename.rfind('.');
  std::string ext = dot == std::string::npos ? "" : filename.substr(dot + 1);
  for (auto& v : ext) v |= 0x20;
  return ext == "rep";
}

static void reset_for_new_game(openbwapi_impl* impl) {
  impl->left_game = false;
  bw_game_free(impl->game);
  impl->game = nullptr;
  impl->map_player_races = {};
  impl->map_player_controllers = {};
  impl->map_filename = impl->set_map_filename;
}

// BWAPI's lobby code runs until it has started the game, as it does on openbw.
static void run_lobby(openbwapi_impl* impl, const char* peer_socket, const std::function<void()>& setup_function) {
  const std::string& filename = impl->set_map_filename;
  impl->game = bw_live_create(impl->env("OPENBW_MPQ_PATH", ".").c_str(), filename.c_str(), impl->game_type_melee,
                              impl->character_name.c_str(), peer_socket);
  if (!impl->game) throw std::runtime_error("cannot start a game on " + filename);
  impl->is_replay = false;
  while (!bw_live_started(impl->game)) setup_function();
}

void Game::createSinglePlayerGame(std::function<void()> setup_function) {
  reset_for_new_game(impl);
  const std::string& filename = impl->set_map_filename;
  if (!is_replay_file(filename)) {
    run_lobby(impl, nullptr, setup_function);
    return;
  }
  impl->game = bw_game_load_replay(impl->env("OPENBW_MPQ_PATH", ".").c_str(), filename.c_str());
  if (!impl->game) throw std::runtime_error("cannot load replay " + filename);
  impl->is_replay = true;
  impl->game_type_melee = bw_game_type(impl->game) == 2;
}

void Game::createMultiPlayerGame(std::function<void()> setup_function) {
  if (is_replay_file(impl->set_map_filename)) not_ported("watching a replay together");
  reset_for_new_game(impl);
  std::string lan_mode = impl->env("OPENBW_LAN_MODE", "LOCAL");
  for (auto& v : lan_mode) v &= ~0x20;
  std::string path = impl->env("OPENBW_LOCAL_PATH", "");
  if (lan_mode != "LOCAL" || path.empty())
    throw std::runtime_error("bwroom games between processes need OPENBW_LAN_MODE=LOCAL and OPENBW_LOCAL_PATH");
  // The other process leaving must reach the game as an event, not end this process.
  signal(SIGPIPE, SIG_IGN);
  run_lobby(impl, path.c_str(), setup_function);
}

void Game::startGame() { bw_live_start(impl->game); }
void Game::switchToSlot(int) { not_ported("switching player slot"); }
int Game::connectedPlayerCount() { return bw_live_connected_players(impl->game); }

struct finder_entry {
  uint32_t u;
  int32_t value;
};

UnitFinderIterator Game::UnitOrderingX() const { return {(void*)bw_unit_finder_x(impl->game)}; }
UnitFinderIterator Game::UnitOrderingY() const { return {(void*)bw_unit_finder_y(impl->game)}; }
size_t Game::UnitOrderingCount() const { return bw_unit_finder_count(impl->game); }

size_t Game::regionCount() const { return bw_region_count(impl->game); }
Region Game::getRegion(size_t index) const { return {index, impl}; }
Region Game::getRegionAt(int x, int y) const {
  size_t index = bw_region_at(impl->game, x, y);
  if (index == (size_t)-1) return {};
  return {index, impl};
}

Unit Game::createUnit(int, int, int, int) { not_ported("creating a unit"); }
void Game::killUnit(Unit) { not_ported("killing a unit"); }
void Game::removeUnit(Unit) { not_ported("removing a unit"); }
Snapshot Game::saveSnapshot() { not_ported("saving a snapshot"); }
void Game::loadSnapshot(const Snapshot&) { not_ported("loading a snapshot"); }
void Game::setRandomSeed(uint32_t value) { bw_set_random_seed(impl->game, value); }
void Game::disableTriggers() { bw_disable_triggers(impl->game); }
void Game::sendCustomAction(const void*, size_t) { not_ported("sending a custom action"); }
void Game::setCustomActionCallback(std::function<void(int, const char*, size_t)>) {}

int Player::playerColorIndex() const {
  // BWAPI asks while building its tables, before a game exists; openbw's blank state says colour 0.
  switch (impl->game ? bw_player_color(impl->game, owner) : 0) {
  case 0: return 111;
  case 1: return 165;
  case 2: return 159;
  case 3: return 164;
  case 4: return 156;
  case 5: return 19;
  case 6: return 255;
  case 7: return 135;
  case 8: return 117;
  default: return 0;
  }
}

const char* Player::szName() const { return bw_player_name(impl->game, owner); }
int Player::nRace() const { return bw_player_race(impl->game, owner); }
int Player::pickedRace() const { return bw_player_picked_race(impl->game, owner); }
int Player::nType() const { return bw_player_controller(impl->game, owner); }
int Player::nTeam() const { return bw_player_force(impl->game, owner); }
int Player::playerAlliances(int n) const { return bw_player_alliance(impl->game, owner, n); }
Position Player::startPosition() const {
  BwPoint p = bw_player_start(impl->game, owner);
  return {(s16)p.x, (s16)p.y};
}
int Player::PlayerVictory() const { return bw_player_victory_state(impl->game, owner); }
int Player::currentUpgradeLevel(int n) const { return bw_player_upgrade_level(impl->game, owner, n); }
int Player::maxUpgradeLevel(int n) const { return bw_player_max_upgrade_level(impl->game, owner, n); }
bool Player::techResearched(int n) const { return bw_player_has_researched(impl->game, owner, n); }
bool Player::techAvailable(int n) const { return bw_player_tech_available(impl->game, owner, n); }
bool Player::upgradeInProgress(int n) const { return bw_player_is_upgrading(impl->game, owner, n); }
bool Player::techResearchInProgress(int n) const { return bw_player_is_researching(impl->game, owner, n); }
bool Player::unitAvailability(int n) const { return bw_player_unit_allowed(impl->game, owner, n); }
int Player::minerals() const { return bw_player_minerals(impl->game, owner); }
int Player::gas() const { return bw_player_gas(impl->game, owner); }
int Player::cumulativeMinerals() const { return bw_player_total_minerals(impl->game, owner); }
int Player::cumulativeGas() const { return bw_player_total_gas(impl->game, owner); }
int Player::suppliesAvailable(int n) const { return bw_player_supply_available(impl->game, owner, n); }
// The real game kept every race's limit at 400 in every replay checked.
int Player::suppliesMax(int) const { return 400; }
int Player::suppliesUsed(int n) const { return bw_player_supply_used(impl->game, owner, n); }
int Player::unitCountsDead(int n) const { return bw_player_unit_deaths(impl->game, owner, n); }
int Player::unitCountsKilled(int n) const { return bw_player_unit_kills(impl->game, owner, n); }
int Player::unitCountsAll(int n) const { return bw_player_unit_count(impl->game, owner, n); }
int Player::allUnitsLost() const { return bw_player_units_lost(impl->game, owner); }
int Player::allBuildingsLost() const { return bw_player_buildings_lost(impl->game, owner); }
int Player::allFactoriesLost() const { return bw_player_factories_lost(impl->game, owner); }
int Player::allUnitsKilled() const { return bw_player_units_killed(impl->game, owner); }
int Player::allBuildingsRazed() const { return bw_player_buildings_razed(impl->game, owner); }
int Player::allFactoriesRazed() const { return bw_player_factories_razed(impl->game, owner); }
int Player::allUnitScore() const { return bw_player_unit_score(impl->game, owner); }
int Player::allKillScore() const { return bw_player_kill_score(impl->game, owner); }
int Player::allBuildingScore() const { return bw_player_building_score(impl->game, owner); }
int Player::allRazingScore() const { return bw_player_razing_score(impl->game, owner); }
// Only map triggers change it, and the real game kept it at 0 in every replay checked.
int Player::customScore() const { return 0; }
u32 Player::playerVision() const { return (u32)bw_player_vision(impl->game, owner); }
int Player::downloadStatus() const { return 100; }

void Player::setRace(int race) { bw_live_set_race(impl->game, owner, race); }
void Player::closeSlot() { bw_live_close_slot(impl->game, owner); }
void Player::openSlot() { bw_live_open_slot(impl->game, owner); }
void Player::setUpgradeLevel(int, int) { not_ported("setting an upgrade level"); }
void Player::setResearched(int, bool) { not_ported("setting a researched tech"); }
void Player::setMinerals(int) { not_ported("setting minerals"); }
void Player::setGas(int) { not_ported("setting gas"); }

Unit::operator bool() const { return u != nullptr; }
size_t Unit::getIndex() const { return unit_id(u); }
u16 Unit::getUnitID() const { return bw_unit_id_raw(impl->game, unit_id(u)); }

#define UNIT_INT(type, method, c_function) \
  type Unit::method() const { return (type)c_function(impl->game, unit_id(u)); }
#define UNIT_REF(method, c_function) \
  Unit Unit::method() const { return {unit_ptr(c_function(impl->game, unit_id(u))), impl}; }

Position Unit::position() const { return {(s16)bw_unit_x(impl->game, unit_id(u)), (s16)bw_unit_y(impl->game, unit_id(u))}; }
UNIT_INT(bool, hasSprite, bw_unit_has_sprite)
UNIT_INT(int, visibilityFlags, bw_unit_visibility_flags)
UNIT_INT(int, unitType, bw_unit_type)
bool Unit::statusFlag(int flag) const { return bw_unit_status_flag(impl->game, unit_id(u), flag); }
UNIT_INT(u32, visibilityStatus, bw_unit_detected_flags)
bool Unit::movementFlag(int flag) const { return bw_unit_movement_flag(impl->game, unit_id(u), flag); }
UNIT_INT(int, orderID, bw_unit_order)
UNIT_INT(int, groundWeaponCooldown, bw_unit_ground_cooldown)
UNIT_INT(int, airWeaponCooldown, bw_unit_air_cooldown)
UNIT_INT(int, playerID, bw_unit_owner)
size_t Unit::buildQueueSlot() const { return 0; }
int Unit::buildQueue(size_t index) const { return bw_unit_queue_at(impl->game, unit_id(u), index); }
// Stock BWAPI misnames this: the real game sets the byte while the fighter is outside, and BWAPI's
// own use of it expects that.
UNIT_INT(bool, fighter_inHanger, bw_unit_fighter_is_outside)
UNIT_REF(fighter_parent, bw_unit_fighter_parent)
UNIT_REF(connectedUnit, bw_unit_connected)
UNIT_INT(int, hitPoints, bw_unit_hp)
UNIT_INT(int, resourceCount, bw_unit_resource_count)
UNIT_INT(u8, currentDirection1, bw_unit_heading)
UNIT_INT(int, current_speed_x, bw_unit_velocity_x)
UNIT_INT(int, current_speed_y, bw_unit_velocity_y)
UNIT_REF(subUnit, bw_unit_subunit)
UNIT_INT(int, mainOrderTimer, bw_unit_main_order_timer)
UNIT_INT(int, spellCooldown, bw_unit_spell_cooldown)
UNIT_INT(bool, hasSprite_pImagePrimary, bw_unit_has_main_image)
UNIT_INT(int, sprite_pImagePrimary_anim, bw_unit_main_image_animation)
UNIT_REF(orderTarget_pUnit, bw_unit_order_target_unit)
UNIT_INT(int, sprite_pImagePrimary_frameSet, bw_unit_main_image_frame_base)
UNIT_INT(int, shieldPoints, bw_unit_shield)
UNIT_INT(int, energy, bw_unit_energy)
UNIT_INT(int, killCount, bw_unit_kill_count)
UNIT_INT(int, acidSporeCount, bw_unit_acid_spores)
UNIT_INT(int, defenseMatrixDamage, bw_unit_matrix_hp)
UNIT_INT(int, defenseMatrixTimer, bw_unit_matrix_timer)
UNIT_INT(int, ensnareTimer, bw_unit_ensnare_timer)
UNIT_INT(int, irradiateTimer, bw_unit_irradiate_timer)
UNIT_INT(int, lockdownTimer, bw_unit_lockdown_timer)
UNIT_INT(int, maelstromTimer, bw_unit_maelstrom_timer)
UNIT_INT(int, plagueTimer, bw_unit_plague_timer)
UNIT_INT(int, removeTimer, bw_unit_remove_timer)
UNIT_INT(int, stasisTimer, bw_unit_stasis_timer)
UNIT_INT(int, stimTimer, bw_unit_stim_timer)
UNIT_INT(int, secondaryOrderID, bw_unit_secondary_order)
UNIT_REF(currentBuildUnit, bw_unit_current_build_unit)
UNIT_REF(moveTarget_pUnit, bw_unit_move_target_unit)
Position Unit::moveTarget() const {
  BwPoint p = bw_unit_move_target(impl->game, unit_id(u));
  return {(s16)p.x, (s16)p.y};
}
Position Unit::orderTarget() const {
  BwPoint p = bw_unit_order_target(impl->game, unit_id(u));
  return {(s16)p.x, (s16)p.y};
}
UNIT_REF(building_addon, bw_unit_addon)
UNIT_REF(nydus_exit, bw_unit_nydus_exit)
UNIT_REF(worker_pPowerup, bw_unit_powerup)
UNIT_INT(int, gatherQueueCount, bw_unit_gather_queue_count)
UNIT_REF(nextGatherer, bw_unit_next_gatherer)
UNIT_INT(int, isBlind, bw_unit_blinded_by)
UNIT_INT(int, resourceType, bw_unit_carrying_flags)
UNIT_INT(int, parasiteFlags, bw_unit_parasite_flags)
UNIT_INT(int, stormTimer, bw_unit_storm_timer)
UNIT_INT(int, movementState, bw_unit_movement_state)
UNIT_INT(int, carrier_inHangerCount, bw_unit_inside_count)
UNIT_INT(int, carrier_outHangerCount, bw_unit_outside_count)
UNIT_INT(int, vulture_spiderMineCount, bw_unit_spider_mines)
UNIT_INT(int, remainingBuildTime, bw_unit_remaining_build_time)
UNIT_INT(bool, silo_bReady, bw_unit_silo_ready)
UNIT_INT(int, building_larvaTimer, bw_unit_larva_timer)
UNIT_INT(int, orderQueueTimer, bw_unit_order_process_timer)
UNIT_INT(int, building_techType, bw_unit_researching)
UNIT_INT(int, building_upgradeResearchTime, bw_unit_research_time)
UNIT_INT(int, building_upgradeType, bw_unit_upgrading)
Position Unit::rally_position() const {
  BwPoint p = bw_unit_rally(impl->game, unit_id(u));
  return {(s16)p.x, (s16)p.y};
}
UNIT_REF(rally_unit, bw_unit_rally_unit)
UNIT_INT(int, orderState, bw_unit_order_state)

void Unit::setHitPoints(int) { not_ported("setting hit points"); }
void Unit::setShields(int) { not_ported("setting shields"); }
void Unit::setEnergy(int) { not_ported("setting energy"); }

Bullet::operator bool() const { return b != nullptr; }
size_t Bullet::getIndex() const { return bullet_id(b); }
bool Bullet::hasSprite() const { return bw_bullet_has_sprite(impl->game, bullet_id(b)); }
Position Bullet::spritePosition() const {
  BwPoint p = bw_bullet_sprite_position(impl->game, bullet_id(b));
  return {(s16)p.x, (s16)p.y};
}
Position Bullet::position() const { return {(s16)bw_bullet_x(impl->game, bullet_id(b)), (s16)bw_bullet_y(impl->game, bullet_id(b))}; }
Unit Bullet::sourceUnit() const { return {unit_ptr(bw_bullet_owner_unit(impl->game, bullet_id(b))), impl}; }
Unit Bullet::attackTargetUnit() const { return {unit_ptr(bw_bullet_target_unit(impl->game, bullet_id(b))), impl}; }
int Bullet::type() const { return bw_bullet_flingy_type(impl->game, bullet_id(b)); }
int Bullet::currentDirection() const { return bw_bullet_direction(impl->game, bullet_id(b)); }
int Bullet::current_speed_x() const { return bw_bullet_velocity_x(impl->game, bullet_id(b)); }
int Bullet::current_speed_y() const { return bw_bullet_velocity_y(impl->game, bullet_id(b)); }
Position Bullet::targetPosition() const { return {(s16)bw_bullet_waypoint_x(impl->game, bullet_id(b)), (s16)bw_bullet_waypoint_y(impl->game, bullet_id(b))}; }
int Bullet::time_remaining() const { return bw_bullet_remaining_time(impl->game, bullet_id(b)); }

using entry_ptr = finder_entry*;

UnitFinderIterator::value_type UnitFinderIterator::operator*() const { return {ptr}; }
UnitFinderIterator& UnitFinderIterator::operator++() { ptr = (entry_ptr)ptr + 1; return *this; }
bool UnitFinderIterator::operator==(It n) const { return ptr == n.ptr; }
bool UnitFinderIterator::operator!=(It n) const { return ptr != n.ptr; }
UnitFinderIterator::pointer UnitFinderIterator::operator->() const { return {ptr}; }
UnitFinderIterator::It UnitFinderIterator::operator++(int) { auto r = *this; ++*this; return r; }
UnitFinderIterator::It& UnitFinderIterator::operator--() { ptr = (entry_ptr)ptr - 1; return *this; }
UnitFinderIterator::It UnitFinderIterator::operator--(int) { auto r = *this; --*this; return r; }
UnitFinderIterator::It& UnitFinderIterator::operator+=(difference_type n) { ptr = (entry_ptr)ptr + n; return *this; }
UnitFinderIterator::It UnitFinderIterator::operator+(difference_type n) const { return {(entry_ptr)ptr + n}; }
UnitFinderIterator::It& UnitFinderIterator::operator-=(difference_type n) { ptr = (entry_ptr)ptr - n; return *this; }
UnitFinderIterator::It UnitFinderIterator::operator-(difference_type n) const { return {(entry_ptr)ptr - n}; }
UnitFinderIterator::difference_type UnitFinderIterator::operator-(It n) const { return (entry_ptr)ptr - (entry_ptr)n.ptr; }
UnitFinderIterator::value_type UnitFinderIterator::operator[](difference_type n) const { return {(entry_ptr)ptr + n}; }
bool UnitFinderIterator::operator<(It n) const { return (entry_ptr)ptr < (entry_ptr)n.ptr; }
bool UnitFinderIterator::operator>(It n) const { return (entry_ptr)ptr > (entry_ptr)n.ptr; }
bool UnitFinderIterator::operator<=(It n) const { return (entry_ptr)ptr <= (entry_ptr)n.ptr; }
bool UnitFinderIterator::operator>=(It n) const { return (entry_ptr)ptr >= (entry_ptr)n.ptr; }

int UnitFinderEntry::unitIndex() const { return ((finder_entry*)ptr)->u + 1; }
int UnitFinderEntry::searchValue() const { return ((finder_entry*)ptr)->value; }

Region::operator bool() const { return index != (size_t)-1; }
size_t Region::getIndex() const { return index; }
size_t Region::groupIndex() const { return bw_region_group(impl->game, index); }
Position Region::getCenter() const {
  BwPoint p = bw_region_center(impl->game, index);
  return {(s16)p.x, (s16)p.y};
}
int Region::accessabilityFlags() const { return bw_region_flags(impl->game, index); }
int Region::rgnBox_left() const { return bw_region_area(impl->game, index).left; }
int Region::rgnBox_right() const { return bw_region_area(impl->game, index).right; }
int Region::rgnBox_top() const { return bw_region_area(impl->game, index).top; }
int Region::rgnBox_bottom() const { return bw_region_area(impl->game, index).bottom; }
size_t Region::neighborCount() const {
  return bw_region_walkable_neighbor_count(impl->game, index) + bw_region_non_walkable_neighbor_count(impl->game, index);
}

Region Region::getNeighbor(size_t n) const {
  size_t walkable = bw_region_walkable_neighbor_count(impl->game, index);
  if (n < walkable) return {bw_region_walkable_neighbor(impl->game, index, n), impl};
  size_t rest = n - walkable;
  if (rest < (size_t)bw_region_non_walkable_neighbor_count(impl->game, index))
    return {bw_region_non_walkable_neighbor(impl->game, index, rest), impl};
  return {};
}

template<typename T>
DefaultIterator<T>::DefaultIterator() { obj.template construct<uintptr_t>(); }
template<typename T>
DefaultIterator<T>::~DefaultIterator() {}

template<>
Unit DefaultIterator<Unit>::operator*() const { return {(bwgame::unit_t*)obj.as<uintptr_t>(), impl}; }
template<>
Bullet DefaultIterator<Bullet>::operator*() const { return {(bwgame::bullet_t*)obj.as<uintptr_t>(), impl}; }

template<>
DefaultIterator<Unit>& DefaultIterator<Unit>::operator++() {
  obj.as<uintptr_t>() = (uintptr_t)unit_ptr(bw_next_unit(impl->game, unit_id((bwgame::unit_t*)obj.as<uintptr_t>())));
  return *this;
}
template<>
DefaultIterator<Bullet>& DefaultIterator<Bullet>::operator++() {
  obj.as<uintptr_t>() = (uintptr_t)bullet_ptr(bw_next_bullet(impl->game, bullet_id((bwgame::bullet_t*)obj.as<uintptr_t>())));
  return *this;
}

template<typename T>
bool DefaultIterator<T>::operator==(const DefaultIterator<T>& n) const {
  return obj.template as<uintptr_t>() == n.obj.template as<uintptr_t>();
}
template<typename T>
bool DefaultIterator<T>::operator!=(const DefaultIterator<T>& n) const {
  return obj.template as<uintptr_t>() != n.obj.template as<uintptr_t>();
}
template<typename T>
typename DefaultIterator<T>::pointer DefaultIterator<T>::operator->() const { return {**this}; }
template<typename T>
typename DefaultIterator<T>::It DefaultIterator<T>::operator++(int) {
  auto r = *this;
  ++*this;
  return r;
}

template struct DefaultIterator<Unit>;
template struct DefaultIterator<Bullet>;

}
