// SPDX-License-Identifier: Unlicense
// SPDX-FileCopyrightText: NONE

//! The public-domain Knuth generator as adapted by Jon Nordby for libmypaint.
//! From kaitoulapin/knuth_rng revision 624ebd28a70614159acaf18e8ab04ec1944568e6.
//! See `LICENSE-UNLICENSE` in the Rust package for the original license text.

const KK: usize = 10;
const LL: usize = 7;
const TT: usize = 7;
const QUALITY: usize = 19;
const SEED_MASK: u64 = (1 << 30) - 1;
const MODULUS: u64 = 1 << 52;
const MASK: u64 = MODULUS - 1;
const ONE_BITS: u64 = 1.0_f64.to_bits();

fn add_units(x: u64, y: u64) -> u64 {
    (x + y) & MASK
}

fn encode(value: u64) -> f64 {
    f64::from_bits(ONE_BITS | value)
}

fn fill_sums(output: &mut [f64], long: &[f64], short: &[f64]) {
    for ((value, &x), &y) in output.iter_mut().zip(long).zip(short) {
        // Masking the sum drops the shared exponent bits and the fractional carry.
        *value = encode(add_units(x.to_bits(), y.to_bits()));
    }
}

/// libmypaint's `rng-double.c` generator, with independent state per instance.
pub struct KnuthRng {
    // The 52-bit numerator occupies the mantissa of a double in [1, 2).
    state: [f64; KK],
    buffer: [f64; KK],
    next: usize,
}

impl KnuthRng {
    pub fn new(seed: i64) -> Self {
        let mut rng = Self {
            state: [1.0; KK],
            buffer: [0.0; KK],
            next: KK,
        };
        rng.set_seed(seed);
        rng
    }

    /// Resets the stream from the low 30 bits of `seed` and discards pending values.
    pub fn set_seed(&mut self, seed: i64) {
        let mut seed = (seed as u64) & SEED_MASK;
        let mut coefficients = [0; 2 * KK - 1];
        let mut ss = 2 * (seed + 2);
        for value in &mut coefficients[..KK] {
            *value = ss;
            ss *= 2;
            if ss >= MODULUS {
                ss -= MODULUS - 2;
            }
        }
        coefficients[1] += 1;

        let mut t = TT - 1;
        while t != 0 {
            for j in (1..KK).rev() {
                coefficients[2 * j] = coefficients[j];
                coefficients[2 * j - 1] = 0;
            }
            for j in (KK..coefficients.len()).rev() {
                let short = j - (KK - LL);
                let long = j - KK;
                coefficients[short] = add_units(coefficients[short], coefficients[j]);
                coefficients[long] = add_units(coefficients[long], coefficients[j]);
            }
            if seed & 1 != 0 {
                coefficients.copy_within(..KK, 1);
                coefficients[0] = coefficients[KK];
                coefficients[LL] = add_units(coefficients[LL], coefficients[KK]);
            }
            if seed == 0 {
                t -= 1;
            } else {
                seed >>= 1;
            }
        }

        for (dst, &value) in self
            .state
            .iter_mut()
            .zip(coefficients[LL..KK].iter().chain(&coefficients[..LL]))
        {
            *dst = encode(value);
        }
        let mut warmup = [1.0; 2 * KK - 1];
        for _ in 0..10 {
            Self::generate(&mut self.state, &mut warmup);
        }
        self.next = KK;
    }

    fn generate(state: &mut [f64; KK], mut window: &mut [f64]) {
        window[..KK].copy_from_slice(state);
        // Each block's short-lag reads map to the preceding block's writes.
        while let Some(block) = window.first_chunk_mut::<{ KK + LL }>() {
            let (history, output) = block.split_at_mut(KK);
            fill_sums(output, history, &history[KK - LL..]);
            window = &mut window[LL..];
        }
        let (history, output) = window.split_at_mut(KK);
        fill_sums(output, history, &history[KK - LL..]);

        let tail = &window[window.len() - KK..];
        let (first, rest) = state.split_at_mut(LL);
        fill_sums(first, tail, &tail[KK - LL..]);
        fill_sums(rest, &tail[LL..], first);
    }

    /// Generates a contiguous block of at least 10 fractions, keeping any pending
    /// scalar values available to subsequent `next_f64` and `fill` calls.
    pub fn get_array(&mut self, output: &mut [f64]) {
        assert!(output.len() >= KK);
        Self::generate(&mut self.state, output);
        for value in output {
            *value -= 1.0;
        }
    }

    fn cycle(state: &mut [f64; KK], output: &mut [f64; KK]) {
        let mut block = [1.0; QUALITY];
        Self::generate(state, &mut block);
        // libmypaint advances by QUALITY and exposes only the first KK values.
        for (value, &encoded) in output.iter_mut().zip(&block[..KK]) {
            *value = encoded - 1.0;
        }
    }

    // The original library also exported an entry point that forces a refill.
    pub(crate) fn next_cycle(&mut self) -> f64 {
        self.next = KK;
        self.next_f64()
    }

    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        if self.next == KK {
            Self::cycle(&mut self.state, &mut self.buffer);
            self.next = 0;
        }
        let value = self.buffer[self.next];
        self.next += 1;
        value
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
    use super::{KK, QUALITY, KnuthRng};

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
