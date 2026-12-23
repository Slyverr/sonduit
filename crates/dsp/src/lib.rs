//! Audio processing for both ends of the link. Pure and allocation-free, so it runs in real-time
//! callbacks and is tested on any machine.
//!
//! - [`ring`]: a lock-free sample queue between two threads.
//! - [`playout`]: the speaker's jitter buffer on top of it.
//! - [`stretch`]: drops a pitch period without a click, to work off a backlog.
//! - [`conceal`]: covers a gap with the sound that came before it.

pub mod conceal;
pub mod playout;
pub mod ring;
pub mod stretch;

pub use stretch::{crossfade, needed, period};
