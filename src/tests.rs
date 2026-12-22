use core::sync::atomic;

use crate::*;

impl<'d, T> CircularBuffer<'d, T>
where
    T: CircularBufferMode
{
    pub fn set_heads(&self, rd_idx: usize, wr_idx: usize) {
        self.header.rd_idx.store(rd_idx, atomic::Ordering::Release);
        self.header.wr_idx.store(wr_idx, atomic::Ordering::Release);
    }
}
impl<'d, WriteOnly> CircularBuffer<'d, WriteOnly> {
    pub fn dump(&self) -> &[u8] { self.inner }
}

#[repr(align(4))]
struct Alignment<const N: usize>([u8; N]);

fn pad<const N: usize, const M: usize>(dst: [u8; N]) -> Alignment<M> {
    // data layout is 8 bytes for rd_idx and wr_idx,
    // and dropping the last byte in the array
    const { assert!(M == N + 9) };
    let mut aligned = Alignment([0u8; M]);
    aligned.0[8..M-1].copy_from_slice(&dst);
    aligned
}
fn make_writeable<'d, const M: usize>(input: &'d mut [u8; M]) -> CircularBuffer::<'d, WriteOnly> {
    CircularBuffer::<WriteOnly>::new(input).unwrap()
}

fn make_readable<'d, const M: usize>(input: &'d mut [u8; M]) -> CircularBuffer::<'d, ReadOnly> {
    CircularBuffer::<ReadOnly>::new(input).unwrap()
}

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
fn write_once() {
    let src = [32; 6];
    let mut dst = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let (bytes_written, _) = buffer.write(&src).into();
    let post = buffer.dump();

    assert_eq!(post, [32, 32, 32, 32, 32, 32, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    assert_eq!(bytes_written, 6);
}
#[test]
fn write_twice() {
    let src1 = [32; 6];
    let src2 = [16; 7];
    let mut dst = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);
    let (bytes_written1, _) = buffer.write(&src1).into();
    let (bytes_written2, _) = buffer.write(&src2).into();

    let post = buffer.dump();

    assert_eq!(post, [32, 32, 32, 32, 32, 32, 16, 16, 16, 16, 16, 16, 16, 13, 14, 15]);
    assert_eq!(bytes_written1, 6);
    assert_eq!(bytes_written2, 7);
}
#[test]
fn write_overflow() {
    let src1 = [32; 11];
    let src2 = [16; 7];
    let mut dst = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);
    let (bytes_written1, _) = buffer.write(&src1).into();
    let (bytes_written2, _) = buffer.write(&src2).into();

    let post = buffer.dump();

    assert_eq!(post, [32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 16, 16, 16, 16, 15] as [u8; 16]);
    assert_eq!(bytes_written1, 11);
    assert_eq!(bytes_written2, 4);
}
#[test]
fn write_maximum() {
    let src = [32u8; 15];
    let mut dst = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);
    let (bytes_written, _) = buffer.write(&src).into();

    let post = buffer.dump();

    assert_eq!(post, [32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 15] as [u8; 16]);
    assert_eq!(bytes_written, 15);
}
#[test]
fn write_maximum_with_overlap() {
    let mut dst = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let small = [16; 6];
    let (bytes_written, _) = buffer.write(&small).into();
    let post = buffer.dump();
    assert_eq!(post, [16, 16, 16, 16, 16, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15] as [u8; 16]);
    assert_eq!(bytes_written, 6);

    let big   = [32; 15];
    let (bytes_written, _) = buffer.write(&big).into();
    let post = buffer.dump();
    assert_eq!(post, [16, 16, 16, 16, 16, 16, 32, 32, 32, 32, 32, 32, 32, 32, 32, 15] as [u8; 16]);
    assert_eq!(bytes_written, 9);
}
#[test]
fn write_maximum_minimum_offset() {
    let mut dst = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let small = [16; 1];
    let (bytes_written, _) = buffer.write(&small).into();
    let post = buffer.dump();
    assert_eq!(post, [16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15] as [u8; 16]);
    assert_eq!(bytes_written, 1);

    let big   = [32; 15];
    let (bytes_written, _) = buffer.write(&big).into();
    let post = buffer.dump();
    assert_eq!(post, [16, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 15] as [u8; 16]);
    assert_eq!(bytes_written, 14);
}
#[test]
fn write_src_too_big_to_fit() {
    let src = [32; 24];
    let mut dst = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let (bytes_written, _) = buffer.write(&src).into();
    let post = buffer.dump();
    assert_eq!(post, [32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 15] as [u8; 16]);
    assert_eq!(bytes_written, 15);
}
#[test]
fn write_src_too_big_to_fit_with_unread_with_unread() {
    let small = [16; 6];
    let very_big = [32; 24];
    let mut dst = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let (bytes_written, _) = buffer.write(&small).into();
    let post = buffer.dump();
    assert_eq!(post, [16, 16, 16, 16, 16, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15] as [u8; 16]);
    assert_eq!(bytes_written, 6);

    buffer.set_heads(6, 6);

    let (bytes_written, _) = buffer.write(&very_big).into();
    let post = buffer.dump();
    assert_eq!(post, [32, 32, 32, 32, 32, 16, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32] as [u8; 16]);
    assert_eq!(bytes_written, 15);
}

#[test]
fn read_basic() {
    let mut dst = [0; 6];
    let mut src = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 6);
    let (bytes_read, _) = buffer.read(&mut dst).into();

    assert_eq!(dst, [0, 1, 2, 3, 4, 5]);
    assert_eq!(bytes_read, 6);
}
#[test]
fn read_zero_bytes() {
    let mut dst = [32; 1];
    let mut src = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    let (bytes_read, _) = buffer.read(&mut dst).into();

    assert_eq!(dst, [32]);
    assert_eq!(bytes_read, 0);
}
#[test]
fn read_twice() {
    let mut dst = [0; 6];
    let mut src = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 6);
    let (bytes_read1, _) = buffer.read(&mut dst).into();
    assert_eq!(dst, [0, 1, 2, 3, 4, 5]);
    assert_eq!(bytes_read1, 6);

    let mut dst = [0; 7];
    buffer.set_heads(6, 13);
    let (bytes_read2, _) = buffer.read(&mut dst).into();

    assert_eq!(dst, [6, 7, 8, 9, 10, 11, 12]);
    assert_eq!(bytes_read2, 7);
}
#[test]
fn read_wait_i_made_the_buffer_too_small() {
    let mut dst = [0; 512];

    let mut src = pad::<1024, 1033>([16; 1024]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 624);
    
    let (bytes_read, need_read_again) = buffer.read(&mut dst).into();

    assert!(bytes_read == dst.len()); // "shit, the buffer's too small"
    assert!(need_read_again);
    assert_eq!(dst, [16; 512]);

    let _old_block = dst;
    let mut dst = [0; 512];

    let (bytes_read, need_read_again) = buffer.read(&mut dst).into();

    assert_eq!(bytes_read, 112);
    assert!(!need_read_again);
    assert_eq!(dst[..bytes_read], [16; 112]);
}
#[test]
fn read_buffer_way_too_big() {
    let mut dst = [0; 1024];
    let mut src = pad::<16, 25>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 15);

    let (bytes_read, _) = buffer.read(&mut dst).into();

    assert_eq!(bytes_read, 15);
    assert_eq!(dst[..15], [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]);
    assert_eq!(dst[15..], [0; 1024-15]);
}

// #[test]
// fn write_improper_finite_field_test() {
//     // two prime-number-lengthed arrays uses finite-field math to ensure proper operation
//     let mut dst = {
//         const LEN: usize = 1459;
//         let mut out = [0; LEN];
//         for i in 0..LEN {
//             out[i] = (i%256) as u8;
//         }
//         out
//     };
//     let src = {
//         const LEN: usize = 677;
//         let mut out = [0; LEN];
//         for i in (0..LEN).rev() {
//             out[i] = ((i+128)%256) as u8;
//         }
//         out
//     };
//
//     let before = dst.clone();
//
//     // pack multiple iteration counts into this test
//     for iterations in [1, dst.len()/2, dst.len()-1] {
//         dst.copy_from_slice(&before); // reset `dst`
//         let mut idx = 0;
//         for _ in 0..iterations {
//             idx = write_with_wrap(&mut dst, idx, &src);
//         }
//
//         assert_ne!(before, dst);
//     }
// }
//
// #[test]
// fn read_improper_finite_field_test() {
//     // two prime-number-lengthed arrays uses finite-field math to ensure proper operation
//     let src = {
//         const LEN: usize = 1459;
//         let mut out = [0; LEN];
//         for i in 0..LEN {
//             out[i] = (i%256) as u8;
//         }
//         out
//     };
//     let mut dst = {
//         const LEN: usize = 677;
//         let mut out = [0; LEN];
//         for i in (0..LEN).rev() {
//             out[i] = ((i+128)%256) as u8;
//         }
//         out
//     };
//
//     let before = dst.clone();
//
//     // pack multiple iteration counts into this test
//     for iterations in [1, src.len()/2, src.len()-1] {
//         dst.copy_from_slice(&before); // reset `dst`
//         let mut idx = 0;
//         for _ in 0..iterations {
//             idx = read_with_wrap(&src, idx, &mut dst);
//         }
//
//         assert_ne!(before, dst);
//     }
// }

// #[test]
// fn write_finite_field_test() {
//     // two prime-number-lengthed arrays uses finite-field math to ensure proper operation
//     const DST_LEN: usize = 1459;
//     let mut dst = {
//         let mut out = [0; DST_LEN];
//         for i in 0..DST_LEN {
//             out[i] = (i%256) as u8;
//         }
//         out
//     };
//     let src = {
//         const LEN: usize = 677;
//         let mut out = [0; LEN];
//         for i in (0..LEN).rev() {
//             out[i] = ((i+128)%256) as u8;
//         }
//         out
//     };
//
//     let before = dst.clone();
//
//     // let len = DST_LEN;
//     let mut idx = 0;
//     for _ in 0..1 {
//         idx = write_with_wrap(&mut dst, idx, &src);
//     }
//
//     assert_eq!(before, dst);
// }

// #[test]
// fn read_finite_field_test() {
//     // two prime-number-lengthed arrays uses finite-field math to ensure proper operation
//     let src = {
//         const LEN: usize = 1459;
//         let mut out = [0; LEN];
//         for i in 0..LEN {
//             out[i] = (i%256) as u8;
//         }
//         out
//     };
//     let mut dst = {
//         const LEN: usize = 677;
//         let mut out = [0; LEN];
//         for i in (0..LEN).rev() {
//             out[i] = ((i+128)%256) as u8;
//         }
//         out
//     };
//
//     let before = dst.clone();
//
//     let len = src.len();
//     let mut idx = 0;
//     for _ in 0..len {
//         idx = read_with_wrap(&src, idx, &mut dst);
//     }
//
//     assert_eq!(before, dst);
// }

