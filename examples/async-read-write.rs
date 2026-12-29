/// An example to showcase using the `async` API

use tokio;

use scb::*;

use shared::random_array;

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
    const N: usize = 10000;
    const { assert!(N>10, "N must be greater than 10"); }

    let message = random_array::<N>();
    println!("Message to send: {:?} ... and {} more byte(s)", &message[..10], N-10);

    let mut data_buf = [0u8; 320];

    let (mut rx, mut tx) = CircularBuffer::<ReadWrite>::new(&mut data_buf).unwrap().split();

    let mut receiver = [0u8; N];

    // stupidly easy to represent this
    tokio::join!(read_async(&mut rx, &mut receiver), write_async(&mut tx, &message));

    println!("Over the wire:   {:?} ... and {} more byte(s)", &receiver[..10], N-10);

    assert_eq!(receiver, message);

    println!("Message received successfully!");
}
