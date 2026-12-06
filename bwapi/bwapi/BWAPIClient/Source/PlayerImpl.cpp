#include <stdexcept>
#include <BWAPI.h>
#include <BWAPI/Client/GameImpl.h>
#include <BWAPI/Client/ForceImpl.h>
#include <BWAPI/Client/PlayerImpl.h>
#include <BWAPI/Client/UnitImpl.h>

namespace BWAPI
{
  void PlayerImpl::setRace(Race) { throw std::runtime_error("setRace is not available to client bots"); }
  void PlayerImpl::closeSlot() { throw std::runtime_error("closeSlot is not available to client bots"); }
  void PlayerImpl::openSlot() { throw std::runtime_error("openSlot is not available to client bots"); }
  void PlayerImpl::setUpgradeLevel(UpgradeType, int) { throw std::runtime_error("setUpgradeLevel is not available to client bots"); }
  void PlayerImpl::setResearched(TechType, bool) { throw std::runtime_error("setResearched is not available to client bots"); }
  void PlayerImpl::setMinerals(int) { throw std::runtime_error("setMinerals is not available to client bots"); }
  void PlayerImpl::setGas(int) { throw std::runtime_error("setGas is not available to client bots"); }
  PlayerImpl::PlayerImpl(int _id)
    : id(_id)
    , self( &(BWAPI::BWAPIClient.data->players[_id]) )
  {
    clear();
  }
  void PlayerImpl::clear()
  {
    units.clear();
  }
  std::string PlayerImpl::getName() const
  {
    return std::string(self->name);
  }
  Race PlayerImpl::getRace() const
  {
    return Race(self->race);
  }
  PlayerType PlayerImpl::getType() const
  {
    return PlayerType(self->type);
  }
  Force PlayerImpl::getForce() const
  {
    return Broodwar->getForce(self->force);
  }
  bool PlayerImpl::isAlly(const Player player) const
  {
    if ( !player )
      return false;
    return self->isAlly[player->getID()];
  }
  bool PlayerImpl::isEnemy(const Player player) const
  {
    if ( !player )
      return false;
    return self->isEnemy[player->getID()];
  }
  bool PlayerImpl::isNeutral() const
  {
    return self->isNeutral;
  }
  TilePosition PlayerImpl::getStartLocation() const
  {
    return TilePosition(self->startLocationX,self->startLocationY);
  }
  bool PlayerImpl::isVictorious() const
  {
    return self->isVictorious;
  }
  bool PlayerImpl::isDefeated() const
  {
    return self->isDefeated;
  }
}
