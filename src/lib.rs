//* this is a decent implementation, but largely falls apart as soon as you try
//* to use it practically.
//* My goal with this was to avoid having to create a dedicated
//* `CircularBuffer` struct, but I think that's what I'd have to do.


/// Perform a wrapping write on a buffer `dst` with an offset `idx`, copying
/// the contents from `src`. The index `idx` is an offset within `dst`, not the
/// `src` buffer.
///
/// Panics:
/// - `src.len()` > `dst.len()`. The implementation assumes `src` fits into
/// `dst`
/// - `idx` > `dst.len()`. Cannot write outside bounds of `dst`
pub fn write_with_wrap(dst: &mut [u8], low: usize, high: usize, src: &[u8]) -> usize {
    let dst_len = dst.len();
    let src_len = src.len();

    // requirements or will panic:
    //   low < dst_len
    //   high < dst_len
    //   src_len <= dst_len
    //   if high < low: src_len >= dst_len + high - low
    //   if dst is bigger than src, copy the contents of the buffer and return the new write head

    // we love safety by runtime panic!
    if src_len > dst_len { panic!("[write_with_wrap] supplied src buffer is larger than destination") }
    if low > dst_len     { panic!("[write_with_wrap] low index is outside bounds of destination") }
    if high > dst_len    { panic!("[write_with_wrap] high index is outside bounds of destination") }
    if high < low && src_len > dst_len + high - low {
        panic!("[write_with_warp] upper index bound is out of range for source buffer")
    }

    let bytes_until_wrap = dst_len-low;
    if bytes_until_wrap >= src_len { // no wrap needed
        dst[low..low+src_len].copy_from_slice(src);
        low+src_len
    } else { // need to wrap
        dst[low..].copy_from_slice(&src[0..bytes_until_wrap]);
        // let leftover_space_in_src = ;
        // We know from the panic condition that `high` is on
        // the range: [0, src_len-bytes_until_wrap], so we can just use it
        // we know that leftover_space_in_src <= src_len because of the panic condition
        dst[..high].copy_from_slice(&src[src_len-leftover_space_in_src..]);
        leftover_space_in_src
    }
}

/// Perform a wrapping read on a buffer `src` with an offset `idx` and copy the
/// contents into `dst`. The index `idx` is an offset within `src`, not the
/// `dst` buffer.
///
/// Panics:
/// - `src.len()` < `dst.len()`. The implementation assumes `dst` will be
/// fully populated
/// - `idx` > `src.len()`. Cannot read outside bounds of `src`
pub fn read_with_wrap(src: &[u8], low: usize, high: usize, dst: &mut [u8]) -> usize {
    let src_len = src.len();
    let dst_len = dst.len();

    // cases:
    // if dst is bigger than src, copy the contents of the buffer and return the new write head
    // if idx > dst_len, error--outside of memory bounds
    // if src is bigger than dst, error--can't write entire dst buffer

    // we love safety by runtime panic!
    if dst_len > src_len { panic!("Tried a wrapping read on a src that is smaller than dst") }
    if low > src_len { panic!("Tried a wrapping write to a starting index that is outside range of destination") }

    // $idx + dst_len <= src_len$
    // define $at_most_left = src_len-idx$ and rewrite
    // $dst_len <= at_most_left$
    let at_most_left = src_len-low; // can read "at most" this many
    if at_most_left >= dst_len {
        dst.copy_from_slice(&src[low..low+dst_len]);
        low+dst_len
    } else {
        dst[..at_most_left].copy_from_slice(&src[low..]);
        let left = dst_len-at_most_left;
        dst[at_most_left..].copy_from_slice(&src[..left]);
        left
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn write_no_overflow() {
        let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let src = [0, 1, 2, 3, 4, 5, 6];
        write_with_wrap(&mut dst, 7usize, &src);
        assert_eq!(dst, [0, 1, 2, 3, 4, 5, 6, 0, 1, 2, 3, 4, 5, 6, 14, 15])
    }
    #[test]
    fn write_offset() {
        let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let src = [6, 5, 4, 3, 2, 1, 0];
        write_with_wrap(&mut dst[2..], 0usize, &src);
        assert_eq!(dst, [0, 1, 6, 5, 4, 3, 2, 1, 0, 9, 10, 11, 12, 13, 14, 15])
    }
    #[test]
    fn write_offset_overflow() {
        let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let src = [10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
        write_with_wrap(&mut dst[3..], 9usize, &src);
        assert_eq!(dst, [0, 1, 2, 6, 5, 4, 3, 2, 1, 0, 10, 11, 10, 9, 8, 7])
    }
    #[test]
    fn write_equal_length_idx0() {
        let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let src = [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
        write_with_wrap(&mut dst, 0usize, &src);
        assert_eq!(dst, [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0])
    }
    #[test]
    fn write_equal_length_nonzero_idx() {
        let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let src = [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
        write_with_wrap(&mut dst, 11usize, &src);
        assert_eq!(dst, [10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11])
    }
    #[test]
    fn write_equal_length_offset_idx0() {
        let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let src = [6, 5, 4, 3, 2, 1, 0];
        write_with_wrap(&mut dst[9..], 0usize, &src);
        assert_eq!(dst, [0, 1, 2, 3, 4, 5, 6, 7, 8, 6, 5, 4, 3, 2, 1, 0])
    }
    #[test]
    fn write_equal_length_offset_nonzero_idx() {
        let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let src = [10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
        write_with_wrap(&mut dst[5..], 7usize, &src);
        assert_eq!(dst, [0, 1, 2, 3, 4, 6, 5, 4, 3, 2, 1, 0, 10, 9, 8, 7])
    }
    #[test]
    #[should_panic]
    fn write_src_bigger_than_dst() {
        let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let src = [32;32];
        write_with_wrap(&mut dst[8..], 7usize, &src);
    }
    #[test]
    #[should_panic]
    fn write_idx_outside_dst() {
        let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let src = [11; 10];
        write_with_wrap(&mut dst[8..], 17usize, &src);
    }

    #[test]
    fn read_no_overflow() {
        let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut dst = [32;7];
        read_with_wrap(&src, 7usize, &mut dst);
        assert_eq!(dst, [7, 8, 9, 10, 11, 12, 13])
    }
    #[test]
    fn read_offset() {
        let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut dst = [32; 7];
        read_with_wrap(&src[2..], 0usize, &mut dst);
        assert_eq!(dst, [2, 3, 4, 5, 6, 7, 8])
    }
    #[test]
    fn read_offset_overflow() {
        let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut dst = [32; 9];
        read_with_wrap(&src[3..], 9usize, &mut dst);
        assert_eq!(dst, [12, 13, 14, 15, 3, 4, 5, 6, 7])
    }
    #[test]
    fn read_equal_length_idx0() {
        let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut dst = [32; 16];
        read_with_wrap(&src, 0usize, &mut dst);
        assert_eq!(dst, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15])
    }
    #[test]
    fn read_equal_length_nonzero_idx() {
        let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut dst = [32; 16];
        read_with_wrap(&src, 11usize, &mut dst);
        assert_eq!(dst, [11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
    }
    #[test]
    fn read_equal_length_offset_idx0() {
        let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut dst = [32; 7];
        read_with_wrap(&src[9..], 0usize, &mut dst);
        assert_eq!(dst, [9, 10, 11, 12, 13, 14, 15])
    }
    #[test]
    fn read_equal_length_offset_nonzero_idx() {
        let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut dst = [32; 11];
        read_with_wrap(&src[5..], 7usize, &mut dst);
        assert_eq!(dst, [12, 13, 14, 15, 5, 6, 7, 8, 9, 10, 11])
    }
    #[test]
    #[should_panic]
    fn write_dst_bigger_than_src() {
        let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut dst = [32; 32];
        read_with_wrap(&src[8..], 7usize, &mut dst);
    }
    #[test]
    #[should_panic]
    fn read_idx_outside_src() {
        let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut dst = [11; 10];
        read_with_wrap(&src[8..], 32usize, &mut dst);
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

}
