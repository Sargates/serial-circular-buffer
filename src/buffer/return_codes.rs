/// An error denoting why creationg failed
#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum BufferCreateError {
    /// Thrown when the size of a supplied slice is less than 8 bytes.
    /// Can't fit read/write indices within size provided
    BufferTooSmall
}

#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum WriteStatus {
    /// Signifies that a write was successful with no side effects
    ///
    /// # Contents
    ///
    /// Signifies the number of bytes written on the previous attempt.
    Success(usize),

    /// Signifies that the TX buffer is too full to write the entire
    /// provided slice as it would result in a loss of data.
    ///
    /// # Contents
    ///
    /// Signifies the number of bytes that were written successfully.
    BufferFull(usize),
}
impl Into<(usize, bool)> for WriteStatus {
    /// Used as a shorthand to extract `n_bytes` and
    /// whether more `read` operations are needed
    ///
    /// # Layout
    /// - `usize`: Number of bytes read
    /// - `bool`: "Is the buffer full?"
    fn into(self) -> (usize, bool) {
        let inner = match self {
            Self::Success(n) => n,
            Self::BufferFull(n) => n,
        };
        (inner, matches!(self, Self::BufferFull(_)))

    }
}

#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum WriteError {}

#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ReadStatus {
    /// Signifies that the buffer is now empty
    ///
    /// # Contents
    ///
    /// Signifies the number of bytes read on the last operation
    BufferEmpty(usize),

    /// Signifies that the buffer is not empty and `read` must be called again
    ///
    /// # Contents
    ///
    /// Signifies the number of bytes read on the last operation
    BufferNotEmpty(usize)
}
impl Into<(usize, bool)> for ReadStatus {
    /// Used as a shorthand to extract `n_bytes` and
    /// whether more `read` operations are needed
    ///
    /// # Layout
    /// - `usize`: Number of bytes read
    /// - `bool`: "Is there more to read?"
    fn into(self) -> (usize, bool) {
        let inner = match self {
            Self::BufferEmpty(n) => n,
            Self::BufferNotEmpty(n) => n,
        };
        (inner, matches!(self, Self::BufferNotEmpty(_)))

    }
}

#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ReadError {}
