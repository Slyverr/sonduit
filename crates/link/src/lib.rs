//! What the Sonduit host and phone share: the encrypted session protocol and link telemetry.
//!
//! Pure code shared by the host and the phone app: no audio, sockets or clocks of its own (callers pass
//! timestamps in microseconds), so everything here is unit-tested on any machine. The one exception is
//! [`socket`], which configures a socket either side has opened.
//!
//! - [`crypto`]: the long-term keys made at pairing, the sessions of the UDP protocol and the sealing
//!   of covers.
//! - [`protocol`]: the HTTP exchange that introduces a phone to a host, and what decrypted frames
//!   hold: audio, pings, and what is playing.
//! - [`quality`]: loss, jitter, gaps and round trips, when to send audio twice, and where the
//!   latency goes.
//! - [`socket`]: voice priority for the audio socket.

pub mod crypto;
pub mod protocol;
pub mod quality;
pub mod socket;
