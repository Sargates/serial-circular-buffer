use super::*;
use crate::errors::IntoPair;
use super::markers::*;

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

    let (bytes_written, _) = tx.write(&MESSAGE).into_pair();
    assert_eq!(4usize, bytes_written);

    let mut receiver = [0; 8];
    let (bytes_read, _) = rx.read(&mut receiver).into_pair();
    assert_eq!(4usize, bytes_read);
    assert_eq!(receiver[..bytes_read], MESSAGE);
}

#[test]
fn destroy_len_equivalence() {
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
    for i in 0..63 { data[i] = i as u8; }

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
