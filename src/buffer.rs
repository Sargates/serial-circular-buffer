use core::marker::PhantomData;
use core::sync::atomic;
use core::sync::atomic::AtomicUsize;

use crate::return_codes::*;

// ******************* Helper functions *******************
/// Calculate the previous index in the circular buffer
pub(crate) fn prev(i: usize, len: usize) -> usize {
    i.wrapping_add(usize::MAX).min(len-1)
}
#[allow(unused)]
/// Calculate the next index in the circular buffer
pub(crate) fn next(i: usize, len: usize) -> usize {
    // not used right now (maybe ever)
    i.wrapping_sub(usize::MAX).rem_euclid(len) // modulo
}

// ******************* Circular Buffer *******************
/// Used to represent a read-only circular buffer.
///
/// Note: "Read-only" refers exclusively to the data buffer;
/// mutable access is still needed to perform reads.
pub struct Read;

/// Used to represent a write-only circular buffer.
pub struct Write;

/// Use to represent a readable and writable circular buffer.
pub struct ReadWrite;

pub trait Duplex<'d> {
    fn from_raw(rd_idx: &'d AtomicUsize, wr_idx: &'d AtomicUsize) -> Self;
}
pub trait CircularBufferMode<'d> { type Mode: Duplex<'d>; }
impl<'d> CircularBufferMode<'d> for Read      { type Mode = HalfDuplex<'d, Read>; }
impl<'d> CircularBufferMode<'d> for Write     { type Mode = HalfDuplex<'d, Write>; }
// this having `Mode = HalfDuplex<'d, Write>` is just to make the type system
// happy. it could be anything that satisfies trait restraints since FullDuplex
// is too annoying to support
impl<'d> CircularBufferMode<'d> for ReadWrite { type Mode = HalfDuplex<'d, Write>; }

#[allow(unused)]
pub struct HalfDuplex<'d, T>(pub(crate) usize, pub(crate) &'d AtomicUsize, PhantomData<T>);
impl<'d> Duplex<'d> for HalfDuplex<'d, Read> {
    fn from_raw(rd_idx: &'d AtomicUsize, _wr_idx: &'d AtomicUsize) -> Self {
        rd_idx.store(0, atomic::Ordering::Release);
        HalfDuplex(0, rd_idx, PhantomData)
    }
}
impl<'d> Duplex<'d> for HalfDuplex<'d, Write> {
    fn from_raw(_rd_idx: &'d AtomicUsize, wr_idx: &'d AtomicUsize) -> Self {
        wr_idx.store(0, atomic::Ordering::Release);
        HalfDuplex(0, wr_idx, PhantomData)
    }
}

/// Represents the first 8 bytes of the TX and RX buffers as atomic `u32`s.
pub(crate) struct CircBufferHeader<'d, T>
where
    T: CircularBufferMode<'d>
{
    pub(crate) rd_idx: &'d AtomicUsize,
    pub(crate) wr_idx: &'d AtomicUsize,
    /// a local tracker to avoid the overhead of atomic reads. either
    /// `wr_idx` or `rd_idx` gets this value written after every operation
    pub(crate) inner: T::Mode,
    _mode: PhantomData<T>,
}

impl<'d, T> CircBufferHeader<'d, T>
where
    T: CircularBufferMode<'d>
{
    /// Zeros the atomic values and builds a header struct
    pub(crate) fn init(rd_idx: &'d AtomicUsize, wr_idx: &'d AtomicUsize) -> Self {
        // to avoid race conditions, we gate with associated values; creating
        // a reader would effectively wipe data in the buffer by resetting
        // these indices
        let inner = T::Mode::from_raw(rd_idx, wr_idx);
        Self { rd_idx, wr_idx, inner, _mode: PhantomData }
    }
}

/// A circular buffer over a slice in memory.
///
/// The implementation assumes it has ownership over the region represented by
/// the slice because creating an owned array is a pain in the ass in embedded.
///
/// As a sidenote, arbitrarily defining `&[u8]` over memory using
/// `slice::from_raw_parts_mut` without first using `&[MaybeUninit<u8>]` is
/// considered undefined behavior by the compiler.
pub struct CircularBuffer<'d, Mode> where
    Mode: CircularBufferMode<'d>
{
    pub(crate) header: CircBufferHeader<'d, Mode>,
    pub(crate) inner: &'d mut [u8],
}

impl<'d, T> CircularBuffer<'d, T>
where
    T: CircularBufferMode<'d>
{
    /// Create a new `CircularBuffer` over a region
    /// of memory represented by a slice.
    ///
    /// # Requirements
    ///
    /// Requires that the alignment of `inner` matches
    /// the alignment of a `usize` pointer, `*mut usize`.
    /// - 4-byte alignment on 32-bit
    /// - 8-byte alignment on 64-bit
    ///
    /// # Safety
    ///
    /// Requires sole ownership over the region represented
    /// by the slice.
    pub fn new(inner: &'d mut [u8]) -> Result<CircularBuffer<'d, T>, BufferCreateError> {
        // split the raw shared-memory buffer and divy up the header fields and in-use memory
        unsafe fn split<'d, T>(raw: &'d mut [u8]) -> Result<(CircBufferHeader<'d, T>, &'d mut [u8]), BufferCreateError>
        where
            T: CircularBufferMode<'d>
        { 
            if raw.len() < 2*core::mem::size_of::<usize>() {
                return Err(BufferCreateError::BufferTooSmall);
            }
            // split the region into header fields and buffer
            let (header, raw) = raw.split_at_mut(2*core::mem::size_of::<usize>());
            let (rd_idx, wr_idx) = header.split_at_mut(core::mem::size_of::<usize>());

            unsafe fn to_atomic(idx: &mut [u8]) -> &AtomicUsize {
                if idx.len() != core::mem::size_of::<AtomicUsize>() {
                    panic!("during creation of the AtomicUsize, supplied non 4-byte slice");
                }
                let ptr = &mut idx[0] as *mut u8 as *mut usize;
                // compiler throws a fit about this line not
                // being in an unsafe block, even though it's
                // in a double-nested unsafe function!
                unsafe { AtomicUsize::from_ptr(&mut *ptr) }
            }

            // here too!!! 
            let header = unsafe {
                CircBufferHeader::<T>::init(to_atomic(rd_idx), to_atomic(wr_idx))
            };

            // Zephyr's ICMsg spec drops the last byte from the active memory region
            let raw_len = raw.len();
            Ok((header, raw.split_at_mut(raw_len-1).0))
        }

        let (header, inner) = unsafe { split(inner) }?;

        Ok(Self { header, inner })
    }
    pub fn destroy(self) -> &'d mut [u8] {
        // we reconstruct the original slice provided to the constructor
        // we know that the memory layout is
        //
        // 2*sizeof(usize)  |  inner.len()  |  1 byte
        //
        // so we can unsafely reconstruct that
        unsafe {
            let start = self.inner.as_mut_ptr().sub(2*core::mem::size_of::<usize>());
            let len = 2*core::mem::size_of::<usize>() + self.inner.len() + 1;
            core::slice::from_raw_parts_mut(start, len)
        }
    }
}

impl<'d> CircularBuffer<'d, Write> {

    /// Perform a write on the circular buffer
    ///
    /// # Safety
    ///
    /// The current implementation can't fail (bar any missing unit tests)
    /// so the return type is `Result<ReadStatus, !>`, which can safely
    /// have `.unwrap()` called
    pub fn write(&mut self, src: &[u8]) -> WriteStatus {
        //* From Zephyr's ICMsg spec, basic circular buffer impl
        //* src: https://docs.zephyrproject.org/latest/services/ipc/ipc_service/backends/ipc_service_icmsg.html#bonding
        // This is usual FIFO with a circular buffer:
        //     The Indexes (rd_idx and wr_idx) are wrapped around when they reach the end of the data buffer.
        //     The FIFO is empty if rd_idx == wr_idx.
        //     The FIFO has one byte less capacity than the data buffer length.
        let rd_idx = self.header.rd_idx.load(atomic::Ordering::Acquire);
        let wr_idx = self.header.inner.0;
        // let wr_idx = self.header.wr_idx.load(atomic::Ordering::Acquire);

        // the commpiler probably makes this optimization already, whatever
        let src_len = src.len();
        let dst_len = self.inner.len();

        // the most bytes that *could* be written in this operation
        let maximum_bytes_writable = core::cmp::min(self.empty_space(), src_len);
        // performance optimization to return early
        if maximum_bytes_writable == 0 { return WriteStatus::BufferFull(0) }

        // the number of unread bytes in the buffer
        let unread_data = self.unread_bytes();

        let tx = &mut self.inner;
        // the most that we can fill the buffer is `dst_len`-1
        // so if the data we want to write 
        let new_wr_idx = if src_len + unread_data >= dst_len {
            // writing all of `src` would overwrite unread
            // data, we need to clamp it to `rd_idx-1`
            prev(rd_idx, dst_len)
        } else {
            (wr_idx + maximum_bytes_writable) % dst_len
        };
        // now we just need to write to the buffer

        let n_bytes_written: usize = 
            if wr_idx <= new_wr_idx { new_wr_idx - wr_idx }
            else                    { dst_len + new_wr_idx - wr_idx }
        ;

        // perform the copy
        if new_wr_idx < wr_idx {
            let bytes_until_wrap = dst_len-wr_idx;
            tx[wr_idx..].copy_from_slice(&src[..bytes_until_wrap]);
            tx[..new_wr_idx].copy_from_slice(&src[bytes_until_wrap..n_bytes_written]);
        } else {
            tx[wr_idx..new_wr_idx].copy_from_slice(&src[..n_bytes_written]);
        }

        self.header.inner.0 = new_wr_idx;
        self.header.wr_idx.store(self.header.inner.0, atomic::Ordering::Release);
        // self.header.wr_idx.store(new_wr_idx, atomic::Ordering::Release);

        if new_wr_idx == prev(rd_idx, dst_len)
             { WriteStatus::BufferFull(n_bytes_written) }
        else { WriteStatus::Success(n_bytes_written) }
    }
    /// Reset the circular buffer by marking all data contained within it as garbage.
    /// 
    /// Does this by setting the read and write heads equal,
    /// effectively making the contained data unreadable on
    /// the other end.
    pub fn reset(&mut self) {
        let wr_idx = self.header.wr_idx.load(atomic::Ordering::Acquire);
        self.header.rd_idx.store(wr_idx, atomic::Ordering::Release);
    }

    /// Gets the number of "empty" bytes (writable) in the array; the maximum
    /// number of bytes writable to the array
    pub fn empty_space(&self) -> usize {
        let dst_len = self.inner.len();

        // the maximum number of bytes that can be written
        // is `N-1` for `self.inner.len() == N`
        dst_len-1 - self.unread_bytes()
    }

    /// Calculates the number of bytes that are
    /// readable from the complementary `ReadOnly`
    pub fn unread_bytes(&self) -> usize {
        let rd_idx = self.header.rd_idx.load(atomic::Ordering::Acquire);
        let wr_idx = self.header.inner.0;
        let dst_len = self.inner.len();

        // the number of unread bytes in the buffer
        if wr_idx >= rd_idx { wr_idx - rd_idx }
        else                { dst_len + wr_idx - rd_idx }
    }
}
impl<'d> CircularBuffer<'d, Read> {
    /// Perform a read on the circular buffer
    ///
    /// # Safety
    ///
    /// The current implementation can't fail (bar any missing unit tests)
    /// so the return type is `Result<ReadStatus, !>`, which can safely
    /// have `.unwrap()` called
    pub fn read(&mut self, dst: &mut [u8]) -> ReadStatus {
        //* From Zephyr's ICMsg spec, basic circular buffer impl
        //* src: https://docs.zephyrproject.org/latest/services/ipc/ipc_service/backends/ipc_service_icmsg.html#bonding
        // This is usual FIFO with a circular buffer:
        //     The Indexes (rd_idx and wr_idx) are wrapped around when they reach the end of the data buffer.
        //     The FIFO is empty if rd_idx == wr_idx.
        //     The FIFO has one byte less capacity than the data buffer length.

        let (status, new_rd_idx) = self._peek(dst);

        self.header.inner.0 = new_rd_idx;
        self.header.rd_idx.store(self.header.inner.0, atomic::Ordering::Release);
        status
    }
    fn _peek(&mut self, dst: &mut [u8]) -> (ReadStatus, usize) {
        let rx = &self.inner;
        let rd_idx = self.header.inner.0;

        // the commpiler probably makes this optimization already, whatever
        let src_len = rx.len();
        let dst_len = dst.len();

        let n_bytes_in_buffer = self.bytes_left_to_read();
        let max_bytes_readable = core::cmp::min(n_bytes_in_buffer, dst_len);
        if max_bytes_readable == 0 { return (ReadStatus::BufferEmpty(0), rd_idx) }

        let dst = &mut dst[..max_bytes_readable]; // cut off the rest, makes index math easier

        let bytes_until_wrap = src_len-rd_idx;

        let new_rd_idx = if bytes_until_wrap >= max_bytes_readable {
            dst[..max_bytes_readable].copy_from_slice(&rx[rd_idx..rd_idx+max_bytes_readable]);
            rd_idx+max_bytes_readable
        } else {
            dst[..bytes_until_wrap].copy_from_slice(&rx[rd_idx..]);
            dst[bytes_until_wrap..].copy_from_slice(&rx[..rd_idx+max_bytes_readable-src_len]);
            rd_idx+max_bytes_readable-src_len
        };

        // were we clamped?
        let status = if n_bytes_in_buffer > dst_len
             { ReadStatus::BufferNotEmpty(max_bytes_readable) }
        else { ReadStatus::BufferEmpty(max_bytes_readable) };

        (status, new_rd_idx)
    }
    /// Peek at the data in the buffer
    ///
    /// Does not increment the read head `rd_idx`. Otherwise equivalent to `read`
    pub fn peek(&mut self, dst: &mut [u8]) -> ReadStatus {
        let (status, _) = self._peek(dst);
        status
    }
    /// The number of bytes made available to `CircularBuffer<Read>` readers of the buffer
    pub fn bytes_left_to_read(&self) -> usize {
        let rd_idx = self.header.inner.0;
        let wr_idx = self.header.wr_idx.load(atomic::Ordering::Acquire);

        // range: [0,src_len)
        if rd_idx <= wr_idx { wr_idx - rd_idx }
        else                { self.inner.len() + wr_idx - rd_idx }

    }
}

impl<'d> CircularBuffer<'d, ReadWrite> {
    /// Split the `ReadWrite` circular buffer into dedicated
    /// `ReadOnly` and `WriteOnly` circular buffers.
    ///
    /// # Side effects:
    ///
    /// Resets the buffer. Make sure the buffer is empty if that's not what you want
    pub fn split(self) -> (CircularBuffer<'d, Read>, CircularBuffer<'d, Write>) {
        let inner: &mut [u8] = self.destroy();

        let len = inner.len();

        // it's probably possible to just do reference shenanigans to duplicate
        // `self` (and the underlying references within it) then call `transmute`
        // similar to how `read`/`write` does it. whatever
        let (tx, rx) = unsafe {
            (
                core::slice::from_raw_parts_mut(core::ptr::from_mut(&mut inner[0]), len),
                core::slice::from_raw_parts_mut(core::ptr::from_mut(&mut inner[0]), len)
            )
        };

        // For `CircularBuffer<ReadWrite>::split`, destroying and then
        // re-constructing dedicated `ReadOnly` and `WriteOnly` should
        // be fine since these are atomic writes.

        // safe to unwrap here. if `self` exists, then we know
        // that creation succeeded once, so re-instantiating
        // this will still work
        (
            CircularBuffer::<Read>::new(rx).unwrap(),
            CircularBuffer::<Write>::new(tx).unwrap()
        )
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_prev_idx() {
        let array_len = 1024;
        let inputs = [0, 256, 512, 1023];
        let outputs = inputs.map(|i| super::prev(i, array_len));
        assert_eq!(outputs, [1023, 255, 511, 1022]);
    }
    #[test]
    fn test_next_idx() {
        let array_len = 1024;
        let inputs = [0, 256, 512, 1023];
        let outputs = inputs.map(|i| super::next(i, array_len));
        assert_eq!(outputs, [1, 257, 513, 0]);
    }

    #[test]
    fn read_write_split() {
        let mut data = [0; 64];
        const MESSAGE: [u8; 4] = [42, 127, 50, 255];

        let buffer = CircularBuffer::<ReadWrite>::new(&mut data).unwrap();

        let (mut rx, mut tx) = buffer.split();

        let (bytes_written, _) = tx.write(&MESSAGE).into();
        assert_eq!(4usize, bytes_written);

        let mut receiver = [0; 8];
        let (bytes_read, _) = rx.read(&mut receiver).into();
        assert_eq!(4usize, bytes_read);
        assert_eq!(receiver[..bytes_read], MESSAGE);
    }

    #[test]
    fn destroy_equivalence() {
        let mut data = [0; 64];

        fn test<'d, T>(data: &'d mut [u8]) where T: CircularBufferMode<'d> {
            let start_len = data.len();

            let buffer = CircularBuffer::<T>::new(data).unwrap();
            let len = buffer.destroy().len();
            assert_eq!(start_len, len);
        }
        test::<Read>(&mut data);

        data.fill(0);

        test::<Write>(&mut data);

        data.fill(0);

        test::<ReadWrite>(&mut data);
        
    }
    #[test]
    fn destroy_address_equivalence() {
        let mut data = [0; 64];
        fn test<'d, T>(data: &'d mut [u8]) where T: CircularBufferMode<'d> {
            let orig = data.as_mut_ptr();
            let buffer = CircularBuffer::<T>::new(data).unwrap();
            let ptr = buffer.destroy().as_mut_ptr();
            assert_eq!(orig, ptr);
        }

        test::<Read>(&mut data);

        data.fill(0);

        test::<Write>(&mut data);

        data.fill(0);

        test::<ReadWrite>(&mut data);
        
    }
    #[test]
    fn destroy_after_split() {
        // read-write buffer
        let mut data = [0u8; 64];
        for i in 0..64 { data[i] = i as u8; }

        // simulate the process of zeroing the first `2*sizeof(usize)`
        let mut matching = data.clone();
        matching[0..2*core::mem::size_of::<usize>()].fill(0);



        let buffer = CircularBuffer::<ReadWrite>::new(&mut data).unwrap();
        let (rx, tx) = buffer.split();

        let tx = tx.destroy();
        let rx = rx.destroy();
        let tx_len = tx.len();
        let rx_len = rx.len();
        assert_eq!(tx_len, matching.len());
        assert_eq!(rx_len, matching.len());

        assert_eq!(tx, matching);
        assert_eq!(rx, matching);
    }
}

