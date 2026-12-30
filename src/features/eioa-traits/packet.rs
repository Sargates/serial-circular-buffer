#![cfg(feature = "packetized")]

use embedded_io_async as eioa;

use crate::packet::{PacketReadError, PacketWriteError};

macro_rules! impl_error {
    ($error:ty, { $($arms:tt)* }) => {
        impl core::fmt::Display for $error {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Debug::fmt(self, f)
            }
        }

        impl core::error::Error for $error {}

        impl embedded_io_async::Error for $error {
            fn kind(&self) -> embedded_io_async::ErrorKind {
                match self {
                    $($arms)*
                }
            }
        }
    }
}

impl_error!(PacketReadError, {
    PacketReadError::ProvidedDstTooSmall => eioa::ErrorKind::InvalidInput,
    PacketReadError::WatchdogTimeout => eioa::ErrorKind::TimedOut,
});

impl_error!(PacketWriteError, {
    PacketWriteError::PacketTooLarge => eioa::ErrorKind::InvalidInput,
    PacketWriteError::WatchdogTimeout => eioa::ErrorKind::TimedOut,
});
