// SPDX-License-Identifier: BSD-3-Clause
//
// Copyright (C) 2011 Paul Mineiro
// All rights reserved.
// Redistribution and use in source and binary forms, with
// or without modification, are permitted provided that the
// following conditions are met:
// * Redistributions of source code must retain the
// above copyright notice, this list of conditions and
// the following disclaimer.
// * Redistributions in binary form must reproduce the
// above copyright notice, this list of conditions and
// the following disclaimer in the documentation and/or
// other materials provided with the distribution.
// * Neither the name of Paul Mineiro nor the names
// of other contributors may be used to endorse or promote
// products derived from this software without specific
// prior written permission.
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
// CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
// INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES
// OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
// ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER
// OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
// INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
// (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE
// GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR
// BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
// LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
// OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
// POSSIBILITY OF SUCH DAMAGE.
// Contact: Paul Mineiro <paul@mineiro.com>

//! Scalar fastapprox approximations used by the legacy pigment blend.

#![allow(
    clippy::excessive_precision,
    reason = "Keep the original fastapprox coefficients"
)]

#[inline(always)]
pub(super) fn log2(reflectance: f32) -> f32 {
    let bits = reflectance.to_bits();
    let mantissa = f32::from_bits((bits & 0x007f_ffff) | 0x3f00_0000);
    // Reflectance from the RGB primaries is positive, so the sign bit is clear.
    let exponent = bits as i32 as f32 * (1.0 / 8_388_608.0);
    exponent - 124.22551499 - 1.498030302 * mantissa - 1.72587999 / (0.3520887068 + mantissa)
}

#[inline(always)]
pub(super) fn exp2(exponent: f32) -> f32 {
    let offset = f32::from(exponent < 0.0);
    // Round to an integer at the 2^23 boundary, then correct to truncation.
    // The bit and floating-point operations can run in packed lanes.
    const BIAS: f32 = 8_388_608.0;
    let magnitude = exponent.abs();
    let nearest = (magnitude + BIAS) - BIAS;
    let whole = (nearest - f32::from(nearest > magnitude)).copysign(exponent);
    let fraction = exponent - whole + offset;
    let biased =
        exponent + 121.2740575 + 27.7280233 / (4.84252568 - fraction) - 1.49012907 * fraction;

    // Positive reflectances from Q15 inputs keep this biased value in [64, 256).
    // In that range, multiplying it by 2^23 gives the 24-bit significand
    // shifted left by six or seven bits, an exact integer.
    debug_assert!((64.0..256.0).contains(&biased));
    let bits = biased.to_bits();
    let significand = (bits & 0x007f_ffff) | 0x0080_0000;
    // The low exponent bit is set in [64, 128) and clear in [128, 256).
    let smaller = 0_u32.wrapping_sub((bits >> 23) & 1);
    let encoded = (significand << 7) - ((significand << 6) & smaller);
    f32::from_bits(encoded)
}
