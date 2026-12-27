mod app_icon;
mod epi_integration;
mod event_loop_context;
pub mod run;

/// File storage which can be used by native backends.
#[cfg(feature = "persistence")]
pub mod file_storage;

pub(crate) mod winit_integration;

#[cfg(all(feature = "glow", target_os = "windows"))]
mod frozen;

#[cfg(feature = "glow")]
mod glow_integration;

#[cfg(all(feature = "glow", target_os = "windows"))]
pub use frozen::{DROP_FRAMES, RENEW_WINDOW, STUCK};

#[cfg(feature = "glow")]
pub use glow_integration::{DISPLAY_HZ, MAX_HZ};

#[cfg(feature = "wgpu")]
mod wgpu_integration;
