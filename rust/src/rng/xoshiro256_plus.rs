// SPDX-License-Identifier: LicenseRef-Xoshiro-Public-Domain
// SPDX-FileCopyrightText: NONE

// The xoshiro256+ transition is from David Blackman and Sebastiano Vigna
// (2018). The SplitMix64 seed expansion is from Sebastiano Vigna (2015).
// https://prng.di.unimi.it/xoshiro256plus.c
// https://prng.di.unimi.it/splitmix64.c
//
// To the extent possible under law, the author has dedicated all copyright
// and related and neighboring rights to this software to the public domain
// worldwide.
//
// Permission to use, copy, modify, and/or distribute this software for any
// purpose with or without fee is hereby granted.
//
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
// WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
// ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
// WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
// ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
// OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

use core::mem::MaybeUninit;

// The brush only draws sequential values, so it can use this stream directly.
pub(crate) struct Xoshiro256Plus {
    state: [u64; 4],
}

impl Xoshiro256Plus {
    pub(crate) const fn new(seed: u64) -> Self {
        // Four successive SplitMix64 outputs are distinct, so they cannot all be zero.
        let mut seed = seed;
        let mut state = [0; 4];
        let mut i = 0;
        while i < state.len() {
            seed = seed.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            state[i] = z ^ (z >> 31);
            i += 1;
        }
        Self { state }
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        let [mut a, mut b, mut c, mut d] = self.state;
        let value = a.wrapping_add(d);
        let t = b << 17;
        c ^= a;
        d ^= b;
        b ^= c;
        a ^= d;
        c ^= t;
        self.state = [a, b, c, d.rotate_left(45)];
        value
    }

    #[inline]
    pub(crate) fn next_f64(&mut self) -> f64 {
        // Use the high bits and retain libmypaint's 52-bit fractional precision.
        f64::from_bits(1.0_f64.to_bits() | (self.next_u64() >> 12)) - 1.0
    }
}

const SCALAR_BATCH: usize = 10;
const C_SEED_MASK: u64 = (1 << 30) - 1;

/// The buffered stream expected by libmypaint's C RNG interface.
pub struct BufferedXoshiro256Plus {
    stream: Xoshiro256Plus,
    pending: [f64; SCALAR_BATCH],
    next: usize,
}

impl BufferedXoshiro256Plus {
    pub fn new(seed: i64) -> Self {
        Self {
            stream: Xoshiro256Plus::new(seed as u64 & C_SEED_MASK),
            pending: [0.0; SCALAR_BATCH],
            next: SCALAR_BATCH,
        }
    }

    pub fn set_seed(&mut self, seed: i64) {
        self.stream = Xoshiro256Plus::new(seed as u64 & C_SEED_MASK);
        self.next = SCALAR_BATCH;
    }

    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        if let Some(&value) = self.pending.get(self.next) {
            self.next += 1;
            value
        } else {
            self.next_cycle()
        }
    }

    pub fn next_cycle(&mut self) -> f64 {
        for value in &mut self.pending {
            *value = self.stream.next_f64();
        }
        self.next = 1;
        self.pending[0]
    }

    /// Bulk calls can fill uninitialized storage and leave pending scalar values alone.
    pub fn get_array(&mut self, output: &mut [MaybeUninit<f64>]) {
        for value in output {
            value.write(self.stream.next_f64());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Xoshiro256Plus;

    #[test]
    fn matches_reference_words_from_seed_zero() {
        let mut rng = Xoshiro256Plus::new(0);
        // xoshiro256plus.c with its state filled by splitmix64.c.
        let expected = [
            0xdaac_60e1_ed6a_4f9b,
            0x3156_a1da_0dc0_8435,
            0xf9ba_3e32_85d0_46ab,
            0x4fd1_9461_1dba_7b01,
            0x40b7_8599_c317_91bf,
            0x03b1_dd31_0503_d6f4,
        ];
        assert_eq!(core::array::from_fn(|_| rng.next_u64()), expected);
    }
}
