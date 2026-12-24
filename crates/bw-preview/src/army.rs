//! Picks what the preview tells about each player's units.
use bw_sim::state::Sim;
use bw_types::ids::UnitTypeId;

/// More rows than this are too much to read at the preview's speed.
pub const ROWS: usize = 5;

/// Unit types with their count. A row stays empty until a new type needs it.
pub type Rows = [Option<(UnitTypeId, i32)>; ROWS];

pub struct Army {
    pub workers: i32,
    pub rows: Rows,
}

/// What a unit type was made from, as its own cost covers only the last step.
fn made_from(ut: UnitTypeId) -> &'static [UnitTypeId] {
    match ut {
        UnitTypeId::ZergLurker => &[UnitTypeId::ZergHydralisk],
        UnitTypeId::ZergGuardian | UnitTypeId::ZergDevourer => &[UnitTypeId::ZergMutalisk],
        UnitTypeId::ProtossArchon => &[UnitTypeId::ProtossHighTemplar; 2],
        UnitTypeId::ProtossDarkArchon => &[UnitTypeId::ProtossDarkTemplar; 2],
        _ => &[],
    }
}

/// Minerals and gas for one unit, doubled so that half a pair of zerglings is a whole number.
fn double_cost(sim: &Sim, ut: UnitTypeId) -> i32 {
    let t = &sim.unit_types[ut as usize];
    let own = t.mineral_cost + t.gas_cost;
    let own = if sim.ut_two_units_in_one_egg(ut) {
        own
    } else {
        2 * own
    };
    own + made_from(ut)
        .iter()
        .map(|&m| double_cost(sim, m))
        .sum::<i32>()
}

/// The finished units of player `p`, in the rows of `before` where possible.
pub fn army(sim: &Sim, p: usize, before: &Rows) -> Army {
    let mut workers = 0;
    let mut counts: Vec<(UnitTypeId, i32)> = Vec::new();
    for u in sim.player_units[p].to_vec(&sim.player_unit_links) {
        let ut = match sim.units[u].unit_type {
            UnitTypeId::TerranSiegeTankSiegeMode => UnitTypeId::TerranSiegeTankTankMode,
            ut => ut,
        };
        if !sim.u_completed(u) || sim.u_hallucination(u) {
            continue;
        }
        if sim.ut_worker(ut) {
            workers += 1;
            continue;
        }
        // Larvae, eggs, mines, interceptors and the like need no supply.
        if sim.ut_building(ut)
            || ut == UnitTypeId::TerranNuclearMissile
            || sim.unit_types[ut as usize].supply_required.0 == 0
        {
            continue;
        }
        match counts.iter_mut().find(|c| c.0 == ut) {
            Some(c) => c.1 += 1,
            None => counts.push((ut, 1)),
        }
    }
    counts.sort_by_key(|&(ut, n)| (-n * double_cost(sim, ut), ut));
    counts.truncate(ROWS);
    Army {
        workers,
        rows: keep_rows(before, &counts),
    }
}

/// Types that were shown before stay in their row, as jumping rows are unreadable.
fn keep_rows(before: &Rows, top: &[(UnitTypeId, i32)]) -> Rows {
    let mut rows = before.map(|row| {
        let (ut, _) = row?;
        top.iter().find(|t| t.0 == ut).copied()
    });
    for &new in top {
        if !rows.iter().flatten().any(|r| r.0 == new.0) {
            let free = rows.iter_mut().find(|r| r.is_none());
            *free.expect("no more types than rows") = Some(new);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use UnitTypeId::*;

    #[test]
    fn types_keep_their_row_and_new_ones_fill_gaps() {
        let before = [
            Some((ZergZergling, 20)),
            Some((ZergHydralisk, 5)),
            Some((ZergMutalisk, 1)),
            None,
            None,
        ];
        let top = [(ZergMutalisk, 9), (ZergLurker, 4), (ZergZergling, 2)];
        let expected = [
            Some((ZergZergling, 2)),
            Some((ZergLurker, 4)),
            Some((ZergMutalisk, 9)),
            None,
            None,
        ];
        assert_eq!(keep_rows(&before, &top), expected);
    }
}
