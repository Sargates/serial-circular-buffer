#![cfg(feature = "embedded-io-async")]

#[path = "eioa-traits/circular-buffer.rs"] mod buffer;
pub use buffer::*;

#[cfg(feature = "packetized")]
#[path = "eioa-traits/packet.rs"] mod packet;
pub use packet::*;


