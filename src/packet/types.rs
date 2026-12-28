// using trait field `const HEADER_SIZE: usize` would require `feature(generic_const_exprs)`
// tracking issue: https://github.com/rust-lang/rust/issues/76560
pub trait Packet<'d, const HEADER_SIZE: usize> {

    /// Returns an array that represents the header.
    ///
    /// This could be stored within `Self` or generated on demand if it's small enough.
    fn header<'b>(&'b self) -> [u8; HEADER_SIZE];

    /// Returns a slice of the `data` field of the packet
    fn data<'b>(&'b self) -> &'b [u8];

    /// Returns a mutable slice to the `data` field of the packet
    fn data_mut<'b>(&'b mut self) -> &'b mut [u8];

    /// Unpacks the packet length from the header.
    /// This value *must* include the HEADER_SIZE and necessary padding
    ///
    /// Used for Write and Read modes
    fn extract_packet_length(header: [u8; HEADER_SIZE]) -> usize;

    /// Unpacks the number of data bytes from the header.
    /// This value *must* only include the number of data bytes within
    /// the packet (excluding padding and `HEADER_SIZE`)
    ///
    /// Used when reading to know how many bytes are actual data.
    fn extract_data_length(header: [u8; HEADER_SIZE]) -> usize;
}

pub enum ReadResult<T> {
    /// In case the maximum size of a packet isn't knowable at compile time
    ProvidedDstTooSmall,
    WatchdogTimeout,
    Success(T)
}

pub enum WriteResult {
    /// Could really only happen if the reader is not actively reading
    WatchdogTimeout,
    Success(usize)
}
