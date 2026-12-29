/// An error denoting why creationg failed
#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum BufferCreateError {
    /// Thrown when the size of a supplied slice is less than 8 bytes.
    /// Can't fit read/write indices within size provided
    BufferTooSmall
}

/// Because [read](crate::CircularBuffer::read) and [write](crate::CircularBuffer::write)
/// can't fail outright, this trait is used as a shorthand to extract the
/// number of bytes written, and a boolean of whether more operations are
/// needed.
///
/// For `write` operations, `(_, false)` signifies the entire slice was written
/// successfully. For `read` operations, `(_, false)` signifies all unread data
/// in the buffer was copied to the provided slice. Additionally for `read`
/// operations, `(0, false)` signifies the buffer is empty, and for `write`
/// operations, (0, false) signifies the provided slice is zero-length.
///
/// # Layout
/// - `usize`: Number of bytes processed (written or read)
/// - `bool`: "Are more operations needed?"
pub trait IntoPair {
    fn into_pair(self) -> (usize, bool);
}

#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum WriteError {
    /// Signifies that the TX buffer is too full to copy into.
    ///
    /// Contains the number of bytes that were written successfully
    IncompleteWrite(usize),
}
impl IntoPair for Result<usize, WriteError> {
    /// See [IntoPair] for documentation
    fn into_pair(self) -> (usize, bool) {
        let inner = match self {
            Ok(n) => n,
            Err(WriteError::IncompleteWrite(n)) => n,
        };
        (inner, matches!(self, Err(_)))
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ReadError {
    /// Signifies that the buffer is not empty and `read` must be called again
    ///
    /// Contains the number of bytes that were copied successfully.
    IncompleteRead(usize)
}
impl IntoPair for Result<usize, ReadError> {
    /// See [IntoPair] for documentation
    fn into_pair(self) -> (usize, bool) {
        let inner = match self {
            Ok(n) => n,
            Err(ReadError::IncompleteRead(n)) => n,
        };
        (inner, matches!(self, Err(_)))
    }
}

