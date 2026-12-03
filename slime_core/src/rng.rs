//! Lightweight deterministic XorShift32 PRNG for `#![no_std]` GBA use.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XorShift32(pub u32);

impl XorShift32 {
    pub const fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0xA3C5_9AC3 } else { seed })
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        if x == 0 {
            x = 0xA3C5_9AC3;
        }
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    pub fn next_range(&mut self, bound: u32) -> u32 {
        if bound <= 1 {
            return 0;
        }
        self.next_u32() % bound
    }
}
