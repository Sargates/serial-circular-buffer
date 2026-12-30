#![cfg(feature = "packetized")]

use crate::*;
use crate::errors::IntoPair;
use crate::packet::*;

impl<'d> CircularBuffer<'d, Read> {
    pub async fn read_packet_async<'b, P, const HEADER_SIZE: usize>(&mut self, packet: &mut P) -> Result<usize, PacketReadError>
    where
        P: Packet<'b, HEADER_SIZE> + PacketRx<'b, HEADER_SIZE>,
        'd: 'b,
    {
        const WATCHDOG_THRESH: usize = 100;
        let mut watchdog: usize = 0;
        // fuckery because captured references can't be returned from a future
        let data_buffer_size = packet.parts_mut().1.len();
        let mut buf = Some(packet);
        core::future::poll_fn(|cx| {
            cx.waker().wake_by_ref();

            let mut peek_header: [u8; HEADER_SIZE] = [0; HEADER_SIZE];
            let (bytes_read, need_more_reads) = self.peek(&mut peek_header).into_pair();

            // threshold to avoid deadlocking whenever desynchronizations occurs
            if watchdog >= WATCHDOG_THRESH {
                return core::task::Poll::Ready(Err(PacketReadError::WatchdogTimeout));
            }

            // status code if there's nothing in the buffer to read
            if bytes_read == 0 && !need_more_reads {
                watchdog += 1;
                return core::task::Poll::Pending;
            }

            // total bytes required to read the packet from the buffer
            let required_bytes = P::extract_packet_length(&peek_header);
            // total data bytes contained within the packet (excludes header and padding)
            let data_len = P::extract_data_length(&peek_header);
            let padded_data_len: usize = required_bytes.saturating_sub(HEADER_SIZE);

            // can the provided packet fit the data in the buffer
            if padded_data_len > data_buffer_size {
                return core::task::Poll::Ready(Err(PacketReadError::ProvidedDstTooSmall));
            }

            if required_bytes > self.bytes_left_to_read() {
                watchdog += 1;
                return core::task::Poll::Pending;
            }
            let packet = buf.take().unwrap();
            let (header, data) = packet.parts_mut();
            let (header_size, _) = self.read(header).into_pair();
            assert_eq!(header_size, HEADER_SIZE);
            let (n_bytes, _) = self.read(&mut data[..padded_data_len]).into_pair();
            assert_eq!(n_bytes, padded_data_len);
            core::task::Poll::Ready(Ok(data_len))
        })
        .await
    }
}

// TODO: this should cover the case where the packet we're trying to write is too large for the buffer.
//       right now it just loops and throws `WatchdogTimeout`
impl<'d> CircularBuffer<'d, Write> {
    pub async fn write_packet_async<'b, P, const HEADER_SIZE: usize>(&mut self, packet: &'b P) -> Result<usize, PacketWriteError>
    where
        P: Packet<'b, HEADER_SIZE> + PacketTx<'b, HEADER_SIZE>,
        'd :'b
    {
        const WATCHDOG_THRESH: usize = 100;
        let mut watchdog: usize = 0;
        core::future::poll_fn(move |cx| {
            cx.waker().wake_by_ref();

            // threshold to avoid deadlocking whenever desynchronizations occurs
            if watchdog >= WATCHDOG_THRESH {
                return core::task::Poll::Ready(Err(PacketWriteError::WatchdogTimeout));
            }

            let (header, data) = packet.parts();
            let required_bytes: usize = P::extract_packet_length(header);
            let data_len: usize = P::extract_data_length(header);
            let n_padding = required_bytes
                .saturating_sub(data_len)
                .saturating_sub(HEADER_SIZE);

            if required_bytes > self.inner.len()-1 {
                return core::task::Poll::Ready(Err(PacketWriteError::PacketTooLarge));
            }


            if required_bytes > self.empty_space() {
                watchdog += 1;
                return core::task::Poll::Pending;
            }

            // 8-byte padding maximum
            let padding: [u8; 8] = [0; 8];
            assert!(n_padding < 8);

            let _ = self.write(header);
            let (n_bytes, _) = self.write(data).into_pair();
            assert_eq!(n_bytes, data.len());
            if n_padding != 0 {
                let (_, _) = self.write(&padding[..n_padding]).into_pair();
            }
            core::task::Poll::Ready(Ok(required_bytes))
        })
        .await
    }
}
