//! Fixed-point numbers, IDs and the fixed game rules. Depends on nothing else in this workspace.
mod fixed;
pub mod ids;
pub mod map;
mod raw_enum;
pub mod rules;

pub use fixed::{Direction, Fp1, Fp8, Rect, Xy, XyFp8};
