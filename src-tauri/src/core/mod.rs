//! Platform-independent logic. Nothing in here may branch on the OS:
//! OS-specific behaviour goes through the traits in `crate::platform`.

pub mod cli;
pub mod clipboard;
pub mod config;
pub mod defaults;
pub mod executor;
pub mod geometry;
pub mod hold;
pub mod model;
pub mod site_icon;
pub mod triggers;
pub mod vault;
