/// An example of a packetized data being transfered.

use tokio;

use scb::*;

use shared::{random_array, random_parition, /* to_mbps */};

enum ReadResult<T> {
    /// In case the maximum size of a packet isn't knowable at compile time
    ProvidedDstTooSmall,
    WatchdogTimeout,
    Success(T)
}

enum WriteResult {
    /// Could really only happen if the reader is not actively reading
    WatchdogTimeout,
    Success(usize)
}

/// The returned slice is the relevant portion of `dst` that contains the
/// packet data.
async fn read_packet_async<'d, 'b>(reader: &mut CircularBuffer<'d, Read>, dst: &'b mut [u8]) -> ReadResult<&'b mut [u8]> {
    const WATCHDOG_THRESH: usize = 100;
    let mut watchdog: usize = 0;
    // fuckery to avoid passing a reference to captured data after the future is polled to completion
    let len = dst.len();
    let mut buf = Some(dst);
    core::future::poll_fn(|cx| {
        cx.waker().wake_by_ref();
        let mut peek_buf: [u8; 2] = [0; 2];
        let (bytes_read, need_more_reads) = reader.peek(&mut peek_buf).into_pair();
        // threshold to avoid deadlocking whenever desynchronizations occurs
        if watchdog >= WATCHDOG_THRESH {
            // println!("[r] watchdog");
            return core::task::Poll::Ready(ReadResult::WatchdogTimeout);
        }

        if bytes_read == 0 && !need_more_reads {
            // println!("[r] no data to read from buffer");
            watchdog += 1;
            return core::task::Poll::Pending;
        }
        // the data layout for this packet
        //
        // big-endian U16 | 2 bytes padding | data
        //
        // so we calculate how many bytes the buffer needs to have available
        let length_header = u16::from_be_bytes(peek_buf);
        let required_bytes: usize = length_header as usize + 4;

        // switching the order of these might be beneficial in
        // multi-core/multi-threaded setups, maybe not for a packetized wrapper
        if required_bytes > reader.bytes_left_to_read() {
            // println!("[r] not enough bytes in buffer to write into packet");
            watchdog += 1;
            return core::task::Poll::Pending;
        }
        if required_bytes > len {
            // println!("[r] dst too small");
            return core::task::Poll::Ready(ReadResult::ProvidedDstTooSmall);
        }

        let dst = buf.take().unwrap();
        let (n_bytes, _) = reader.read(&mut dst[..required_bytes]).into_pair();
        assert_eq!(n_bytes, required_bytes);
        core::task::Poll::Ready(ReadResult::Success(&mut dst[..required_bytes]))
    })
    .await
}

async fn write_packet_async<'d>(writer: &mut CircularBuffer<'d, Write>, packet: &[u8]) -> WriteResult {
    const WATCHDOG_THRESH: usize = 100;
    let mut watchdog: usize = 0;
    core::future::poll_fn(move |cx| {
        cx.waker().wake_by_ref();

        // threshold to avoid deadlocking whenever desynchronizations occurs
        if watchdog >= WATCHDOG_THRESH {
            // println!("[w] watchdog");
            return core::task::Poll::Ready(WriteResult::WatchdogTimeout);
        }

        assert!(packet.len() >= 4);
        let mut header_buf: [u8; 2] = [0; 2];
        header_buf.copy_from_slice(&packet[..2]);
        // the data layout for this packet
        //
        // big-endian U16 | 2 bytes padding | data
        // 
        // so we calculate how many bytes the buffer needs to have available
        let length_header = u16::from_be_bytes(header_buf);
        let required_bytes: usize = length_header as usize + 4;

        assert_eq!(required_bytes, packet.len());

        if required_bytes > writer.empty_space() {
            // println!("[w] not enough space in buffer to write packet");
            watchdog += 1;
            return core::task::Poll::Pending;
        }

        let (n_bytes, _) = writer.write(packet).into_pair();
        assert_eq!(n_bytes, required_bytes);
        // println!("[w] packet written");
        core::task::Poll::Ready(WriteResult::Success(required_bytes))
    })
    .await
}

#[derive(Eq, PartialEq, Clone, Debug)]
struct Packet { inner: Box<[u8]> }

impl Packet {
    /// Create a new heap-allocated packet from a slice of data
    ///
    /// You probably wouldn't want to construct these from a `Vec`,
    /// but whatever
    fn new(data: &[u8]) -> Self {
        let mut inner = Vec::new();
        inner.extend([0, 0, 0,0 ]);
        inner.extend_from_slice(&data);
        let pad = [0u8; 4];
        if data.len()%4 != 0 {
            let i = 4-data.len()%4;
            inner.extend_from_slice(&pad[..i]);
        }
        assert!(inner.len()%4 == 0);
        inner.first_chunk_mut::<2>()
            .unwrap()
            .copy_from_slice(&(data.len().next_multiple_of(4) as u16).to_be_bytes());
        let inner = inner.into_boxed_slice();
        Self { inner }
    }
    fn inner(&self) -> &[u8] {
        &*self.inner
    }
    fn inner_mut(&mut self) -> &mut [u8] {
        &mut *self.inner
    }
}

#[tokio::main]
async fn main() {
    const N: usize = 30000;
    const { assert!(N>10, "N must be greater than 10"); }
    let mut message = random_array::<N>();
    println!("Message to send: {:?} ... and {} more byte(s)", &message[..10], N-10);

    let packets = random_parition(&mut message)
        .map(|e| Packet::new(e))
        .collect::<Vec<Packet>>()
    ;

    let mut data_buf = [0u8; 0x800];
    let (mut rx, mut tx) = CircularBuffer::<ReadWrite>::new(&mut data_buf).unwrap().split();

    // generate random packets
    let mut rx_data = [0u8; N];
    let mut receivers = random_parition(&mut rx_data)
        .map(|e| Packet::new(e))
        .collect::<Vec<Packet>>()
    ;

    for (receiver, packet) in receivers.iter_mut().zip(&packets) {
        let packet = packet.inner();
        let dst = receiver.inner_mut();
        loop {
            match tokio::join!(read_packet_async(&mut rx, dst), write_packet_async(&mut tx, &packet)) {
                (ReadResult::ProvidedDstTooSmall, _)
                    => panic!("Provided read buffer cannot fit the packet. Handle this however you want"),
                (ReadResult::WatchdogTimeout, _)
                    => panic!("Reader timed out. Handle this however you want"),
                (_, WriteResult::WatchdogTimeout)
                    => panic!("Writer timed out. Handle this however you want"),
                (ReadResult::Success(_next_packet), WriteResult::Success(_bytes_written))
                    => {
                    // do something with the packet
                    break; 
                }
            }
        }
        assert_eq!(dst, packet);
    }

    // this doesn't work because of padding and the fact that packets are
    // heap-allocated and not slices within the array :(
    // assert_eq!(rx_data, message);

    println!("Packets received successfully!");
}

