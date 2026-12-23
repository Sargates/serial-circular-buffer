#![no_std]

// **************** The circular buffer ****************
mod buffer;
pub use buffer::*;

// ******************* Status codes *******************
mod return_codes;
pub mod codes {
    use crate::return_codes;

    pub use return_codes::{
        BufferCreateError,
        WriteStatus, WriteError,
        ReadStatus, ReadError,
    };
}

#[cfg(target_pointer_width = "64")]
#[cfg(test)]
#[path = "64-bit-tests.rs"] pub(crate) mod tests;

#[cfg(target_pointer_width = "32")]
#[cfg(test)]
#[path = "32-bit-tests.rs"] pub(crate) mod tests;
