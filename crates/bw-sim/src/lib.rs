//! Live game state and game logic. Takes parsed data as values, so it never reads files.
#![allow(non_snake_case)]
mod actions;
pub mod arena;
mod bullets;
mod cpp_sort;
mod creep;
mod damage;
mod flingy;
mod frame_loop;
mod geometry;
mod iscript;
pub mod map_load;
mod movement;
pub(crate) mod orders;
mod pathfinder;
mod permissions;
mod players;
mod production;
mod regions;
mod sprites;
pub mod state;
mod status_effects;
mod tables;
mod targeting;
mod triggers;
mod unit_finder;
mod unit_flags;
mod unit_lifecycle;
mod vision;

/// Integer square root, rounding down.
pub fn isqrt(mut n: u64) -> u64 {
    let mut r = 0u64;
    let mut p = 1u64 << 62;
    while p > n {
        p /= 4;
    }
    while p != 0 {
        if n >= r + p {
            n -= r + p;
            r += 2 * p;
        }
        r /= 2;
        p /= 4;
    }
    r
}
