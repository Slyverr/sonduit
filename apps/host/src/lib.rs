//! The Sonduit host: the computer's side of the audio, and the server a phone pairs with.
//!
//! What depends on the operating system is in [`addresses`], [`audio`], [`media`] and [`system`].
//! Each keeps what all systems share in its `mod.rs` and has one module per system next to it, with
//! the same few functions. Supporting another system means adding those modules.

pub mod addresses;
pub mod audio;
pub mod cli;
pub mod media;
pub mod security;
pub mod server;
pub mod stats;
pub mod system;
pub mod udp;
