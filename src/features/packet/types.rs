// using trait field `const HEADER_SIZE: usize` would require `feature(generic_const_exprs)`
// tracking issue: https://github.com/rust-lang/rust/issues/76560
/// Trait to allow sending packets over the circular buffer.
pub trait Packet<'d, const HEADER_SIZE: usize> {
    /// Creates a new packet from a buffer.
    fn new(data: &'d mut[u8]) -> Self;

    /// Returns a tuple of the header and data slices.
    fn parts<'b>(&'b self) -> (&'b [u8; HEADER_SIZE], &'b [u8]);

    /// Returns a tuple of mutable references to the header and data slices.
    fn parts_mut<'b>(&'b mut self) -> (&'b mut [u8; HEADER_SIZE], &'b mut [u8]);

    /// Unpacks the packet length from the header.
    /// This value *must* include the HEADER_SIZE any necessary padding
    ///
    /// Used for Write and Read modes
    fn extract_packet_length(header: &[u8; HEADER_SIZE]) -> usize;

    /// Unpacks the number of data bytes from the header.
    /// This value *must* only include the number of data bytes within
    /// the packet (excluding padding and `HEADER_SIZE`)
    ///
    /// Used when reading to know how many bytes are actual data.
    fn extract_data_length(header: &[u8; HEADER_SIZE]) -> usize;
}

#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[derive(Debug)]
pub enum ReadResult<T> {
    /// Intended to give feed back to systems where the maximum size of a
    /// packet cannot be known.
    ProvidedDstTooSmall,
    /// Intended to avoid deadlocks due to reading too many times in a row.
    /// This condition is tracked via internal state within the future, it is
    /// not cancel-safe
    WatchdogTimeout,
    /// Self-explanatory
    Success(T)
}

#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[derive(Debug)]
pub enum WriteResult {
    /// Signifies that the packet trying to be written
    /// is too large to fit in the buffer
    PacketTooLarge,
    /// Intended to avoid deadlocks due to writing a packet too many times in a
    /// row. This condition is tracked via internal state within the future, it
    /// is not cancel-safe
    WatchdogTimeout,
    /// Self-explanatory
    Success(usize)
}
