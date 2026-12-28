#![cfg(feature = "packetized")]

use crate::*;
use crate::packet::*;

impl<'d> CircularBuffer<'d, Read> {
    pub async fn read_packet_async<'b, P, const HEADER_SIZE: usize>(&mut self, packet: &mut P) -> ReadResult<usize>
    where
        P: Packet<'b, HEADER_SIZE>,
        'd: 'b,
    {
        const WATCHDOG_THRESH: usize = 100;
        let mut watchdog: usize = 0;
        // fuckery because captured references can't be returned from a future
        let data_buffer_size = packet.data().len();
        let mut buf = Some(packet.data_mut());
        core::future::poll_fn(|cx| {
            cx.waker().wake_by_ref();

            let mut peek_header: [u8; HEADER_SIZE] = [0; HEADER_SIZE];
            let (bytes_read, need_more_reads) = self.peek(&mut peek_header).into();

            // threshold to avoid deadlocking whenever desynchronizations occurs
            if watchdog >= WATCHDOG_THRESH {
                return core::task::Poll::Ready(ReadResult::WatchdogTimeout);
            }

            // status code if there's nothing in the buffer to read
            if bytes_read == 0 && !need_more_reads {
                watchdog += 1;
                return core::task::Poll::Pending;
            }

            // total bytes required to read the packet from the buffer
            let required_bytes = P::extract_packet_length(peek_header);
            // total data bytes contained within the packet (excludes header and padding)
            let data_len = P::extract_data_length(peek_header);
            let padded_data_len: usize = required_bytes.saturating_sub(HEADER_SIZE);

            // can the provided packet fit the data in the buffer
            if padded_data_len > data_buffer_size {
                return core::task::Poll::Ready(ReadResult::ProvidedDstTooSmall);
            }

            if required_bytes > self.bytes_left_to_read() {
                // println!("[r] not enough bytes in buffer to write into packet");
                watchdog += 1;
                return core::task::Poll::Pending;
            }
            let dst = buf.take().unwrap();
            let (header_size, _) = self.read(&mut peek_header).into();
            assert_eq!(header_size, HEADER_SIZE);
            let (n_bytes, _) = self.read(&mut dst[..padded_data_len]).into();
            assert_eq!(n_bytes, padded_data_len);
            core::task::Poll::Ready(ReadResult::Success(data_len))
        })
        .await
    }
}

impl<'d> CircularBuffer<'d, Write> {
    pub async fn write_packet_async<'b, P, const HEADER_SIZE: usize>(&mut self, packet: &'b P) -> WriteResult
    where
        P: Packet<'b, HEADER_SIZE>,
        'd :'b
    {
        const WATCHDOG_THRESH: usize = 100;
        let mut watchdog: usize = 0;
        core::future::poll_fn(move |cx| {
            cx.waker().wake_by_ref();

            // threshold to avoid deadlocking whenever desynchronizations occurs
            if watchdog >= WATCHDOG_THRESH {
                // println!("[w] watchdog");
                return core::task::Poll::Ready(WriteResult::WatchdogTimeout);
            }

            let header = packet.header();
            let data = packet.data();
            let required_bytes: usize = P::extract_packet_length(header);
            let data_len: usize = P::extract_data_length(header);
            let n_padding = required_bytes
                .saturating_sub(data_len)
                .saturating_sub(HEADER_SIZE);

            if required_bytes > self.empty_space() {
                // println!("[w] not enough space in buffer to write packet");
                watchdog += 1;
                return core::task::Poll::Pending;
            }

            let padding: [u8; 4] = [0; 4];
            let _ = self.write(&header);
            let (n_bytes, _) = self.write(data).into();
            assert_eq!(n_bytes, data.len());
            if n_padding != 0 {
                let (_, _) = self.write(&padding[..n_padding]).into();
            }
            // println!("[w] packet written");
            core::task::Poll::Ready(WriteResult::Success(required_bytes))
        })
        .await
    }
}
