extern crate std;

use core::sync::atomic;

use crate::*;
use crate::errors::IntoPair;
use crate::buffer::markers::*;

impl<'d> CircularBuffer<'d, Write> {
    pub fn dump(&self) -> (usize, usize, usize, &[u8]) {
        (
            self.header.rd_idx.load(atomic::Ordering::Acquire),
            self.header.wr_idx.load(atomic::Ordering::Acquire),
            self.header.inner.0,
            self.inner
        )
    }
}

impl<'d> CircularBuffer<'d, Read> {
    pub fn set_heads(&mut self, rd_idx: usize, wr_idx: usize) {
        self.header.wr_idx.store(wr_idx, atomic::Ordering::Release);
        self.header.rd_idx.store(rd_idx, atomic::Ordering::Release);
        self.header.inner.0 = rd_idx;
    }
    pub fn reset_heads(&mut self) {
        self.header.wr_idx.store(0, atomic::Ordering::Release);
        self.header.rd_idx.store(0, atomic::Ordering::Release);
        self.header.inner.0 = 0;
    }
}
impl<'d> CircularBuffer<'d, Write> {
    pub fn set_heads(&mut self, rd_idx: usize, wr_idx: usize) {
        self.header.wr_idx.store(wr_idx, atomic::Ordering::Release);
        self.header.rd_idx.store(rd_idx, atomic::Ordering::Release);
        self.header.inner.0 = wr_idx;
    }
    pub fn reset_heads(&mut self) {
        self.header.wr_idx.store(0, atomic::Ordering::Release);
        self.header.rd_idx.store(0, atomic::Ordering::Release);
        self.header.inner.0 = 0;
    }
}

#[repr(align(8))]
struct Alignment<const N: usize>([u8; N]);

// compile-time, target-aware function to add necessary padding to an array
fn pad<const N: usize, const M: usize>(dst: [u8; N]) -> Alignment<M> {
    // data layout is `2*sizeof(usize)` for rd_idx and wr_idx,
    // and dropping the last byte in the array
    const PTR_PAD: usize = 2*core::mem::size_of::<usize>();
    const { assert!(M == N + PTR_PAD + 1) };
    let mut aligned = Alignment([0u8; M]);
    aligned.0[PTR_PAD..M-1].copy_from_slice(&dst);
    aligned
}
pub fn make_writeable<'d, const M: usize>(input: &'d mut [u8; M]) -> CircularBuffer::<'d, Write> {
    CircularBuffer::<Write>::new(input).unwrap()
}

pub fn make_readable<'d, const M: usize>(input: &'d mut [u8; M]) -> CircularBuffer::<'d, Read> {
    CircularBuffer::<Read>::new(input).unwrap()
}
pub fn make_readwrite<'d, const M: usize>(input: &'d mut [u8; M]) -> CircularBuffer::<'d, ReadWrite> {
    CircularBuffer::<ReadWrite>::new(input).unwrap()
}

// ************************ Write-Only Tests ************************
#[test]
fn write_once() {
    let src = [32; 6];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let (bytes_written, _) = buffer.write(&src).into_pair();
    let post = buffer.dump();

    assert_eq!(post.3, [32, 32, 32, 32, 32, 32, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    assert_eq!(bytes_written, 6);
}
#[test]
fn write_twice() {
    let src1 = [32; 6];
    let src2 = [16; 7];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);
    let (bytes_written1, _) = buffer.write(&src1).into_pair();
    let (bytes_written2, _) = buffer.write(&src2).into_pair();

    let post = buffer.dump();

    assert_eq!(post.3, [32, 32, 32, 32, 32, 32, 16, 16, 16, 16, 16, 16, 16, 13, 14, 15]);
    assert_eq!(bytes_written1, 6);
    assert_eq!(bytes_written2, 7);
}
#[test]
fn write_overflow() {
    let src1 = [32; 11];
    let src2 = [16; 7];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);
    let (bytes_written1, _) = buffer.write(&src1).into_pair();
    let (bytes_written2, _) = buffer.write(&src2).into_pair();

    let post = buffer.dump();

    assert_eq!(post.3, [32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 16, 16, 16, 16, 15] as [u8; 16]);
    assert_eq!(bytes_written1, 11);
    assert_eq!(bytes_written2, 4);
}
#[test]
fn write_maximum() {
    let src = [32u8; 15];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);
    let (bytes_written, _) = buffer.write(&src).into_pair();

    let post = buffer.dump();

    assert_eq!(post.3, [32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 15] as [u8; 16]);
    assert_eq!(bytes_written, 15);
}
#[test]
fn write_maximum_with_overlap() {
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let small = [16; 6];
    let (bytes_written, _) = buffer.write(&small).into_pair();
    let post = buffer.dump();
    assert_eq!(post.3, [16, 16, 16, 16, 16, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15] as [u8; 16]);
    assert_eq!(bytes_written, 6);

    let big   = [32; 15];
    let (bytes_written, _) = buffer.write(&big).into_pair();
    let post = buffer.dump();
    assert_eq!(post.3, [16, 16, 16, 16, 16, 16, 32, 32, 32, 32, 32, 32, 32, 32, 32, 15] as [u8; 16]);
    assert_eq!(bytes_written, 9);
}
#[test]
fn write_maximum_minimum_offset() {
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let small = [16; 1];
    let (bytes_written, _) = buffer.write(&small).into_pair();
    let post = buffer.dump();
    assert_eq!(post.3, [16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15] as [u8; 16]);
    assert_eq!(bytes_written, 1);

    let big   = [32; 15];
    let (bytes_written, _) = buffer.write(&big).into_pair();
    let post = buffer.dump();
    assert_eq!(post.3, [16, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 15] as [u8; 16]);
    assert_eq!(bytes_written, 14);
}
#[test]
fn write_src_too_big_to_fit() {
    let src = [32; 24];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let (bytes_written, _) = buffer.write(&src).into_pair();
    let post = buffer.dump();
    assert_eq!(post.3, [32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 15] as [u8; 16]);
    assert_eq!(bytes_written, 15);
}
#[test]
fn write_src_too_big_to_fit_with_unread_with_unread() {
    let small = [16; 6];
    let very_big = [32; 24];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let (bytes_written, _) = buffer.write(&small).into_pair();
    let post = buffer.dump();
    assert_eq!(post.3, [16, 16, 16, 16, 16, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15] as [u8; 16]);
    assert_eq!(bytes_written, 6);

    buffer.set_heads(6, 6);

    let (bytes_written, _) = buffer.write(&very_big).into_pair();
    let post = buffer.dump();
    assert_eq!(post.3, [32, 32, 32, 32, 32, 16, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32] as [u8; 16]);
    assert_eq!(bytes_written, 15);
}
#[test]
fn write_too_full() {
    let src = [32; 16];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let (bytes_written, is_full) = buffer.write(&src).into_pair();
    let post = buffer.dump();

    assert!(is_full);
    assert_eq!(bytes_written, 15);
    assert_eq!(post.3, [32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 15] as [u8; 16]);


    let (bytes_written, is_full) = buffer.write(&src).into_pair();

    assert!(is_full);
    assert_eq!(bytes_written, 0);
}
#[test]
fn write_too_full_with_offset() {
    let src = [32; 16];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    buffer.set_heads(6, 6);

    let (bytes_written, is_full) = buffer.write(&src).into_pair();
    let post = buffer.dump();

    assert!(is_full);
    assert_eq!(bytes_written, 15);
    assert_eq!(post.3, [32, 32, 32, 32, 32, 5, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32] as [u8; 16]);

    let (bytes_written, is_full) = buffer.write(&src).into_pair();

    assert!(is_full);
    assert_eq!(bytes_written, 0);
}
#[test]
fn write_while_full() {
    let src = [32; 15];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let (bytes_written, is_full) = buffer.write(&src).into_pair();
    // let post = buffer.dump();

    assert!(is_full);
    assert_eq!(bytes_written, 15);
    // assert_eq!(post.3, [32, 32, 32, 32, 32, 5, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32] as [u8; 16]);

    let garb = [1];
    let (bytes_written, is_full) = buffer.write(&garb).into_pair();

    assert!(is_full);
    assert_eq!(bytes_written, 0);
}
#[test]
fn write_empty_while_full() {
    let src = [32; 15];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let (bytes_written, is_full) = buffer.write(&src).into_pair();
    // let post = buffer.dump();

    assert!(is_full);
    assert_eq!(bytes_written, 15);
    // assert_eq!(post.3, [32, 32, 32, 32, 32, 5, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32] as [u8; 16]);

    let garb = [];
    let (bytes_written, is_full) = buffer.write(&garb).into_pair();

    assert!(!is_full);
    assert_eq!(bytes_written, 0);
}

// ************************** WriteOnly Utility Function Tests **************************
#[test]
fn write_unread_bytes() {
    let src = [32; 6];
    let mut dst = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_writeable(&mut dst.0);

    let (bytes_written, _) = buffer.write(&src).into_pair();
    let unread = buffer.unread_bytes();

    assert_eq!(bytes_written, unread);
}

#[test]
fn write_empty_space() {
    let mut dst = pad::<16, 33>([0; 16]);
    let mut buffer = make_writeable(&mut dst.0);

    fn test(buffer: &mut CircularBuffer<'_, Write>, src: &[u8]) {
        buffer.reset();
        let (bytes_written, _) = buffer.write(&src).into_pair();
        assert_eq!(bytes_written, buffer.unread_bytes());
        assert_eq!(bytes_written, 15 - buffer.empty_space());
    }

    let data = std::vec![
        [7, 25, 51, 56, 80, 92, 96, 123, 127, 134, 138, 170, 187, 198, 220, 234    ],
        [5, 9, 34, 43, 52, 58, 73, 75, 101, 122, 139, 166, 171, 190, 235, 247      ],
        [3, 10, 16, 20, 32, 42, 48, 56, 67, 103, 136, 170, 224, 237, 243, 248      ],
        [4, 15, 19, 83, 93, 98, 100, 111, 120, 135, 164, 169, 200, 202, 224, 240   ],
        [8, 35, 92, 118, 120, 135, 149, 152, 172, 181, 190, 194, 201, 205, 228, 253],
        [29, 35, 80, 98, 136, 138, 144, 167, 185, 197, 203, 208, 209, 211, 213, 238],
        [2, 36, 42, 49, 72, 114, 133, 160, 173, 185, 186, 210, 213, 219, 222, 227  ],
        [22, 33, 37, 40, 59, 83, 100, 105, 151, 152, 153, 168, 189, 228, 234, 248  ],
        [19, 25, 49, 96, 101, 115, 119, 136, 137, 159, 167, 175, 219, 226, 240, 242],
        [36, 37, 58, 95, 97, 109, 111, 112, 126, 138, 160, 181, 183, 188, 202, 240 ],
        [6, 44, 46, 75, 103, 121, 125, 140, 155, 161, 178, 193, 206, 241, 245, 249 ],
        [7, 19, 23, 28, 36, 53, 74, 86, 108, 111, 115, 133, 150, 154, 164, 239     ],
        [11, 29, 43, 61, 88, 110, 117, 127, 135, 149, 173, 177, 185, 202, 212, 241 ],
        [21, 26, 27, 46, 50, 54, 78, 114, 146, 168, 173, 174, 175, 210, 235, 252   ],
        [2, 16, 27, 96, 129, 149, 182, 183, 184, 189, 207, 215, 216, 233, 243, 250 ],
        [7, 22, 31, 39, 46, 47, 62, 96, 114, 138, 171, 188, 200, 206, 253, 255     ],
        [8, 14, 53, 72, 85, 96, 100, 115, 121, 124, 137, 156, 158, 192, 207, 247   ]
    ];

    for i in 0..=16 {
        test(&mut buffer, &data[i][..i])
    }
}

// ************************** Read-Only Tests **************************
#[test]
fn read_basic() {
    let mut dst = [0; 6];
    let mut src = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 6);
    let (bytes_read, _) = buffer.read(&mut dst).into_pair();

    assert_eq!(dst, [0, 1, 2, 3, 4, 5]);
    assert_eq!(bytes_read, 6);
}
#[test]
fn read_zero_bytes() {
    let mut dst = [32; 1];
    let mut src = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    let (bytes_read, _) = buffer.read(&mut dst).into_pair();

    assert_eq!(dst, [32]);
    assert_eq!(bytes_read, 0);
}
#[test]
fn read_twice() {
    let mut dst = [0; 6];
    let mut src = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 6);
    let (bytes_read1, _) = buffer.read(&mut dst).into_pair();
    assert_eq!(dst, [0, 1, 2, 3, 4, 5]);
    assert_eq!(bytes_read1, 6);

    let mut dst = [0; 7];
    buffer.set_heads(6, 13);
    let (bytes_read2, _) = buffer.read(&mut dst).into_pair();

    assert_eq!(dst, [6, 7, 8, 9, 10, 11, 12]);
    assert_eq!(bytes_read2, 7);
}
#[test]
fn read_wait_i_made_the_buffer_too_small() {
    let mut dst = [0; 512];

    let mut src = pad::<1024, 1041>([16; 1024]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 624);
    
    let (bytes_read, need_read_again) = buffer.read(&mut dst).into_pair();

    assert!(bytes_read == dst.len()); // "shit, the buffer's too small"
    assert!(need_read_again);
    assert_eq!(dst, [16; 512]);

    let _old_block = dst;
    let mut dst = [0; 512];

    let (bytes_read, need_read_again) = buffer.read(&mut dst).into_pair();

    assert_eq!(bytes_read, 112);
    assert!(!need_read_again);
    assert_eq!(dst[..bytes_read], [16; 112]);
}
#[test]
fn read_buffer_way_too_big() {
    let mut dst = [0; 1024];
    let mut src = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 15);

    let (bytes_read, _) = buffer.read(&mut dst).into_pair();

    assert_eq!(bytes_read, 15);
    assert_eq!(dst[..15], [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]);
    assert_eq!(dst[15..], [0; 1024-15]);
}

#[test]
fn read_no_new_data() {
    let mut dst = [0; 16];
    let mut internal = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let buffer = make_readwrite(&mut internal.0);

    let (mut rx, mut tx) = buffer.split();

    let garbage = [16, 16, 16, 16];
    let (bytes_written, _) = tx.write(&garbage).into_pair();

    assert_eq!(bytes_written, 4);

    let (bytes_read, need_more_reads) = rx.read(&mut dst).into_pair();
    assert_eq!(bytes_read, 4);
    assert!(!need_more_reads);
    assert_eq!(dst[..bytes_read], garbage);

    let (bytes_written, _) = rx.read(&mut dst).into_pair();

    assert_eq!(bytes_written, 0);
}
#[test]
fn read_zero_sized_dst() {
    let mut dst = [0;0];
    let mut src = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 6);
    let (bytes_read, _) = buffer.read(&mut dst).into_pair();

    assert_eq!(dst, []);
    assert_eq!(bytes_read, 0);
}
#[test]
fn read_while_empty() {
    let mut dst = [0;15];
    let mut src = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 15);
    let (bytes_read, need_more_reads) = buffer.read(&mut dst).into_pair();

    assert!(!need_more_reads);
    assert_eq!(bytes_read, 15);
    // assert_eq!(post.3, [32, 32, 32, 32, 32, 5, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32] as [u8; 16]);

    let mut garb = [1];
    let (bytes_read, need_more_reads) = buffer.read(&mut garb).into_pair();

    assert!(!need_more_reads);
    assert_eq!(bytes_read, 0);
}
#[test]
fn read_nothing_while_empty() {
    let mut dst = [0;15];
    let mut src = pad::<16, 33>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 15);
    let (bytes_read, need_more_reads) = buffer.read(&mut dst).into_pair();

    assert!(!need_more_reads);
    assert_eq!(bytes_read, 15);
    // assert_eq!(post.3, [32, 32, 32, 32, 32, 5, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32] as [u8; 16]);

    let mut garb = [];
    let (bytes_read, need_more_reads) = buffer.read(&mut garb).into_pair();

    assert!(!need_more_reads);
    assert_eq!(bytes_read, 0);
}

#[test]
fn peek_eq_read() {
    let mut peek = [0;15];
    let mut dst = peek.clone();
    let mut src = pad::<16, 33>([16; 16]);
    let mut buffer = make_readable(&mut src.0);

    buffer.set_heads(0, 6);
    let (bytes_peeked, would_need_more_reads) = buffer.peek(&mut peek).into_pair();

    assert!(!would_need_more_reads);
    assert_eq!(bytes_peeked, 6);

    let (bytes_read, need_more_reads) = buffer.read(&mut dst).into_pair();

    assert!(!need_more_reads);
    assert_eq!(bytes_read, bytes_peeked);
    assert_eq!(dst, peek);
}

// ************************ Mixed-Operation Tests ************************
#[test]
fn rw_basic() {
    let mut dst = [0; 16];
    let mut internal = pad::<16, 33>([0; 16]);
    let buffer = make_readwrite(&mut internal.0);

    let (mut rx, mut tx) = buffer.split();

    let garbage = [16, 16, 16, 16];
    let (bytes_written, _) = tx.write(&garbage).into_pair();

    assert_eq!(bytes_written, garbage.len());

    let (bytes_read, _) = rx.read(&mut dst).into_pair();
    assert_eq!(bytes_read, bytes_written);
    assert_eq!(dst[..bytes_read], garbage[..bytes_written]);
}

#[test]
fn rw_peek_test() {
    let mut dst = [0; 16];
    let src_data = [7, 25, 51, 56, 80, 92, 96, 123, 127, 134, 138, 170, 187, 198, 220, 234];
    let mut internal = pad::<16, 33>(src_data.clone());
    let buffer = make_readwrite(&mut internal.0);

    let (mut rx, mut tx) = buffer.split();

    let mut peek = move |dst: &mut [u8], i: usize| {
        tx.reset_heads();
        tx.set_heads(0, 15);
        dst.fill(0);
        let (bytes_read,_) = rx.peek(&mut dst[..i]).into_pair();
        assert_eq!(bytes_read, i);
        assert_eq!(dst[..i], src_data[..i]);
    };

    for i in 0..16 {
        peek(&mut dst, i);
    }
}

#[test]
fn rw_all_available() {
    let mut dst = [0; 15];
    let mut internal = pad::<16, 33>([0; 16]);
    let buffer = make_readwrite(&mut internal.0);

    let (mut rx, mut tx) = buffer.split();

    let garbage = [16; 16];
    let (bytes_written, _) = tx.write(&garbage).into_pair();

    assert_eq!(bytes_written, garbage.len()-1);

    let (bytes_read, need_more_reads) = rx.read(&mut dst).into_pair();
    assert_eq!(bytes_read, bytes_written);
    assert!(!need_more_reads);
    assert_eq!(dst[..bytes_read], garbage[..bytes_written]);
}

#[test]
fn rw_too_large() {
    let mut dst = [0; 16];
    let mut internal = pad::<16, 33>([0; 16]);
    let buffer = make_readwrite(&mut internal.0);

    let (mut rx, mut tx) = buffer.split();

    let garbage = [16; 32];
    let (bytes_written, _) = tx.write(&garbage).into_pair();

    assert_eq!(bytes_written, 15);

    let (bytes_read, need_more_reads) = rx.read(&mut dst).into_pair();
    assert_eq!(bytes_written, bytes_read);
    assert!(!need_more_reads);
    assert_eq!(dst[..bytes_read], garbage[..bytes_written]);
}

#[test]
fn rw_reporting() {
    let mut dst = [0; 15];
    let mut internal = pad::<16, 33>([0; 16]);
    let buffer = make_readwrite(&mut internal.0);

    let (mut rx, mut tx) = buffer.split();

    let garbage = [16; 16];
    let (bytes_written, _) = tx.write(&garbage).into_pair();

    assert_eq!(bytes_written, garbage.len()-1);

    let (bytes_read, need_more_reads) = rx.read(&mut dst).into_pair();
    assert_eq!(bytes_read, bytes_written);
    assert!(!need_more_reads);
    assert_eq!(dst[..bytes_read], garbage[..bytes_written]);
}
