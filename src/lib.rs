//! drainwatch: find blocked drains from water-level readings.
//!
//! The pipeline is small enough to run on a microcontroller-class device:
//!
//! 1. [`orifice`] turns a water height and an inflow into the fraction of the
//!    outlet that is still open (a mass balance over the tank).
//! 2. [`iforest`] scores how unusual that picture is against a healthy baseline.
//! 3. [`detect`] combines both into a `Clear` / `Watch` / `Blocked` level.
//! 4. [`muskingum`] routes an inflow hydrograph downstream to show what a
//!    blocked reach does to a flood peak.
//!
//! [`sim`] generates synthetic readings so everything can be tested without
//! hardware. No third-party crates are used.

pub mod csv;
pub mod detect;
pub mod iforest;
pub mod muskingum;
pub mod orifice;
pub mod rng;
pub mod sim;
