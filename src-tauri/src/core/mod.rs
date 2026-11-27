//! Platform-independent logic. Nothing in here may branch on the OS:
//! OS-specific behaviour goes through the traits in `crate::platform`.

pub mod cli;
pub mod config;
pub mod defaults;
pub mod geometry;
pub mod model;
pub mod triggers;
