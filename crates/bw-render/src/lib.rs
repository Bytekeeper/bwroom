//! Draws a game the way the original does: into an 8-bit picture that uses the tileset's palette.
//! It only reads the simulation. Ported from openbw's `ui/ui.h`.
mod draw;
mod graphics;
mod minimap;
mod overlay;

pub use draw::{View, draw, to_rgba};
pub use graphics::{COMMAND_ICON_SIZE, CommandIcons, Graphics, ICON_SIZE};
pub use minimap::{MinimapColors, draw_minimap};
pub use overlay::{Overlay, unit_at, units_in};
