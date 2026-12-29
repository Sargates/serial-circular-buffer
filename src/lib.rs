#![no_std]

mod buffer;
pub use buffer::{CircularBuffer, markers, errors};
pub use buffer::errors::{ReadError, WriteError, IntoPair};
pub use markers::{Read, Write, ReadWrite};

mod features;

#[allow(unused)]
pub use features::*;

#[cfg(target_pointer_width = "64")]
#[cfg(test)]
#[path = "64-bit-tests.rs"] pub(crate) mod unit_tests;

#[cfg(target_pointer_width = "32")]
#[cfg(test)]
#[path = "32-bit-tests.rs"] pub(crate) mod unit_tests;

