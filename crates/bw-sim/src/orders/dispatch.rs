use crate::arena::*;
use crate::state::*;
use crate::tables::*;
use bw_types::ids::*;
use bw_types::map::*;
use bw_types::rules::*;
use bw_types::{Fp8, Rect, Xy, XyFp8};

impl Sim {
    pub(crate) fn order_hidden_BunkerGuard(&mut self, u: UnitId) {
        if !self.unit_can_fire_from_bunker(u) {
            return;
        }
        self.u_set_status_flag(u, unit_status::READY_TO_ATTACK);
        if self.units[u].subunit.is_some() {
            self.u_set_status_flag(self.units[u].subunit, unit_status::READY_TO_ATTACK);
        }
        if self.try_attack_something(u) {
            let pos = self.units[u].order_target.pos;
            self.set_next_target_waypoint(FlingyId::Unit(u), pos);
        } else if self.units[u].main_order_timer == 0 {
            self.units[u].main_order_timer = 15;
            let target = self.find_acquire_random_target(u);
            self.units[u].order_target.unit = target;
            if self.units[u].order_target.unit.is_some() {
                self.units[u].order_process_timer = 0;
            }
        }
    }

    pub(crate) fn execute_hidden_unit_main_order(&mut self, u: UnitId) {
        match self.units[u].order_type {
            OrderId::Die => {
                self.order_Die(u);
                return;
            }
            OrderId::PlayerGuard
            | OrderId::TurretGuard
            | OrderId::TurretAttack
            | OrderId::EnterTransport => {
                let order = if self.u_in_bunker(u) {
                    OrderId::BunkerGuard
                } else {
                    OrderId::Nothing
                };
                self.set_unit_order(u, order);
                return;
            }
            OrderId::UnusedPowerup => {
                panic!("hidden UnusedPowerup");
            }
            OrderId::Nothing => return,
            OrderId::NothingWait => return,
            OrderId::InfestingCommandCenter => {
                self.order_InfestingCommandCenter(u);
                return;
            }
            OrderId::HarvestGas => {
                self.order_HarvestGas(u);
                return;
            }
            OrderId::PowerupIdle => {
                panic!("hidden PowerupIdle");
            }
            OrderId::NukeLaunch => {
                self.order_NukeLaunch(u);
                return;
            }
            OrderId::ResetCollision => {
                self.order_ResetCollision(u);
                return;
            }
            OrderId::ResetHarvestCollision => {
                self.order_ResetHarvestCollision(u);
                return;
            }
            OrderId::Neutral => return,
            OrderId::MedicIdle => return,
            OrderId::MedicHeal => return,
            _ => {}
        }
        if self.units[u].order_process_timer != 0 {
            self.units[u].order_process_timer -= 1;
            return;
        }
        self.units[u].order_process_timer = 8;
        match self.units[u].order_type {
            OrderId::BunkerGuard => self.order_hidden_BunkerGuard(u),
            OrderId::EnterTransport => panic!("hidden EnterTransport"),
            OrderId::ComputerAI => panic!("hidden ComputerAI"),
            OrderId::RescuePassive => panic!("hidden RescuePassive"),
            _ => {}
        }
    }

    pub(crate) fn execute_hidden_unit_secondary_order(&mut self, u: UnitId) {
        match self.units[u].secondary_order_type {
            Some(OrderId::TrainFighter) => self.secondary_order_TrainFighter(u),
            Some(OrderId::Cloak) => self.secondary_order_Cloak(u),
            Some(OrderId::Decloak) => self.secondary_order_Decloak(u),
            _ => {}
        }
    }

    pub(crate) fn update_hidden_unit(&mut self, u: UnitId) {
        if self.units[u].subunit.is_some() && !self.ut_turret(self.units[u].unit_type) {
            let prev_iscript_unit = self.iscript_unit;
            self.iscript_unit = self.units[u].subunit;
            self.update_hidden_unit(self.units[u].subunit);
            self.iscript_unit = prev_iscript_unit;
        }
        self.execute_movement(u);
        self.update_unit_values(u);

        self.execute_hidden_unit_main_order(u);
        self.execute_hidden_unit_secondary_order(u);

        if self.units[u].sprite.is_some() {
            if !self.iscript_execute_sprite(self.units[u].sprite) {
                self.units[u].sprite = SpriteId::NONE;
            }
        }
    }

    pub(crate) fn execute_main_order(&mut self, u: UnitId) {
        match self.units[u].order_type {
            OrderId::Die => {
                self.order_Die(u);
                return;
            }
            OrderId::IncompleteWarping => {
                self.order_IncompleteWarping(u);
                return;
            }
            OrderId::NukeTrack => {
                self.order_NukeTrack(u);
                return;
            }
            OrderId::WarpIn => {
                panic!("WarpIn");
            }
            _ => {}
        }

        if self.unit_is_disabled(u) || (!self.u_can_move(u) && self.u_cannot_attack(u)) {
            if self.units[u].main_order_timer == 0 {
                self.units[u].main_order_timer = 15;
            }
            if self.unit_is_disabled(u) {
                return;
            }
        }

        match self.units[u].order_type {
            OrderId::TurretGuard => {
                self.order_TurretGuard(u);
            }
            OrderId::TurretAttack => {
                self.order_TurretAttack(u);
            }
            OrderId::DroneBuild => {
                self.order_DroneBuild(u);
            }
            OrderId::PlaceBuilding => {
                self.order_PlaceBuilding(u);
            }
            OrderId::PlaceProtossBuilding => {
                self.order_PlaceProtossBuilding(u);
            }
            OrderId::ConstructingBuilding => {
                self.order_ConstructingBuilding(u);
            }
            OrderId::Repair => {
                self.order_Repair(u);
            }
            OrderId::ZergBirth => {
                self.order_ZergBirth(u);
            }
            OrderId::ZergUnitMorph => {
                self.order_ZergUnitMorph(u);
            }
            OrderId::IncompleteBuilding => {
                self.order_IncompleteBuilding(u);
            }
            OrderId::IncompleteMorphing => {
                self.order_IncompleteMorphing(u);
            }
            OrderId::ScarabAttack => {
                self.order_ScarabAttack(u);
            }
            OrderId::RechargeShieldsUnit => {
                self.order_RechargeShieldsUnit(u);
            }
            OrderId::BuildingLand => {
                self.order_BuildingLand(u);
            }
            OrderId::BuildingLiftoff => {
                self.order_BuildingLiftoff(u);
            }
            OrderId::ResearchTech => {
                self.order_ResearchTech(u);
            }
            OrderId::Upgrade => {
                self.order_Upgrade(u);
            }
            OrderId::GatheringInterrupted => {
                self.order_GatheringInterrupted(u);
            }
            OrderId::GatherWaitInterrupted => {
                self.order_GatherWaitInterrupted(u);
            }
            OrderId::RechargeShieldsUnitRemoveOverlay => {
                self.order_RechargeShieldsUnitRemoveOverlay(u);
            }
            OrderId::Sieging => {
                self.order_Sieging(u);
            }
            OrderId::Unsieging => {
                self.order_Unsieging(u);
            }
            OrderId::ArchonWarp => {
                self.order_ArchonWarp(u);
            }
            OrderId::CompletingArchonSummon => {
                self.order_CompletingArchonSummon(u);
            }
            OrderId::NukeTrain => {
                self.order_NukeTrain(u);
            }
            OrderId::InitializeArbiter => {
                self.order_InitializeArbiter(u);
            }
            OrderId::ResetCollision => {
                self.order_ResetCollision(u);
            }
            OrderId::ResetHarvestCollision => {
                self.order_ResetHarvestCollision(u);
            }
            OrderId::CTFCOP2 => {
                panic!("CTFCOP2");
            }
            OrderId::SelfDestructing => {
                self.order_SelfDestructing(u);
            }
            OrderId::Critter => {
                self.order_Critter(u);
            }
            OrderId::MedicHeal => {
                self.order_MedicHeal(u);
            }
            OrderId::HealMove => {
                self.order_HealMove(u);
            }
            OrderId::MedicHoldPosition => {
                self.order_MedicHoldPosition(u);
            }
            OrderId::MedicHealToIdle => {
                self.order_MedicHealToIdle(u);
            }
            OrderId::DarkArchonMeld => {
                self.order_DarkArchonMeld(u);
            }
            _ => {}
        }
        if self.units[u].order_process_timer != 0 {
            self.units[u].order_process_timer -= 1;
            return;
        }
        self.units[u].order_process_timer = 8;
        match self.units[u].order_type {
            OrderId::Stop => {
                self.order_Stop(u);
            }
            OrderId::Guard => {
                self.order_Guard(u);
            }
            OrderId::PlayerGuard => {
                self.order_PlayerGuard(u);
            }
            OrderId::BunkerGuard => {
                panic!("BunkerGuard");
            }
            OrderId::Move => {
                self.order_Move(u);
            }
            OrderId::ReaverStop => {
                self.order_ReaverStop(u);
            }
            OrderId::MoveToAttack => {
                self.order_MoveToTargetOrder(u);
            }
            OrderId::AttackUnit => {
                self.order_AttackUnit(u);
            }
            OrderId::AttackFixedRange => {
                self.order_AttackFixedRange(u);
            }
            OrderId::Hover => {
                panic!("Hover");
            }
            OrderId::AttackMove => {
                self.order_AttackMove(u);
            }
            OrderId::InfestedCommandCenter => {
                self.order_InfestedCommandCenter(u);
            }
            OrderId::UnusedNothing => {
                panic!("UnusedNothing");
            }
            OrderId::UnusedPowerup => {
                panic!("UnusedPowerup");
            }
            OrderId::TowerGuard => {
                self.order_TowerGuard(u);
            }
            OrderId::TowerAttack => {
                self.order_TowerAttack(u);
            }
            OrderId::SpiderMine => {
                self.order_SpiderMine(u);
            }
            OrderId::StayInRange => {
                self.order_StayInRange(u);
            }
            OrderId::Nothing => {
                self.order_Nothing(u);
            }
            OrderId::DroneStartBuild => {
                self.order_DroneStartBuild(u);
            }
            OrderId::CastInfestation => {
                self.order_CastInfestation(u);
            }
            OrderId::MoveToInfest => {
                self.order_MoveToTargetOrder(u);
            }
            OrderId::InfestingCommandCenter => {
                self.order_InfestingCommandCenter(u);
            }
            OrderId::MoveToRepair => {
                self.order_MoveToTargetOrder(u);
            }
            OrderId::PlaceAddon => {
                self.order_PlaceAddon(u);
            }
            OrderId::ZergBuildingMorph => {
                self.order_ZergBuildingMorph(u);
            }
            OrderId::BuildNydusExit => {
                self.order_BuildNydusExit(u);
            }
            OrderId::EnterNydusCanal => {
                self.order_EnterNydusCanal(u);
            }
            OrderId::IncompleteWarping => {
                panic!("IncompleteWarping");
            }
            OrderId::Follow => {
                self.order_Follow(u);
            }
            OrderId::Carrier => {
                self.order_Carrier(u);
            }
            OrderId::ReaverCarrierMove => {
                self.order_Move(u);
            }
            OrderId::CarrierStop => {
                self.order_CarrierStop(u);
            }
            OrderId::CarrierAttack => {
                self.order_CarrierAttack(u);
            }
            OrderId::CarrierMoveToAttack => {
                self.order_MoveToTargetOrder(u);
            }
            OrderId::CarrierIgnore2 => {
                panic!("CarrierIgnore2");
            }
            OrderId::CarrierFight => {
                self.order_Carrier(u);
            }
            OrderId::CarrierHoldPosition => {
                self.order_Carrier(u);
            }
            OrderId::Reaver => {
                self.order_Reaver(u);
            }
            OrderId::ReaverAttack => {
                self.order_ReaverAttack(u);
            }
            OrderId::ReaverMoveToAttack => {
                self.order_MoveToTargetOrder(u);
            }
            OrderId::ReaverFight => {
                self.order_Reaver(u);
            }
            OrderId::ReaverHoldPosition => {
                self.order_Reaver(u);
            }
            OrderId::InterceptorAttack => {
                self.order_InterceptorAttack(u);
            }
            OrderId::RechargeShieldsBattery => {
                self.order_RechargeShieldsBattery(u);
            }
            OrderId::InterceptorReturn => {
                self.order_InterceptorReturn(u);
            }
            OrderId::DroneLand => {
                self.order_DroneLand(u);
            }
            OrderId::DroneLiftOff => {
                panic!("DroneLiftOff");
            }
            OrderId::LiftingOff => {
                self.order_LiftingOff(u);
            }
            OrderId::Larva => {
                self.order_Larva(u);
            }
            OrderId::Harvest1 => {
                self.order_MoveToGas(u);
            }
            OrderId::Harvest2 => {
                self.order_MoveToTargetOrder(u);
            }
            OrderId::MoveToGas => {
                self.order_MoveToGas(u);
            }
            OrderId::WaitForGas => {
                self.order_WaitForGas(u);
            }
            OrderId::HarvestGas => {
                self.order_HarvestGas(u);
            }
            OrderId::ReturnGas => {
                self.order_ReturnGas(u);
            }
            OrderId::MoveToMinerals => {
                self.order_MoveToMinerals(u);
            }
            OrderId::WaitForMinerals => {
                self.order_WaitForMinerals(u);
            }
            OrderId::MiningMinerals => {
                self.order_MiningMinerals(u);
            }
            OrderId::ReturnMinerals => {
                self.order_ReturnMinerals(u);
            }
            OrderId::EnterTransport => {
                self.order_EnterTransport(u);
            }
            OrderId::PickupIdle => {
                self.order_PickupIdle(u);
            }
            OrderId::PickupTransport => {
                self.order_PickupTransport(u);
            }
            OrderId::PickupBunker => {
                self.order_PickupBunker(u);
            }
            OrderId::Pickup4 => {
                panic!("Pickup4");
            }
            OrderId::WatchTarget => {
                self.order_WatchTarget(u);
            }
            OrderId::InitCreepGrowth => {
                self.order_InitCreepGrowth(u);
            }
            OrderId::HoldPosition => {
                self.order_HoldPosition(u);
            }
            OrderId::QueenHoldPosition => {
                self.order_QueenHoldPosition(u);
            }
            OrderId::Unload => {
                self.order_Unload(u);
            }
            OrderId::MoveUnload => {
                self.order_MoveUnload(u);
            }
            OrderId::FireYamatoGun => {
                self.order_Spell(u);
            }
            OrderId::MoveToFireYamatoGun => {
                self.order_MoveToTargetOrder(u);
            }
            OrderId::CastLockdown => {
                self.order_Spell(u);
            }
            OrderId::Burrowing => {
                self.order_Burrowing(u);
            }
            OrderId::Burrowed => {
                self.order_Burrowed(u);
            }
            OrderId::Unburrowing => {
                self.order_Unburrowing(u);
            }
            OrderId::CastDarkSwarm => {
                self.order_Spell(u);
            }
            OrderId::CastParasite => {
                self.order_Spell(u);
            }
            OrderId::CastSpawnBroodlings => {
                self.order_Spell(u);
            }
            OrderId::CastEMPShockwave => {
                self.order_Spell(u);
            }
            OrderId::NukeLaunch => {
                self.order_NukeLaunch(u);
            }
            OrderId::NukePaint => {
                self.order_NukePaint(u);
            }
            OrderId::NukeUnit => {
                self.order_NukeUnit(u);
            }
            OrderId::CastNuclearStrike => {
                self.order_CastNuclearStrike(u);
            }
            OrderId::PlaceMine => {
                self.order_PlaceMine(u);
            }
            OrderId::RightClickAction => {
                self.order_RightClickAction(u);
            }
            OrderId::SuicideUnit => {
                self.order_SuicideUnit(u);
            }
            OrderId::SuicideLocation => {
                self.order_SuicideLocation(u);
            }
            OrderId::SuicideHoldPosition => {
                self.order_SuicideHoldPosition(u);
            }
            OrderId::CastRecall => {
                self.order_CastRecall(u);
            }
            OrderId::Teleport => {
                panic!("Teleport");
            }
            OrderId::CastScannerSweep => {
                self.order_CastScannerSweep(u);
            }
            OrderId::Scanner => {
                self.order_Scanner(u);
            }
            OrderId::CastDefensiveMatrix => {
                self.order_CastDefensiveMatrix(u);
            }
            OrderId::CastPsionicStorm => {
                self.order_Spell(u);
            }
            OrderId::CastIrradiate => {
                self.order_Spell(u);
            }
            OrderId::CastPlague => {
                self.order_Spell(u);
            }
            OrderId::CastConsume => {
                self.order_Spell(u);
            }
            OrderId::CastEnsnare => {
                self.order_Spell(u);
            }
            OrderId::CastStasisField => {
                self.order_Spell(u);
            }
            OrderId::CastHallucination => {
                self.order_CastHallucination(u);
            }
            OrderId::Patrol => {
                self.order_Patrol(u);
            }
            OrderId::CTFCOPInit => {
                panic!("CTFCOPInit");
            }
            OrderId::CTFCOP2 => {
                panic!("CTFCOP2");
            }
            OrderId::ComputerAI => {
                panic!("ComputerAI");
            }
            OrderId::AtkMoveEP => {
                panic!("AtkMoveEP");
            }
            OrderId::HarassMove => {
                panic!("HarassMove");
            }
            OrderId::AIPatrol => {
                panic!("AIPatrol");
            }
            OrderId::GuardPost => {
                panic!("GuardPost");
            }
            OrderId::RescuePassive => {
                panic!("RescuePassive");
            }
            OrderId::Neutral => {
                self.order_Neutral(u);
            }
            OrderId::ComputerReturn => {
                panic!("ComputerReturn");
            }
            OrderId::InitializePsiProvider => {
                self.order_InitializePsiProvider(u);
            }
            OrderId::HiddenGun => {
                panic!("HiddenGun");
            }
            OrderId::OpenDoor => {
                panic!("OpenDoor");
            }
            OrderId::CloseDoor => {
                panic!("CloseDoor");
            }
            OrderId::HideTrap => {
                panic!("HideTrap");
            }
            OrderId::RevealTrap => {
                panic!("RevealTrap");
            }
            OrderId::EnableDoodad => {
                panic!("EnableDoodad");
            }
            OrderId::WarpIn => {
                panic!("WarpIn");
            }
            OrderId::MedicIdle => {
                self.order_MedicIdle(u);
            }
            OrderId::CastRestoration => {
                self.order_Spell(u);
            }
            OrderId::CastDisruptionWeb => {
                self.order_Spell(u);
            }
            OrderId::CastMindControl => {
                self.order_CastMindControl(u);
            }
            OrderId::CastFeedback => {
                self.order_Feedback(u);
            }
            OrderId::CastOpticalFlare => {
                self.order_Spell(u);
            }
            OrderId::CastMaelstrom => {
                self.order_Spell(u);
            }
            _ => {}
        }
    }

    pub(crate) fn rally_unit(&mut self, u: UnitId, factory_unit: UnitId) {
        if !self.unit_is_factory(factory_unit) {
            return;
        }
        let target = self.units[factory_unit].building_rally;
        if target.unit == factory_unit {
            return;
        }
        if target.pos.x != 0 {
            if target.unit.is_some() && self.units[target.unit].owner == self.units[u].owner {
                self.set_unit_order_on_unit(u, OrderId::Follow, target.unit);
            } else {
                self.set_unit_order_at(u, OrderId::Move, target.pos);
            }
        }
    }

    pub(crate) fn secondary_order_Train(&mut self, u: UnitId) {
        if self.unit_is_disabled(u) {
            return;
        }
        if self.unit_race(self.units[u].unit_type) == RACE_ZERG
            && !self.unit_is(
                self.units[u].unit_type,
                UnitTypeId::ZergInfestedCommandCenter,
            )
        {
            return;
        }
        if self.units[u].secondary_order_state == 0 || self.units[u].secondary_order_state == 1 {
            if self.units[u].build_queue.is_empty() {
                self.set_secondary_order(u, OrderId::Nothing);
                self.sprite_run_anim(self.units[u].sprite, Anim::WorkingToIdle);
            } else {
                let mut build_unit = UnitId::NONE;
                let build_unit_type = self.units[u].build_queue[0];
                if self.u_grounded_building(u)
                    || self.unit_is_carrier(self.units[u].unit_type)
                    || self.unit_is_reaver(self.units[u].unit_type)
                {
                    let owner = self.units[u].owner;
                    if self.has_available_supply_for(
                        owner,
                        build_unit_type,
                        self.units[u].secondary_order_state == 0,
                    ) {
                        let pos = self.sprites[self.units[u].sprite].position;
                        build_unit = self.create_unit(build_unit_type, pos, owner);
                        if build_unit.is_none() {
                            self.display_last_error_for_player(owner);
                        }
                    }
                }
                self.units[u].current_build_unit = build_unit;
                if build_unit.is_some() {
                    self.units[u].secondary_order_state = 2;
                    self.sprite_run_anim(self.units[u].sprite, Anim::IsWorking);
                } else {
                    self.units[u].secondary_order_state = 1;
                }
            }
        } else if self.units[u].secondary_order_state == 2 {
            let build_unit = self.units[u].current_build_unit;
            if build_unit.is_some() {
                if self.resume_building_unit(build_unit, true) {
                    if self.u_completed(build_unit) {
                        if self.unit_is(
                            self.units[build_unit].unit_type,
                            UnitTypeId::TerranNuclearMissile,
                        ) {
                            self.hide_unit(build_unit, true);
                        } else {
                            self.rally_unit(build_unit, u);
                        }
                        if !self.units[u].build_queue.is_empty() {
                            self.units[u].build_queue.remove(0);
                        }
                        self.units[u].current_build_unit = UnitId::NONE;
                        self.units[u].secondary_order_state = 0;
                    }
                } else {
                    if !self.units[u].build_queue.is_empty() {
                        if self.units[u].current_build_unit.is_some() {
                            self.cancel_building_unit(self.units[u].current_build_unit);
                        } else if !self.ut_building(self.units[u].build_queue[0]) {
                            self.refund_unit_costs(
                                self.units[u].owner,
                                self.units[u].build_queue[0],
                            );
                        }
                        self.units[u].build_queue.remove(0);
                    }
                    self.units[u].current_build_unit = UnitId::NONE;
                    self.units[u].secondary_order_state = 0;
                }
            } else {
                self.units[u].secondary_order_state = 0;
            }
        }
    }

    pub(crate) fn secondary_order_BuildAddon(&mut self, u: UnitId) {
        if self.unit_is_disabled(u) {
            return;
        }
        let addon = self.units[u].current_build_unit;
        if addon.is_none() {
            self.units[u].building_addon_build_type = None;
            self.set_secondary_order(u, OrderId::Nothing);
            return;
        }
        if !self.u_grounded_building(u) && !self.u_completed(addon) {
            self.cancel_building_unit(addon);
            self.units[u].building_addon_build_type = None;
            self.set_secondary_order(u, OrderId::Nothing);
            return;
        }
        self.resume_building_unit(addon, false);
        if self.u_completed(addon) {
            self.connect_addon(u, addon);
            self.units[u].building_addon_build_type = None;
            self.set_secondary_order(u, OrderId::Nothing);
        }
    }

    pub(crate) fn secondary_order_Cloak(&mut self, u: UnitId) {
        self.set_unit_cloaked(u);
    }

    pub(crate) fn secondary_order_Decloak(&mut self, u: UnitId) {
        self.set_secondary_order(u, OrderId::Nothing);
    }

    pub(crate) fn secondary_order_SpawningLarva(&mut self, u: UnitId) {
        if self.units[u].order_process_timer != 0 {
            return;
        }
        if self.units[u].owner == 11 {
            return;
        }
        let mut larva_count = 0;
        let area = self.square_at(self.sprites[self.units[u].sprite].position, 32 * 8);
        let mut f = self.finder_begin(area, false);
        loop {
            let n = self.finder_next(&mut f);
            if n.is_none() {
                break;
            }
            if !self.unit_is(self.units[n].unit_type, UnitTypeId::ZergLarva) {
                continue;
            }
            if self.units[n].connected_unit != u {
                continue;
            }
            if self.us_hidden(ThingyRef::Unit(n)) {
                continue;
            }
            larva_count += 1;
            if larva_count >= 3 {
                self.finder_end(f);
                return;
            }
        }
        self.finder_end(f);
        if self.units[u].building_larva_timer != 0 {
            self.units[u].building_larva_timer -= 1;
            return;
        }
        if self.spawn_larva(u).is_some() {
            self.units[u].building_larva_timer = 37;
        } else {
            self.units[u].building_larva_timer = 3;
        }
    }

    pub(crate) fn secondary_order_SpreadCreep(&mut self, u: UnitId) {
        if self.unit_is_hatchery(self.units[u].unit_type) {
            self.secondary_order_SpawningLarva(u);
        }
        if self.units[u].building_creep_timer != 0 {
            self.units[u].building_creep_timer -= 1;
            return;
        }
        self.units[u].building_creep_timer = 15;
        let mut any_tiles_occupied = false;
        let pos = self.sprites[self.units[u].sprite].position;
        if !self.spread_creep(UnitTypeId::ZergHive, pos, Some(&mut any_tiles_occupied))
            && !any_tiles_occupied
        {
            if self.unit_is_hatchery(self.units[u].unit_type) {
                self.set_secondary_order(u, OrderId::SpawningLarva);
            } else {
                self.set_secondary_order(u, OrderId::Nothing);
            }
        }
    }

    pub(crate) fn secondary_order_CloakNearbyUnits(&mut self, u: UnitId) {
        let w = self.unit_air_weapon(u);
        let Some(w) = w else {
            panic!("secondary_order_CloakNearbyUnits: no air weapon");
        };
        let range = self.weapon_max_range(u, w);
        let mut area = self.square_at(self.sprites[self.units[u].sprite].position, range);
        if area.from.x < 0 {
            area.from.x = 0;
        } else if area.to.x > self.map_width as i32 {
            area.to.x = self.map_width as i32;
        }
        if area.from.y < 0 {
            area.from.y = 0;
        } else if area.to.y > self.map_height as i32 {
            area.to.y = self.map_height as i32;
        }
        let mut f = self.finder_begin(area, false);
        loop {
            let target = self.finder_next(&mut f);
            if target.is_none() {
                break;
            }
            if self.units[target].owner != self.units[u].owner {
                continue;
            }
            let target_type = self.units[target].unit_type;
            if self.ut_building(target_type) {
                continue;
            }
            if self.unit_is_arbiter(target_type) {
                continue;
            }
            if self.u_hallucination(target) {
                continue;
            }
            if self.ut_powerup(target_type) {
                continue;
            }
            if self.unit_is(target_type, UnitTypeId::TerranNuclearMissile) {
                continue;
            }
            if self.units[target].order_type == OrderId::WarpIn {
                continue;
            }
            if !self.unit_target_in_range(u, target, range) {
                continue;
            }
            self.set_unit_cloaked(target);
            if !self.u_passively_cloaked(target) {
                self.u_set_status_flag(target, unit_status::PASSIVELY_CLOAKED);
            }
        }
        self.finder_end(f);
    }

    pub(crate) fn secondary_order_TrainFighter(&mut self, u: UnitId) {
        let unit_type = self.units[u].unit_type;
        if !self.unit_is_carrier(unit_type) && !self.unit_is_reaver(unit_type) {
            return;
        }
        if self.units[u].secondary_order_state == 0 || self.units[u].secondary_order_state == 1 {
            if self.units[u].build_queue.is_empty() {
                self.units[u].secondary_order_state = 3;
                self.units[u].current_build_unit = UnitId::NONE;
            } else {
                let mut build_unit = UnitId::NONE;
                let build_unit_type = self.units[u].build_queue[0];
                if self.u_grounded_building(u)
                    || self.unit_is_carrier(unit_type)
                    || self.unit_is_reaver(unit_type)
                {
                    let owner = self.units[u].owner;
                    if self.has_available_supply_for(
                        owner,
                        build_unit_type,
                        self.units[u].secondary_order_state == 0,
                    ) {
                        let pos = self.sprites[self.units[u].sprite].position;
                        build_unit = self.create_unit(build_unit_type, pos, owner);
                        if build_unit.is_none() {
                            self.display_last_error_for_player(owner);
                        }
                    }
                }
                self.units[u].current_build_unit = build_unit;
                if build_unit.is_some() {
                    if self.unit_is_fighter(self.units[build_unit].unit_type) {
                        self.units[build_unit].fighter_parent = u;
                    }
                    self.units[u].secondary_order_state = 2;
                } else {
                    self.units[u].secondary_order_state = 1;
                }
            }
        } else if self.units[u].secondary_order_state == 2 {
            let build_unit = self.units[u].current_build_unit;
            if build_unit.is_none() {
                self.units[u].secondary_order_state = 0;
            } else {
                self.resume_building_unit(build_unit, false);
                if self.u_completed(build_unit) {
                    self.hide_unit(build_unit, true);
                    if self.unit_is_fighter(self.units[build_unit].unit_type) {
                        if self.unit_is_carrier(self.units[u].unit_type) {
                            self.carrier_inside_units[u.idx()]
                                .push_front(&mut self.fighter_links, build_unit);
                            self.units[u].carrier_inside_count += 1;
                        } else if self.unit_is_reaver(self.units[u].unit_type) {
                            self.carrier_inside_units[u.idx()]
                                .push_front(&mut self.fighter_links, build_unit);
                            self.units[u].carrier_inside_count += 1;
                        }
                        self.units[build_unit].fighter_is_outside = false;
                    }
                    self.units[u].build_queue.remove(0);
                    self.units[u].current_build_unit = UnitId::NONE;
                    self.units[u].secondary_order_state = 0;
                }
            }
        } else if self.units[u].secondary_order_state == 3 {
            if self.unit_is_carrier(self.units[u].unit_type) {
                let mut it = self.carrier_inside_units[u.idx()].first;
                while it.is_some() {
                    let n = it;
                    'body: {
                        if self.units[n].hp >= self.ut(self.units[n].unit_type).hitpoints {
                            break 'body;
                        }
                        self.set_unit_hp(n, self.units[n].hp + Fp8(128));
                        return;
                    }
                    it = self.fighter_links[n].next;
                }
            } else {
                self.units[u].secondary_order_state = 4;
            }
        }
    }

    pub(crate) fn secondary_order_ShieldBattery(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if self.units[u].secondary_order_state == 0 {
            if target.is_some() {
                self.sprite_run_anim(self.units[u].sprite, Anim::IsWorking);
                self.units[u].secondary_order_state = 1;
            }
        } else if self.units[u].secondary_order_state == 1 {
            if target.is_some() {
                if self.units[target].order_type != OrderId::RechargeShieldsUnit {
                    self.units[u].order_target.unit = UnitId::NONE;
                    self.units[u].secondary_order_state = 2;
                }
            } else {
                self.units[u].secondary_order_state = 2;
            }
        } else if self.units[u].secondary_order_state == 2 {
            if target.is_some() {
                self.units[u].secondary_order_state = 1;
            } else {
                self.sprite_run_anim(self.units[u].sprite, Anim::WorkingToIdle);
                self.units[u].secondary_order_state = 0;
            }
        }
    }

    pub(crate) fn execute_secondary_order(&mut self, u: UnitId) {
        if self.units[u].secondary_order_type == Some(OrderId::Hallucination2) {
            let un = &self.units[u];
            if un.defensive_matrix_hp != Fp8(0)
                || un.stim_timer != 0
                || un.ensnare_timer != 0
                || un.lockdown_timer != 0
                || un.irradiate_timer != 0
                || un.stasis_timer != 0
                || un.parasite_flags != 0
                || un.storm_timer != 0
                || un.plague_timer != 0
                || un.blinded_by != 0
                || un.maelstrom_timer != 0
            {
                self.kill_unit(u);
            }
            return;
        }
        if self.unit_is_disabled(u) {
            return;
        }
        match self.units[u].secondary_order_type {
            Some(OrderId::BuildAddon) => self.secondary_order_BuildAddon(u),
            Some(OrderId::Train) => self.secondary_order_Train(u),
            Some(OrderId::TrainFighter) => self.secondary_order_TrainFighter(u),
            Some(OrderId::ShieldBattery) => self.secondary_order_ShieldBattery(u),
            Some(OrderId::SpawningLarva) => self.secondary_order_SpawningLarva(u),
            Some(OrderId::SpreadCreep) => self.secondary_order_SpreadCreep(u),
            Some(OrderId::Cloak) => self.secondary_order_Cloak(u),
            Some(OrderId::Decloak) => self.secondary_order_Decloak(u),
            Some(OrderId::CloakNearbyUnits) => self.secondary_order_CloakNearbyUnits(u),
            _ => {}
        }
    }

    pub(crate) fn unit_is_at_move_target(&self, u: FlingyId) -> bool {
        self.sprites[self.fl(u).sprite].position == self.fl(u).move_target.pos
    }

    pub(crate) fn order_Critter(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            let r = self.lcg_rand_range(48, 0, 255);
            let dir = self.direction_from_index(r as usize);
            let mut distance = 32;
            if self.unit_is(self.units[u].unit_type, UnitTypeId::CritterKakaru) {
                distance = self.lcg_rand_range(48, 160, 640);
            }
            let mut target_pos = self.sprites[self.units[u].sprite].position
                + self.to_xy(self.direction_xy_int(dir, distance));
            target_pos =
                self.restrict_move_target_to_valid_bounds(self.units[u].unit_type, target_pos);
            self.units[u].order_target.pos = target_pos;
            self.set_unit_move_target(u, target_pos);
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                if self.unit_is(self.units[u].unit_type, UnitTypeId::CritterKakaru) {
                    self.units[u].order_state = 0;
                } else if self.u_immovable(u) {
                    self.units[u].main_order_timer = 75;
                    self.units[u].order_state = 2;
                } else {
                    self.units[u].main_order_timer = self.lcg_rand_range(47, 0, 75);
                    if self.units[u].main_order_timer <= 15 {
                        self.units[u].main_order_timer = 0;
                    }
                    self.units[u].order_state = 2;
                }
            }
        } else if self.units[u].order_state == 2 {
            if self.units[u].main_order_timer == 0 {
                self.units[u].order_state = 0;
            }
        }
    }

    pub(crate) fn order_RightClickAction(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            self.set_unit_move_target(u, self.units[u].order_target.pos);
            self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            self.units[u].order_state = 1;
        } else if self.units[u].order_state == 1 {
            if self.unit_position_is_visible(u, self.units[u].order_target.pos) {
                let Some(target_unit_type) = self.units[u].order_unit_type else {
                    panic!("order_RightClickAction: null unit type");
                };
                let pos = self.units[u].order_target.pos;
                let mut target = self.find_unit_noexpand(
                    Rect {
                        from: pos - Xy::new(96, 96),
                        to: pos + Xy::new(96, 96),
                    },
                    |n: UnitId| {
                        if self.units[n].unit_type != target_unit_type {
                            return false;
                        }
                        let size = self.ut(self.units[n].unit_type).placement_size;
                        let n_pos = self.sprites[self.units[n].sprite].position;
                        if ((n_pos.x + size.x / 2) as u32).wrapping_sub(pos.x as u32)
                            >= size.x as u32
                        {
                            return false;
                        }
                        if ((n_pos.y + size.y / 2) as u32).wrapping_sub(pos.y as u32)
                            >= size.y as u32
                        {
                            return false;
                        }
                        true
                    },
                );
                let action = self.default_action(u);
                let default_order = self.get_default_order(action, u, pos, target, None);
                if let Some(mut order) = default_order {
                    if order == OrderId::AttackDefault {
                        order = self.ut(self.units[u].unit_type).attack_unit;
                    }
                    if self.unit_can_receive_order(u, order, self.units[u].owner) {
                        if order == OrderId::RallyPointUnit {
                            if self.unit_is_factory(u) {
                                if target.is_none() {
                                    target = u;
                                }
                                self.units[u].building_rally.unit = target;
                                self.units[u].building_rally.pos =
                                    self.sprites[self.units[target].sprite].position;
                            }
                        } else if order == OrderId::RallyPointTile {
                            if self.unit_is_factory(u) {
                                self.units[u].building_rally.unit = UnitId::NONE;
                                self.units[u].building_rally.pos = pos;
                            }
                        } else if target.is_some() {
                            self.queue_order_front(
                                u,
                                order,
                                OrderTarget {
                                    position: self.sprites[self.units[target].sprite].position,
                                    unit: target,
                                    ..Default::default()
                                },
                            );
                            self.order_done(u, OrderTarget::default());
                        } else {
                            self.queue_order_front(
                                u,
                                order,
                                OrderTarget {
                                    position: pos,
                                    ..Default::default()
                                },
                            );
                            self.order_done(u, OrderTarget::default());
                        }
                    }
                } else {
                    self.stop_unit(u);
                    self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].move_target.pos);
                    self.order_done(u, OrderTarget::default());
                }
            }
        }
    }

    pub(crate) fn order_Patrol(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            if self.unit_order_queue[u.idx()].is_empty()
                || self.orders[self.unit_order_queue[u.idx()].first].order_type != OrderId::Patrol
            {
                self.set_queued_order(
                    u,
                    true,
                    OrderId::Patrol,
                    OrderTarget {
                        position: self.units[u].order_target.pos,
                        unit: self.units[u].order_target.unit,
                        ..Default::default()
                    },
                );
                self.activate_next_order(u);
                self.queue_order_back(
                    u,
                    OrderId::Patrol,
                    OrderTarget {
                        position: self.sprites[self.units[u].sprite].position,
                        ..Default::default()
                    },
                );
                return;
            }
        }
        if self.attack_move_movement(u, false) {
            if self.units[u].main_order_timer == 0 {
                self.units[u].main_order_timer = 15;
                if self.unit_is(self.units[u].unit_type, UnitTypeId::TerranMedic)
                    && self.units[u].order_target.unit.is_none()
                {
                    let target = self.find_medic_target(u);
                    if target.is_some() {
                        self.queue_order_front(
                            u,
                            OrderId::Patrol,
                            OrderTarget {
                                position: self.units[u].order_target.pos,
                                ..Default::default()
                            },
                        );
                        self.queue_order_front(
                            u,
                            OrderId::MedicHeal,
                            OrderTarget {
                                position: self.sprites[self.units[target].sprite].position,
                                unit: target,
                                ..Default::default()
                            },
                        );
                        self.units[u].auto_target_unit = UnitId::NONE;
                        self.order_done(u, OrderTarget::default());
                        self.u_set_status_flag(u, unit_status::READY_TO_ATTACK);
                        if self.units[u].subunit.is_some() {
                            self.u_set_status_flag(
                                self.units[u].subunit,
                                unit_status::READY_TO_ATTACK,
                            );
                        }
                        return;
                    }
                }
                if !self.unit_is_at_move_target(FlingyId::Unit(u)) {
                    self.attack_move_acquire_target(u, false);
                } else {
                    if self.u_immovable(u) {
                        self.queue_order_back(
                            u,
                            OrderId::Patrol,
                            OrderTarget {
                                position: self.units[u].order_target.pos,
                                ..Default::default()
                            },
                        );
                    } else {
                        self.queue_order_back(
                            u,
                            OrderId::Patrol,
                            OrderTarget {
                                position: self.sprites[self.units[u].sprite].position,
                                ..Default::default()
                            },
                        );
                    }
                    self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
                    self.order_done(u, OrderTarget::default());
                }
            }
        }
    }

    pub(crate) fn order_MoveToTargetOrder(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            if self.u_can_move(u) {
                self.set_unit_move_target(u, self.units[u].order_target.pos);
                self.set_next_target_waypoint(FlingyId::Unit(u), self.units[u].order_target.pos);
            }
            self.units[u].order_state = 1;
        } else {
            if self.player_position_is_visible(self.units[u].owner, self.units[u].order_target.pos)
            {
                let pos = self.units[u].order_target.pos;
                let target = self.find_unit_noexpand(
                    Rect {
                        from: pos - Xy::new(96, 96),
                        to: pos + Xy::new(96, 96),
                    },
                    |n: UnitId| {
                        if Some(self.units[n].unit_type) != self.units[u].order_unit_type {
                            return false;
                        }
                        let size = self.ut(self.units[n].unit_type).placement_size;
                        let n_pos = self.sprites[self.units[n].sprite].position;
                        if ((n_pos.x + size.x / 2) as u32).wrapping_sub(pos.x as u32)
                            >= size.x as u32
                        {
                            return false;
                        }
                        if ((n_pos.y + size.y / 2) as u32).wrapping_sub(pos.y as u32)
                            >= size.y as u32
                        {
                            return false;
                        }
                        true
                    },
                );
                if target.is_some() {
                    let mut order = self.ordert(self.units[u].order_type).target_order;
                    if order == OrderId::AttackDefault {
                        order = self.ut(self.units[u].unit_type).attack_unit;
                        let turret = self.unit_turret(u);
                        if turret.is_some() {
                            self.queue_order_front(
                                turret,
                                self.ut(self.units[turret].unit_type).attack_unit,
                                OrderTarget {
                                    position: self.sprites[self.units[target].sprite].position,
                                    unit: target,
                                    ..Default::default()
                                },
                            );
                            self.order_done(turret, OrderTarget::default());
                        }
                    }
                    self.queue_order_front(
                        u,
                        order,
                        OrderTarget {
                            position: self.sprites[self.units[target].sprite].position,
                            unit: target,
                            ..Default::default()
                        },
                    );
                }
                self.order_done(u, OrderTarget::default());
            }
        }
    }

    pub(crate) fn crappy_move_to_target(&mut self, u: UnitId, target: UnitId) {
        let target_sprite_pos = self.sprites[self.units[target].sprite].position;
        let mut target_pos = target_sprite_pos;
        let speed = self.units[u].flingy_top_speed.mul_int(2).integer_part();
        if self.units[target].position != self.units[target].move_target.pos && speed != 0 {
            if self.u_movement_flag(FlingyId::Unit(target), 4) {
                target_pos = self.units[target].move_target.pos;
            } else {
                let vec = target_sprite_pos - self.sprites[self.units[u].sprite].position;
                let mut x = vec.x.wrapping_abs() as u32;
                let mut y = vec.y.wrapping_abs() as u32;
                if x < y {
                    std::mem::swap(&mut x, &mut y);
                }
                let distance = if x / 4 < y {
                    x.wrapping_add(x / 32)
                        .wrapping_add(y.wrapping_mul(3) / 8)
                        .wrapping_sub(x / 32)
                        .wrapping_add(y.wrapping_mul(3) / 64)
                        .wrapping_sub(x / 128)
                        .wrapping_add(y.wrapping_mul(3) / 256)
                } else {
                    x.wrapping_add(x / 32).wrapping_add(y.wrapping_mul(3) / 256)
                };
                // C++ converts the signed speed to unsigned here, because the distance is unsigned.
                let t = (distance / (speed as u32)) as i32;
                let pred_speed = if self.units[u].flingy_movement_type == 2 {
                    self.units[target].flingy_top_speed
                } else {
                    std::cmp::min(
                        self.units[target].next_speed
                            + self.units[target].flingy_acceleration.mul_int(t).div_int(2),
                        self.units[target].flingy_top_speed,
                    )
                };
                let pred_distance = pred_speed.mul_int(t);
                let direction_vec = DIRECTION_TABLE
                    [self.direction_index(self.units[target].next_velocity_direction)];
                let offset = self.to_xy(XyFp8::new(
                    direction_vec.x.mul(pred_distance),
                    direction_vec.y.mul(pred_distance),
                ));
                target_pos = target_sprite_pos + offset;
                target_pos = self.restrict_pos_to_map_bounds(target_pos);
            }
        }
        self.set_flingy_move_target(FlingyId::Unit(u), target_pos, UnitId::NONE);
        self.set_next_target_waypoint(FlingyId::Unit(u), target_pos);
    }

    #[allow(clippy::only_used_in_recursion, reason = "openbw's signature")]
    pub(crate) fn get_default_order(
        &self,
        action: usize,
        u: UnitId,
        pos: Xy,
        target: UnitId,
        target_unit_type: Option<UnitTypeId>,
    ) -> Option<OrderId> {
        let u_type = self.units[u].unit_type;
        match action {
            0 => None,
            1 => {
                if self.u_grounded_building(u) {
                    None
                } else if target.is_some() {
                    let target_type = self.units[target].unit_type;
                    if self.unit_is_special_beacon(target_type) || self.ut_powerup(target_type) {
                        Some(OrderId::Move)
                    } else if self.unit_target_is_enemy(u, target) {
                        Some(OrderId::AttackDefault)
                    } else if self.unit_provides_space(target)
                        && self.unit_can_load_target(target, u)
                    {
                        Some(OrderId::EnterTransport)
                    } else if self.u_burrowed(target) {
                        Some(OrderId::Move)
                    } else {
                        Some(OrderId::Follow)
                    }
                } else if target_unit_type.is_some() {
                    Some(OrderId::RightClickAction)
                } else {
                    Some(OrderId::Move)
                }
            }
            2 => {
                if self.u_grounded_building(u) {
                    if self.unit_is_factory(u) {
                        if target.is_some() {
                            Some(OrderId::RallyPointUnit)
                        } else {
                            Some(OrderId::RallyPointTile)
                        }
                    } else {
                        None
                    }
                } else if target.is_some() {
                    if self.unit_provides_space(u) && self.unit_can_load_target(u, target) {
                        Some(OrderId::PickupTransport)
                    } else if self.unit_provides_space(target)
                        && self.unit_can_load_target(target, u)
                    {
                        Some(OrderId::EnterTransport)
                    } else if self.u_burrowed(target) {
                        Some(OrderId::Move)
                    } else if self.unit_is_queen(u_type)
                        && !self.u_invincible(target)
                        && self.unit_can_be_infested(target)
                    {
                        Some(OrderId::CastInfestation)
                    } else if self.unit_is(u_type, UnitTypeId::TerranMedic) {
                        Some(OrderId::HealMove)
                    } else {
                        Some(OrderId::Follow)
                    }
                } else if self.unit_is_queen(u_type) && target_unit_type.is_some() {
                    Some(OrderId::RightClickAction)
                } else {
                    Some(OrderId::Move)
                }
            }
            3 => {
                if target.is_none()
                    || self.unit_is_special_beacon(self.units[target].unit_type)
                    || self.ut_powerup(self.units[target].unit_type)
                {
                    Some(self.ut(u_type).return_to_idle)
                } else if self.unit_target_is_enemy(u, target) {
                    Some(OrderId::AttackDefault)
                } else {
                    Some(self.ut(u_type).return_to_idle)
                }
            }
            4 => {
                let o = if target.is_some() {
                    self.get_default_gather_order(u, target)
                } else {
                    None
                };
                if o.is_some() {
                    o
                } else {
                    self.get_default_order(1, u, pos, target, target_unit_type)
                }
            }
            5 => {
                if target.is_none() {
                    return self.get_default_order(1, u, pos, target, target_unit_type);
                }
                let order = self.get_default_gather_order(u, target);
                if order.is_some() {
                    return order;
                }
                let target_type = self.units[target].unit_type;
                if self.u_grounded_building(target) && !self.u_completed(target) {
                    if self.units[target].owner == self.units[u].owner
                        && self.unit_race(target_type) == RACE_TERRAN
                    {
                        if !self.ut_addon(target_type) {
                            let connected = self.units[target].connected_unit;
                            if connected.is_none()
                                || self.units[connected].order_target.unit != target
                            {
                                return Some(OrderId::ConstructingBuilding);
                            }
                        }
                    }
                } else if self.alliances[self.units[u].owner as usize]
                    [self.units[target].owner as usize]
                    != 0
                {
                    let can_enter =
                        self.unit_provides_space(target) && self.unit_can_load_target(target, u);
                    if (self.ut_building(target_type) || !can_enter)
                        && self.unit_race(target_type) == RACE_TERRAN
                        && self.ut_mechanical(target_type)
                        && self.u_completed(target)
                        && self.units[target].hp < self.ut(target_type).hitpoints
                    {
                        return Some(OrderId::Repair);
                    } else if can_enter {
                        return Some(OrderId::EnterTransport);
                    }
                }
                self.get_default_order(1, u, pos, target, target_unit_type)
            }
            6 => None,
            _ => panic!("get_default_order: unknown action {}", action),
        }
    }

    pub(crate) fn default_action(&mut self, u: UnitId) -> usize {
        let mut action: usize;
        if self.ut(self.units[u].unit_type).id == UnitTypeId::ZergLurker && self.u_burrowed(u) {
            action = 3;
        } else {
            action = self.ut(self.units[u].unit_type).right_click_action as usize;
            if action == 0 && self.u_grounded_building(u) && self.unit_is_factory(u) {
                action = 2;
            }
        }
        if self.u_hallucination(u) {
            if action == 4 || action == 5 {
                action = 1;
            }
        }
        action
    }

    pub(crate) fn order_SelfDestructing(&mut self, u: UnitId) {
        self.kill_unit(u);
    }

    pub(crate) fn order_Stop(&mut self, u: UnitId) {
        self.stop_unit(u);
        let move_target_pos = self.units[u].move_target.pos;
        self.set_next_target_waypoint(FlingyId::Unit(u), move_target_pos);
        self.iscript_run_to_idle(u);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_Move(&mut self, u: UnitId) {
        if self.units[u].order_state == 0 {
            if self.units[u].order_target.unit.is_some() {
                let target = self.units[u].order_target.unit;
                self.move_to_target_reset(u, target);
            } else {
                let order_pos = self.units[u].order_target.pos;
                self.set_unit_move_target(u, order_pos);
                let order_pos = self.units[u].order_target.pos;
                self.set_next_target_waypoint(FlingyId::Unit(u), order_pos);
            }
            self.units[u].order_state = 1;
        } else {
            if self.unit_is_at_move_target(FlingyId::Unit(u)) {
                self.order_done(u, OrderTarget::default());
            }
        }
    }

    pub(crate) fn order_Nothing(&mut self, u: UnitId) {
        if !self.unit_order_queue[u.idx()].is_empty() {
            self.activate_next_order(u);
        }
    }

    pub(crate) fn order_Die(&mut self, u: UnitId) {
        if self.units[u].user_action_flags & 4 != 0 {
            self.hide_unit(u, true);
        }
        let subunit = self.units[u].subunit;
        if subunit.is_some() {
            let subunit_sprite = self.units[subunit].sprite;
            let main_image = self.sprites[subunit_sprite].main_image;
            if main_image.is_some() {
                self.sprites[subunit_sprite]
                    .images
                    .remove(&mut self.image_links, main_image);
                let sprite = self.units[u].sprite;
                self.sprites[sprite]
                    .images
                    .push_front(&mut self.image_links, main_image);
                self.images[main_image].sprite = sprite;
                self.i_unset_flag(main_image, image_flags::HAS_DIRECTIONAL_FRAMES);
            }
            self.destroy_unit(subunit);
            self.units[u].subunit = UnitId::NONE;
        }
        self.units[u].order_state = 1;
        if !self.us_hidden(ThingyRef::Unit(u))
            && (!self.u_hallucination(u) || self.u_lifetime_expired(u))
        {
            let sprite = self.units[u].sprite;
            self.sprite_run_anim(sprite, Anim::Death);
            self.destroy_unit_impl(u);
        } else {
            if self.u_hallucination(u) {
                self.play_sound(619, None, u, false);
                let position = self.sprites[self.units[u].sprite].position;
                let t =
                    self.create_thingy(SpriteTypeId::SPRITEID_Hallucination_Death1, position, 0);
                if t.is_some() {
                    let t_sprite = self.thingies[t].sprite;
                    self.sprites[t_sprite].elevation_level =
                        self.sprites[self.units[u].sprite].elevation_level + 1;
                    if !self.us_hidden(ThingyRef::Thingy(t)) {
                        let visibility =
                            self.tile_visibility(self.sprites[t_sprite].position) as i32;
                        self.set_sprite_visibility(t_sprite, visibility);
                    }
                }
            }
            self.hide_unit(u, true);
            self.destroy_unit(u);
        }
    }

    pub(crate) fn order_ResetCollision(&mut self, u: UnitId) {
        let sprite = self.units[u].sprite;
        self.sprites[sprite].elevation_level = self.ut(self.units[u].unit_type).elevation_level;
        self.u_unset_status_flag(u, unit_status::GATHERING);
        self.u_unset_status_flag(u, unit_status::NO_COLLIDE);
        self.u_set_status_flag(u, unit_status::GROUND_UNIT);
        self.check_unit_collision(u);
        self.reset_movement_state(u);
        if self.unit_order_queue[u.idx()].is_empty() {
            let return_to_idle = self.ut(self.units[u].unit_type).return_to_idle;
            self.set_queued_order(u, false, return_to_idle, OrderTarget::default());
        }
        self.u_unset_status_flag(u, unit_status::ORDER_NOT_INTERRUPTIBLE);
        self.order_done(u, OrderTarget::default());
    }

    pub(crate) fn order_Follow(&mut self, u: UnitId) {
        let target = self.units[u].order_target.unit;
        if target.is_none() {
            self.order_done(u, OrderTarget::default());
            return;
        }
        if self.units[u].order_state == 0 {
            self.move_to_target_reset(u, target);
            if self.unit_is_nydus(self.units[target].unit_type) {
                if self.unit_can_enter_nydus(u, target) {
                    self.set_unit_order_on_unit(u, OrderId::EnterNydusCanal, target);
                    return;
                }
            } else if self.unit_is(
                self.units[target].unit_type,
                UnitTypeId::ProtossShieldBattery,
            ) {
                if self.unit_can_use_shield_battery(u, target) {
                    self.set_unit_order_on_unit(u, OrderId::RechargeShieldsUnit, target);
                    return;
                }
            }
            self.units[u].order_state = 1;
        }
        if self.units[u].main_order_timer == 0 {
            self.units[u].main_order_timer = 7;
            if self.unit_target_is_enemy(u, target) && self.unit_can_attack_target(u, target) {
                self.set_unit_order(u, OrderId::Guard);
                return;
            }
            if !self.u_flying(u) {
                if !self.unit_can_reach_unit(u, target) {
                    self.stop_unit(u);
                    let move_target_pos = self.units[u].move_target.pos;
                    self.set_next_target_waypoint(FlingyId::Unit(u), move_target_pos);
                    return;
                }
            }
            if self.unit_is_rescuable(target) {
                if !self.unit_target_in_range(u, target, 1) {
                    self.move_to_target_reset(u, target);
                    return;
                }
            }
            if !self.unit_target_in_range(u, target, 32 * 3) {
                self.try_follow_unit(u, target);
                return;
            }
            if !self.u_grounded_building(target) && self.unit_order_queue[u.idx()].is_empty() {
                self.stop_unit(u);
                let move_target_pos = self.units[u].move_target.pos;
                self.set_next_target_waypoint(FlingyId::Unit(u), move_target_pos);
                return;
            }
            self.order_done(u, OrderTarget::default());
        }
    }

    pub(crate) fn order_Neutral(&mut self, u: UnitId) {
        let target = self.units[u].auto_target_unit;
        if target.is_some() {
            self.units[u].auto_target_unit = UnitId::NONE;
            if !self.us_hidden(ThingyRef::Unit(target))
                && !self.unit_target_is_undetected(u, target)
                && self.units[target].owner != self.units[u].owner
            {
                let owner = self.units[u].owner as usize;
                let target_owner = self.units[target].owner as usize;
                self.players[owner].controller = CONTROLLER_COMPUTER_GAME;
                self.alliances[owner][target_owner] = 0;
                self.alliances[target_owner][owner] = 0;
                panic!(
                    "a neutral unit attacked something. this triggers computer player behavior which is not supported yet :("
                );
            }
        }
    }

    pub(crate) fn stop_flingy(&mut self, u: FlingyId) {
        if self.u_movement_flag(u, 4) {
            return;
        }
        self.u_unset_movement_flag(u, 0x10);
        self.u_unset_movement_flag(u, 0x20);
        self.u_unset_movement_flag(u, 0x40);
        let position = self.fl(u).position;
        self.fl_mut(u).move_target.pos = position;
        self.fl_mut(u).move_target.unit = UnitId::NONE;
        self.fl_mut(u).next_movement_waypoint = position;
        if self.u_movement_flag(u, 2) && self.fl(u).flingy_movement_type == 0 {
            let d = self.unit_halt_distance(u);
            let offset = self.direction_xy_fp8(self.fl(u).next_velocity_direction, d);
            let move_target = self.to_xy(self.fl(u).exact_position + offset);
            self.fl_mut(u).move_target.pos = move_target;
            self.fl_mut(u).next_movement_waypoint = move_target;
            if !self.unit_is_at_move_target(u) {
                self.u_set_movement_flag(u, 4);
            }
        }
    }

    pub(crate) fn stop_unit(&mut self, u: UnitId) {
        if self.units[u].pathing_flags & 2 != 0 {
            self.units[u].pathing_flags |= 4;
        }
        self.stop_flingy(FlingyId::Unit(u));
        let move_target = self.restrict_move_target_to_valid_bounds(
            self.units[u].unit_type,
            self.units[u].move_target.pos,
        );
        if self.units[u].move_target.pos != move_target {
            self.units[u].move_target.pos = move_target;
            self.units[u].next_movement_waypoint = move_target;
        }
        self.units[u].move_target_timer = 15;
    }

    pub(crate) fn order_done(&mut self, u: UnitId, target: OrderTarget) {
        if !self.unit_order_queue[u.idx()].is_empty() {
            self.units[u].user_action_flags |= 1;
            self.activate_next_order(u);
        } else {
            let order_type = self.ut(self.units[u].unit_type).return_to_idle;
            self.set_unit_order_with_target(u, order_type, target);
        }
    }

    pub(crate) fn set_next_target_waypoint(&mut self, u: FlingyId, pos: Xy) {
        if self.fl(u).next_target_waypoint == pos {
            return;
        }
        self.fl_mut(u).next_target_waypoint = pos;
    }

    pub(crate) fn move_to_target(&mut self, u: UnitId, target: UnitId) {
        let target_pos = self.sprites[self.units[target].sprite].position;
        let move_target_pos = self.units[u].move_target.pos;
        if self.units[u].move_target.unit == target
            && (move_target_pos == target_pos
                || self.unit_pos_is_bordering_target(u, move_target_pos, target))
        {
            self.u_unset_status_flag(u, unit_status::IMMOVABLE);
        } else {
            self.set_unit_move_target_unit(u, target);
        }
    }

    pub(crate) fn move_to_target_reset(&mut self, u: UnitId, target: UnitId) {
        self.move_to_target(u, target);
        let pos = self.sprites[self.units[target].sprite].position;
        self.set_next_target_waypoint(FlingyId::Unit(u), pos);
    }

    pub(crate) fn is_facing_next_target_waypoint(&self, u: UnitId, angle: Fp8) -> bool {
        if self.units[u].position == self.units[u].next_target_waypoint {
            return true;
        }
        let d = self.units[u].heading
            - self.xy_direction(
                self.units[u].next_target_waypoint - self.sprites[self.units[u].sprite].position,
            );
        if Fp8(d.0 as i32).abs() <= angle {
            return true;
        }
        false
    }

    pub(crate) fn try_follow_unit(&mut self, u: UnitId, target: UnitId) -> bool {
        if self.units[u].move_target_timer != 0 {
            return true;
        }
        if !self.unit_target_is_visible(u, target) {
            if !self.unit_target_in_range(u, target, 32 * 14) {
                if self.unit_is_at_move_target(FlingyId::Unit(u)) && !self.u_immovable(u) {
                    self.order_done(u, OrderTarget::default());
                    return false;
                }
                return true;
            }
        }
        self.move_to_target(u, target);
        true
    }

    pub(crate) fn follow_ahead_of_unit(&mut self, u: UnitId, target: UnitId) {
        if self.units[u].move_target_timer != 0 {
            return;
        }
        if self.unit_can_see_target(u, target) & self.u_movement_flag(FlingyId::Unit(target), 2) {
            let mut move_target = self.sprites[self.units[target].sprite].position;
            let halt_distance = self.unit_halt_distance(FlingyId::Unit(u));
            let offset = self.direction_xy_fp8(
                self.units[target].next_velocity_direction,
                halt_distance.mul_int(3),
            );
            let pos = self.sprites[self.units[target].sprite].position + self.to_xy(offset);
            if self.is_in_map_bounds(pos) {
                move_target = pos;
            }
            self.set_unit_move_target(u, move_target);
        } else {
            self.try_follow_unit(u, target);
        }
    }

    pub(crate) fn is_at_next_target_waypoint_or_within_attack_angle(&self, u: UnitId) -> bool {
        if self.units[u].position == self.units[u].next_target_waypoint {
            return true;
        }
        let weapon = self.unit_ground_weapon(u);
        if let Some(weapon) = weapon {
            let d = self.units[u].heading
                - self.xy_direction(
                    self.units[u].next_target_waypoint
                        - self.sprites[self.units[u].sprite].position,
                );
            let heading_error = Fp8(d.0 as i32).abs();
            if heading_error <= self.wt(weapon).attack_angle {
                return true;
            }
        }
        false
    }

    pub(crate) fn remove_queued_order(&mut self, u: UnitId, o: OrderNodeId) {
        if self.ordert(self.orders[o].order_type).highlight != -1 {
            self.units[u].order_queue_count -= 1;
        }
        if self.units[u].order_queue_count == -1 {
            self.units[u].order_queue_count = 0;
        }
        self.unit_order_queue[u.idx()].remove(&mut self.order_links, o);
        self.orders_pool.push(&mut self.order_links, o);
        self.active_orders_size = self.active_orders_size.wrapping_sub(1);
    }

    pub(crate) fn create_order(&mut self, order_type: OrderId, target: OrderTarget) -> OrderNodeId {
        let o = self.orders_pool.top(&mut self.order_links);
        if o.is_none() {
            return OrderNodeId::NONE;
        }
        self.orders_pool.pop(&mut self.order_links);
        self.active_orders_size += 1;
        self.orders[o].order_type = order_type;
        self.orders[o].target = target;
        o
    }

    /// `pos` is the order to insert before; NONE means the end of the queue.
    pub(crate) fn queue_order(
        &mut self,
        pos: OrderNodeId,
        u: UnitId,
        order_type: OrderId,
        target: OrderTarget,
    ) {
        let o = self.create_order(order_type, target);
        if o.is_none() {
            self.local_unit_status_error(u, 872);
            return;
        }
        if self.ordert(self.orders[o].order_type).highlight != -1 {
            self.units[u].order_queue_count += 1;
        }
        self.unit_order_queue[u.idx()].insert(&mut self.order_links, pos, o);
    }

    pub(crate) fn queue_order_back(&mut self, u: UnitId, order_type: OrderId, target: OrderTarget) {
        self.queue_order(OrderNodeId::NONE, u, order_type, target);
    }

    pub(crate) fn queue_order_front(
        &mut self,
        u: UnitId,
        order_type: OrderId,
        target: OrderTarget,
    ) {
        let first = self.unit_order_queue[u.idx()].first;
        self.queue_order(first, u, order_type, target);
    }

    pub(crate) fn remove_one_order(&mut self, u: UnitId, order_type: OrderId) {
        let mut it = self.unit_order_queue[u.idx()].first;
        while it.is_some() {
            let o = it;
            if self.orders[o].order_type == order_type {
                self.remove_queued_order(u, o);
                break;
            }
            it = self.order_links[o].next;
        }
    }

    pub(crate) fn set_queued_order(
        &mut self,
        u: UnitId,
        interrupt: bool,
        order_type: OrderId,
        target: OrderTarget,
    ) {
        if self.units[u].order_type == OrderId::Die {
            return;
        }
        while !self.unit_order_queue[u.idx()].is_empty() {
            let o = self.unit_order_queue[u.idx()].last;
            if o.is_none() {
                break;
            }
            let o_type = self.orders[o].order_type;
            if (!interrupt || !self.ordert(o_type).can_be_interrupted) && o_type != order_type {
                break;
            }
            self.remove_queued_order(u, o);
        }
        if order_type == OrderId::Cloak {
            panic!("cloak fixme");
        } else {
            self.queue_order_back(u, order_type, target);
        }
    }

    pub(crate) fn set_secondary_order(&mut self, u: UnitId, order_type: OrderId) {
        if self.units[u].secondary_order_type == Some(order_type) {
            return;
        }
        self.units[u].secondary_order_type = Some(order_type);
        self.units[u].secondary_order_state = 0;
        self.units[u].current_build_unit = UnitId::NONE;
    }

    pub(crate) fn issue_order(
        &mut self,
        u: UnitId,
        mut queue: bool,
        order_type: OrderId,
        mut target: OrderTarget,
    ) {
        if target.unit.is_some() {
            target.position = self.sprites[self.units[target.unit].sprite].position;
        }
        if queue && !self.ordert(order_type).can_be_queued {
            queue = false;
        }
        if queue {
            match self.units[u].order_type {
                OrderId::Guard
                | OrderId::PlayerGuard
                | OrderId::Nothing
                | OrderId::PickupIdle
                | OrderId::Patrol
                | OrderId::MedicIdle => {
                    queue = false;
                }
                _ => {}
            }
        }
        if queue {
            if self.units[u].order_queue_count < 8 && self.active_orders_size < 1800 {
                self.queue_order_back(u, order_type, target);
            }
        } else {
            self.set_unit_order_with_target(u, order_type, target);
        }
    }

    pub(crate) fn iscript_run_to_idle(&mut self, u: UnitId) {
        self.units[u].status_flags &= !unit_status::ISCRIPT_NOBRK;
        let sprite = self.units[u].sprite;
        self.sprites[sprite].flags &= !sprite_flags::ISCRIPT_NOBRK;
        let prev_iscript_unit = self.iscript_unit;
        self.iscript_unit = u;
        let prev_iscript_flingy = self.iscript_flingy;
        self.iscript_flingy = Some(FlingyId::Unit(u));
        let mut anim: Option<Anim> = None;
        let sid = self.sprites[sprite].sprite_type;
        let main_image = self.sprites[sprite].main_image;
        match self.images[main_image].iscript_state.animation {
            Anim::AirAttkInit | Anim::AirAttkRpt => {
                anim = Some(Anim::AirAttkToIdle);
            }
            Anim::AlmostBuilt => {
                if sid == SpriteTypeId::SPRITEID_SCV
                    || sid == SpriteTypeId::SPRITEID_Drone
                    || sid == SpriteTypeId::SPRITEID_Probe
                {
                    anim = Some(Anim::GndAttkToIdle);
                }
            }
            Anim::GndAttkInit | Anim::GndAttkRpt => {
                anim = Some(Anim::GndAttkToIdle);
            }
            Anim::SpecialState1 => {
                if sid == SpriteTypeId::SPRITEID_Medic {
                    anim = Some(Anim::WalkingToIdle);
                }
            }
            Anim::CastSpell => {
                anim = Some(Anim::WalkingToIdle);
            }
            _ => {}
        }
        if let Some(anim) = anim {
            self.sprite_run_anim(sprite, anim);
        }
        self.u_unset_movement_flag(FlingyId::Unit(u), 8);
        self.iscript_flingy = prev_iscript_flingy;
        self.iscript_unit = prev_iscript_unit;
    }

    pub(crate) fn activate_next_order(&mut self, u: UnitId) {
        if self.unit_order_queue[u.idx()].is_empty() {
            return;
        }
        let front = self.unit_order_queue[u.idx()].first;
        if (self.u_order_not_interruptible(u) || self.u_iscript_nobrk(u))
            && self.orders[front].order_type != OrderId::Die
        {
            return;
        }
        let order_type = self.orders[front].order_type;
        let target = self.orders[front].target;
        self.remove_queued_order(u, front);

        self.units[u].user_action_flags &= !1;
        self.u_unset_status_flag(u, unit_status::FLAG_8);
        self.u_unset_status_flag(u, unit_status::READY_TO_ATTACK);
        let can_be_interrupted = self.ordert(order_type).can_be_interrupted;
        self.u_set_status_flag_to(u, unit_status::ORDER_NOT_INTERRUPTIBLE, !can_be_interrupted);
        self.units[u].order_process_timer = 0;
        self.units[u].move_target_timer = 0;

        self.units[u].order_type = order_type;
        self.units[u].order_state = 0;

        if target.unit.is_some() {
            if self.unit_dead(target.unit) || self.units[target.unit].sprite.is_none() {
                panic!("attempt to activate order with dead target");
            }
            let pos = self.sprites[self.units[target.unit].sprite].position;
            self.units[u].order_target.unit = target.unit;
            self.units[u].order_target.pos = pos;
            self.units[u].order_unit_type = None;
        } else {
            self.units[u].order_target.unit = UnitId::NONE;
            self.units[u].order_target.pos = target.position;
            self.units[u].order_unit_type = target.unit_type;
        }
        self.units[u].auto_target_unit = UnitId::NONE;
        self.iscript_run_to_idle(u);
        let subunit = self.units[u].subunit;
        if !self.ut_turret(self.units[u].unit_type)
            && subunit.is_some()
            && self.ut_turret(self.units[subunit].unit_type)
        {
            let unit_type = self.units[u].unit_type;
            let subunit_type = self.units[subunit].unit_type;
            let mut turret_order_type = Some(order_type);
            if order_type == self.ut(unit_type).return_to_idle {
                turret_order_type = Some(self.ut(subunit_type).return_to_idle);
            } else if order_type == self.ut(unit_type).attack_unit {
                turret_order_type = Some(self.ut(subunit_type).attack_unit);
            } else if order_type == self.ut(unit_type).attack_move {
                turret_order_type = Some(self.ut(subunit_type).attack_move);
            } else if !self.ordert(order_type).valid_for_turret {
                turret_order_type = None;
            }
            if let Some(turret_order_type) = turret_order_type {
                self.set_unit_order_with_target(subunit, turret_order_type, target);
            }
        }
    }

    pub(crate) fn set_unit_order(&mut self, u: UnitId, order_type: OrderId) {
        self.units[u].user_action_flags |= 1;
        self.set_queued_order(u, true, order_type, OrderTarget::default());
        self.activate_next_order(u);
    }

    pub(crate) fn set_unit_order_with_target(
        &mut self,
        u: UnitId,
        order_type: OrderId,
        target: OrderTarget,
    ) {
        self.units[u].user_action_flags |= 1;
        self.set_queued_order(u, true, order_type, target);
        self.activate_next_order(u);
    }

    pub(crate) fn set_unit_order_on_unit(
        &mut self,
        u: UnitId,
        order_type: OrderId,
        target_unit: UnitId,
    ) {
        self.units[u].user_action_flags |= 1;
        let mut target = OrderTarget::default();
        target.unit = target_unit;
        if target_unit.is_some() {
            target.position = self.sprites[self.units[target_unit].sprite].position;
        }
        self.set_queued_order(u, true, order_type, target);
        self.activate_next_order(u);
    }

    pub(crate) fn set_unit_order_at(&mut self, u: UnitId, order_type: OrderId, position: Xy) {
        self.units[u].user_action_flags |= 1;
        let mut target = OrderTarget::default();
        target.position = position;
        self.set_queued_order(u, true, order_type, target);
        self.activate_next_order(u);
    }
}
