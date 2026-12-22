//! Audio processing for both ends of the link. Pure and allocation-free, so it runs in real-time
//! callbacks and is tested on any machine.
//!
//! - [`ring`]: a lock-free sample queue between two threads.
//! - [`playout`]: the speaker's jitter buffer on top of it.
//! - [`stretch`]: drops a pitch period without a click, to work off a backlog.
//! - [`resample`]: converts between a device's sample rate and the link's.

pub mod playout;
pub mod resample;
pub mod ring;
pub mod stretch;

pub use stretch::{crossfade, needed, period};
