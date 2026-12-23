//! The computers this phone deals with: pairing with them, keeping them, telling them things.

pub mod http;
mod paired;
mod presence;
mod route;

pub use self::paired::{PairedHost, PairedHosts};
pub use self::route::Route;
