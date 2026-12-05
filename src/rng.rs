use std::time::{SystemTime, UNIX_EPOCH};

pub struct Rng(u64);

impl Rng {
    pub fn from_entropy() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0x9e37_79b9_7f4a_7c15, |duration| duration.as_nanos() as u64);
        Self(seed.max(1))
    }

    #[cfg(test)]
    pub fn seeded(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub fn range(&mut self, start: usize, end_exclusive: usize) -> usize {
        assert!(start < end_exclusive);
        start + self.next() as usize % (end_exclusive - start)
    }

    pub fn chance(&mut self, percent: usize) -> bool {
        self.range(0, 100) < percent
    }
}

#[cfg(test)]
mod tests {
    use super::Rng;

    #[test]
    fn seeded_rng_is_reproducible_and_in_range() {
        let mut first = Rng::seeded(42);
        let mut second = Rng::seeded(42);
        for _ in 0..100 {
            let a = first.range(3, 11);
            assert!((3..11).contains(&a));
            assert_eq!(a, second.range(3, 11));
        }
    }
}
