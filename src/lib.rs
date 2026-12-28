#![no_std]

mod buffer;
pub use buffer::{CircularBuffer, markers, codes as buffer_codes};
pub use buffer::codes::{ReadStatus, WriteStatus};
pub use markers::{Read, Write, ReadWrite};

#[cfg(feature = "packetized")]
pub mod packet;

#[cfg(target_pointer_width = "64")]
#[cfg(test)]
#[path = "64-bit-tests.rs"] pub(crate) mod tests;

#[cfg(target_pointer_width = "32")]
#[cfg(test)]
#[path = "32-bit-tests.rs"] pub(crate) mod tests;
