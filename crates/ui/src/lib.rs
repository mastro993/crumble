//! Crumble's views and presentation state, on Rune (ADR 0012).

mod account_color;
mod agenda;
mod calendar;
mod calendars_popover;
mod crumble;
mod engines;
mod event_details;
pub mod fixture;
mod icons;
mod local_models;
mod note;
mod provider_reads;
mod providers;
mod recording;
mod route;
mod scenes;
mod settings;
mod shell;
mod suggestions;
mod summarization;
#[cfg(test)]
mod test_support;
mod transcription;

pub use crumble::Crumble;
pub use scenes::{SCENES, Scene, app, spec};

/// The window's starting size, in points.
pub const SIZE: (f32, f32) = (1180.0, 728.0);
/// The smallest the window resizes to.
pub const MIN_SIZE: (f32, f32) = (860.0, 588.0);
