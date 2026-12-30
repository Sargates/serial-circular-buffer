#![cfg(feature = "embedded-io-async")]

#[path = "eioa-traits/circular-buffer.rs"] mod buffer;

#[cfg(feature = "packetized")]
#[path = "eioa-traits/packet.rs"] mod packet;


