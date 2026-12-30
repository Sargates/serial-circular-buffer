/// Used to contain all marker types

use core::marker::PhantomData;
use core::sync::atomic;
use core::sync::atomic::AtomicUsize;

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
pub trait CircularBufferMode<'d>              { type Mode: Duplex<'d>; }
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


// pub enum ZeroOnInit {
//     ReadIndex,
//     WriteIndex,
//     Both
// }
//
// pub trait CircularBufferMode<'d>              { const ZERO_ON_INIT: ZeroOnInit; }
// impl<'d> CircularBufferMode<'d> for Read      { const ZERO_ON_INIT: ZeroOnInit = ZeroOnInit::WriteIndex; }
// impl<'d> CircularBufferMode<'d> for Write     { const ZERO_ON_INIT: ZeroOnInit = ZeroOnInit::WriteIndex; }
// impl<'d> CircularBufferMode<'d> for ReadWrite { const ZERO_ON_INIT: ZeroOnInit = ZeroOnInit::Both; }
