use crate::*;
use crate::packet::*;

extern crate std;

#[derive(Debug)]
struct ExamplePacket<'d> {
    header: [u8; 4],
    data: &'d mut [u8]
}
impl<'d> ExamplePacket<'d> {
    fn new(data: &'d mut[u8]) -> Self {
        Self { header: [0; 4], data }
            .compute_header()
    }
    pub fn compute_header(mut self) -> Self {
        let len = self.data.len();
        let data_len = (len as u16).to_be_bytes();
        let packet_len = ((len + 4usize)
            .next_multiple_of(4) as u16)
            .to_be_bytes()
        ;
        self.header[..2].copy_from_slice(&packet_len);
        self.header[2..].copy_from_slice(&data_len);
        self
    }
}

/// In this case, the packet header is 4 bytes
/// the data layout for this packet
///
/// big-endian U16 | 2 bytes padding | data | padding to 4 bytes
/// 
/// so we calculate how many bytes the buffer needs to have available
impl<'d> Packet<'d, 4> for ExamplePacket<'d> {
    fn extract_packet_length(header: &[u8; 4]) -> usize {
        u16::from_be_bytes(*header.first_chunk::<2>().unwrap()) as usize
    }

    fn extract_data_length(header: &[u8; 4]) -> usize {
        u16::from_be_bytes(*header.last_chunk::<2>().unwrap()) as usize
    }
}

impl<'d> PacketTx<'d, 4> for ExamplePacket<'d> {
    fn parts<'b>(&'b self) -> (&'b [u8; 4], &'b [u8]) {
        (&self.header, &*self.data)
    }
}

impl<'d> PacketRx<'d, 4> for ExamplePacket<'d> {
    fn parts_mut<'b>(&'b mut self) -> (&'b mut [u8; 4], &'b mut [u8]) {
        (&mut self.header, self.data)
    }
}


async fn write_result_too_large<'d>(_rx: &mut CircularBuffer<'d, Read>, tx: &mut CircularBuffer<'d, Write>) {
    let mut message_data = [64; 64];
    let message = ExamplePacket::new(&mut message_data);

    core::assert_matches!(tx.write_packet_async(&message).await, WriteResult::PacketTooLarge);
}

async fn write_result_watchdog<'d>(_rx: &mut CircularBuffer<'d, Read>, tx: &mut CircularBuffer<'d, Write>) {
    let mut message_data = [64; 32];
    let message = ExamplePacket::new(&mut message_data);

    // write the packet once
    core::assert_matches!(tx.write_packet_async(&message).await, WriteResult::Success(_));

    // write the packet again without ever reading from `rx`
    core::assert_matches!(tx.write_packet_async(&message).await, WriteResult::WatchdogTimeout);
}

async fn read_result_too_small<'d>(rx: &mut CircularBuffer<'d, Read>, tx: &mut CircularBuffer<'d, Write>) {
    let mut message_data = [64; 32];
    let message = ExamplePacket::new(&mut message_data);

    let mut small_receiver = [0; 24];
    let mut receiver = ExamplePacket::new(&mut small_receiver);

    // write a packet, read it back
    core::assert_matches!(tx.write_packet_async(&message).await, WriteResult::Success(_));

    // write the packet again without ever reading from `rx`
    core::assert_matches!(rx.read_packet_async(&mut receiver).await, ReadResult::ProvidedDstTooSmall);
}

async fn read_result_watchdog<'d>(rx: &mut CircularBuffer<'d, Read>, tx: &mut CircularBuffer<'d, Write>) {
    let mut message_data = [64; 32];
    let message = ExamplePacket::new(&mut message_data);
    // std::println!("{:?}", message);

    let mut receiver_data = [0; 32];
    let mut receiver = ExamplePacket::new(&mut receiver_data);
    
    // write the packet once
    core::assert_matches!(tx.write_packet_async(&message).await, WriteResult::Success(_));
    // read the packet back,
    core::assert_matches!(rx.read_packet_async(&mut receiver).await, ReadResult::Success(_));

    // try to read another packet that doesn't exist
    core::assert_matches!(rx.read_packet_async(&mut receiver).await, ReadResult::WatchdogTimeout);
}


#[tokio::test]
async fn test_return_codes() {
    let mut data = [0;64];
    let (mut rx, mut tx) = CircularBuffer::<ReadWrite>::new(&mut data).unwrap().split();

    write_result_too_large(&mut rx, &mut tx).await;
    tx.reset();
    write_result_watchdog(&mut rx, &mut tx).await;
    tx.reset();
    read_result_too_small(&mut rx, &mut tx).await;
    tx.reset();
    read_result_watchdog(&mut rx, &mut tx).await;
}
