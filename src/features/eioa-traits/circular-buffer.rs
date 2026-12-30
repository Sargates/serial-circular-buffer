use embedded_io_async as eioa;

use crate::*;
use crate::debug;

impl<'d> eioa::ErrorType for CircularBuffer<'d, Write> {
    type Error = core::convert::Infallible;
}

impl<'d> eioa::ErrorType for CircularBuffer<'d, Read> {
    type Error = core::convert::Infallible;
}

impl<'d> eioa::Write for CircularBuffer<'d, Write> {
    async fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
        debug!("[<scb::CircularBuffer as eio_async::Write>] Sending slice data: {}", &buf);
        let out = self.write_exact_async(buf).await;
        debug!("[<scb::CircularBuffer as eio_async::Write>] Send complete");
        Ok(out)
    }

    async fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl<'d> eioa::Read for CircularBuffer<'d, Read> {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
        debug!("[<scb::CircularBuffer as eio_async::Read>] Reading into slice...");
        let out = self.read_exact_async(buf).await;
        debug!("[<scb::CircularBuffer as eio_async::Read>] Read complete: {}", &buf);
        Ok(out)
    }
}



