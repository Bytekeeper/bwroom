//! Parsers for game files. Knows nothing about game logic.
pub mod casc;
pub mod chk;
pub mod compress;
pub mod dat;
pub mod game_data;
pub mod mpq;
pub mod pack;
mod reader;
pub mod replay;
pub mod write;

pub use reader::{Error, Reader, Result};

pub fn crc32(data: &[u8]) -> u32 {
    let mut r = 0xffffffffu32;
    for &byte in data {
        r ^= byte as u32;
        for _ in 0..8 {
            r = (r >> 1) ^ if r & 1 != 0 { 0xedb88320 } else { 0 };
        }
    }
    r
}
