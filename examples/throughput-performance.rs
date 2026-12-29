/// An example to showcase using the `async` API

use tokio;

use scb::*;

use shared::{random_array, to_mbps};

use std::time::{Instant, Duration};

async fn read_async<'d>(reader: &mut CircularBuffer<'d, Read>, dst: &mut [u8]) -> usize {
    let mut accumulator = 0;
    core::future::poll_fn(move |cx| {
        // println!("[r] accumulator = {}", accumulator);
        let (n_bytes, _) = reader.read(&mut dst[accumulator..]).into_pair();
        accumulator += n_bytes;

        if accumulator == dst.len() {
            return core::task::Poll::Ready(accumulator);
        }
        cx.waker().wake_by_ref();
        core::task::Poll::Pending
    })
    .await
}

async fn write_async<'d>(writer: &mut CircularBuffer<'d, Write>, src: &[u8]) -> usize {
    let mut accumulator = 0;
    core::future::poll_fn(move |cx| {
        // println!("[w] accumulator = {}", accumulator);
        let (n_bytes, _) = writer.write(&src[accumulator..]).into_pair();
        accumulator += n_bytes;

        if accumulator == src.len() {
            return core::task::Poll::Ready(accumulator);
        }
        cx.waker().wake_by_ref();
        core::task::Poll::Pending
    })
    .await
}

#[tokio::main]
async fn main() {
    // make it a multiple of 4 for the best results
    const N: usize = 30000;
    const { assert!(N>10, "N must be greater than 10"); }

    let message = random_array::<N>();
    println!("Message to send: {:?} ... and {} more byte(s)", &message[..10], N-10);

    let mut data_buf = [0u8; 0x800];
    let (mut rx, mut tx) = CircularBuffer::<ReadWrite>::new(&mut data_buf).unwrap().split();
    let mut receiver = [0u8; N];

    const ITER: usize = 10000;
    let mut data: [u128; ITER] = [0; ITER];

    for i in 0..ITER {
        let start = Instant::now();

        // this could be optimized further by not waiting for `read_async` to
        // finish before starting another `tx` transfer. because it doesn't do
        // that, deadtime accumulates which negatively affects the performance
        // metric
        tokio::join!(read_async(&mut rx, &mut receiver), write_async(&mut tx, &message));
        let end = Instant::now();
        data[i] = ((end-start) as Duration).as_nanos();
        assert_eq!(receiver, message, "Iteration #{i} failed");

        // reset the buffer
        receiver.fill(0);
    }
    println!("Message received successfully!");

    let avg = data.into_iter()
        .fold(0 as u128, |mut acc, e| {
            acc += e;
            acc
        })
        / ITER as u128 // average
    ;
    let deviation = f64::sqrt((data.into_iter()
        .map(|e| {
            let nanos: u128 = e.abs_diff(avg);
            nanos*nanos
        })
        .fold(0 as u128, |mut acc, e| {
            acc += e;
            acc
        })
        / (ITER as u128)) as f64)
    ;

    // Measuring performance like this is shitty. It's entirely
    // configuration-dependent and additionally depends on CPU clock speed.
    println!("****************************************************************************************");
    println!("Be aware that this metric is meaningless because it is extremely configuration-dependent");
    println!("****************************************************************************************");

    println!("Average time for communication: {:.3} microseconds", (avg as f64) / 10_000.0);
    println!("Standard deviation:             {:.3} microseconds", deviation / 10_000.0);
    println!("Data rate:                      {:.3?} Mb/s", to_mbps(N as u128, avg))
}
