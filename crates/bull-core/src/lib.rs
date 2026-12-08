#![forbid(unsafe_code)]

//! Pure domain engine for BULL: item identity, Turkish folding, calculator,
//! web engines, frecency, ranking, fuzzy catalog, and config validation.

pub mod calc;
pub mod catalog;
pub mod config;
pub mod engines;
pub mod error;
pub mod frecency;
pub mod glob;
pub mod item;
pub mod normalize;
pub mod query;
pub mod rank;
pub mod shutdown;
