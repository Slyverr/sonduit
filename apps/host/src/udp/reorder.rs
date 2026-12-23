//! Per-peer UDP reorder buffer.

use bytes::Bytes;

/// Small per-peer reorder buffer so slightly out-of-order Wi-Fi UDP packets
/// are reassembled in order instead of being silently dropped.
pub type ReorderQueue = sonduit_link::quality::reorder::ReorderQueue<Bytes>;
