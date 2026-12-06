use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;

impl Sim {
    pub(crate) fn unit_can_upgrade(&self, u: UnitId, upgrade: UpgradeTypeId) -> bool {
        if !self.u_completed(u) {
            return false;
        }
        if self.u_hallucination(u) {
            return false;
        }
        if self.unit_is_disabled(u) {
            return false;
        }
        let owner = self.units[u].owner;
        let ut = self.units[u].unit_type;
        if self.player_upgrade_level(owner, upgrade)
            >= self.player_max_upgrade_level(self.units[u].owner, upgrade)
        {
            return false;
        }
        if self.player_is_upgrading(owner, upgrade) {
            return false;
        }
        match upgrade {
            UpgradeTypeId::TerranInfantryArmor => {
                if !self.unit_is(ut, UnitTypeId::TerranEngineeringBay) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::TerranInfantryArmor) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::TerranScienceFacility) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::TerranVehiclePlating => {
                if !self.unit_is(ut, UnitTypeId::TerranArmory) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::TerranVehiclePlating) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::TerranScienceFacility) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::TerranShipPlating => {
                if !self.unit_is(ut, UnitTypeId::TerranArmory) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::TerranShipPlating) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::TerranScienceFacility) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::ZergCarapace => {
                if !self.unit_is(ut, UnitTypeId::ZergEvolutionChamber) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                match self.player_upgrade_level(owner, UpgradeTypeId::ZergCarapace) {
                    1 => {
                        if !self.player_has_completed_unit(owner, UnitTypeId::ZergLair)
                            && !self.player_has_unit(owner, UnitTypeId::ZergHive)
                        {
                            return false;
                        }
                    }
                    2 => {
                        if !self.player_has_completed_unit(owner, UnitTypeId::ZergHive) {
                            return false;
                        }
                    }
                    _ => {}
                }
                return true;
            }
            UpgradeTypeId::ZergFlyerCarapace => {
                if !self.unit_is(ut, UnitTypeId::ZergSpire)
                    && !self.unit_is(ut, UnitTypeId::ZergGreaterSpire)
                {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                match self.player_upgrade_level(owner, UpgradeTypeId::ZergFlyerCarapace) {
                    1 => {
                        if !self.player_has_completed_unit(owner, UnitTypeId::ZergLair)
                            && !self.player_has_unit(owner, UnitTypeId::ZergHive)
                        {
                            return false;
                        }
                    }
                    2 => {
                        if !self.player_has_completed_unit(owner, UnitTypeId::ZergHive) {
                            return false;
                        }
                    }
                    _ => {}
                }
                return true;
            }
            UpgradeTypeId::ProtossGroundArmor => {
                if !self.unit_is(ut, UnitTypeId::ProtossForge) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::ProtossGroundArmor) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::ProtossTemplarArchives) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::ProtossAirArmor => {
                if !self.unit_is(ut, UnitTypeId::ProtossCyberneticsCore) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::ProtossAirArmor) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::ProtossFleetBeacon) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::TerranInfantryWeapons => {
                if !self.unit_is(ut, UnitTypeId::TerranEngineeringBay) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::TerranInfantryWeapons) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::TerranScienceFacility) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::TerranVehicleWeapons => {
                if !self.unit_is(ut, UnitTypeId::TerranArmory) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::TerranVehicleWeapons) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::TerranScienceFacility) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::TerranShipWeapons => {
                if !self.unit_is(ut, UnitTypeId::TerranArmory) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::TerranShipWeapons) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::TerranScienceFacility) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::ZergMeleeAttacks => {
                if !self.unit_is(ut, UnitTypeId::ZergEvolutionChamber) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                match self.player_upgrade_level(owner, UpgradeTypeId::ZergMeleeAttacks) {
                    1 => {
                        if !self.player_has_completed_unit(owner, UnitTypeId::ZergLair)
                            && !self.player_has_unit(owner, UnitTypeId::ZergHive)
                        {
                            return false;
                        }
                    }
                    2 => {
                        if !self.player_has_completed_unit(owner, UnitTypeId::ZergHive) {
                            return false;
                        }
                    }
                    _ => {}
                }
                return true;
            }
            UpgradeTypeId::ZergMissileAttacks => {
                if !self.unit_is(ut, UnitTypeId::ZergEvolutionChamber) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                match self.player_upgrade_level(owner, UpgradeTypeId::ZergMissileAttacks) {
                    1 => {
                        if !self.player_has_completed_unit(owner, UnitTypeId::ZergLair)
                            && !self.player_has_unit(owner, UnitTypeId::ZergHive)
                        {
                            return false;
                        }
                    }
                    2 => {
                        if !self.player_has_completed_unit(owner, UnitTypeId::ZergHive) {
                            return false;
                        }
                    }
                    _ => {}
                }
                return true;
            }
            UpgradeTypeId::ZergFlyerAttacks => {
                if !self.unit_is(ut, UnitTypeId::ZergSpire)
                    && !self.unit_is(ut, UnitTypeId::ZergGreaterSpire)
                {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                match self.player_upgrade_level(owner, UpgradeTypeId::ZergFlyerAttacks) {
                    1 => {
                        if !self.player_has_completed_unit(owner, UnitTypeId::ZergLair)
                            && !self.player_has_unit(owner, UnitTypeId::ZergHive)
                        {
                            return false;
                        }
                    }
                    2 => {
                        if !self.player_has_completed_unit(owner, UnitTypeId::ZergHive) {
                            return false;
                        }
                    }
                    _ => {}
                }
                return true;
            }
            UpgradeTypeId::ProtossGroundWeapons => {
                if !self.unit_is(ut, UnitTypeId::ProtossForge) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::ProtossGroundWeapons) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::ProtossTemplarArchives) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::ProtossAirWeapons => {
                if !self.unit_is(ut, UnitTypeId::ProtossCyberneticsCore) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::ProtossAirWeapons) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::ProtossFleetBeacon) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::ProtossPlasmaShields => {
                if !self.unit_is(ut, UnitTypeId::ProtossForge) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if self.player_upgrade_level(owner, UpgradeTypeId::ProtossPlasmaShields) != 0 {
                    if !self.player_has_completed_unit(owner, UnitTypeId::ProtossCyberneticsCore) {
                        return false;
                    }
                }
                return true;
            }
            UpgradeTypeId::U238Shells => {
                if !self.unit_is(ut, UnitTypeId::TerranAcademy) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::IonThrusters => {
                if !self.unit_is(ut, UnitTypeId::TerranMachineShop) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::TitanReactor => {
                if !self.unit_is(ut, UnitTypeId::TerranScienceFacility) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::OcularImplants => {
                if !self.unit_is(ut, UnitTypeId::TerranCovertOps) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::MoebiusReactor => {
                if !self.unit_is(ut, UnitTypeId::TerranCovertOps) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::ApolloReactor => {
                if !self.unit_is(ut, UnitTypeId::TerranControlTower) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::ColossusReactor => {
                if !self.unit_is(ut, UnitTypeId::TerranPhysicsLab) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::VentralSacs => {
                if !self.unit_is(ut, UnitTypeId::ZergLair)
                    && !self.unit_is(ut, UnitTypeId::ZergHive)
                {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::Antennae => {
                if !self.unit_is(ut, UnitTypeId::ZergLair)
                    && !self.unit_is(ut, UnitTypeId::ZergHive)
                {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::PneumatizedCarapace => {
                if !self.unit_is(ut, UnitTypeId::ZergLair)
                    && !self.unit_is(ut, UnitTypeId::ZergHive)
                {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::MetabolicBoost => {
                if !self.unit_is(ut, UnitTypeId::ZergSpawningPool) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::AdrenalGlands => {
                if !self.unit_is(ut, UnitTypeId::ZergSpawningPool) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergHive) {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::MuscularAugments => {
                if !self.unit_is(ut, UnitTypeId::ZergHydraliskDen) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::GroovedSpines => {
                if !self.unit_is(ut, UnitTypeId::ZergHydraliskDen) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::GameteMeiosis => {
                if !self.unit_is(ut, UnitTypeId::ZergQueensNest) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::MetasynapticNode => {
                if !self.unit_is(ut, UnitTypeId::ZergDefilerMound) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::SingularityCharge => {
                if !self.unit_is(ut, UnitTypeId::ProtossCyberneticsCore) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::LegEnhancements => {
                if !self.unit_is(ut, UnitTypeId::ProtossCitadelofAdun) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::ScarabDamage => {
                if !self.unit_is(ut, UnitTypeId::ProtossRoboticsSupportBay) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::ReaverCapacity => {
                if !self.unit_is(ut, UnitTypeId::ProtossRoboticsSupportBay) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::GraviticDrive => {
                if !self.unit_is(ut, UnitTypeId::ProtossRoboticsSupportBay) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::SensorArray => {
                if !self.unit_is(ut, UnitTypeId::ProtossObservatory) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::GraviticBoosters => {
                if !self.unit_is(ut, UnitTypeId::ProtossObservatory) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::KhaydarinAmulet => {
                if !self.unit_is(ut, UnitTypeId::ProtossTemplarArchives) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::ApialSensors => {
                if !self.unit_is(ut, UnitTypeId::ProtossFleetBeacon) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::GraviticThrusters => {
                if !self.unit_is(ut, UnitTypeId::ProtossFleetBeacon) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::CarrierCapacity => {
                if !self.unit_is(ut, UnitTypeId::ProtossFleetBeacon) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::KhaydarinCore => {
                if !self.unit_is(ut, UnitTypeId::ProtossArbiterTribunal) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::ArgusJewel => {
                if !self.unit_is(ut, UnitTypeId::ProtossFleetBeacon) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::CaduceusReactor => {
                if !self.unit_is(ut, UnitTypeId::TerranAcademy) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::ArgusTalisman => {
                if !self.unit_is(ut, UnitTypeId::ProtossTemplarArchives) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::ChitinousPlating => {
                if !self.unit_is(ut, UnitTypeId::ZergUltraliskCavern) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::AnabolicSynthesis => {
                if !self.unit_is(ut, UnitTypeId::ZergUltraliskCavern) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UpgradeTypeId::CharonBoosters => {
                if !self.unit_is(ut, UnitTypeId::TerranMachineShop) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranArmory) {
                    return false;
                }
                return true;
            }
            _ => {
                return false;
            }
        }
    }

    pub(crate) fn unit_can_use_tech_for_owner(
        &self,
        u: UnitId,
        tech: TechTypeId,
        owner: i32,
    ) -> bool {
        if self.units[u].owner != owner {
            return false;
        }
        self.unit_can_use_tech(u, tech)
    }

    pub(crate) fn unit_can_use_tech(&self, u: UnitId, tech: TechTypeId) -> bool {
        if !self.u_completed(u) {
            return false;
        }
        if self.u_hallucination(u) {
            return false;
        }
        if self.unit_is_disabled(u) {
            return false;
        }
        let owner = self.units[u].owner;
        let ut = self.units[u].unit_type;
        if !self.player_tech_available(owner, tech) {
            return false;
        }
        match tech {
            TechTypeId::StimPacks => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::StimPacks) {
                    return false;
                }
                if !self.unit_is_marine(ut) && !self.unit_is_firebat(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::Lockdown => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::Lockdown) {
                    return false;
                }
                if !self.unit_is_ghost(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::SpiderMines => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::SpiderMines)
                {
                    return false;
                }
                if self.unit_spider_mine_count(u) == 0 {
                    return false;
                }
                if !self.unit_is_vulture(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::ScannerSweep => {
                if !self.unit_is(ut, UnitTypeId::TerranComsatStation) {
                    return false;
                }
                return true;
            }
            TechTypeId::TankSiegeMode => {
                if !self.ut_hero(ut)
                    && !self.player_has_researched(owner, TechTypeId::TankSiegeMode)
                {
                    return false;
                }
                if !self.unit_is_tank(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::EMPShockwave => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::EMPShockwave)
                {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::TerranScienceVessel)
                    && !self.unit_is(ut, UnitTypeId::HeroMagellan)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::DefensiveMatrix => {
                if !self.unit_is(ut, UnitTypeId::TerranScienceVessel)
                    && !self.unit_is(ut, UnitTypeId::HeroMagellan)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Irradiate => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::Irradiate) {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::TerranScienceVessel)
                    && !self.unit_is(ut, UnitTypeId::HeroMagellan)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::YamatoGun => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::YamatoGun) {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::TerranBattlecruiser)
                    && !self.unit_is(ut, UnitTypeId::HeroHyperion)
                    && !self.unit_is(ut, UnitTypeId::HeroNoradII)
                    && !self.unit_is(ut, UnitTypeId::HeroGerardDuGalle)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::CloakingField => {
                if !self.ut_hero(ut)
                    && !self.player_has_researched(owner, TechTypeId::CloakingField)
                {
                    return false;
                }
                if !self.unit_is_wraith(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::PersonnelCloaking => {
                if !self.ut_hero(ut)
                    && !self.player_has_researched(owner, TechTypeId::PersonnelCloaking)
                {
                    return false;
                }
                if !self.unit_is_ghost(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::Restoration => {
                if !self.player_has_researched(owner, TechTypeId::Restoration) {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::TerranMedic) {
                    return false;
                }
                return true;
            }
            TechTypeId::Healing => {
                if !self.unit_is(ut, UnitTypeId::TerranMedic) {
                    return false;
                }
                return true;
            }
            TechTypeId::Burrowing => {
                if !self.ut_hero(ut)
                    && !self.unit_is(ut, UnitTypeId::ZergLurker)
                    && !self.player_has_researched(owner, TechTypeId::Burrowing)
                {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::ZergLurker)
                    && !self.unit_is(ut, UnitTypeId::ZergDrone)
                    && !self.unit_is(ut, UnitTypeId::ZergInfestedTerran)
                    && !self.unit_is(ut, UnitTypeId::ZergDefiler)
                    && !self.unit_is(ut, UnitTypeId::ZergZergling)
                    && !self.unit_is(ut, UnitTypeId::ZergHydralisk)
                    && !self.unit_is(ut, UnitTypeId::HeroUncleanOne)
                    && !self.unit_is(ut, UnitTypeId::HeroDevouringOne)
                    && !self.unit_is(ut, UnitTypeId::HeroHunterKiller)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Infestation => {
                if !self.unit_is_queen(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::SpawnBroodlings => {
                if !self.ut_hero(ut)
                    && !self.player_has_researched(owner, TechTypeId::SpawnBroodlings)
                {
                    return false;
                }
                if !self.unit_is_queen(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::Parasite => {
                if !self.unit_is_queen(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::DarkSwarm => {
                if !self.unit_is_defiler(ut) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::Plague => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::Plague) {
                    return false;
                }
                if !self.unit_is_defiler(ut) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::Consume => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::Consume) {
                    return false;
                }
                if !self.unit_is_defiler(ut)
                    && !self.unit_is(ut, UnitTypeId::HeroInfestedDuran)
                    && !self.unit_is(ut, UnitTypeId::HeroInfestedKerrigan)
                {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::Ensnare => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::Ensnare) {
                    return false;
                }
                if !self.unit_is_queen(ut) && !self.unit_is(ut, UnitTypeId::HeroInfestedKerrigan) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::PsionicStorm => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::PsionicStorm)
                {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::ProtossHighTemplar)
                    && !self.unit_is(ut, UnitTypeId::HeroTassadar)
                    && !self.unit_is(ut, UnitTypeId::HeroInfestedKerrigan)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Hallucination => {
                if !self.ut_hero(ut)
                    && !self.player_has_researched(owner, TechTypeId::Hallucination)
                {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::ProtossHighTemplar)
                    && !self.unit_is(ut, UnitTypeId::HeroTassadar)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::ArchonWarp => {
                if !self.unit_is(ut, UnitTypeId::ProtossHighTemplar) {
                    return false;
                }
                return true;
            }
            TechTypeId::Recall => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::Recall) {
                    return false;
                }
                if !self.unit_is_arbiter(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::StasisField => {
                if !self.ut_hero(ut) && !self.player_has_researched(owner, TechTypeId::StasisField)
                {
                    return false;
                }
                if !self.unit_is_arbiter(ut) {
                    return false;
                }
                return true;
            }
            TechTypeId::DisruptionWeb => {
                if !self.ut_hero(ut)
                    && !self.player_has_researched(owner, TechTypeId::DisruptionWeb)
                {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::ProtossCorsair)
                    && !self.unit_is(ut, UnitTypeId::HeroRaszagal)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::DarkArchonMeld => {
                if !self.unit_is(ut, UnitTypeId::ProtossDarkTemplar) {
                    return false;
                }
                return true;
            }
            TechTypeId::MindControl => {
                if !self.player_has_researched(owner, TechTypeId::MindControl) {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::ProtossDarkArchon) {
                    return false;
                }
                return true;
            }
            TechTypeId::Feedback => {
                if !self.unit_is(ut, UnitTypeId::ProtossDarkArchon) {
                    return false;
                }
                return true;
            }
            TechTypeId::OpticalFlare => {
                if !self.unit_is(ut, UnitTypeId::TerranMedic) {
                    return false;
                }
                if !self.player_has_researched(owner, TechTypeId::OpticalFlare) {
                    return false;
                }
                return true;
            }
            TechTypeId::Maelstrom => {
                if !self.player_has_researched(owner, TechTypeId::Maelstrom) {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::ProtossDarkArchon) {
                    return false;
                }
                return true;
            }
            TechTypeId::LurkerAspect => {
                if !self.player_has_researched(owner, TechTypeId::LurkerAspect) {
                    return false;
                }
                if !self.unit_is(ut, UnitTypeId::ZergHydralisk) {
                    return false;
                }
                return true;
            }
            _ => {
                return false;
            }
        }
    }

    pub(crate) fn unit_can_move(&self, u: UnitId) -> bool {
        if self.u_grounded_building(u) {
            return false;
        }
        if self.ut(self.units[u].unit_type).right_click_action == 0 {
            return false;
        }
        if self.ut(self.units[u].unit_type).right_click_action == 3 {
            return false;
        }
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker) && self.u_burrowed(u) {
            return false;
        }
        true
    }

    pub(crate) fn unit_can_hold_position(&self, u: UnitId) -> bool {
        if self.ut(self.units[u].unit_type).right_click_action != 0 {
            return true;
        }
        if self.u_grounded_building(u) && self.unit_is_factory(u) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_immovable_attacker(&self, u: UnitId) -> bool {
        if self.unit_is(self.units[u].unit_type, UnitTypeId::ZergLurker) && self.u_burrowed(u) {
            return true;
        }
        if self.ut(self.units[u].unit_type).right_click_action == 3 {
            return true;
        }
        false
    }

    pub(crate) fn unit_can_build(&self, u: UnitId, unit_type: UnitTypeId) -> bool {
        if !self.u_completed(u) {
            return false;
        }
        if self.unit_is_disabled(u) {
            return false;
        }
        if self.u_hallucination(u) {
            return false;
        }
        let owner = self.units[u].owner;
        if !self.unit_type_allowed[owner as usize][unit_type as usize] {
            return false;
        }
        if self.units[u].build_queue.len() >= 5 {
            if *self.units[u].build_queue.last().unwrap() <= UnitTypeId::SpellDisruptionWeb {
                return false;
            }
        }

        let ty = self.units[u].unit_type;
        match unit_type {
            UnitTypeId::TerranMarine => {
                if !self.unit_is(ty, UnitTypeId::TerranBarracks) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranGhost => {
                if !self.unit_is(ty, UnitTypeId::TerranBarracks) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranCovertOps) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranAcademy) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranVulture => {
                if !self.unit_is(ty, UnitTypeId::TerranFactory) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranGoliath => {
                if !self.unit_is(ty, UnitTypeId::TerranFactory) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranArmory) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranSiegeTankTankMode => {
                if !self.unit_is(ty, UnitTypeId::TerranFactory) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.unit_has_addon(u, UnitTypeId::TerranMachineShop) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranSCV => {
                if !self.unit_is(ty, UnitTypeId::TerranCommandCenter) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranWraith => {
                if !self.unit_is(ty, UnitTypeId::TerranStarport) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranScienceVessel => {
                if !self.unit_is(ty, UnitTypeId::TerranStarport) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if !self.unit_has_addon(u, UnitTypeId::TerranControlTower) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranScienceFacility) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranDropship => {
                if !self.unit_is(ty, UnitTypeId::TerranStarport) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if !self.unit_has_addon(u, UnitTypeId::TerranControlTower) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranBattlecruiser => {
                if !self.unit_is(ty, UnitTypeId::TerranStarport) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if !self.unit_has_addon(u, UnitTypeId::TerranControlTower) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranPhysicsLab) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranFirebat => {
                if !self.unit_is(ty, UnitTypeId::TerranBarracks) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranAcademy) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranNuclearMissile => {
                if !self.unit_is(ty, UnitTypeId::TerranNuclearSilo) {
                    return false;
                }
                if self.ut_building(ty) && self.units[u].silo_nuke.is_some() {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranMedic => {
                if !self.unit_is(ty, UnitTypeId::TerranBarracks) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranAcademy) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranValkyrie => {
                if !self.unit_is(ty, UnitTypeId::TerranStarport) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if !self.unit_has_addon(u, UnitTypeId::TerranControlTower) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranArmory) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergZergling => {
                if !self.unit_is(ty, UnitTypeId::ZergLarva) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergSpawningPool) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergHydralisk => {
                if !self.unit_is(ty, UnitTypeId::ZergLarva) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergHydraliskDen) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergUltralisk => {
                if !self.unit_is(ty, UnitTypeId::ZergLarva) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergUltraliskCavern) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergDrone => {
                if !self.unit_is(ty, UnitTypeId::ZergLarva) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergOverlord => {
                if !self.unit_is(ty, UnitTypeId::ZergLarva) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergMutalisk => {
                if !self.unit_is(ty, UnitTypeId::ZergLarva) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergSpire)
                    && !self.player_has_unit(owner, UnitTypeId::ZergGreaterSpire)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergGuardian => {
                if !self.unit_is(ty, UnitTypeId::ZergMutalisk) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergGreaterSpire) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergQueen => {
                if !self.unit_is(ty, UnitTypeId::ZergLarva) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergQueensNest) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergDefiler => {
                if !self.unit_is(ty, UnitTypeId::ZergLarva) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergDefilerMound) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergScourge => {
                if !self.unit_is(ty, UnitTypeId::ZergLarva) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergSpire)
                    && !self.player_has_unit(owner, UnitTypeId::ZergGreaterSpire)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergInfestedTerran => {
                if !self.unit_is(ty, UnitTypeId::ZergInfestedCommandCenter) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergDevourer => {
                if !self.unit_is(ty, UnitTypeId::ZergMutalisk) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergGreaterSpire) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergLurker => {
                if !self.unit_is(ty, UnitTypeId::ZergHydralisk) {
                    return false;
                }
                if !self.player_has_researched(owner, TechTypeId::LurkerAspect) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossProbe => {
                if !self.unit_is(ty, UnitTypeId::ProtossNexus) {
                    return false;
                }
                if self.unit_is_building_addon(u) || self.unit_is_building_protoss_thing(u) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossZealot => {
                if !self.unit_is(ty, UnitTypeId::ProtossGateway) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossDragoon => {
                if !self.unit_is(ty, UnitTypeId::ProtossGateway) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossCyberneticsCore) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossHighTemplar => {
                if !self.unit_is(ty, UnitTypeId::ProtossGateway) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossTemplarArchives) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossShuttle => {
                if !self.unit_is(ty, UnitTypeId::ProtossRoboticsFacility) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossScout => {
                if !self.unit_is(ty, UnitTypeId::ProtossStargate) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossArbiter => {
                if !self.unit_is(ty, UnitTypeId::ProtossStargate) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossArbiterTribunal) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossCarrier => {
                if !self.unit_is(ty, UnitTypeId::ProtossStargate) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossFleetBeacon) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossInterceptor => {
                if !self.unit_is_carrier(ty) {
                    return false;
                }
                if self.unit_interceptor_count(u) + self.unit_queued_fighter_units(u)
                    >= self.unit_max_interceptor_count(u)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossReaver => {
                if !self.unit_is(ty, UnitTypeId::ProtossRoboticsFacility) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossRoboticsSupportBay) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossScarab => {
                if !self.unit_is_reaver(ty) {
                    return false;
                }
                if self.unit_scarab_count(u) + self.unit_queued_fighter_units(u)
                    >= self.unit_max_scarab_count(u)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossObserver => {
                if !self.unit_is(ty, UnitTypeId::ProtossRoboticsFacility) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossObservatory) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossCorsair => {
                if !self.unit_is(ty, UnitTypeId::ProtossStargate) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossDarkTemplar => {
                if !self.unit_is(ty, UnitTypeId::ProtossGateway) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossTemplarArchives) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranCommandCenter => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranComsatStation => {
                if !self.unit_is(ty, UnitTypeId::TerranCommandCenter) {
                    return false;
                }
                if self.unit_addon(u).is_some() {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranAcademy) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranNuclearSilo => {
                if !self.unit_is(ty, UnitTypeId::TerranCommandCenter) {
                    return false;
                }
                if self.unit_addon(u).is_some() {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranCovertOps) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranSupplyDepot => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranRefinery => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranBarracks => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranCommandCenter) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranAcademy => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranBarracks) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranFactory => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranBarracks) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranStarport => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranFactory) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranControlTower => {
                if !self.unit_is(ty, UnitTypeId::TerranStarport) {
                    return false;
                }
                if self.unit_addon(u).is_some() {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranScienceFacility => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranStarport) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranCovertOps => {
                if !self.unit_is(ty, UnitTypeId::TerranScienceFacility) {
                    return false;
                }
                if self.unit_addon(u).is_some() {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranPhysicsLab => {
                if !self.unit_is(ty, UnitTypeId::TerranScienceFacility) {
                    return false;
                }
                if self.unit_addon(u).is_some() {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranMachineShop => {
                if !self.unit_is(ty, UnitTypeId::TerranFactory) {
                    return false;
                }
                if self.unit_addon(u).is_some() {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranEngineeringBay => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranCommandCenter) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranArmory => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranFactory) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranMissileTurret => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranEngineeringBay) {
                    return false;
                }
                return true;
            }
            UnitTypeId::TerranBunker => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.unit_is(ty, UnitTypeId::TerranSCV)
                    && self.units[u].order_type == OrderId::ConstructingBuilding
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::TerranBarracks) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergHatchery => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergLair => {
                if !self.unit_is(ty, UnitTypeId::ZergHatchery) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergSpawningPool) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergHive => {
                if !self.unit_is(ty, UnitTypeId::ZergLair) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergQueensNest) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergSpawningPool => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergHatchery)
                    && !self.player_has_unit(owner, UnitTypeId::ZergLair)
                    && !self.player_has_unit(owner, UnitTypeId::ZergHive)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergHydraliskDen => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergSpawningPool) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergDefilerMound => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergHive) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergGreaterSpire => {
                if !self.unit_is(ty, UnitTypeId::ZergSpire) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergHive) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergQueensNest => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergLair)
                    && !self.player_has_unit(owner, UnitTypeId::ZergHive)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergEvolutionChamber => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergHatchery)
                    && !self.player_has_unit(owner, UnitTypeId::ZergLair)
                    && !self.player_has_unit(owner, UnitTypeId::ZergHive)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergUltraliskCavern => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergHive) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergSpire => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergLair)
                    && !self.player_has_unit(owner, UnitTypeId::ZergHive)
                {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergNydusCanal => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergHive) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergCreepColony => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_burrowed(u) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergSporeColony => {
                if !self.unit_is(ty, UnitTypeId::ZergCreepColony) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergEvolutionChamber) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergSunkenColony => {
                if !self.unit_is(ty, UnitTypeId::ZergCreepColony) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergSpawningPool) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ZergExtractor => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossNexus => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossRoboticsFacility => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossCyberneticsCore) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossPylon => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossAssimilator => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossObservatory => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossRoboticsFacility) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossGateway => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossNexus) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossPhotonCannon => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossForge) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossCitadelofAdun => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossCyberneticsCore) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossCyberneticsCore => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossGateway) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossTemplarArchives => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossCitadelofAdun) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossForge => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossNexus) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossStargate => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossCyberneticsCore) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossFleetBeacon => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossStargate) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossArbiterTribunal => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossStargate) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossTemplarArchives) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossRoboticsSupportBay => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossRoboticsFacility) {
                    return false;
                }
                return true;
            }
            UnitTypeId::ProtossShieldBattery => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ProtossGateway) {
                    return false;
                }
                return true;
            }
            _ => {
                return false;
            }
        }
    }

    pub(crate) fn unit_can_receive_order(&self, u: UnitId, order: OrderId, owner: i32) -> bool {
        let ty = self.units[u].unit_type;
        if self.units[u].owner != owner {
            return false;
        }
        if order != OrderId::RallyPointUnit && order != OrderId::RallyPointTile {
            if !self.u_completed(u) {
                return false;
            }
        }
        if self.unit_is_disabled(u) {
            return false;
        }
        if !self.unit_is(ty, UnitTypeId::ZergLurker) && self.u_burrowed(u) {
            if order != OrderId::Unburrowing {
                return false;
            }
        }
        if self.unit_is(ty, UnitTypeId::TerranSCV)
            && self.units[u].order_type == OrderId::ConstructingBuilding
            && order != OrderId::Stop
        {
            return false;
        }
        if self.unit_is_ghost(ty) && self.units[u].order_type == OrderId::NukeTrack {
            return false;
        }
        if self.unit_is(ty, UnitTypeId::ProtossArchon)
            || self.unit_is(ty, UnitTypeId::ProtossDarkArchon)
        {
            if self.units[u].order_type == OrderId::CompletingArchonSummon {
                return false;
            }
        }
        self.unit_order_allowed(u, order)
    }

    pub(crate) fn unit_order_allowed(&self, u: UnitId, order: OrderId) -> bool {
        let ty = self.units[u].unit_type;
        match order {
            OrderId::Die => {
                return true;
            }
            OrderId::Stop => {
                return true;
            }
            OrderId::Guard => {
                if self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            OrderId::PlayerGuard => {
                if self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            OrderId::TurretGuard => {
                if !self.ut_turret(ty) {
                    return false;
                }
                return true;
            }
            OrderId::BunkerGuard => {
                if !self.unit_is(ty, UnitTypeId::TerranBunker) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::Move => {
                if !self.unit_can_move(u) {
                    return false;
                }
                return true;
            }
            OrderId::InterceptorAttack => {
                if !self.unit_is(ty, UnitTypeId::ProtossInterceptor) {
                    return false;
                }
                return true;
            }
            OrderId::ScarabAttack => {
                if !self.unit_is(ty, UnitTypeId::ProtossScarab) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::SpiderMine => {
                if !self.unit_is(ty, UnitTypeId::TerranVultureSpiderMine) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::Carrier => {
                if !self.unit_is_carrier(ty) {
                    return false;
                }
                return true;
            }
            OrderId::Reaver => {
                if !self.unit_is_reaver(ty) {
                    return false;
                }
                return true;
            }
            OrderId::ReaverCarrierMove => {
                if !self.unit_is_carrier(ty) && !self.unit_is_reaver(ty) {
                    return false;
                }
                return true;
            }
            OrderId::CarrierStop => {
                if !self.unit_is_carrier(ty) {
                    return false;
                }
                return true;
            }
            OrderId::ReaverStop => {
                if !self.unit_is_reaver(ty) {
                    return false;
                }
                return true;
            }
            OrderId::CarrierHoldPosition => {
                if !self.unit_is_carrier(ty) {
                    return false;
                }
                return true;
            }
            OrderId::ReaverHoldPosition => {
                if !self.unit_is_reaver(ty) {
                    return false;
                }
                return true;
            }
            OrderId::CarrierAttack => {
                if !self.unit_is_carrier(ty) {
                    return false;
                }
                return true;
            }
            OrderId::ReaverAttack => {
                if !self.unit_is_reaver(ty) {
                    return false;
                }
                return true;
            }
            OrderId::CarrierMoveToAttack => {
                if !self.unit_is_carrier(ty) {
                    return false;
                }
                return true;
            }
            OrderId::ReaverMoveToAttack => {
                if !self.unit_is_reaver(ty) {
                    return false;
                }
                return true;
            }
            OrderId::CarrierIgnore2 => {
                if !self.unit_is_carrier(ty) && !self.unit_is_reaver(ty) {
                    return false;
                }
                return true;
            }
            OrderId::CarrierFight => {
                if !self.unit_is_carrier(ty) {
                    return false;
                }
                return true;
            }
            OrderId::ReaverFight => {
                if !self.unit_is_reaver(ty) {
                    return false;
                }
                return true;
            }
            OrderId::AttackDefault => {
                if self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            OrderId::MoveToAttack => {
                if self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            OrderId::AttackUnit => {
                if !self.unit_can_move(u) {
                    return false;
                }
                return true;
            }
            OrderId::AttackFixedRange => {
                if self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            OrderId::AttackTile => {
                if self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            OrderId::Hover => {
                if !self.unit_can_move(u) {
                    return false;
                }
                return true;
            }
            OrderId::AttackMove => {
                if !self.unit_can_move(u) {
                    return false;
                }
                return true;
            }
            OrderId::AtkMoveEP => {
                if !self.unit_can_move(u) {
                    return false;
                }
                return true;
            }
            OrderId::StayInRange => {
                if !self.unit_can_move(u) {
                    return false;
                }
                return true;
            }
            OrderId::TowerGuard => {
                if !self.unit_is(ty, UnitTypeId::TerranMissileTurret)
                    && !self.unit_is(ty, UnitTypeId::ZergSporeColony)
                    && !self.unit_is(ty, UnitTypeId::ZergSunkenColony)
                    && !self.unit_is(ty, UnitTypeId::ProtossPhotonCannon)
                {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::TowerAttack => {
                if !self.unit_is(ty, UnitTypeId::TerranMissileTurret)
                    && !self.unit_is(ty, UnitTypeId::ZergSporeColony)
                    && !self.unit_is(ty, UnitTypeId::ZergSunkenColony)
                    && !self.unit_is(ty, UnitTypeId::ProtossPhotonCannon)
                    && !self.unit_is_trap(ty)
                {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::TurretAttack => {
                if !self.ut_turret(ty) {
                    return false;
                }
                return true;
            }
            OrderId::Nothing => {
                return true;
            }
            OrderId::DroneStartBuild => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::DroneBuild => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::DroneLand => {
                if !self.unit_is(ty, UnitTypeId::ZergDrone) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::PlaceBuilding => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::PlaceProtossBuilding => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::CreateProtossBuilding => {
                if !self.unit_is(ty, UnitTypeId::ProtossProbe) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::PlaceAddon => {
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::RallyPointUnit => {
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::RallyPointTile => {
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::InfestedCommandCenter => {
                if !self.unit_is(ty, UnitTypeId::TerranCommandCenter) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::BuildNydusExit => {
                if !self.unit_is_nydus(ty) {
                    return false;
                }
                if self.units[u].nydus_exit.is_some() {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::QueenHoldPosition => {
                if !self.unit_is_queen(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::CastInfestation => {
                if !self.unit_is_queen(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::MoveToInfest => {
                if !self.unit_is_queen(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::InfestingCommandCenter => {
                if !self.unit_is_queen(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::ConstructingBuilding => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::Repair => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::MoveToRepair => {
                if !self.unit_is(ty, UnitTypeId::TerranSCV) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::ZergBirth => {
                if !self.unit_is(ty, UnitTypeId::ZergEgg)
                    && !self.unit_is(ty, UnitTypeId::ZergCocoon)
                {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::Follow => {
                if !self.unit_can_move(u) {
                    return false;
                }
                return true;
            }
            OrderId::InterceptorReturn => {
                if !self.ut_worker(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::BuildingLand => {
                if !self.ut_flying_building(ty) {
                    return false;
                }
                if self.u_grounded_building(u) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::BuildingLiftoff => {
                if !self.ut_flying_building(ty) {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::LiftingOff => {
                if !self.ut_flying_building(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::CTFCOP2 => {
                if !self.unit_is(ty, UnitTypeId::SpecialZergFlagBeacon)
                    && !self.unit_is(ty, UnitTypeId::SpecialTerranFlagBeacon)
                    && !self.unit_is(ty, UnitTypeId::SpecialProtossFlagBeacon)
                {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::Larva => {
                if !self.unit_is(ty, UnitTypeId::ZergLarva) {
                    return false;
                }
                return true;
            }
            OrderId::SpawningLarva => {
                if self.unit_is_hatchery(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::Harvest1 => {
                if !self.ut_worker(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::Harvest2 => {
                if !self.ut_worker(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::MoveToGas => {
                if !self.ut_worker(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::WaitForGas => {
                if !self.ut_worker(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::ReturnGas => {
                if !self.ut_worker(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::MoveToMinerals => {
                if !self.ut_worker(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::WaitForMinerals => {
                if !self.ut_worker(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::ReturnMinerals => {
                if !self.ut_worker(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::EnterTransport => {
                return true;
            }
            OrderId::Unload => {
                if !self.unit_provides_space(u) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::MoveUnload => {
                if !self.unit_provides_space(u) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::PickupTransport => {
                if !self.unit_provides_space(u) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::PickupBunker => {
                if !self.unit_is(ty, UnitTypeId::TerranBunker) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::PickupIdle => {
                if !self.unit_provides_space(u) && !self.unit_is(ty, UnitTypeId::ZergOverlord) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::PowerupIdle => {
                if !self.ut_powerup(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::WatchTarget => {
                return true;
            }
            OrderId::InitCreepGrowth => {
                if !self.unit_is(ty, UnitTypeId::ZergCreepColony)
                    && !self.unit_is(ty, UnitTypeId::ZergHatchery)
                    && !self.unit_is(ty, UnitTypeId::ZergLair)
                    && !self.unit_is(ty, UnitTypeId::ZergHive)
                {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::StoppingCreepGrowth => {
                if !self.unit_is(ty, UnitTypeId::ZergSporeColony)
                    && !self.unit_is(ty, UnitTypeId::ZergSunkenColony)
                {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::SpreadCreep => {
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::GuardianAspect => {
                if !self.unit_is(ty, UnitTypeId::ZergMutalisk) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::HoldPosition => {
                if !self.unit_can_hold_position(u) {
                    return false;
                }
                return true;
            }
            OrderId::Patrol => {
                if !self.unit_can_move(u) {
                    return false;
                }
                return true;
            }
            OrderId::RechargeShieldsBattery => {
                if !self.unit_is(ty, UnitTypeId::ProtossShieldBattery) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::Scanner => {
                if !self.unit_is(ty, UnitTypeId::SpellScannerSweep) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::NukeWait => {
                if !self.unit_is(ty, UnitTypeId::TerranNuclearMissile) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::NukeLaunch => {
                if !self.unit_is(ty, UnitTypeId::TerranNuclearMissile) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::NukePaint => {
                if !self.unit_is(ty, UnitTypeId::TerranGhost) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::NukeUnit => {
                if !self.unit_is(ty, UnitTypeId::TerranNuclearMissile) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::CastNuclearStrike => {
                if !self.unit_is(ty, UnitTypeId::TerranNuclearMissile) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::NukeTrack => {
                if !self.unit_is(ty, UnitTypeId::TerranNuclearMissile) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::InitializeArbiter => {
                if !self.unit_is_arbiter(ty) {
                    return false;
                }
                return true;
            }
            OrderId::CloakNearbyUnits => {
                if !self.unit_is_arbiter(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::RightClickAction => {
                return true;
            }
            OrderId::SuicideUnit => {
                if !self.unit_is(ty, UnitTypeId::ZergInfestedTerran) {
                    return false;
                }
                return true;
            }
            OrderId::SuicideLocation => {
                if !self.unit_is(ty, UnitTypeId::ZergInfestedTerran) {
                    return false;
                }
                return true;
            }
            OrderId::SuicideHoldPosition => {
                if !self.unit_is(ty, UnitTypeId::ZergInfestedTerran)
                    && !self.unit_is(ty, UnitTypeId::ZergScourge)
                {
                    return false;
                }
                return true;
            }
            OrderId::SelfDestructing => {
                if !self.unit_is(ty, UnitTypeId::ProtossScarab) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::Critter => {
                if !self.unit_is_critter(ty) {
                    return false;
                }
                return true;
            }
            OrderId::HiddenGun => {
                if !self.unit_is_trap(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::OpenDoor => {
                if !self.unit_is(ty, UnitTypeId::SpecialUpperLevelDoor)
                    && !self.unit_is(ty, UnitTypeId::SpecialRightUpperLevelDoor)
                    && !self.unit_is(ty, UnitTypeId::SpecialPitDoor)
                    && !self.unit_is(ty, UnitTypeId::SpecialRightPitDoor)
                {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::CloseDoor => {
                if !self.unit_is(ty, UnitTypeId::SpecialUpperLevelDoor)
                    && !self.unit_is(ty, UnitTypeId::SpecialRightUpperLevelDoor)
                    && !self.unit_is(ty, UnitTypeId::SpecialPitDoor)
                    && !self.unit_is(ty, UnitTypeId::SpecialRightPitDoor)
                {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::HideTrap => {
                if !self.unit_is_trap(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::RevealTrap => {
                if !self.unit_is_trap(ty) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::MedicIdle => {
                if !self.unit_is(ty, UnitTypeId::TerranMedic) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::MedicHeal => {
                if !self.unit_is(ty, UnitTypeId::TerranMedic) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::HealMove => {
                if !self.unit_is(ty, UnitTypeId::TerranMedic) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::MedicHoldPosition => {
                if !self.unit_is(ty, UnitTypeId::TerranMedic) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            OrderId::CastMindControl => {
                if !self.unit_is(ty, UnitTypeId::ProtossDarkArchon) {
                    return false;
                }
                if self.u_hallucination(u) {
                    return false;
                }
                return true;
            }
            _ => {
                return false;
            }
        }
    }

    pub(crate) fn unit_build_order_valid(
        &self,
        u: UnitId,
        order: OrderId,
        unit_type: UnitTypeId,
        owner: i32,
    ) -> bool {
        let ty = self.units[u].unit_type;
        match order {
            OrderId::DroneStartBuild
            | OrderId::PlaceBuilding
            | OrderId::PlaceProtossBuilding
            | OrderId::CreateProtossBuilding
            | OrderId::PlaceAddon => {
                if !self.unit_can_build(u, unit_type) {
                    return false;
                }
                if !self.unit_can_receive_order(u, order, owner) {
                    return false;
                }
                return true;
            }
            OrderId::CTFCOP2 => {
                if self.current_frame > 600 {
                    return false;
                }
                if !self.unit_is(ty, unit_type) {
                    return false;
                }
                if !self.unit_can_receive_order(u, order, owner) {
                    return false;
                }
                return true;
            }
            OrderId::BuildNydusExit | OrderId::BuildingLand => {
                if !self.unit_is(ty, unit_type) {
                    return false;
                }
                if !self.unit_can_receive_order(u, order, owner) {
                    return false;
                }
                return true;
            }
            _ => {
                return false;
            }
        }
    }

    pub(crate) fn unit_can_research_for_owner(
        &self,
        u: UnitId,
        tech: TechTypeId,
        owner: i32,
    ) -> bool {
        if self.units[u].owner != owner {
            return false;
        }
        self.unit_can_research(u, tech)
    }

    pub(crate) fn unit_can_research(&self, u: UnitId, tech: TechTypeId) -> bool {
        if !self.u_completed(u) {
            return false;
        }
        if self.u_hallucination(u) {
            return false;
        }
        if self.unit_is_disabled(u) {
            return false;
        }
        let owner = self.units[u].owner;
        if !self.player_tech_available(owner, tech) {
            return false;
        }
        if self.player_has_researched(owner, tech) {
            return false;
        }
        if self.player_is_researching(owner, tech) {
            return false;
        }
        let ty = self.units[u].unit_type;
        match tech {
            TechTypeId::StimPacks => {
                if !self.unit_is(ty, UnitTypeId::TerranAcademy) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::Lockdown => {
                if !self.unit_is(ty, UnitTypeId::TerranCovertOps) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::SpiderMines => {
                if !self.unit_is(ty, UnitTypeId::TerranMachineShop) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::TankSiegeMode => {
                if !self.unit_is(ty, UnitTypeId::TerranMachineShop) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::EMPShockwave => {
                if !self.unit_is(ty, UnitTypeId::TerranScienceFacility) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::Irradiate => {
                if !self.unit_is(ty, UnitTypeId::TerranScienceFacility) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::YamatoGun => {
                if !self.unit_is(ty, UnitTypeId::TerranPhysicsLab) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::CloakingField => {
                if !self.unit_is(ty, UnitTypeId::TerranControlTower) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::PersonnelCloaking => {
                if !self.unit_is(ty, UnitTypeId::TerranCovertOps) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::Restoration => {
                if !self.unit_is(ty, UnitTypeId::TerranAcademy) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::OpticalFlare => {
                if !self.unit_is(ty, UnitTypeId::TerranAcademy) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                if !self.u_grounded_building(u) {
                    return false;
                }
                return true;
            }
            TechTypeId::Burrowing => {
                if !self.unit_is(ty, UnitTypeId::ZergHatchery)
                    && !self.unit_is(ty, UnitTypeId::ZergLair)
                    && !self.unit_is(ty, UnitTypeId::ZergHive)
                {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::SpawnBroodlings => {
                if !self.unit_is(ty, UnitTypeId::ZergQueensNest) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Parasite => {
                if !self.unit_is(ty, UnitTypeId::ZergQueensNest) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Plague => {
                if !self.unit_is(ty, UnitTypeId::ZergDefilerMound) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Consume => {
                if !self.unit_is(ty, UnitTypeId::ZergDefilerMound) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Ensnare => {
                if !self.unit_is(ty, UnitTypeId::ZergQueensNest) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::LurkerAspect => {
                if !self.unit_is(ty, UnitTypeId::ZergHydraliskDen) {
                    return false;
                }
                if !self.player_has_completed_unit(owner, UnitTypeId::ZergLair)
                    && !self.player_has_completed_unit(owner, UnitTypeId::ZergHive)
                {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::PsionicStorm => {
                if !self.unit_is(ty, UnitTypeId::ProtossTemplarArchives) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Hallucination => {
                if !self.unit_is(ty, UnitTypeId::ProtossTemplarArchives) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Recall => {
                if !self.unit_is(ty, UnitTypeId::ProtossArbiterTribunal) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::StasisField => {
                if !self.unit_is(ty, UnitTypeId::ProtossArbiterTribunal) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::DisruptionWeb => {
                if !self.unit_is(ty, UnitTypeId::ProtossFleetBeacon) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::MindControl => {
                if !self.unit_is(ty, UnitTypeId::ProtossTemplarArchives) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Feedback => {
                if !self.unit_is(ty, UnitTypeId::ProtossTemplarArchives) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            TechTypeId::Maelstrom => {
                if !self.unit_is(ty, UnitTypeId::ProtossTemplarArchives) {
                    return false;
                }
                if self.unit_is_constructing(u)
                    || self.unit_is_researching(u)
                    || self.unit_is_upgrading(u)
                {
                    return false;
                }
                return true;
            }
            _ => {
                return false;
            }
        }
    }

    pub(crate) fn unit_can_upgrade_for_owner(
        &self,
        u: UnitId,
        upgrade: UpgradeTypeId,
        owner: i32,
    ) -> bool {
        if self.units[u].owner != owner {
            return false;
        }
        self.unit_can_upgrade(u, upgrade)
    }
}
