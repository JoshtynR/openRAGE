//! Bit-exact port of .NET's seeded `System.Random` (Knuth subtractive generator).
//!
//! Needed only to read key blobs produced by CodeWalker, which obfuscates them
//! with byte streams from `new Random(seed).NextBytes(...)`.

const MBIG: i32 = i32::MAX;
const MSEED: i32 = 161_803_398;

pub struct DotNetRandom {
    seed_array: [i32; 56],
    inext: usize,
    inextp: usize,
}

impl DotNetRandom {
    pub fn new(seed: i32) -> Self {
        let mut seed_array = [0i32; 56];
        let subtraction = if seed == i32::MIN { i32::MAX } else { seed.abs() };
        let mut mj = MSEED - subtraction;
        seed_array[55] = mj;
        let mut mk = 1i32;
        for i in 1..55 {
            let ii = (21 * i) % 55;
            seed_array[ii] = mk;
            mk = mj.wrapping_sub(mk);
            if mk < 0 {
                mk = mk.wrapping_add(MBIG);
            }
            mj = seed_array[ii];
        }
        for _ in 1..5 {
            for i in 1..56 {
                seed_array[i] = seed_array[i].wrapping_sub(seed_array[1 + (i + 30) % 55]);
                if seed_array[i] < 0 {
                    seed_array[i] = seed_array[i].wrapping_add(MBIG);
                }
            }
        }
        Self { seed_array, inext: 0, inextp: 21 }
    }

    fn internal_sample(&mut self) -> i32 {
        self.inext = if self.inext + 1 >= 56 { 1 } else { self.inext + 1 };
        self.inextp = if self.inextp + 1 >= 56 { 1 } else { self.inextp + 1 };
        let mut ret = self.seed_array[self.inext].wrapping_sub(self.seed_array[self.inextp]);
        if ret == MBIG {
            ret -= 1;
        }
        if ret < 0 {
            ret = ret.wrapping_add(MBIG);
        }
        self.seed_array[self.inext] = ret;
        ret
    }

    pub fn next_bytes(&mut self, buf: &mut [u8]) {
        for b in buf {
            *b = (self.internal_sample() % 256) as u8;
        }
    }

    #[cfg(test)]
    pub fn next(&mut self) -> i32 {
        self.internal_sample()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_dotnet_reference() {
        // new Random(0).Next() == 1559595546 and new Random(42).Next() == 1434747710
        // in every .NET runtime (legacy seeded algorithm).
        assert_eq!(DotNetRandom::new(0).next(), 1_559_595_546);
        assert_eq!(DotNetRandom::new(42).next(), 1_434_747_710);
    }

    #[test]
    fn a_negative_seed_behaves_like_its_absolute_value() {
        let mut a = DotNetRandom::new(-42);
        let mut b = DotNetRandom::new(42);
        assert_eq!((0..20).map(|_| a.next()).collect::<Vec<_>>(), (0..20).map(|_| b.next()).collect::<Vec<_>>());
    }

    #[test]
    fn the_smallest_seed_is_treated_as_the_largest() {
        assert_eq!(DotNetRandom::new(i32::MIN).next(), DotNetRandom::new(i32::MAX).next());
    }

    #[test]
    fn next_bytes_are_the_samples_modulo_256() {
        let mut bytes = DotNetRandom::new(7);
        let mut samples = DotNetRandom::new(7);
        let mut buf = [0u8; 40];
        bytes.next_bytes(&mut buf);
        for b in buf {
            assert_eq!(b, (samples.next() % 256) as u8);
        }
    }

    #[test]
    fn samples_are_never_negative() {
        let mut rng = DotNetRandom::new(123);
        assert!((0..500).all(|_| rng.next() >= 0));
    }

    #[test]
    fn different_seeds_give_different_streams() {
        let mut a = [0u8; 16];
        let mut b = [0u8; 16];
        DotNetRandom::new(1).next_bytes(&mut a);
        DotNetRandom::new(2).next_bytes(&mut b);
        assert_ne!(a, b);
    }
}
