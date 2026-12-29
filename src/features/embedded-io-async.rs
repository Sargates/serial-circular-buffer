#![cfg(feature = "embedded-io-async")]
use embedded_io_async as eioa;

use crate::*;
use crate::debug;

impl<'d> eioa::ErrorType for CircularBuffer<'d, Write> {
    type Error = core::convert::Infallible;
}

impl<'d> eioa::Write for CircularBuffer<'d, Write> {
    async fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
        debug!("[scb::eio_async] Sending packet...");
        let out = self.write_async_complete(buf).await;
        debug!("[scb::eio_async] Send complete");
        Ok(out)
    }

    async fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}


