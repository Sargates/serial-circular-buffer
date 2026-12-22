

// **************** The circular buffer ****************
mod buffer;
pub use buffer::*;

// ******************* Status codes *******************
mod return_codes;
mod codes {
    use crate::return_codes;

    use return_codes::{
        BufferCreateError,
        WriteStatus, WriteError,
        ReadStatus, ReadError,
    };
}

#[cfg(test)]
mod tests;
