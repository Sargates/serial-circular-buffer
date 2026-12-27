use rand::rngs::ChaCha12Rng;
use rand::{SeedableRng, Rng};

pub fn random_array<const N: usize>() -> [u8; N] {
    // "random", but whatever
    let mut rng = ChaCha12Rng::from_seed([42; 32]);

    let mut out = [0u8; N];

    for i in 0..N/4 {
        let array: [u8; 4] = rng.next_u32().to_le_bytes();
        out[4*i..4*(i+1)].copy_from_slice(&array);
    }

    out
}

// naive conversion, doesn't account for float imprecision away from zero
pub fn to_mbps(n_bytes: u128, nanos: u128) -> f64 {
    8.0 * (n_bytes as f64 * 0.000_001) / (nanos as f64 * 0.000_000_001)
}

