use core::marker::PhantomData;
use core::sync::atomic;
use core::sync::atomic::AtomicUsize;

use crate::return_codes::*;

// ******************* Helper functions *******************
/// Calculate the previous index in the circular buffer
pub(crate) fn prev(i: usize, len: usize) -> usize {
    i.wrapping_add(usize::MAX).min(len-1)
}
/// Calculate the next index in the circular buffer
pub(crate) fn next(i: usize, len: usize) -> usize {
    i.wrapping_sub(usize::MAX).rem_euclid(len) // modulo
}

/// Used to represent a read-only circular buffer.
///
/// "Read-only" refers exclusively to the data buffer.
#[allow(unused)]
pub struct ReadOnly;

/// Used to represent a write-only circular buffer.
///
/// "Write-only" refers exclusively to the data buffer.
#[allow(unused)]
pub struct WriteOnly;

/// Use to represent a readable and writable circular buffer.
///
/// Not implemented (for now)
#[allow(unused)]
pub struct ReadWrite;

#[allow(unused)]
pub trait CircularBufferMode {}
impl CircularBufferMode for ReadOnly {}
impl CircularBufferMode for WriteOnly {}
impl CircularBufferMode for ReadWrite {}

/// Represents the first 8 bytes of the TX and RX buffers as atomic `u32`s.
pub(crate) struct CircBufferHeader<'d> {
    pub(crate) rd_idx: &'d AtomicUsize,
    pub(crate) wr_idx: &'d AtomicUsize,
}

impl<'d> CircBufferHeader<'d> {
    /// Zeros the atomic values and constructs a header struct
    pub(crate) fn init(rd_idx: &'d AtomicUsize, wr_idx: &'d AtomicUsize) -> Self {
        rd_idx.store(0, atomic::Ordering::Release);
        wr_idx.store(0, atomic::Ordering::Release);
        Self { rd_idx, wr_idx }
    }
}

/// A circular buffer over a slice in memory.
///
/// The implementation assumes it has ownership over the region represented by
/// the slice because creating an owned array is a pain in the ass in embedded.
///
/// As a tidbit, arbitrarily defining `&[u8]` over memory using
/// `slice::from_raw_parts_mut` without first using `&[MaybeUninit<u8>]` is
/// considered undefined behavior by the compiler. The ICMsg implementation
/// handles this on its own though
pub struct CircularBuffer<'d, Mode> {
    pub(crate) header: CircBufferHeader<'d>,
    pub(crate) inner: &'d mut [u8],
    pub(crate) _mode: PhantomData<Mode>
}

impl<'d, T> CircularBuffer<'d, T>
where
    T: CircularBufferMode
{
    /// Create a new `CircularBuffer` over a region of memory represented by a slice.
    ///
    /// # Safety
    ///
    /// Requires sole ownership over the region represented by the slice.
    /// This requirement ***is not*** statically enforced by the type system.
    pub fn new(inner: &'d mut [u8]) -> Result<CircularBuffer<'d, T>, BufferCreateError> {
        // split the raw shared-memory buffer and divy up the header fields and in-use memory
        unsafe fn split<'d>(raw: &'d mut [u8]) -> Result<(CircBufferHeader<'d>, &'d mut [u8]), BufferCreateError> { 
            if raw.len() < 8 {
                return Err(BufferCreateError::BufferTooSmall);
            }
            // split the region into header fields and buffer
            let (header, raw) = raw.split_at_mut(8);
            let (rd_idx, wr_idx) = header.split_at_mut(4);

            unsafe fn to_atomic(idx: &mut [u8]) -> &AtomicUsize {
                if idx.len() != 4 {
                    panic!("during creation of the AtomicUsize, supplied non 4-byte slice");
                }
                let ptr = &mut idx[0] as *mut u8 as *mut usize;
                // compiler throws a fucking fit about this line not being in
                // an unsafe block, even though it's in a double-nested unsafe
                // function!
                unsafe { AtomicUsize::from_ptr(&mut *ptr) }
            }

            // this shit too!!! 
            let header = unsafe {
                CircBufferHeader::init(to_atomic(rd_idx), to_atomic(wr_idx))
            };

            // Zephyr's ICMsg spec drops the last byte from the active memory region
            let raw_len = raw.len();
            Ok((header, raw.split_at_mut(raw_len-1).0))
        }


        let (header, inner) = unsafe { split(inner) }?;

        Ok(Self { header, inner, _mode: PhantomData })
    }
}

impl<'d> CircularBuffer<'d, WriteOnly> {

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
        let tx = &mut self.inner;
        let rd_idx = self.header.rd_idx.load(atomic::Ordering::Acquire);
        let wr_idx = self.header.wr_idx.load(atomic::Ordering::Acquire);

        // the commpiler probably makes this optimization already, whatever
        let src_len = src.len();
        let dst_len = tx.len();

        // There's no way to differentiate between reading 0 bytes and reading
        // N bytes (where N is `rx.len()`) because `rd_idx` and `wr_idx` would
        // both be equal, so we define this limit is use it where necessary in
        // the math
        // let max_writable_idx = dst_len.saturating_sub(1);

        // println!("{wr_idx:?}");
        // println!("{src_len:?}");
        // println!("{dst_len:?}");

        // This method is kind of shit.
        // I wish I understood whatever kind math this is enough to be
        // able to work through this mathematically.
        
        // Three cases:
        // - src is bigger than dst
        //     fill `dst`, wrap, fill remainder, send `bytes_written` as `dst_len`
        // - src is smaller than dst and we don't wrap
        //     fill `dst` on range `[wr_idx, wr_idx+src_len)`
        // - src is smaller than dst, but we wrap
        //     fill `dst[wr_idx..]`, wrap, and fill the leftover `dst`
        // let bytes_until_wrap = dst_len-wr_idx;
        // let (bytes_written, new_wr_idx) = {
        //     if max_writable_idx < src_len { // case 1
        //         println!("case 1");
        //         // neato math to calculate previous index
        //         let new_wr_idx = prev(wr_idx, dst_len-1);
        //         if wr_idx != 0 {
        //             tx[wr_idx..].copy_from_slice(&src[..bytes_until_wrap]);
        //             tx[..new_wr_idx].copy_from_slice(&src[bytes_until_wrap..max_writable_idx]);
        //         } else {
        //             tx[..new_wr_idx].copy_from_slice(&src[..max_writable_idx]);
        //         }
        //         (max_writable_idx, new_wr_idx)
        //     } else if bytes_until_wrap >= src_len { // case 2
        //         println!("case 2");
        //         tx[wr_idx..wr_idx+src_len].copy_from_slice(src);
        //         (src_len, wr_idx+src_len)
        //     } else  { // case 3: bytes_until_wrap < src_len
        //         println!("case 3");
        //         tx[wr_idx..].copy_from_slice(&src[..bytes_until_wrap]);
        //         let the_rest = src_len-bytes_until_wrap;
        //         tx[..the_rest].copy_from_slice(&src[src_len-the_rest..]);
        //         (src_len, the_rest)
        //     }
        // };
        
        // the number of unread bytes in the buffer
        let unread_data_count = if wr_idx >= rd_idx
             { wr_idx - rd_idx }
        else { dst_len + wr_idx - rd_idx };

        // the most bytes that *could* be written in this operation
        let maximum_bytes_writable =
            if wr_idx == prev(rd_idx, dst_len)
                 { 0 }
            else { core::cmp::min(dst_len-1, src_len) }
        ;

        // the most that we can fill the buffer is `dst_len`-1
        // so if the data we want to write 
        let new_wr_idx = if src_len + unread_data_count >= dst_len {
            // writing all of `src` would overwrite
            // unread data, we need to clamp it
            prev(rd_idx, dst_len)
        } else {
            // no clamp needed, generic wrapping write
            (wr_idx + maximum_bytes_writable) % dst_len
        };
        // now we just need to write to the buffer


        // // we calculate the "new" write head (after this operation) by assuming
        // // that there's no clamping due to `rd_idx`, then applying the clamp
        // // afterwards
        // let new_wr_idx = (wr_idx + maximum_bytes_writable) % dst_len;

        // clamp the `new_wr_idx` to prevent overwriting unread data
        // let new_wr_idx = if
        // ((wr_idx >= rd_idx) && (new_wr_idx < wr_idx) && (rd_idx <= new_wr_idx)) ||
        // ((wr_idx < rd_idx) && (rd_idx <= new_wr_idx))
        //
        //          { prev(rd_idx, dst_len) }
        //     else { new_wr_idx }
        // ;
        println!("rd_idx = {rd_idx:?}");
        println!("wr_idx = {wr_idx:?}");
        println!("src_len = {src_len:?}");
        println!("dst_len = {dst_len:?}");


        let n_bytes_written: usize = 
            if wr_idx <= new_wr_idx { new_wr_idx - wr_idx }
            else                    { dst_len + new_wr_idx - wr_idx }
        ;

        println!("unread_data_count = {unread_data_count:?}");
        println!("n_bytes_written = {n_bytes_written:?}");
        println!("new_wr_idx = {new_wr_idx:?}");

        // perform the copy
        if new_wr_idx < wr_idx {
            let bytes_until_wrap = dst_len-wr_idx;
            tx[wr_idx..].copy_from_slice(&src[..bytes_until_wrap]);
            tx[..new_wr_idx].copy_from_slice(&src[bytes_until_wrap..n_bytes_written]);
        } else {
            tx[wr_idx..new_wr_idx].copy_from_slice(&src[..n_bytes_written]);
        }

        // I don't even want to think about race conditions and overwriting unread data.
        // For IPC: Maybe you could reserve a secondary channel and 4-bytes in the tx buffer to act
        // as an ACK number--something similar to TCP? I don't know. I pray that it won't matter
        // TODO: there needs to be something that reads rd_idx and makes sure `wr_idx` doesn't wrap
        //       over it. that is, in a buffer of 512 bytes, writing 256 bytes, then writing 320
        //       bytes will overwrite the first 64 bytes, regardless of whether they're unread
        //* solution! we don't write to `rd_idx` on the TX side! (mindblowing, I know!)
        // self.header.rd_idx.store(wr_idx, atomic::Ordering::Release);
        self.header.wr_idx.store(new_wr_idx, atomic::Ordering::Release);
        // return bytes_written;
        if new_wr_idx == prev(rd_idx, dst_len)
             { WriteStatus::BufferFull(n_bytes_written) }
        else { WriteStatus::Success(n_bytes_written) }
    }
}
impl<'d> CircularBuffer<'d, ReadOnly> {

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

        let rx = &self.inner;
        let rd_idx = self.header.rd_idx.load(atomic::Ordering::Acquire);
        let wr_idx = self.header.wr_idx.load(atomic::Ordering::Acquire);

        // the commpiler probably makes this optimization already, whatever
        let src_len = rx.len();
        let dst_len = dst.len();

        // range: [0,src_len)
        let n_bytes_available: usize =
            if rd_idx <= wr_idx { wr_idx - rd_idx }
            else                { src_len + wr_idx - rd_idx }
        ;

        let bytes_read = core::cmp::min(n_bytes_available, dst_len);
        let dst = &mut dst[..bytes_read]; // cut off the rest, makes index math easier

        let bytes_until_wrap = src_len-rd_idx;

        let new_rd_idx = if bytes_until_wrap >= bytes_read {
            dst[..bytes_read].copy_from_slice(&rx[rd_idx..rd_idx+bytes_read]);
            rd_idx+bytes_read
        } else {
            dst[..bytes_until_wrap].copy_from_slice(&rx[rd_idx..]);
            dst[bytes_until_wrap..].copy_from_slice(&rx[..rd_idx+bytes_read-src_len]);
            rd_idx+bytes_read-src_len
        };

        self.header.rd_idx.store(new_rd_idx, atomic::Ordering::Release);

        // were we clamped?
        if n_bytes_available > dst_len
             { ReadStatus::BufferNotEmpty(bytes_read) }
        else { ReadStatus::BufferEmpty(bytes_read) }
    }
}


// we just transmute to 
impl<'d> CircularBuffer<'d, ReadWrite> {
    pub fn write(&mut self, src: &[u8]) -> WriteStatus {
        unsafe {
            core::mem::transmute::<&mut Self, &mut CircularBuffer<'d, WriteOnly>>(self)
                .write(src)
        }
    }
    pub fn read(&mut self, dst: &mut [u8]) -> ReadStatus {
        unsafe {
            core::mem::transmute::<&mut Self, &mut CircularBuffer<'d, ReadOnly>>(self)
                .read(dst)
        }
    }
    // not implemented yet. you'd need to unsafely duplicate `inner: &mut [u8]`
    // and pass it to two new instances of Read and Write. Duplicating *should*
    // be fine--I think this implementation is thread-safe--but I'm not making
    // any guarantees.
    pub fn split(self) -> (CircularBuffer<'d, ReadOnly>, CircularBuffer<'d, WriteOnly>) {
        todo!()
    }
}
