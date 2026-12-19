//! Crumble's views and presentation state, on Rune (ADR 0012).

mod account_color;
mod calendar;
mod calendars_popover;
mod crumble;
pub mod fixture;
mod icons;
mod local_models;
mod providers;
mod route;
mod scenes;
mod settings;
mod shell;
#[cfg(test)]
mod test_support;

pub use crumble::Crumble;
pub use scenes::{SCENES, Scene, spec};

/// The window's starting size, in points.
pub const SIZE: (f32, f32) = (1180.0, 728.0);
/// The smallest the window resizes to.
pub const MIN_SIZE: (f32, f32) = (860.0, 588.0);
