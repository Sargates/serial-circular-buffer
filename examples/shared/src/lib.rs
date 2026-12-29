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
// doesn't actually matter unless n_bytes > 2^24 or nanos > 2^24
pub fn to_mbps(n_bytes: u128, nanos: u128) -> f64 {
    8.0 * (n_bytes as f64 * 0.000_001) / (nanos as f64 * 0.000_000_001)
}

pub fn random_parition<'d>(mut data: &'d mut [u8]) -> impl Iterator<Item=&'d mut [u8]> {
    // "random", but whatever
    let mut rng = ChaCha12Rng::from_seed([127; 32]);

    let mut vec: Vec<&mut [u8]> = Vec::new();
    let mut stack: Vec<u8> = Vec::new();
    stack.push(255);

    loop {
        if !stack.is_empty() {
            let len = stack.pop().unwrap();
            if data.len() == 0 { break; }
            let mut len: usize = std::cmp::max(len as usize, 1);
            if len > data.len() { len = data.len() }

            let (partition, new_data) = data.split_at_mut(len);
            vec.push(partition);

            data = new_data;
            continue
        }

        for i in rng.next_u32().to_le_bytes().iter() {
            stack.push(*i);
        }
    }

    vec.into_iter()
}
