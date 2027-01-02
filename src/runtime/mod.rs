//! Preload runtime lifecycle, logging, persistence, networking, and crash reporting.
pub(crate) mod boot;
pub(crate) mod broken;
#[cfg(target_os = "linux")]
pub(crate) mod crash;
pub mod log;
pub(crate) mod native;
pub mod report;
pub(crate) mod storage;
pub(crate) mod web;
