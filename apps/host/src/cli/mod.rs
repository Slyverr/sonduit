//! The command line's side: talking to the host that is running.

mod client;
pub mod commands;

pub use self::client::Client;
