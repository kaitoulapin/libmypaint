// SPDX-License-Identifier: Unlicense
// SPDX-FileCopyrightText: NONE

//! The public-domain Knuth generator as adapted by Jon Nordby for libmypaint.
//! From kaitoulapin/knuth_rng revision 624ebd28a70614159acaf18e8ab04ec1944568e6.
//! See `LICENSE-UNLICENSE` in the Rust package for the original license text.

use core::mem::MaybeUninit;

const KK: usize = 10;
const LL: usize = 7;
const TT: usize = 7;
const QUALITY: usize = 19;
// An even block lets the compiler work on pairs of doubles.
const BLOCK: usize = LL - 1;
const SEED_MASK: u64 = (1 << 30) - 1;
const MODULUS: u64 = 1 << 52;
const MASK: u64 = MODULUS - 1;
const ONE_BITS: u64 = 1.0_f64.to_bits();

const fn add_units(x: u64, y: u64) -> u64 {
    (x + y) & MASK
}

#[inline]
fn decode(value: u64) -> f64 {
    f64::from_bits(value) - 1.0
}

#[inline]
fn add_fractions(x: f64, y: f64) -> f64 {
    // Multiples of 2^-52 add exactly throughout [0, 2).
    let sum = x + y;
    if sum >= 1.0 { sum - 1.0 } else { sum }
}

/// libmypaint's `rng-double.c` generator, with independent state per instance.
pub struct KnuthRng {
    // The mantissa of each encoded double holds the 52-bit numerator.
    state: [u64; KK],
    buffer: [f64; KK],
    next: usize,
}

impl KnuthRng {
    pub const fn new(seed: i64) -> Self {
        Self {
            state: Self::seed_state(seed),
            buffer: [0.0; KK],
            next: KK,
        }
    }

    /// Resets the stream from the low 30 bits of `seed` and discards pending values.
    pub fn set_seed(&mut self, seed: i64) {
        self.state = Self::seed_state(seed);
        self.next = KK;
    }

    const fn seed_state(seed: i64) -> [u64; KK] {
        let mut seed = (seed as u64) & SEED_MASK;
        let mut coefficients = [0; 2 * KK - 1];
        let mut ss = 2 * (seed + 2);
        let mut i = 0;
        while i < KK {
            coefficients[i] = ss;
            ss *= 2;
            if ss >= MODULUS {
                ss -= MODULUS - 2;
            }
            i += 1;
        }
        coefficients[1] += 1;

        let mut t = TT - 1;
        while t != 0 {
            let mut j = KK;
            while j > 1 {
                j -= 1;
                coefficients[2 * j] = coefficients[j];
                coefficients[2 * j - 1] = 0;
            }
            j = coefficients.len();
            while j > KK {
                j -= 1;
                let short = j - (KK - LL);
                let long = j - KK;
                coefficients[short] = add_units(coefficients[short], coefficients[j]);
                coefficients[long] = add_units(coefficients[long], coefficients[j]);
            }
            if seed & 1 != 0 {
                j = KK;
                while j != 0 {
                    coefficients[j] = coefficients[j - 1];
                    j -= 1;
                }
                coefficients[0] = coefficients[KK];
                coefficients[LL] = add_units(coefficients[LL], coefficients[KK]);
            }
            if seed == 0 {
                t -= 1;
            } else {
                seed >>= 1;
            }
        }

        let mut state = [0; KK];
        i = 0;
        while i < KK {
            state[i] = ONE_BITS | coefficients[(i + LL) % KK];
            i += 1;
        }
        i = 0;
        while i < 10 {
            Self::advance_cycle(&mut state);
            i += 1;
        }
        state
    }

    #[inline]
    fn advance<const N: usize>(state: &mut [f64; KK]) {
        // The first LL new values depend only on the current window.
        let next: [f64; N] =
            core::array::from_fn(|i| add_fractions(state[i], state[i + (KK - LL)]));
        state.copy_within(N.., 0);
        state[KK - N..].copy_from_slice(&next);
    }

    const fn advance_cycle(state: &mut [u64; KK]) {
        Self::advance_units::<LL>(state);
        Self::advance_units::<LL>(state);
        Self::advance_units::<{ QUALITY - 2 * LL }>(state);
    }

    /// Generates a contiguous block of at least 10 fractions, keeping any pending
    /// scalar values available to subsequent `next_f64` and `fill` calls.
    pub fn get_array(&mut self, output: &mut [f64]) {
        self.generate(output, core::convert::identity);
    }

    pub(crate) fn get_array_uninit(&mut self, output: &mut [MaybeUninit<f64>]) {
        self.generate(output, MaybeUninit::new);
    }

    #[inline(never)]
    fn generate_short<const N: usize, T>(&mut self, output: &mut [T; N], store: impl Fn(f64) -> T) {
        let mut units = self.state;
        for (dst, &value) in output[..KK].iter_mut().zip(&units) {
            *dst = store(decode(value));
        }
        if N == KK {
            // A full window needs no shift. The final KK - LL values use
            // the first values of the new window for the short lag.
            let mut next = [0; KK];
            for i in 0..LL {
                next[i] = ONE_BITS | add_units(units[i], units[i + KK - LL]);
            }
            for i in LL..KK {
                next[i] = ONE_BITS | add_units(units[i], next[i - LL]);
            }
            self.state = next;
            return;
        }
        Self::advance_units::<LL>(&mut units);
        Self::advance_units::<{ KK - LL }>(&mut units);
        if N == QUALITY {
            for (dst, &value) in output[KK..].iter_mut().zip(&units) {
                *dst = store(decode(value));
            }
            Self::advance_units::<LL>(&mut units);
            Self::advance_units::<{ QUALITY - KK - LL }>(&mut units);
        }
        self.state = units;
    }

    #[inline]
    const fn advance_units<const N: usize>(state: &mut [u64; KK]) {
        let mut next = [0; N];
        let mut i = 0;
        while i < N {
            next[i] = ONE_BITS | add_units(state[i], state[i + (KK - LL)]);
            i += 1;
        }
        i = 0;
        while i < KK - N {
            state[i] = state[i + N];
            i += 1;
        }
        let (_, tail) = state.split_at_mut(KK - N);
        tail.copy_from_slice(&next);
    }

    fn generate<T>(&mut self, output: &mut [T], store: impl Fn(f64) -> T) {
        assert!(output.len() >= KK);
        if let Ok(output) = <&mut [T; KK]>::try_from(&mut *output) {
            return self.generate_short(output, store);
        }
        if let Ok(output) = <&mut [T; QUALITY]>::try_from(&mut *output) {
            return self.generate_short(output, store);
        }
        // Convert only the rolling window so bulk output needs no second pass.
        let mut window = self.state.map(decode);
        Self::generate_bulk(&mut window, output, store);
        self.state = window.map(|value| (value + 1.0).to_bits());
    }

    #[inline(never)]
    fn generate_bulk<T>(window: &mut [f64; KK], output: &mut [T], store: impl Fn(f64) -> T) {
        let mut state = *window;
        let (blocks, tail) = output.as_chunks_mut::<BLOCK>();
        for block in blocks {
            for (dst, &value) in block.iter_mut().zip(&state) {
                *dst = store(value);
            }
            Self::advance::<BLOCK>(&mut state);
        }
        for (dst, &value) in tail.iter_mut().zip(&state) {
            *dst = store(value);
        }
        match tail.len() {
            0 => {}
            1 => Self::advance::<1>(&mut state),
            2 => Self::advance::<2>(&mut state),
            3 => Self::advance::<3>(&mut state),
            4 => Self::advance::<4>(&mut state),
            _ => Self::advance::<5>(&mut state),
        }
        *window = state;
    }

    fn cycle(state: &mut [u64; KK], output: &mut [f64; KK]) {
        // libmypaint advances by QUALITY and exposes only the first KK values.
        *output = state.map(decode);
        Self::advance_cycle(state);
    }

    // The original library also exported an entry point that forces a refill.
    #[inline(never)]
    pub(crate) fn next_cycle(&mut self) -> f64 {
        let first = decode(self.state[0]);
        Self::cycle(&mut self.state, &mut self.buffer);
        self.next = 1;
        first
    }

    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        if let Some(&value) = self.buffer.get(self.next) {
            self.next += 1;
            value
        } else {
            self.next_cycle()
        }
    }

    /// Fills a slice with the sequence produced by repeated `next_f64` calls.
    pub fn fill(&mut self, mut output: &mut [f64]) {
        if self.next < KK {
            let count = output.len().min(KK - self.next);
            let (head, rest) = output.split_at_mut(count);
            head.copy_from_slice(&self.buffer[self.next..self.next + count]);
            self.next += count;
            output = rest;
        }
        let (blocks, tail) = output.as_chunks_mut::<KK>();
        for block in blocks {
            Self::cycle(&mut self.state, block);
        }
        if !tail.is_empty() {
            Self::cycle(&mut self.state, &mut self.buffer);
            tail.copy_from_slice(&self.buffer[..tail.len()]);
            self.next = tail.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{KK, KnuthRng, QUALITY};

    #[test]
    fn matches_libmypaint_bulk_smoke_values() {
        let mut rng = KnuthRng::new(310952);
        let mut output = [0.0; 2009];
        for _ in 0..2009 {
            rng.get_array(&mut output[..1009]);
        }
        assert_eq!(output[0], 0.132_833_003_181_966_45);
        rng.set_seed(310952);
        for _ in 0..1009 {
            rng.get_array(&mut output);
        }
        assert_eq!(output[0], 0.646_946_694_267_889_6);
    }

    #[test]
    fn scalar_refills_discard_the_unexposed_values() {
        let mut raw = KnuthRng::new(-97);
        let mut scalar = KnuthRng::new(-97);
        let mut block = [0.0; QUALITY];
        let mut expected = [0.0; 6 * KK];
        for chunk in expected.as_chunks_mut::<KK>().0 {
            raw.get_array(&mut block);
            chunk.copy_from_slice(&block[..KK]);
        }

        let mut actual = [0.0; 6 * KK];
        actual[0] = scalar.next_f64();
        scalar.fill(&mut actual[1..20]);
        scalar.fill(&mut []);
        scalar.fill(&mut actual[20..]);
        assert_eq!(actual, expected);
    }

    #[test]
    fn bulk_preserves_pending_scalar_values_until_reseed() {
        let mut rng = KnuthRng::new(42);
        let mut reference = KnuthRng::new(42);
        rng.next_f64();
        reference.next_f64();
        rng.get_array(&mut [0.0; 37]);
        let mut pending = [0.0; KK - 1];
        rng.fill(&mut pending);
        assert_eq!(pending, std::array::from_fn(|_| reference.next_f64()));

        rng.next_f64();
        rng.set_seed(42 + (1 << 30));
        assert_eq!(rng.next_f64(), KnuthRng::new(42).next_f64());
    }
}
