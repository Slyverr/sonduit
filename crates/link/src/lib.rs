//! What the Sonduit host and phone share: the encrypted session protocol and link telemetry.
//!
//! Pure code shared by the host and the phone app: no audio, sockets or clocks of its own (callers pass
//! timestamps in microseconds), so everything here is unit-tested on any machine. The one exception is
//! [`socket`], which configures a socket either side has opened.
//!
//! - [`keys`]: the long-term keys made at pairing.
//! - [`session`]: the handshake, per-connection keys and replay protection of the UDP protocol.
//! - [`packet`]: what a decrypted frame holds, audio with its redundancy included.
//! - [`media`]: what the computer is playing, and the phone's media buttons.
//! - [`pairing`]: the HTTP exchange that introduces a phone to a host.
//! - [`wire`]: the PING / PONG control frames and the receive-side [`wire::LinkReport`] they carry.
//! - [`seq`]: loss, reordering, duplicate and jitter accounting for one audio stream.
//! - [`rtt`]: round-trip estimation from the four NTP-style timestamps of a ping/pong.
//! - [`budget`]: turns the measurements into a per-direction latency budget.
//! - [`socket`]: voice priority for the audio socket.

pub mod budget;
pub mod cover;
pub mod fec;
pub mod gap;
pub mod keys;
pub mod media;
pub mod packet;
pub mod pairing;
pub mod rtt;
pub mod seq;
pub mod session;
pub mod socket;
pub mod wire;
