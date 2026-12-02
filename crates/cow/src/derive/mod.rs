//! Derivation of an NVFP4 child tensor from its higher-precision parent.
//!
//! The child's packed 4-bit codes are predicted from the parent values and the
//! child's block scales; only the elements where the prediction differs from the
//! stored codes are recorded, so the child is restored bit-exactly.

pub mod exceptions;
pub mod nvfp4;

use crate::error::{Error, Result};

/// Version of the prediction recipe; changes whenever predicted codes may differ.
pub const RECIPE_VERSION: u32 = 1;

/// Stable identifier of the prediction recipe and its version.
pub fn recipe_id() -> &'static str {
    "nvfp4-e2m1-e4m3b16-div(s*g)-nearest-even-v1"
}

/// The stored difference between predicted and actual child codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedPayload {
    /// Serialized exception stream (see [`exceptions`]).
    pub exceptions: Vec<u8>,
    /// Number of elements whose code differs from the prediction.
    pub flip_count: usize,
}

/// Records how `actual_packed` (two codes per byte, low nibble first) differs from
/// the codes predicted from `parent_bf16`, the E4M3 block `scales` and tensor scale `g`.
pub fn derive_child(
    parent_bf16: &[u8],
    scales: &[u8],
    g: f32,
    actual_packed: &[u8],
) -> Result<DerivedPayload> {
    let pred = nvfp4::predict_codes(parent_bf16, scales, g, nvfp4::BLOCK)?;
    let actual = nvfp4::unpack_codes(actual_packed, pred.len())?;
    let exceptions = exceptions::encode(&actual, &pred)?;
    let flip_count = actual.iter().zip(&pred).filter(|(a, p)| a != p).count();
    Ok(DerivedPayload {
        exceptions,
        flip_count,
    })
}

/// Rebuilds the original packed child bytes from the parent, scales and payload.
pub fn reconstruct(
    parent_bf16: &[u8],
    scales: &[u8],
    g: f32,
    payload: &DerivedPayload,
) -> Result<Vec<u8>> {
    let pred = nvfp4::predict_codes(parent_bf16, scales, g, nvfp4::BLOCK)?;
    let codes = exceptions::decode(&pred, &payload.exceptions)?;
    if codes.iter().zip(&pred).filter(|(a, p)| a != p).count() != payload.flip_count {
        return Err(Error::Corrupt("flip count mismatch"));
    }
    Ok(nvfp4::pack_codes(&codes))
}
