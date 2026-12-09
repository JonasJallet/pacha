#[derive(Debug, Clone)]
pub(super) struct Random {
    state: u32,
}

impl Random {
    pub(super) fn new(seed: u32) -> Random {
        Random { state: seed }
    }

    pub(super) fn next(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 0x3d));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

#[cfg(test)]
mod tests {
    use super::Random;

    #[test]
    fn the_random_source_is_mulberry32() {
        let table: [(u32, [u32; 3]); 5] = [
            (0, [1_144_304_738, 1_416_247, 958_946_056]),
            (1, [2_693_262_067, 11_749_833, 2_265_367_787]),
            (3, [3_093_350_482, 166_052_715, 1_959_330_548]),
            (7, [50_271_532, 266_108_690, 4_195_786_334]),
            (u32::MAX, [3_850_105_811, 813_802_916, 3_073_704_848]),
        ];
        for (seed, draws) in table {
            let mut random = Random::new(seed);
            for draw in draws {
                assert_eq!(
                    random.next(),
                    f64::from(draw) / 4_294_967_296.0,
                    "seed {seed}"
                );
            }
        }
    }
}
