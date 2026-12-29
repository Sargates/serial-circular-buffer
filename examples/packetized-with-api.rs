//! A basic example of a packet implementation.
//!
//! Defines a simple, 4-byte header for a packet that can be sent
//! via a `CircularBuffer<Write>`, then received and decoded via
//! `CircularBuffer<Read>`.

use scb::*;
use scb::packet::{self as scb_packet, Packet, PacketRx, PacketTx};
use shared::{random_array, random_parition};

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
impl<'d> PacketRx<'d, 4> for ExamplePacket<'d> {
    fn parts_mut<'b>(&'b mut self) -> (&'b mut [u8; 4], &'b mut [u8]) {
        (&mut self.header, self.data)
    }
}
impl<'d> PacketTx<'d, 4> for ExamplePacket<'d> {
    fn parts<'b>(&'b self) -> (&'b [u8; 4], &'b [u8]) {
        (&self.header, &*self.data)
    }
}


#[tokio::main]
async fn main() {
    const N: usize = 200000;
    let mut random = random_array::<N>();
    let partitions = random_parition(&mut random);

    let mut data_array = [0; 1000];
    let (mut rx, mut tx) = CircularBuffer::<ReadWrite>::new(&mut data_array).unwrap().split();

    // create packets from the partitions
    let mut src_packets = partitions
        .map(|d| ExamplePacket::new(d))
    ;

    // create a large packet that is guaranteed to fit any packet over the wire
    //
    // for this example, the maximum packet that `random_parition` can generate
    // is 255, so 255+4=259 is the maximum size for a packet, 512 is plenty.
    let mut receiver_packet = [0; 256];
    let mut receiver_packet = ExamplePacket::new(&mut receiver_packet);
    
    let mut rx_total: [u8; N] = [0; N];

    let mut rx_write_head = 0;
    let mut current = src_packets.next();

    // to emulate parallel workloads
    let (_, rx_total) = tokio::join!(
        async move { loop {
            let wr_res = tx.write_packet_async(current.as_ref().unwrap()).await;
            match wr_res {
                scb_packet::WriteResult::PacketTooLarge => {
                    panic!("Packet is too large to fit in buffer. Handle this however you want");
                },
                scb_packet::WriteResult::WatchdogTimeout => {
                    println!("[w] watchdog trigger");
                    continue
                },
                scb_packet::WriteResult::Success(_bytes_written) => {},
            }
            current = src_packets.next();
            if current.is_none() {
                break;
            }
        } },
        async move { loop {
            let rd_res = rx.read_packet_async(&mut receiver_packet).await;
            match rd_res {
                scb_packet::ReadResult::ProvidedDstTooSmall => {
                    panic!("Destination will not fit packet. Handle this however you want");
                },
                scb_packet::ReadResult::WatchdogTimeout => {
                    println!("[r] watchdog trigger");
                    continue
                },
                scb_packet::ReadResult::Success(bytes_read) => {
                    // copy data from the receiver packet into the buffer
                    let new_rx_write_head = rx_write_head + bytes_read;
                    let data = receiver_packet.parts().1;
                    rx_total[rx_write_head..new_rx_write_head].copy_from_slice(&data[..bytes_read]);
                    rx_write_head = new_rx_write_head;
                }
            }
            // this is an `async move` future, so we need to return the buffer
            if rx_write_head >= N { return rx_total; }
        } },
    );

    assert_eq!(rx_total, random);

    println!("Transmission successful!");
}

