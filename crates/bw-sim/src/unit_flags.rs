use crate::arena::*;
use crate::state::*;
use bw_types::ids::*;
use bw_types::rules::*;

impl Sim {
    pub(crate) fn unit_is_factory(&self, u: UnitId) -> bool {
        let ut = self.units[u].unit_type;
        if self.unit_is(ut, UnitTypeId::TerranCommandCenter) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::TerranBarracks) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::TerranFactory) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::TerranStarport) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergInfestedCommandCenter) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergHatchery) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergLair) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergHive) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ProtossNexus) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ProtossGateway) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ProtossStargate) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ProtossRoboticsFacility) {
            return true;
        }
        false
    }

    pub(crate) fn u_set_status_flag(&mut self, u: UnitId, flag: i32) {
        self.units[u].status_flags |= flag;
    }

    pub(crate) fn u_unset_status_flag(&mut self, u: UnitId, flag: i32) {
        self.units[u].status_flags &= !flag;
    }

    pub(crate) fn u_set_status_flag_to(&mut self, u: UnitId, flag: i32, value: bool) {
        if value {
            self.units[u].status_flags |= flag;
        } else {
            self.units[u].status_flags &= !flag;
        }
    }

    pub(crate) fn u_set_movement_flag(&mut self, u: FlingyId, flag: i32) {
        self.fl_mut(u).movement_flags |= flag;
    }

    pub(crate) fn u_unset_movement_flag(&mut self, u: FlingyId, flag: i32) {
        self.fl_mut(u).movement_flags &= !flag;
    }

    pub(crate) fn i_set_flag(&mut self, i: ImageId, flag: i32) {
        self.images[i].flags |= flag;
    }

    pub(crate) fn i_unset_flag(&mut self, i: ImageId, flag: i32) {
        self.images[i].flags &= !flag;
    }

    pub(crate) fn i_set_flag_to(&mut self, i: ImageId, flag: i32, value: bool) {
        if value {
            self.i_set_flag(i, flag);
        } else {
            self.i_unset_flag(i, flag);
        }
    }

    pub(crate) fn ut_flag(&self, ut: UnitTypeId, flag: u32) -> bool {
        (self.ut(ut).flags & flag) != 0
    }

    pub fn u_status_flag(&self, u: UnitId, flag: i32) -> bool {
        (self.units[u].status_flags & flag) != 0
    }

    pub(crate) fn us_flag(&self, u: ThingyRef, flag: i32) -> bool {
        (self.sprites[self.th(u).sprite].flags & flag) != 0
    }

    pub(crate) fn s_flag(&self, s: SpriteId, flag: i32) -> bool {
        (self.sprites[s].flags & flag) != 0
    }

    pub fn u_movement_flag(&self, u: FlingyId, flag: i32) -> bool {
        (self.fl(u).movement_flags & flag) != 0
    }

    pub(crate) fn i_flag(&self, i: ImageId, flag: i32) -> bool {
        (self.images[i].flags & flag) != 0
    }

    pub fn u_completed(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::COMPLETED)
    }

    pub(crate) fn u_in_bunker(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::IN_BUNKER)
    }

    pub(crate) fn u_loaded(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::LOADED)
    }

    pub(crate) fn u_immovable(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::IMMOVABLE)
    }

    pub(crate) fn u_disabled(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::DISABLED)
    }

    pub(crate) fn u_burrowed(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::BURROWED)
    }

    pub(crate) fn u_can_turn(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::CAN_TURN)
    }

    pub(crate) fn u_can_move(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::CAN_MOVE)
    }

    pub(crate) fn u_grounded_building(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::GROUNDED_BUILDING)
    }

    pub fn u_hallucination(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::HALLUCINATION)
    }

    pub(crate) fn u_lifetime_expired(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::LIFETIME_EXPIRED)
    }

    pub(crate) fn u_flying(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::FLYING)
    }

    pub(crate) fn u_speed_upgrade(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::SPEED_UPGRADE)
    }

    pub(crate) fn u_cooldown_upgrade(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::COOLDOWN_UPGRADE)
    }

    pub(crate) fn u_gathering(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::GATHERING)
    }

    pub(crate) fn u_requires_detector(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::REQUIRES_DETECTOR)
    }

    pub(crate) fn u_cloaked(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::CLOAKED)
    }

    pub(crate) fn u_cannot_attack(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::CANNOT_ATTACK)
    }

    pub(crate) fn u_order_not_interruptible(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE)
    }

    pub(crate) fn u_iscript_nobrk(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::ISCRIPT_NOBRK)
    }

    pub(crate) fn u_collision(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::COLLISION)
    }

    pub(crate) fn u_ground_unit(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::GROUND_UNIT)
    }

    pub(crate) fn u_no_collide(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::NO_COLLIDE)
    }

    pub fn u_invincible(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::INVINCIBLE)
    }

    pub(crate) fn u_ready_to_attack(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::READY_TO_ATTACK)
    }

    pub(crate) fn u_passively_cloaked(&self, u: UnitId) -> bool {
        self.u_status_flag(u, unit_status::PASSIVELY_CLOAKED)
    }

    pub fn ut_turret(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::TURRET)
    }

    pub fn ut_worker(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::WORKER)
    }

    pub(crate) fn ut_hero(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::HERO)
    }

    pub fn ut_building(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::BUILDING)
    }

    pub(crate) fn ut_addon(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::ADDON)
    }

    pub(crate) fn ut_flyer(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::FLYER)
    }

    pub(crate) fn ut_can_turn(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::CAN_TURN)
    }

    pub(crate) fn ut_can_move(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::CAN_MOVE)
    }

    pub(crate) fn ut_invincible(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::INVINCIBLE)
    }

    pub(crate) fn ut_two_units_in_one_egg(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::TWO_UNITS_IN_ONE_EGG)
    }

    pub(crate) fn ut_regens_hp(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::REGENS_HP)
    }

    pub(crate) fn ut_flying_building(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::FLYING_BUILDING)
    }

    pub(crate) fn ut_requires_psionic_matrix(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::REQUIRES_PSIONIC_MATRIX)
    }

    pub(crate) fn ut_can_burrow(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::CAN_BURROW)
    }

    pub fn ut_has_energy(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::HAS_ENERGY)
    }

    pub(crate) fn ut_resource_depot(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::RESOURCE_DEPOT)
    }

    pub fn ut_resource(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::RESOURCE)
    }

    pub(crate) fn ut_initially_cloaked(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::INITIALLY_CLOAKED)
    }

    pub(crate) fn ut_detector(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::DETECTOR)
    }

    pub(crate) fn ut_requires_creep(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::REQUIRES_CREEP)
    }

    pub(crate) fn ut_mechanical(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::MECHANICAL)
    }

    pub(crate) fn ut_organic(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::ORGANIC)
    }

    pub(crate) fn ut_robotic(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::ROBOTIC)
    }

    pub(crate) fn ut_powerup(&self, ut: UnitTypeId) -> bool {
        self.ut_flag(ut, unit_flags::POWERUP)
    }

    pub(crate) fn us_hidden(&self, u: ThingyRef) -> bool {
        self.us_flag(u, sprite_flags::HIDDEN)
    }

    pub fn unit_is_mineral_field(&self, ut: UnitTypeId) -> bool {
        if ut == UnitTypeId::ResourceMineralField {
            return true;
        }
        if ut == UnitTypeId::ResourceMineralFieldType2 {
            return true;
        }
        if ut == UnitTypeId::ResourceMineralFieldType3 {
            return true;
        }
        false
    }

    pub fn unit_is_carrier(&self, ut: UnitTypeId) -> bool {
        self.unit_is(ut, UnitTypeId::ProtossCarrier) || self.unit_is(ut, UnitTypeId::HeroGantrithor)
    }

    pub fn unit_is_reaver(&self, ut: UnitTypeId) -> bool {
        self.unit_is(ut, UnitTypeId::ProtossReaver) || self.unit_is(ut, UnitTypeId::HeroWarbringer)
    }

    pub(crate) fn unit_is_queen(&self, ut: UnitTypeId) -> bool {
        self.unit_is(ut, UnitTypeId::ZergQueen) || self.unit_is(ut, UnitTypeId::HeroMatriarch)
    }

    pub fn unit_is_hatchery(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::ZergHatchery) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergLair) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergHive) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_marine(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::TerranMarine) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroJimRaynorMarine) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_firebat(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::TerranFirebat) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroGuiMontag) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_ghost(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::TerranGhost) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroSarahKerrigan) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroAlexeiStukov) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroSamirDuran) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroInfestedDuran) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_wraith(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::TerranWraith) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroTomKazansky) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_map_revealer(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::SpellScannerSweep) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::SpecialMapRevealer) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_refinery(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::TerranRefinery) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ProtossAssimilator) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergExtractor) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_non_flag_beacon(&self, ut: UnitTypeId) -> bool {
        ut >= UnitTypeId::SpecialZergBeacon && ut <= UnitTypeId::SpecialProtossBeacon
    }

    pub(crate) fn unit_is_special_beacon(&self, ut: UnitTypeId) -> bool {
        ut >= UnitTypeId::SpecialZergBeacon && ut <= UnitTypeId::SpecialProtossFlagBeacon
    }

    pub(crate) fn unit_is_scout(&self, ut: UnitTypeId) -> bool {
        self.unit_is(ut, UnitTypeId::ProtossScout)
            || self.unit_is(ut, UnitTypeId::HeroMojo)
            || self.unit_is(ut, UnitTypeId::HeroArtanis)
    }

    pub fn unit_is_vulture(&self, ut: UnitTypeId) -> bool {
        self.unit_is(ut, UnitTypeId::TerranVulture)
            || self.unit_is(ut, UnitTypeId::HeroJimRaynorVulture)
    }

    pub fn unit_is_nydus(&self, ut: UnitTypeId) -> bool {
        self.unit_is(ut, UnitTypeId::ZergNydusCanal)
    }

    pub(crate) fn unit_is_defiler(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::ZergDefiler) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroUncleanOne) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_ultralisk(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::ZergUltralisk) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroTorrasque) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_arbiter(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::ProtossArbiter) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroDanimoth) {
            return true;
        }
        false
    }

    pub fn unit_is_egg(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::ZergEgg) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergCocoon) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ZergLurkerEgg) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_goliath(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::TerranGoliath) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroAlanSchezar) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_critter(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::CritterRhynadon) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::CritterBengalaas) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::CritterRagnasaur) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::CritterScantid) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::CritterKakaru) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::CritterUrsadon) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_sieged_tank(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::TerranSiegeTankSiegeMode) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroEdmundDukeSiegeMode) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_unsieged_tank(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::TerranSiegeTankTankMode) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::HeroEdmundDukeTankMode) {
            return true;
        }
        false
    }

    pub(crate) fn unit_is_tank(&self, ut: UnitTypeId) -> bool {
        self.unit_is_sieged_tank(ut) || self.unit_is_unsieged_tank(ut)
    }

    pub fn unit_is_trap(&self, ut: UnitTypeId) -> bool {
        ut >= UnitTypeId::SpecialFloorMissileTrap && ut <= UnitTypeId::SpecialRightWallFlameTrap
    }

    pub(crate) fn unit_is_zerg_building(&self, ut: UnitTypeId) -> bool {
        ut >= UnitTypeId::ZergInfestedCommandCenter && ut <= UnitTypeId::SpecialCerebrateDaggoth
    }

    pub fn unit_is_fighter(&self, ut: UnitTypeId) -> bool {
        if self.unit_is(ut, UnitTypeId::ProtossInterceptor) {
            return true;
        }
        if self.unit_is(ut, UnitTypeId::ProtossScarab) {
            return true;
        }
        false
    }

    pub fn unit_is(&self, ut: UnitTypeId, unit_type_id: UnitTypeId) -> bool {
        ut == unit_type_id
    }
}
