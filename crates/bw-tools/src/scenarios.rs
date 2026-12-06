//! Generates replay files that exercise game features real replays rarely reach: small flat maps
//! with units placed and tech researched, plus scripted commands. Both openbw and the Rust port
//! read these as ordinary replays, so openbw stays the reference.
use bw_formats::write::{write_map, write_replay};
use bw_sim::arena::UnitId;
use bw_types::ids::*;
use bw_types::map::*;
use bw_types::rules::GameData;
use std::rc::Rc;

const MAP_TILES: i32 = 64;
const NO_TARGET: u16 = 0;
/// The number a replay command uses for "no unit type".
const NO_UNIT_TYPE: u16 = 228;

#[derive(Clone)]
struct PlacedUnit {
    ty: UnitTypeId,
    x: i32,
    y: i32,
    owner: i32,
    hp_percent: i32,
    shield_percent: i32,
}

#[derive(Clone)]
enum Cmd {
    /// An order at a position or on a unit, by the index in the scenario's unit list.
    Order(OrderId, (i32, i32), Option<usize>),
    Default((i32, i32), Option<usize>),
    Build(OrderId, (i32, i32), UnitTypeId),
    Train(UnitTypeId),
    Stop,
    Hold,
    MorphDarkArchon,
    CancelNuke,
    CancelAddon,
    TrainFighter,
    ReaverStop,
    Cheat(u32),
    SetHp(usize, i32),
    SetShield(usize, i32),
    SetEnergy(usize, i32),
    SetUpgrade(i32, UpgradeTypeId, i8),
}

#[derive(Clone)]
struct Step {
    frame: i32,
    owner: i32,
    selection: Vec<usize>,
    cmd: Cmd,
}

struct Scenario {
    name: String,
    races: [i32; 2],
    units: Vec<PlacedUnit>,
    steps: Vec<Step>,
    triggers: Vec<Trigger>,
    locations: Vec<MapLocation>,
    frames: i32,
    /// Random commands are added from this seed, instead of scripted steps.
    fuzz_seed: Option<u32>,
}

impl Scenario {
    fn new(name: &str, races: [i32; 2], frames: i32) -> Scenario {
        Scenario {
            name: name.into(),
            races,
            units: Vec::new(),
            steps: Vec::new(),
            triggers: Vec::new(),
            locations: Vec::new(),
            frames,
            fuzz_seed: None,
        }
    }
    /// Places a unit and returns its number for use in commands.
    fn unit(&mut self, ty: UnitTypeId, x: i32, y: i32, owner: i32) -> usize {
        self.units.push(PlacedUnit {
            ty,
            x,
            y,
            owner,
            hp_percent: 100,
            shield_percent: 100,
        });
        self.units.len() - 1
    }
    /// Places a building by its top-left tile, so it lines up with the tile grid.
    fn building(&mut self, d: &GameData, ty: UnitTypeId, tile: (i32, i32), owner: i32) -> usize {
        let size = d.units[ty as usize].placement_size;
        self.unit(
            ty,
            tile.0 * 32 + size.x / 2,
            tile.1 * 32 + size.y / 2,
            owner,
        )
    }
    fn step(&mut self, frame: i32, owner: i32, selection: &[usize], cmd: Cmd) {
        self.steps.push(Step {
            frame,
            owner,
            selection: selection.to_vec(),
            cmd,
        });
    }
}

const ZERG: i32 = 0;
const TERRAN: i32 = 1;
const PROTOSS: i32 = 2;

/// A caster using an order on a target unit, and on the ground beside it.
fn spell(
    caster_race: i32,
    name: &str,
    caster: UnitTypeId,
    order: OrderId,
    target: UnitTypeId,
    on_unit: bool,
) -> Scenario {
    let mut s = Scenario::new(name, [caster_race, TERRAN], 500);
    let c = s.unit(caster, 600, 600, 0);
    let t = s.unit(target, 760, 600, 1);
    let bystander = s.unit(UnitTypeId::TerranMarine, 780, 640, 1);
    let _ = bystander;
    s.step(
        10,
        0,
        &[c],
        Cmd::Order(order, (760, 600), if on_unit { Some(t) } else { None }),
    );
    s
}

fn all_scenarios(d: &GameData) -> Vec<Scenario> {
    use OrderId as O;
    use UnitTypeId as U;
    let mut all = vec![
        spell(
            TERRAN,
            "lockdown",
            U::TerranGhost,
            O::CastLockdown,
            U::TerranSiegeTankTankMode,
            true,
        ),
        spell(
            TERRAN,
            "optical_flare",
            U::TerranMedic,
            O::CastOpticalFlare,
            U::TerranMarine,
            true,
        ),
        spell(
            TERRAN,
            "yamato",
            U::TerranBattlecruiser,
            O::FireYamatoGun,
            U::TerranGoliath,
            true,
        ),
        spell(
            TERRAN,
            "move_to_yamato",
            U::TerranBattlecruiser,
            O::MoveToFireYamatoGun,
            U::TerranGoliath,
            true,
        ),
        spell(
            ZERG,
            "dark_swarm",
            U::ZergDefiler,
            O::CastDarkSwarm,
            U::TerranMarine,
            false,
        ),
        spell(
            ZERG,
            "plague",
            U::ZergDefiler,
            O::CastPlague,
            U::TerranMarine,
            false,
        ),
        spell(
            ZERG,
            "ensnare",
            U::ZergQueen,
            O::CastEnsnare,
            U::TerranMarine,
            false,
        ),
        spell(
            ZERG,
            "parasite",
            U::ZergQueen,
            O::CastParasite,
            U::TerranMarine,
            true,
        ),
        spell(
            ZERG,
            "broodlings",
            U::ZergQueen,
            O::CastSpawnBroodlings,
            U::TerranMarine,
            true,
        ),
        spell(
            PROTOSS,
            "hallucination",
            U::ProtossHighTemplar,
            O::CastHallucination,
            U::TerranMarine,
            true,
        ),
        spell(
            PROTOSS,
            "disruption_web",
            U::ProtossCorsair,
            O::CastDisruptionWeb,
            U::TerranMarine,
            false,
        ),
        spell(
            PROTOSS,
            "mind_control",
            U::ProtossDarkArchon,
            O::CastMindControl,
            U::TerranGoliath,
            true,
        ),
        spell(
            PROTOSS,
            "feedback",
            U::ProtossDarkArchon,
            O::CastFeedback,
            U::TerranGhost,
            true,
        ),
        spell(
            PROTOSS,
            "maelstrom",
            U::ProtossDarkArchon,
            O::CastMaelstrom,
            U::ZergHydralisk,
            false,
        ),
    ];

    // Each status effect, then Restoration removing them all from one unit.
    let mut s = Scenario::new("restoration_all", [TERRAN, ZERG], 900);
    // Far enough that the area spells below cannot freeze or kill the medic before it casts.
    let medic = s.unit(U::TerranMedic, 1100, 600, 0);
    // Battlecruisers can take the status effects without dying before Restoration lands.
    let victim = s.unit(U::TerranBattlecruiser, 650, 600, 0);
    let ghost = s.unit(U::TerranGhost, 560, 560, 1);
    let vessel = s.unit(U::TerranScienceVessel, 700, 560, 1);
    let queen = s.unit(U::ZergQueen, 560, 640, 1);
    let defiler = s.unit(U::ZergDefiler, 700, 640, 1);
    let archon = s.unit(U::ProtossDarkArchon, 720, 700, 1);
    let devourer = s.unit(U::ZergDevourer, 560, 500, 1);
    s.step(
        5,
        1,
        &[ghost],
        Cmd::Order(O::CastLockdown, (650, 600), Some(victim)),
    );
    s.step(
        30,
        1,
        &[vessel],
        Cmd::Order(O::CastIrradiate, (650, 600), Some(victim)),
    );
    s.step(
        40,
        1,
        &[queen],
        Cmd::Order(O::CastEnsnare, (650, 600), None),
    );
    s.step(
        60,
        1,
        &[defiler],
        Cmd::Order(O::CastPlague, (650, 600), None),
    );
    s.step(
        70,
        1,
        &[queen],
        Cmd::Order(O::CastParasite, (650, 600), Some(victim)),
    );
    s.step(
        80,
        1,
        &[archon],
        Cmd::Order(O::CastMaelstrom, (650, 600), None),
    );
    s.step(
        5,
        1,
        &[devourer],
        Cmd::Order(O::AttackDefault, (650, 600), Some(victim)),
    );
    s.step(
        110,
        0,
        &[medic],
        Cmd::Order(O::CastRestoration, (650, 600), Some(victim)),
    );
    all.push(s);

    // Devourer acid spores stacking on one target.
    let mut s = Scenario::new("acid_spores", [ZERG, TERRAN], 500);
    let devourer = s.unit(U::ZergDevourer, 500, 500, 0);
    let bc = s.unit(U::TerranBattlecruiser, 600, 500, 1);
    s.step(
        5,
        0,
        &[devourer],
        Cmd::Order(O::AttackDefault, (600, 500), Some(bc)),
    );
    all.push(s);

    // A reaver stopped while its scarab is flying, which makes the scarab destroy itself.
    let mut s = Scenario::new("reaver_stop", [PROTOSS, TERRAN], 400);
    let reaver = s.unit(U::ProtossReaver, 500, 500, 0);
    let target = s.unit(U::TerranMarine, 700, 500, 1);
    s.step(5, 0, &[reaver], Cmd::TrainFighter);
    s.step(
        120,
        0,
        &[reaver],
        Cmd::Order(O::AttackDefault, (700, 500), Some(target)),
    );
    s.step(140, 0, &[reaver], Cmd::ReaverStop);
    all.push(s);

    // Nuke: train in a silo attached to a command center, then launch.
    for (name, cancel) in [("nuke", false), ("nuke_cancel", true)] {
        let mut s = Scenario::new(name, [TERRAN, ZERG], 2400);
        let cc = s.building(d, U::TerranCommandCenter, (20, 20), 0);
        let silo = s.building(d, U::TerranNuclearSilo, (24, 21), 0);
        s.building(d, U::TerranScienceFacility, (28, 20), 0);
        s.building(d, U::TerranCovertOps, (32, 21), 0);
        let ghost = s.unit(U::TerranGhost, 900, 900, 0);
        s.unit(U::ZergHatchery, 1200, 900, 1);
        s.step(5, 0, &[silo], Cmd::Train(U::TerranNuclearMissile));
        s.step(5, 0, &[cc], Cmd::Stop);
        s.step(
            200,
            0,
            &[ghost],
            Cmd::Order(O::NukePaint, (1100, 900), None),
        );
        if cancel {
            s.step(350, 0, &[ghost], Cmd::CancelNuke);
        }
        all.push(s);
    }

    // Starting an add-on and cancelling it.
    let mut s = Scenario::new("cancel_addon", [TERRAN, ZERG], 300);
    let cc = s.building(d, U::TerranCommandCenter, (20, 20), 0);
    s.step(
        5,
        0,
        &[cc],
        Cmd::Build(O::PlaceAddon, (24, 21), U::TerranComsatStation),
    );
    s.step(40, 0, &[cc], Cmd::CancelAddon);
    all.push(s);

    // Infesting a damaged command center, then training from it.
    let mut s = Scenario::new("infest", [ZERG, TERRAN], 1500);
    let queen = s.unit(U::ZergQueen, 500, 600, 0);
    let cc = s.building(d, U::TerranCommandCenter, (20, 18), 1);
    s.units[cc].hp_percent = 30;
    s.step(
        10,
        0,
        &[queen],
        Cmd::Order(O::CastInfestation, (700, 600), Some(cc)),
    );
    s.step(700, 0, &[cc], Cmd::Train(U::ZergInfestedTerran));
    all.push(s);

    // Nydus canal: build the exit, then walk through.
    let mut s = Scenario::new("nydus", [ZERG, TERRAN], 900);
    s.building(d, U::ZergHatchery, (10, 10), 0);
    s.building(d, U::ZergHatchery, (40, 40), 0);
    let canal = s.building(d, U::ZergNydusCanal, (15, 10), 0);
    let ling = s.unit(U::ZergZergling, 450, 420, 0);
    s.step(
        20,
        0,
        &[canal],
        Cmd::Build(O::BuildNydusExit, (45, 40), U::ZergNydusCanal),
    );
    s.step(120, 0, &[ling], Cmd::Default((500, 340), Some(canal)));
    all.push(s);

    // Suicide attackers: on a unit, on a location, and holding position.
    let mut s = Scenario::new("suicide", [ZERG, TERRAN], 700);
    let scourge = s.unit(U::ZergScourge, 500, 500, 0);
    let bc = s.unit(U::TerranBattlecruiser, 650, 500, 1);
    let infested = s.unit(U::ZergInfestedTerran, 500, 700, 0);
    let barracks = s.building(d, U::TerranBarracks, (20, 21), 1);
    let scourge2 = s.unit(U::ZergScourge, 500, 900, 0);
    let infested2 = s.unit(U::ZergInfestedTerran, 500, 1000, 0);
    let scourge3 = s.unit(U::ZergScourge, 500, 1100, 0);
    s.unit(U::TerranWraith, 620, 1100, 1);
    s.step(
        5,
        0,
        &[scourge],
        Cmd::Order(O::AttackDefault, (650, 500), Some(bc)),
    );
    s.step(
        5,
        0,
        &[infested],
        Cmd::Order(O::AttackDefault, (700, 700), Some(barracks)),
    );
    s.step(
        5,
        0,
        &[scourge2],
        Cmd::Order(O::AttackDefault, (900, 900), None),
    );
    s.step(
        5,
        0,
        &[infested2],
        Cmd::Order(O::AttackDefault, (900, 1000), None),
    );
    s.step(5, 0, &[scourge3], Cmd::Hold);
    s.step(5, 0, &[infested2], Cmd::Hold);
    all.push(s);

    // Queen holding position.
    let mut s = Scenario::new("queen_hold", [ZERG, TERRAN], 200);
    let queen = s.unit(U::ZergQueen, 500, 500, 0);
    s.unit(U::TerranMarine, 600, 500, 1);
    s.step(5, 0, &[queen], Cmd::Hold);
    all.push(s);

    // Recall.
    let mut s = Scenario::new("recall", [PROTOSS, TERRAN], 500);
    let arbiter = s.unit(U::ProtossArbiter, 400, 400, 0);
    s.unit(U::ProtossZealot, 1000, 1000, 0);
    s.unit(U::ProtossDragoon, 1020, 1000, 0);
    s.step(
        5,
        0,
        &[arbiter],
        Cmd::Order(O::CastRecall, (1010, 1000), None),
    );
    all.push(s);

    // Consume.
    let mut s = Scenario::new("consume", [ZERG, TERRAN], 400);
    let defiler = s.unit(U::ZergDefiler, 500, 500, 0);
    let ling = s.unit(U::ZergZergling, 560, 500, 0);
    s.step(
        5,
        0,
        &[defiler],
        Cmd::Order(O::CastConsume, (560, 500), Some(ling)),
    );
    all.push(s);

    // Merging two dark templar, and using cheat and test commands.
    let mut s = Scenario::new("dark_archon_merge", [PROTOSS, TERRAN], 700);
    let a = s.unit(U::ProtossDarkTemplar, 500, 500, 0);
    let b = s.unit(U::ProtossDarkTemplar, 540, 500, 0);
    s.step(5, 0, &[a, b], Cmd::MorphDarkArchon);
    all.push(s);

    let mut s = Scenario::new("cheats", [TERRAN, ZERG], 100);
    let m = s.unit(U::TerranMarine, 500, 500, 0);
    let g = s.unit(U::TerranGhost, 540, 500, 0);
    let z = s.unit(U::ProtossZealot, 580, 500, 1);
    s.step(5, 0, &[m], Cmd::Cheat(0));
    s.step(6, 0, &[m], Cmd::SetHp(m, 5));
    s.step(7, 0, &[m], Cmd::SetShield(z, 3));
    s.step(8, 0, &[m], Cmd::SetEnergy(g, 7));
    s.step(
        9,
        0,
        &[m],
        Cmd::SetUpgrade(0, UpgradeTypeId::TerranInfantryArmor, 2),
    );
    all.push(s);

    // Shield battery, on a damaged zealot.
    let mut s = Scenario::new("shield_battery", [PROTOSS, TERRAN], 500);
    s.building(d, U::ProtossPylon, (20, 20), 0);
    let battery = s.building(d, U::ProtossShieldBattery, (22, 20), 0);
    let zealot = s.unit(U::ProtossZealot, 600, 760, 0);
    s.units[zealot].shield_percent = 10;
    s.step(50, 0, &[zealot], Cmd::Default((720, 660), Some(battery)));
    s.step(
        50,
        0,
        &[battery],
        Cmd::Order(O::RechargeShieldsBattery, (600, 760), Some(zealot)),
    );
    all.push(s);

    // Orders that are normally only reached in special situations, issued directly.
    for (name, race, ty, order, target) in [
        (
            "order_move_to_infest",
            ZERG,
            U::ZergQueen,
            O::MoveToInfest,
            U::TerranCommandCenter,
        ),
        (
            "order_move_to_repair",
            TERRAN,
            U::TerranSCV,
            O::MoveToRepair,
            U::TerranGoliath,
        ),
        (
            "order_carrier_move",
            PROTOSS,
            U::ProtossCarrier,
            O::CarrierMoveToAttack,
            U::TerranMarine,
        ),
        (
            "order_reaver_move",
            PROTOSS,
            U::ProtossReaver,
            O::ReaverMoveToAttack,
            U::TerranMarine,
        ),
        (
            "order_nuke_unit",
            TERRAN,
            U::TerranGhost,
            O::NukeUnit,
            U::TerranMarine,
        ),
        (
            "order_nuke_strike",
            TERRAN,
            U::TerranGhost,
            O::CastNuclearStrike,
            U::TerranMarine,
        ),
        (
            "order_suicide_location",
            ZERG,
            U::ZergScourge,
            O::SuicideLocation,
            U::TerranWraith,
        ),
        (
            "order_reaver_carrier_move",
            PROTOSS,
            U::ProtossReaver,
            O::ReaverCarrierMove,
            U::TerranMarine,
        ),
    ] {
        all.push(spell(race, name, ty, order, target, true));
    }

    // A neutral player's units.
    let mut s = Scenario::new("neutral_units", [TERRAN, ZERG], 200);
    s.unit(U::TerranMarine, 500, 500, 11);
    s.unit(U::ProtossZealot, 540, 500, 0);
    all.push(s);

    all.extend(trigger_scenarios());
    all
}

/// The game's own random number formula, so a seed always gives the same scenario.
struct Rng(u32);

impl Rng {
    fn next(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(22695477).wrapping_add(1);
        ((self.0 >> 16) & 0x7fff) % n
    }
}

/// Unit types the game can place on a map. Some special types stop the game at map load.
fn placeable_types(data: &Rc<GameData>, melee: &[Trigger]) -> Vec<UnitTypeId> {
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut good = Vec::new();
    for id in 0..202u16 {
        let ty = UnitTypeId::from_raw(id as i32).unwrap();
        let mut s = Scenario::new("probe", [TERRAN, ZERG], 1);
        if data.units[id as usize].flags & bw_types::rules::unit_flags::BUILDING != 0 {
            s.building(data, ty, (20, 20), 0);
        } else {
            s.unit(ty, 700, 700, 0);
        }
        let mut replay = base_replay(data, &s);
        replay.frame_count = 1;
        let sim_data = data.clone();
        let loaded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::start_sim(sim_data, &replay, melee)
        }));
        // A turret placed alone has no body to sit on and crashes the game when given orders.
        if loaded.is_ok()
            && data.units[id as usize].flags & bw_types::rules::unit_flags::TURRET == 0
        {
            good.push(ty);
        }
    }
    std::panic::set_hook(quiet);
    good
}

fn fuzz_scenario(d: &GameData, types: &[UnitTypeId], seed: u32) -> Scenario {
    let mut rng = Rng(seed);
    let races = [rng.next(3) as i32, rng.next(3) as i32];
    let mut s = Scenario::new(&format!("fuzz_{seed}"), races, 4000);
    s.fuzz_seed = Some(seed);
    for owner in 0..2 {
        for _ in 0..40 {
            let ty = types[rng.next(types.len() as u32) as usize];
            if d.units[ty as usize].flags & bw_types::rules::unit_flags::BUILDING != 0 {
                s.building(
                    d,
                    ty,
                    (2 + rng.next(56) as i32, 2 + rng.next(56) as i32),
                    owner,
                );
            } else {
                s.unit(
                    ty,
                    100 + rng.next(1850) as i32,
                    100 + rng.next(1850) as i32,
                    owner,
                );
            }
        }
    }
    for _ in 0..12 {
        s.unit(
            UnitTypeId::ResourceMineralField,
            100 + rng.next(1850) as i32,
            100 + rng.next(1850) as i32,
            11,
        );
    }
    s
}

/// Orders a player's commands can really produce. Other order numbers make units run code meant for
/// a different kind of unit, which crashes openbw as well and so ends the comparison early.
const PLAYER_ORDERS: [OrderId; 32] = [
    OrderId::Move,
    OrderId::AttackDefault,
    OrderId::AttackMove,
    OrderId::Patrol,
    OrderId::Follow,
    OrderId::HoldPosition,
    OrderId::Repair,
    OrderId::Harvest1,
    OrderId::RallyPointUnit,
    OrderId::RallyPointTile,
    OrderId::EnterTransport,
    OrderId::PickupTransport,
    OrderId::CastLockdown,
    OrderId::CastDarkSwarm,
    OrderId::CastParasite,
    OrderId::CastSpawnBroodlings,
    OrderId::CastEMPShockwave,
    OrderId::CastScannerSweep,
    OrderId::CastDefensiveMatrix,
    OrderId::CastIrradiate,
    OrderId::CastPlague,
    OrderId::CastConsume,
    OrderId::CastEnsnare,
    OrderId::CastStasisField,
    OrderId::CastHallucination,
    OrderId::CastRestoration,
    OrderId::CastDisruptionWeb,
    OrderId::CastMindControl,
    OrderId::CastFeedback,
    OrderId::CastOpticalFlare,
    OrderId::CastMaelstrom,
    OrderId::CastRecall,
];

fn fuzz_actions(sim: &bw_sim::state::Sim, frames: i32, seed: u32) -> Vec<u8> {
    let mut rng = Rng(seed ^ 0x5a5a5a5a);
    let live: Vec<UnitId> = {
        let mut v = sim.visible_units.to_vec(&sim.unit_links);
        v.extend(sim.hidden_units.to_vec(&sim.unit_links));
        v
    };
    let unit_ref =
        |u: UnitId| ((u.idx() as u32 + 1) | ((sim.units[u].unit_id_generation % 32) << 11)) as u16;
    let own: Vec<Vec<u16>> = (0..2)
        .map(|p| {
            live.iter()
                .filter(|u| sim.units[**u].owner == p)
                .map(|u| unit_ref(*u))
                .collect()
        })
        .collect();
    let any: Vec<u16> = live.iter().map(|u| unit_ref(*u)).collect();

    let mut out = Vec::new();
    let mut frame = 1;
    while frame < frames {
        let owner = rng.next(2) as usize;
        // Units made during the game are not known here, so some picks are guesses at the next free numbers.
        let pick = |rng: &mut Rng, list: &[u16]| -> u16 {
            if rng.next(4) == 0 || list.is_empty() {
                let index = 1700 - rng.next(300);
                (index | (1 + rng.next(3)) << 11) as u16
            } else {
                list[rng.next(list.len() as u32) as usize]
            }
        };
        let mut body = vec![owner as u8, 9];
        let n = 1 + rng.next(12);
        body.push(n as u8);
        for _ in 0..n {
            body.extend_from_slice(&pick(&mut rng, &own[owner]).to_le_bytes());
        }
        body.push(owner as u8);
        let x = rng.next(2040) as i16;
        let y = rng.next(2040) as i16;
        let target = if rng.next(3) == 0 {
            0
        } else {
            pick(&mut rng, &any)
        };
        let unit_type = rng.next(228) as u16;
        match rng.next(30) {
            0..=7 => {
                let order = PLAYER_ORDERS[rng.next(PLAYER_ORDERS.len() as u32) as usize];
                body.push(21);
                body.extend_from_slice(&x.to_le_bytes());
                body.extend_from_slice(&y.to_le_bytes());
                body.extend_from_slice(&target.to_le_bytes());
                body.extend_from_slice(&NO_UNIT_TYPE.to_le_bytes());
                body.extend_from_slice(&[order as u8, rng.next(2) as u8]);
            }
            8..=12 => {
                body.push(20);
                body.extend_from_slice(&x.to_le_bytes());
                body.extend_from_slice(&y.to_le_bytes());
                body.extend_from_slice(&target.to_le_bytes());
                body.extend_from_slice(&NO_UNIT_TYPE.to_le_bytes());
                body.push(rng.next(2) as u8);
            }
            13 | 14 => {
                let orders = [
                    OrderId::PlaceBuilding,
                    OrderId::PlaceProtossBuilding,
                    OrderId::PlaceAddon,
                    OrderId::BuildNydusExit,
                    OrderId::DroneStartBuild,
                ];
                body.extend_from_slice(&[12, orders[rng.next(5) as usize] as u8]);
                body.extend_from_slice(&(rng.next(64) as u16).to_le_bytes());
                body.extend_from_slice(&(rng.next(64) as u16).to_le_bytes());
                body.extend_from_slice(&unit_type.to_le_bytes());
            }
            15 | 16 => {
                body.push(31);
                body.extend_from_slice(&unit_type.to_le_bytes());
            }
            17 => {
                body.push(35);
                body.extend_from_slice(&unit_type.to_le_bytes());
            }
            18 => {
                body.push(53);
                body.extend_from_slice(&unit_type.to_le_bytes());
            }
            19 => body.extend_from_slice(&[48, rng.next(44) as u8]),
            20 => body.extend_from_slice(&[50, rng.next(61) as u8]),
            21 => {
                let queued = [26, 30, 37, 38, 40, 43, 44, 45];
                body.extend_from_slice(&[queued[rng.next(8) as usize], rng.next(2) as u8]);
            }
            22 => {
                let plain = [24, 25, 27, 28, 39, 42, 46, 49, 51, 52, 54, 90];
                body.push(plain[rng.next(12) as usize]);
            }
            23 => body.extend_from_slice(&[[33, 34][rng.next(2) as usize], 0]),
            24 => {
                body.push(32);
                body.extend_from_slice(&(rng.next(6) as u16).to_le_bytes());
            }
            25 => {
                body.push(41);
                body.extend_from_slice(&target.to_le_bytes());
            }
            26 => {
                body.push(47);
                body.extend_from_slice(&x.to_le_bytes());
                body.extend_from_slice(&y.to_le_bytes());
            }
            27 => body.extend_from_slice(&[19, rng.next(3) as u8, rng.next(10) as u8]),
            28 => {
                body.push(10 + rng.next(2) as u8);
                body.push(1);
                body.extend_from_slice(&pick(&mut rng, &own[owner]).to_le_bytes());
            }
            _ => {
                body.push(14);
                body.extend_from_slice(&(rng.next(0x1000000)).to_le_bytes());
            }
        }
        out.extend_from_slice(&frame.to_le_bytes());
        out.push(body.len() as u8);
        out.extend(body);
        frame += 1 + rng.next(5) as i32;
    }
    out
}

const AREA_A: i32 = 1;
const AREA_B: i32 = 2;

fn locations() -> Vec<MapLocation> {
    vec![
        MapLocation {
            left: 400,
            top: 400,
            right: 900,
            bottom: 800,
            elevation_flags: 0,
        },
        MapLocation {
            left: 1000,
            top: 1000,
            right: 1300,
            bottom: 1300,
            elevation_flags: 0,
        },
    ]
}

fn trigger(conditions: &[TriggerCondition], actions: &[TriggerAction], player: usize) -> Trigger {
    let mut t = Trigger {
        conditions: [TriggerCondition::default(); 16],
        actions: [TriggerAction::default(); 64],
        execution_flags: 0,
        enabled: [false; 28],
    };
    t.conditions[..conditions.len()].copy_from_slice(conditions);
    t.actions[..actions.len()].copy_from_slice(actions);
    t.enabled[player] = true;
    t
}

fn always() -> TriggerCondition {
    TriggerCondition {
        kind: 22,
        ..Default::default()
    }
}

fn action(kind: i32) -> TriggerAction {
    TriggerAction {
        kind,
        ..Default::default()
    }
}

fn trigger_scenario(name: &str, triggers: Vec<Trigger>) -> Scenario {
    let mut s = Scenario::new(name, [TERRAN, ZERG], 400);
    s.locations = locations();
    s.triggers = triggers;
    use UnitTypeId as U;
    s.unit(U::TerranMarine, 500, 500, 0);
    s.unit(U::TerranMarine, 520, 500, 0);
    s.unit(U::TerranGoliath, 560, 500, 0);
    s.unit(U::TerranDropship, 600, 500, 0);
    s.unit(U::ZergZergling, 500, 700, 1);
    s.unit(U::ZergHydralisk, 540, 700, 1);
    s.unit(U::ResourceMineralField, 700, 500, 11);
    s.unit(U::ResourceVespeneGeyser, 800, 500, 11);
    s.unit(U::TerranBarracks, 1100, 1100, 0);
    s
}

fn trigger_scenarios() -> Vec<Scenario> {
    let mut all = Vec::new();
    // Every player group the game knows, over a harmless action, so all group rules run.
    let mut groups = Vec::new();
    for group in [0, 1, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 26] {
        groups.push(trigger(
            &[always()],
            &[TriggerAction {
                kind: 26,
                group_n: group,
                num_n: 8,
                extra_n: 0,
                group2_n: 10,
                ..Default::default()
            }],
            0,
        ));
    }
    all.push(trigger_scenario("trigger_player_groups", groups));

    // Conditions: command, bring, elapsed time and opponents, with each comparison and unit class.
    let mut conditions = Vec::new();
    for num_n in 0..3 {
        conditions.push(trigger(
            &[TriggerCondition {
                kind: 12,
                num_n,
                count_n: 50,
                ..Default::default()
            }],
            &[action(3)],
            0,
        ));
        for group in [0, 1, 13, 14, 17, 26] {
            conditions.push(trigger(
                &[TriggerCondition {
                    kind: 14,
                    num_n,
                    count_n: 1,
                    group,
                    ..Default::default()
                }],
                &[action(3)],
                0,
            ));
            for unit_id in [0, 229, 230, 231, 232] {
                conditions.push(trigger(
                    &[TriggerCondition {
                        kind: 2,
                        group,
                        num_n,
                        count_n: 1,
                        unit_id,
                        ..Default::default()
                    }],
                    &[action(3)],
                    0,
                ));
                conditions.push(trigger(
                    &[TriggerCondition {
                        kind: 3,
                        location: AREA_A,
                        group,
                        num_n,
                        count_n: 1,
                        unit_id,
                        ..Default::default()
                    }],
                    &[action(3)],
                    0,
                ));
            }
        }
    }
    all.push(trigger_scenario("trigger_conditions", conditions));

    let simple =
        |name: &str, a: TriggerAction| trigger_scenario(name, vec![trigger(&[always()], &[a], 0)]);
    all.push(simple("trigger_victory", action(1)));
    all.push(simple("trigger_defeat", action(2)));
    all.push(simple("trigger_preserve", action(3)));
    all.push(trigger_scenario(
        "trigger_wait",
        vec![trigger(
            &[always()],
            &[
                TriggerAction {
                    kind: 4,
                    time_n: 100,
                    ..Default::default()
                },
                action(1),
            ],
            0,
        )],
    ));

    for script in [
        0x3069562bu32,
        0x3169562b,
        0x3269562b,
        0x3369562b,
        0x3469562b,
        0x3569562b,
        0x3669562b,
        0x3769562b,
    ] {
        all.push(simple(
            &format!("trigger_ai_{script:x}"),
            TriggerAction {
                kind: 15,
                group2_n: script as i32,
                ..Default::default()
            },
        ));
    }
    for (name, kind) in [("kill", 22), ("remove", 24), ("remove_at", 25)] {
        for unit in [0, 200, 229, 230, 231, 232] {
            for num in [0, 1, 4] {
                for group in [0, 1, 17] {
                    all.push(simple(
                        &format!("trigger_{name}_{unit}_{num}_{group}"),
                        TriggerAction {
                            kind,
                            group_n: group,
                            extra_n: unit,
                            num_n: num,
                            location: AREA_A,
                            ..Default::default()
                        },
                    ));
                }
            }
        }
    }
    for (resource, mode) in [
        (0, 7),
        (1, 7),
        (2, 7),
        (0, 8),
        (1, 8),
        (2, 8),
        (0, 9),
        (1, 9),
        (2, 9),
    ] {
        all.push(simple(
            &format!("trigger_resources_{resource}_{mode}"),
            TriggerAction {
                kind: 26,
                group_n: 13,
                extra_n: resource,
                num_n: mode,
                group2_n: 300,
                ..Default::default()
            },
        ));
    }
    for unit in [0, 229] {
        all.push(simple(
            &format!("trigger_move_location_{unit}"),
            TriggerAction {
                kind: 38,
                group_n: 0,
                extra_n: unit,
                location: AREA_A,
                group2_n: AREA_B,
                ..Default::default()
            },
        ));
    }
    for ty in [
        UnitTypeId::TerranMarine,
        UnitTypeId::TerranBarracks,
        UnitTypeId::ZergHatchery,
        UnitTypeId::ZergSpawningPool,
        UnitTypeId::ProtossPylon,
        UnitTypeId::TerranComsatStation,
        UnitTypeId::ResourceMineralField,
        UnitTypeId::ResourceVespeneGeyser,
        UnitTypeId::TerranRefinery,
    ] {
        all.push(simple(
            &format!("trigger_create_{}", ty as u16),
            TriggerAction {
                kind: 44,
                group_n: 13,
                extra_n: ty as i32,
                num_n: 2,
                location: AREA_B,
                ..Default::default()
            },
        ));
    }
    for order in [0, 1, 2] {
        for unit in [0, 229] {
            all.push(simple(
                &format!("trigger_order_{order}_{unit}"),
                TriggerAction {
                    kind: 46,
                    group_n: 0,
                    extra_n: unit,
                    num_n: order,
                    location: AREA_A,
                    group2_n: AREA_B,
                    ..Default::default()
                },
            ));
        }
    }
    all.push(simple(
        "trigger_set_resources",
        TriggerAction {
            kind: 52,
            group_n: 17,
            location: AREA_A,
            group2_n: 77,
            ..Default::default()
        },
    ));
    all
}

/// A plain flat tile: buildable, with every part walkable.
fn flat_tile(d: &GameData, tileset: usize) -> u16 {
    let (cv5, vf4) = (&d.tilesets.cv5[tileset], &d.tilesets.vf4[tileset]);
    for (group, entry) in cv5.iter().enumerate() {
        if entry.flags & 0x80 != 0 {
            continue;
        }
        for sub in 0..16 {
            let mega = entry.mega_tile_index[sub] as usize;
            if mega != 0 && vf4[mega].iter().all(|f| f & 1 != 0) {
                return (group << 4 | sub) as u16;
            }
        }
    }
    panic!("tileset {tileset} has no flat tile");
}

fn build_map(d: &GameData, s: &Scenario) -> Map {
    let free_units = UnitSettings {
        uses_default: vec![0; 228],
        hp: d.units.iter().map(|u| u.hitpoints.0 as u32).collect(),
        shield_points: d.units.iter().map(|u| u.shield_points as u16).collect(),
        armor: d.units.iter().map(|u| u.armor as u8).collect(),
        build_time: d
            .units
            .iter()
            .map(|u| u.build_time.min(48) as u16)
            .collect(),
        mineral_cost: vec![0; 228],
        gas_cost: vec![0; 228],
        string_index: d
            .units
            .iter()
            .map(|u| u.unit_map_string_index as u16)
            .collect(),
        weapon_damage: d.weapons.iter().map(|w| w.damage_amount as u16).collect(),
        weapon_bonus_damage: d.weapons.iter().map(|w| w.damage_bonus as u16).collect(),
    };
    let default_upgrades = UpgradeSettings {
        uses_default: vec![1; 61],
        mineral_cost: vec![0; 61],
        mineral_cost_factor: vec![0; 61],
        gas_cost: vec![0; 61],
        gas_cost_factor: vec![0; 61],
        time_cost: vec![0; 61],
        time_cost_factor: vec![0; 61],
    };
    let default_techs = TechSettings {
        uses_default: vec![1; 44],
        mineral_cost: vec![0; 44],
        gas_cost: vec![0; 44],
        build_time: vec![0; 44],
        energy_cost: vec![0; 44],
    };
    let mut controllers = [CONTROLLER_INACTIVE; 12];
    controllers[0] = CONTROLLER_OCCUPIED;
    controllers[1] = CONTROLLER_OCCUPIED;
    controllers[11] = CONTROLLER_NEUTRAL;
    let mut races = [0; 12];
    races[0] = s.races[0];
    races[1] = s.races[1];
    let mut player_forces = [0; 8];
    player_forces[0] = 1;
    player_forces[1] = 2;
    Map {
        version: 205,
        tile_width: MAP_TILES,
        tile_height: MAP_TILES,
        tileset: 0,
        controllers,
        races,
        player_forces,
        force_flags: [0; 4],
        tiles: vec![flat_tile(d, 0); (MAP_TILES * MAP_TILES) as usize],
        mask_sections: vec![vec![0xff; (MAP_TILES * MAP_TILES) as usize]],
        units: s
            .units
            .iter()
            .map(|u| MapUnit {
                x: u.x,
                y: u.y,
                unit_type: u.ty as u16,
                valid_flags: 0,
                valid_properties: 2 | 4 | 8 | 0x10,
                owner: u.owner,
                hp_percent: u.hp_percent,
                shield_percent: u.shield_percent,
                energy_percent: 100,
                resources: 5000,
                flags: 0,
            })
            .collect(),
        locations: s.locations.clone(),
        trigger_sections: vec![s.triggers.clone()],
        unit_settings_broodwar: vec![free_units],
        upgrade_settings_broodwar: vec![default_upgrades],
        tech_settings_broodwar: vec![default_techs],
        unit_restrictions: vec![UnitRestrictions {
            player_available: vec![1; 12 * 228],
            global_available: vec![1; 228],
            player_uses_global_default: vec![0; 12 * 228],
        }],
        upgrade_restrictions_broodwar: vec![UpgradeRestrictions {
            count: 61,
            player_max_level: vec![0; 12 * 61],
            player_cur_level: vec![0; 12 * 61],
            global_max_level: d.upgrades.iter().map(|u| u.max_level as u8).collect(),
            global_cur_level: vec![0; 61],
            player_uses_global_default: vec![1; 12 * 61],
        }],
        // Every tech is researched from the start, so no scenario has to wait for research.
        tech_restrictions_broodwar: vec![TechRestrictions {
            count: 44,
            player_available: vec![1; 12 * 44],
            player_researched: vec![1; 12 * 44],
            global_available: vec![1; 44],
            global_researched: vec![1; 44],
            player_uses_global_default: vec![0; 12 * 44],
        }],
        colors: Some([0, 1, 2, 3, 4, 5, 6, 7]),
        ..Map::default()
    }
}

/// The replay's generation-tagged number of each placed unit, as the game assigns them at map load.
fn unit_refs(sim: &bw_sim::state::Sim, s: &Scenario) -> Vec<u16> {
    let mut live = sim.visible_units.to_vec(&sim.unit_links);
    live.extend(sim.hidden_units.to_vec(&sim.unit_links));
    let mut taken: Vec<UnitId> = Vec::new();
    s.units
        .iter()
        .map(|p| {
            let found = live.iter().copied().filter(|u| {
                let n = &sim.units[*u];
                n.unit_type == p.ty && n.owner == p.owner && !taken.contains(u)
            });
            let nearest = found.min_by_key(|u| {
                let pos = sim.units[*u].position;
                (pos.x - p.x).abs() + (pos.y - p.y).abs()
            });
            let u =
                nearest.unwrap_or_else(|| panic!("{}: unit {:?} was not created", s.name, p.ty));
            taken.push(u);
            ((u.idx() as u32 + 1) | ((sim.units[u].unit_id_generation % 32) << 11)) as u16
        })
        .collect()
}

fn encode_cmd(cmd: &Cmd, refs: &[u16]) -> Vec<u8> {
    let mut b = Vec::new();
    let i16le = |b: &mut Vec<u8>, v: i32| b.extend_from_slice(&(v as i16).to_le_bytes());
    let u16le = |b: &mut Vec<u8>, v: u16| b.extend_from_slice(&v.to_le_bytes());
    let target = |t: &Option<usize>| t.map_or(NO_TARGET, |i| refs[i]);
    let none = NO_UNIT_TYPE;
    match cmd {
        Cmd::Order(order, pos, t) => {
            b.push(21);
            i16le(&mut b, pos.0);
            i16le(&mut b, pos.1);
            u16le(&mut b, target(t));
            u16le(&mut b, none);
            b.extend_from_slice(&[*order as u8, 0]);
        }
        Cmd::Default(pos, t) => {
            b.push(20);
            i16le(&mut b, pos.0);
            i16le(&mut b, pos.1);
            u16le(&mut b, target(t));
            u16le(&mut b, none);
            b.push(0);
        }
        Cmd::Build(order, tile, ty) => {
            b.extend_from_slice(&[12, *order as u8]);
            u16le(&mut b, tile.0 as u16);
            u16le(&mut b, tile.1 as u16);
            u16le(&mut b, *ty as u16);
        }
        Cmd::Train(ty) => {
            b.push(31);
            u16le(&mut b, *ty as u16);
        }
        Cmd::Stop => b.extend_from_slice(&[26, 0]),
        Cmd::Hold => b.extend_from_slice(&[43, 0]),
        Cmd::MorphDarkArchon => b.push(90),
        Cmd::CancelNuke => b.push(46),
        Cmd::CancelAddon => b.push(52),
        Cmd::TrainFighter => b.push(39),
        Cmd::ReaverStop => b.push(28),
        Cmd::Cheat(flags) => {
            b.push(18);
            b.extend_from_slice(&flags.to_le_bytes());
        }
        Cmd::SetHp(u, v) | Cmd::SetShield(u, v) | Cmd::SetEnergy(u, v) => {
            let subtype = match cmd {
                Cmd::SetHp(..) => 0,
                Cmd::SetShield(..) => 1,
                _ => 2,
            };
            b.extend_from_slice(&[210, 0, subtype]);
            u16le(&mut b, refs[*u]);
            b.extend_from_slice(&v.to_le_bytes());
        }
        Cmd::SetUpgrade(player, upgrade, level) => {
            b.extend_from_slice(&[210, 1, 0, *player as u8, *upgrade as u8, *level as u8]);
        }
    }
    b
}

fn encode_actions(s: &Scenario, refs: &[u16]) -> Vec<u8> {
    let mut steps = s.steps.clone();
    steps.sort_by_key(|x| x.frame);
    let mut out = Vec::new();
    for step in &steps {
        let mut body = vec![step.owner as u8, 9, step.selection.len() as u8];
        for &u in &step.selection {
            body.extend_from_slice(&refs[u].to_le_bytes());
        }
        body.push(step.owner as u8);
        body.extend(encode_cmd(&step.cmd, refs));
        out.extend_from_slice(&step.frame.to_le_bytes());
        out.push(body.len() as u8);
        out.extend(body);
    }
    out
}

fn base_replay(d: &GameData, s: &Scenario) -> Replay {
    let mut replay = Replay {
        frame_count: s.frames,
        random_seed: 12345,
        game_type: 10,
        map_name: s.name.as_bytes().to_vec(),
        resource_type: 1,
        starting_minerals: 5000,
        player_id: [-1; 12],
        map: write_map(&build_map(d, s)),
        ..Replay::default()
    };
    replay.player_id[0] = 0;
    replay.player_id[1] = 1;
    replay.controllers[0] = CONTROLLER_OCCUPIED;
    replay.controllers[1] = CONTROLLER_OCCUPIED;
    replay.controllers[11] = CONTROLLER_NEUTRAL;
    replay.races[0] = s.races[0];
    replay.races[1] = s.races[1];
    replay.forces[0] = 1;
    replay.forces[1] = 2;
    for (i, c) in replay.player_colors.iter_mut().enumerate() {
        *c = i as u32;
    }
    replay
}

const FUZZ_SCENARIOS: u32 = 60;

/// Writes one replay file per scenario into `out_dir` and returns how many it wrote.
pub fn generate(data: &Rc<GameData>, melee: &[Trigger], out_dir: &str) -> usize {
    std::fs::create_dir_all(out_dir).expect("cannot create output folder");
    let mut scenarios = all_scenarios(data);
    let types = placeable_types(data, melee);
    println!("{} of 202 unit types can be placed", types.len());
    for seed in 1..=FUZZ_SCENARIOS {
        scenarios.push(fuzz_scenario(data, &types, seed));
    }
    for s in &scenarios {
        let mut replay = base_replay(data, s);
        let sim = crate::start_sim(data.clone(), &replay, melee);
        replay.actions = match s.fuzz_seed {
            Some(seed) => fuzz_actions(&sim, s.frames, seed),
            None => encode_actions(s, &unit_refs(&sim, s)),
        };
        std::fs::write(format!("{out_dir}/{}.rep", s.name), write_replay(&replay))
            .expect("cannot write replay");
    }
    scenarios.len()
}
