// Plays a replay and logs what the public BWAPI sees, so that two BWAPI builds can be compared.
// Writes one hash line per frame to STATE_DUMP_OUT, plus every field for frames in
// STATE_DUMP_FROM..=STATE_DUMP_TO.
#include "BWAPI/GameImpl.h"
#include "BWAPI/UnitImpl.h"
#include "BW/BWData.h"

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <sstream>
#include <vector>

using namespace BWAPI;

static uint64_t hash_text(uint64_t h, const std::string& s) {
  for (unsigned char c : s) h = (h ^ c) * 1099511628211ull;
  return h;
}

// BWAPI numbers units in the order of a set keyed by memory address, so those numbers differ between
// builds. The simulation's slot number identifies a unit instead; the IDs get a separate hash.
static int slot(Unit u) { return static_cast<UnitImpl*>(u)->getArrayIndex(); }
static int unit_id(Unit u) { return u ? slot(u) : -1; }

static std::string player_line(Player p) {
  std::ostringstream s;
  s << "P " << p->getID() << " name=" << p->getName() << " race=" << p->getRace().getName()
    << " type=" << p->getType().getName() << " force=" << (p->getForce() ? p->getForce()->getName() : "-")
    << " start=" << p->getStartLocation().x << "," << p->getStartLocation().y
    << " minerals=" << p->minerals() << " gas=" << p->gas() << " gathered=" << p->gatheredMinerals()
    << "," << p->gatheredGas() << " victorious=" << p->isVictorious() << " defeated=" << p->isDefeated()
    << " left=" << p->leftGame() << " color=" << p->getColor().getID();
  for (auto race : {Races::Zerg, Races::Terran, Races::Protoss})
    s << " supply=" << p->supplyUsed(race) << "/" << p->supplyTotal(race);
  s << " upgrades=";
  for (auto type : UpgradeTypes::allUpgradeTypes())
    s << p->getUpgradeLevel(type) << "/" << p->getMaxUpgradeLevel(type) << p->isUpgrading(type) << ",";
  s << " tech=";
  for (auto type : TechTypes::allTechTypes())
    s << p->hasResearched(type) << p->isResearching(type) << p->isResearchAvailable(type);
  s << " counts=";
  for (auto type : UnitTypes::allUnitTypes())
    s << p->allUnitCount(type) << "," << p->completedUnitCount(type) << "," << p->incompleteUnitCount(type) << ";";
  s << " scores=" << p->getUnitScore() << "," << p->getKillScore() << "," << p->getBuildingScore() << ","
    << p->getRazingScore() << " lost_killed=";
  for (auto type : UnitTypes::allUnitTypes())
    if (p->deadUnitCount(type) || p->killedUnitCount(type))
      s << type.getName() << ":" << p->deadUnitCount(type) << "/" << p->killedUnitCount(type) << ";";
  return s.str();
}

static std::string unit_line(Unit u) {
  std::ostringstream s;
  s << "U " << slot(u) << " type=" << u->getType().getID()
    << " player=" << u->getPlayer()->getID() << " exists=" << u->exists() << " pos=" << u->getPosition().x << ","
    << u->getPosition().y << " tile=" << u->getTilePosition().x << "," << u->getTilePosition().y
    << " angle=" << u->getAngle() << " velocity=" << u->getVelocityX() << "," << u->getVelocityY()
    << " hp=" << u->getHitPoints() << " shield=" << u->getShields() << " energy=" << u->getEnergy()
    << " resources=" << u->getResources() << " group=" << u->getResourceGroup() << " kills=" << u->getKillCount()
    << " acid=" << u->getAcidSporeCount() << " interceptors=" << u->getInterceptorCount()
    << " scarabs=" << u->getScarabCount() << " mines=" << u->getSpiderMineCount()
    << " ground_cd=" << u->getGroundWeaponCooldown() << " air_cd=" << u->getAirWeaponCooldown()
    << " spell_cd=" << u->getSpellCooldown() << " matrix=" << u->getDefenseMatrixPoints() << ","
    << u->getDefenseMatrixTimer() << " timers=" << u->getEnsnareTimer() << "," << u->getIrradiateTimer() << ","
    << u->getLockdownTimer() << "," << u->getMaelstromTimer() << "," << u->getOrderTimer() << ","
    << u->getPlagueTimer() << "," << u->getRemoveTimer() << "," << u->getStasisTimer() << "," << u->getStimTimer()
    << " build_type=" << u->getBuildType().getID() << " train=" << u->getTrainingQueue().size()
    << " tech=" << u->getTech().getID() << " upgrade=" << u->getUpgrade().getID()
    << " build_time=" << u->getRemainingBuildTime() << " train_time=" << u->getRemainingTrainTime()
    << " research_time=" << u->getRemainingResearchTime() << " upgrade_time=" << u->getRemainingUpgradeTime()
    << " build_unit=" << unit_id(u->getBuildUnit()) << " target=" << unit_id(u->getTarget())
    << " target_pos=" << u->getTargetPosition().x << "," << u->getTargetPosition().y
    << " order=" << u->getOrder().getID() << " order2=" << u->getSecondaryOrder().getID()
    << " order_target=" << unit_id(u->getOrderTarget()) << " order_pos=" << u->getOrderTargetPosition().x << ","
    << u->getOrderTargetPosition().y << " rally=" << u->getRallyPosition().x << "," << u->getRallyPosition().y
    << "," << unit_id(u->getRallyUnit()) << " addon=" << unit_id(u->getAddon()) << " nydus=" << unit_id(u->getNydusExit())
    << " powerup=" << unit_id(u->getPowerUp()) << " transport=" << unit_id(u->getTransport())
    << " loaded=" << u->getLoadedUnits().size() << " carrier=" << unit_id(u->getCarrier())
    << " interceptor_list=" << u->getInterceptors().size() << " hatchery=" << unit_id(u->getHatchery())
    << " larva=" << u->getLarva().size() << " flags=" << u->hasNuke() << u->isAccelerating() << u->isAttacking()
    << u->isAttackFrame() << u->isBeingConstructed() << u->isBeingGathered() << u->isBeingHealed() << u->isBlind()
    << u->isBraking() << u->isBurrowed() << u->isCarryingGas() << u->isCarryingMinerals() << u->isCloaked()
    << u->isCompleted() << u->isConstructing() << u->isDefenseMatrixed() << u->isDetected() << u->isEnsnared()
    << u->isFlying() << u->isFollowing() << u->isGatheringGas() << u->isGatheringMinerals() << u->isHallucination()
    << u->isHoldingPosition() << u->isIdle() << u->isInterruptible() << u->isInvincible() << u->isIrradiated()
    << u->isLifted() << u->isLoaded() << u->isLockedDown() << u->isMaelstrommed() << u->isMorphing() << u->isMoving()
    << u->isParasited() << u->isPatrolling() << u->isPlagued() << u->isRepairing() << u->isResearching()
    << u->isSelected() << u->isSieged() << u->isStartingAttack() << u->isStasised() << u->isStimmed() << u->isStuck()
    << u->isTraining() << u->isUnderAttack() << u->isUnderDarkSwarm() << u->isUnderDisruptionWeb()
    << u->isUnderStorm() << u->isPowered() << u->isUpgrading() << u->isVisible();
  return s.str();
}

static std::string bullet_line(Bullet b) {
  std::ostringstream s;
  s << "B " << b->getID() << " type=" << b->getType().getID() << " player=" << (b->getPlayer() ? b->getPlayer()->getID() : -1)
    << " source=" << unit_id(b->getSource()) << " pos=" << b->getPosition().x << "," << b->getPosition().y
    << " angle=" << b->getAngle() << " velocity=" << b->getVelocityX() << "," << b->getVelocityY()
    << " target=" << unit_id(b->getTarget()) << " target_pos=" << b->getTargetPosition().x << ","
    << b->getTargetPosition().y << " timer=" << b->getRemoveTimer() << " visible=" << b->isVisible();
  return s.str();
}

// Terrain and vision answers change rarely, so one line per frame is enough to catch a difference.
static std::string map_line() {
  uint64_t h = 14695981039346656037ull;
  auto add = [&h](int v) { h = (h ^ (uint64_t)(unsigned)v) * 1099511628211ull; };
  for (int y = 0; y < Broodwar->mapHeight(); ++y) {
    for (int x = 0; x < Broodwar->mapWidth(); ++x) {
      add(Broodwar->isBuildable(x, y));
      add(Broodwar->getGroundHeight(x, y));
      add(Broodwar->hasCreep(x, y));
      add(Broodwar->isVisible(x, y));
      add(Broodwar->isExplored(x, y));
      add(Broodwar->isWalkable(x * 4, y * 4));
    }
  }
  std::ostringstream s;
  s << "M " << h;
  return s.str();
}

static std::string static_lines() {
  std::ostringstream s;
  s << "S name=" << Broodwar->mapName() << " file=" << Broodwar->mapFileName() << " hash=" << Broodwar->mapHash()
    << " size=" << Broodwar->mapWidth() << "x" << Broodwar->mapHeight() << " replay=" << Broodwar->isReplay()
    << " type=" << Broodwar->getGameType().getName() << " end=" << Broodwar->getReplayFrameCount()
    << " regions=" << Broodwar->getAllRegions().size() << "\n";
  for (auto f : Broodwar->getForces()) s << "F " << f->getID() << " " << f->getName() << " " << f->getPlayers().size() << "\n";
  std::vector<Region> regions(Broodwar->getAllRegions().begin(), Broodwar->getAllRegions().end());
  std::sort(regions.begin(), regions.end(), [](Region a, Region b) { return a->getID() < b->getID(); });
  for (auto r : regions) {
    std::vector<int> neighbors;
    for (auto n : r->getNeighbors()) neighbors.push_back(n->getID());
    std::sort(neighbors.begin(), neighbors.end());
    s << "R " << r->getID() << " group=" << r->getRegionGroupID() << " center=" << r->getCenter().x << ","
      << r->getCenter().y << " priority=" << r->getDefensePriority() << " higher=" << r->isHigherGround()
      << " accessible=" << r->isAccessible() << " box=" << r->getBoundsLeft() << "," << r->getBoundsTop() << ","
      << r->getBoundsRight() << "," << r->getBoundsBottom() << " neighbors=";
    for (int n : neighbors) s << n << ",";
    s << "\n";
  }
  return s.str();
}

int main() {
  const char* out_path = std::getenv("STATE_DUMP_OUT");
  if (!out_path) {
    printf("set STATE_DUMP_OUT\n");
    return 1;
  }
  int from = std::getenv("STATE_DUMP_FROM") ? std::atoi(std::getenv("STATE_DUMP_FROM")) : -1;
  int to = std::getenv("STATE_DUMP_TO") ? std::atoi(std::getenv("STATE_DUMP_TO")) : -2;
  std::ofstream out(out_path);
  int result = 0;

  BW::sacrificeThreadForUI([&] {
    try {
      BW::GameOwner gameOwner;
      gameOwner.setPrintTextCallback([](const char*) {});
      BWAPI::BroodwarImpl_handle h(gameOwner.getGame());
      h->autoMenuManager.startGame();

      bool wrote_static = false;
      while (!h->bwgame.gameOver()) {
        h->update();
        if (!wrote_static) {
          out << static_lines();
          wrote_static = true;
        }
        int frame = Broodwar->getFrameCount();
        std::vector<Unit> units(Broodwar->getAllUnits().begin(), Broodwar->getAllUnits().end());
        std::sort(units.begin(), units.end(), [](Unit a, Unit b) { return slot(a) < slot(b); });
        std::vector<Bullet> bullets(Broodwar->getBullets().begin(), Broodwar->getBullets().end());
        std::sort(bullets.begin(), bullets.end(), [](Bullet a, Bullet b) { return a->getID() < b->getID(); });

        uint64_t digest = 14695981039346656037ull;
        bool full = frame >= from && frame <= to;
        auto add = [&](const std::string& line) {
          digest = hash_text(digest, line);
          if (full) out << frame << " " << line << "\n";
        };
        for (auto p : Broodwar->getPlayers()) add(player_line(p));
        for (auto u : units) add(unit_line(u));
        for (auto b : bullets) add(bullet_line(b));
        if (frame % 24 == 0) add(map_line());
        uint64_t ids = 14695981039346656037ull;
        for (auto u : units) ids = hash_text(ids, std::to_string(slot(u)) + "=" + std::to_string(u->getID()) + "," + std::to_string(u->getReplayID()) + ";");
        std::ostringstream lists;
        for (auto i = h->bwgame.UnitNodeList_VisibleUnit_begin(), e = h->bwgame.UnitNodeList_VisibleUnit_end(); i != e; ++i)
          lists << (*i).getIndex() << ":" << (*i).position().x << ":" << (*i).position().y << ",";
        lists << "|";
        for (auto i = h->bwgame.UnitNodeList_HiddenUnit_begin(), e = h->bwgame.UnitNodeList_HiddenUnit_end(); i != e; ++i)
          lists << (*i).getIndex() << ":" << (*i).position().x << ":" << (*i).position().y << ",";
        lists << "|";
        for (auto i = h->bwgame.UnitNodeList_ScannerSweep_begin(), e = h->bwgame.UnitNodeList_ScannerSweep_end(); i != e; ++i)
          lists << (*i).getIndex() << ",";
        lists << "|";
        for (auto i = h->bwgame.BulletNodeTable_begin(), e = h->bwgame.BulletNodeTable_end(); i != e; ++i)
          lists << (*i).getIndex() << ",";
        if (full) out << frame << " L " << lists.str() << "\n";
        out << "H " << frame << " " << digest << " units=" << units.size() << " bullets=" << bullets.size()
            << " lists=" << hash_text(14695981039346656037ull, lists.str()) << " ids=" << ids << "\n";

        h->bwgame.nextFrame();
      }
      h->update();
      h->onGameEnd();
      h->bwgame.leaveGame();
    } catch (const std::exception& e) {
      printf("Error: %s\n", e.what());
      result = 1;
    }
  });
  return result;
}
