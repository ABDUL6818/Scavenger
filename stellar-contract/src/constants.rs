//! Shared numeric constants for the Scavenger contract.
//!
//! Every literal in this module carries its unit so call sites do not need
//! to re-derive it.

/// Basis-point divisor. `10_000` basis points equal 100%.
///
/// Unit: basis points (1 bp = 0.01%).
pub const BASIS_POINTS_DIVISOR: u128 = 10_000;

/// Number of grams in one kilogram.
///
/// Unit: grams per kilogram. Material weights are stored in grams.
pub const GRAMS_PER_KG: u64 = 1_000;
