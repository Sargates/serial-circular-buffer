/// An example to showcase actively reading from and writing to the buffer.
/// This example uses `ReadWrite` because it's (likely) running on a host,
/// if you're running this on embedded over shared-memory, you'd do a
/// `ReadOnly` on one end and `WriteOnly` on the other and it *should*
/// work the same way.
///
/// Side note:
/// This example worked perfectly on the very first try. Shout out unit tests

use rand::rngs::ChaCha12Rng;
use rand::{SeedableRng, Rng};

use scb::*;


fn random_array<const N: usize>() -> [u8; N] {
    let mut rng = ChaCha12Rng::from_seed([42; 32]);

    let mut out = [0u8; N];

    for i in 0..N/4 {
        let array: [u8; 4] = rng.next_u32().to_le_bytes();
        out[4*i..4*(i+1)].copy_from_slice(&array);
    }

    out
}

fn main() {
    // make it a multiple of 4 for the best results
    const N: usize = 10000;
    const { assert!(N>10, "N must be greater than 10"); }

    let message = random_array::<N>();
    println!("Message to send: {:?} ... and {} more byte(s)", &message[..10], N-10);

    let mut data_buf = [0u8; 64];
    let (mut rx, mut tx) = CircularBuffer::<ReadWrite>::new(&mut data_buf).unwrap().split();

    let mut progress = (0usize, 0usize); // (read, write)

    let mut receiver = [0u8; N];
    let mut intermediate = [0; 32];
    
    loop {
        // read stage
        let (bytes_read, _) = rx.read(&mut intermediate).into();
        receiver[progress.0..progress.0+bytes_read].copy_from_slice(&intermediate[..bytes_read]);
        progress.0 += bytes_read;

        // write stage
        // condition needed to ensure we don't panic from index-out-of-bounds
        if progress.1 < N {
            let (bytes_written, _) = tx.write(&message[progress.1..]).into();
            progress.1 += bytes_written;
        }

        if progress.0 >= N { break; }
    }

    assert_eq!(progress.0, N);
    assert_eq!(progress.1, N);

    println!("Over the wire:   {:?} ... and {} more byte(s)", &receiver[..10], N-10);
    
    assert_eq!(receiver, message);
    
    println!("Message received successfully!");
}
