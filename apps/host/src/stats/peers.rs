//! What the host knows about each phone's link, and the ping/pong that measures the round trip.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonduit_link::protocol::wire::{LinkReport, Ping, Pong, encode_pong};
use sonduit_link::quality::gap::GapTracker;
use sonduit_link::quality::seq::SeqTracker;

use super::MicStats;

/// A mic packet counts as "live" for this long after it arrived.
const MIC_LIVE_US: u64 = 2_000_000;
/// Phones ping twice a second; this long without one and they are gone.
const CONNECTED_US: u64 = 3_000_000;
/// An open app announces itself every few seconds; this long without and it has gone.
const PRESENT: Duration = Duration::from_secs(12);
/// A level older than this is from a phone that has stopped sending.
const LEVEL_US: u64 = 500_000;

const CONNECT_REQUEST_TTL: Duration = Duration::from_secs(20);

/// What the host knows about one paired phone's link.
#[derive(Default)]
struct PeerLink {
  /// Mic packets arriving from the phone.
  uplink: SeqTracker,
  /// The phone's own view of the speaker stream, from its latest ping.
  phone: Option<LinkReport>,
  /// The phone's smoothed round trip, from its latest ping.
  rtt_us: u32,
  last_ping_us: u64,
  last_mic_us: u64,
  /// Whether its packets come through USB tethering, when that can be told.
  over_usb: Option<bool>,
  /// RMS of the latest mic frame, 0..1.
  mic_level: f32,
  /// Silence between mic packets: what makes the jitter buffer run dry.
  uplink_gaps: GapTracker,
  pings: u32,
}

impl PeerLink {
  /// Only while audio is arriving, so a muted phone does not keep its last level.
  fn level_at(&self, now_us: u64) -> f32 {
    if self.last_mic_us != 0 && now_us.saturating_sub(self.last_mic_us) < LEVEL_US {
      self.mic_level
    } else {
      0.0
    }
  }
}

pub struct LinkHub {
  epoch: Instant,
  peers: Mutex<HashMap<[u8; 8], PeerLink>>,
  selftest_busy: AtomicBool,
  /// Devices the desktop has asked to connect, waiting for their next heartbeat.
  connect_requests: Mutex<HashMap<String, Instant>>,
  /// When each phone that is not streaming last said it is around.
  present: Mutex<HashMap<String, Instant>>,
  pub mic: Arc<MicStats>,
}

fn ms(us: u32) -> f64 {
  (us as f64 / 100.0).round() / 10.0
}

fn report_json(r: &LinkReport) -> Value {
  let total = r.received as f64 + r.lost as f64;
  json!({
      "received": r.received,
      "lost": r.lost,
      "recovered": r.recovered,
      "lossPct": if total > 0.0 { (r.lost as f64 / total * 1000.0).round() / 10.0 } else { 0.0 },
      "jitterMs": ms(r.jitter_us),
      "bufferMs": ms(r.buffer_us),
      "targetMs": ms(r.target_us),
      "underruns": r.underruns,
      "deviceMs": ms(r.fixed_us),
  })
}

impl LinkHub {
  pub fn new(mic: Arc<MicStats>) -> Arc<Self> {
    Arc::new(Self {
      epoch: Instant::now(),
      peers: Mutex::new(HashMap::new()),
      selftest_busy: AtomicBool::new(false),
      connect_requests: Mutex::default(),
      present: Mutex::default(),
      mic,
    })
  }

  /// Claim the single self-test slot; `false` when one is already running.
  pub fn try_begin_selftest(&self) -> bool {
    !self.selftest_busy.swap(true, Ordering::AcqRel)
  }

  pub fn end_selftest(&self) {
    self.selftest_busy.store(false, Ordering::Release);
  }

  /// Microseconds on the host's monotonic clock (the `t1`/`t2` of a pong).
  pub fn now_us(&self) -> u64 {
    self.epoch.elapsed().as_micros() as u64
  }

  fn with_peer<R>(&self, id: &[u8; 8], f: impl FnOnce(&mut PeerLink) -> R) -> R {
    let mut guard = self.peers.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.entry(*id).or_default())
  }

  /// The phone is streaming: it has pinged within the last few seconds.
  pub fn connected(&self, id: &[u8; 8]) -> bool {
    let now = self.now_us();
    let guard = self.peers.lock().unwrap_or_else(|e| e.into_inner());
    guard
      .get(id)
      .is_some_and(|p| p.last_ping_us != 0 && now.saturating_sub(p.last_ping_us) < CONNECTED_US)
  }

  pub fn set_over_usb(&self, id: &[u8; 8], over_usb: Option<bool>) {
    self.with_peer(id, |p| p.over_usb = over_usb);
  }

  pub fn over_usb(&self, id: &[u8; 8]) -> Option<bool> {
    let guard = self.peers.lock().unwrap_or_else(|e| e.into_inner());
    guard.get(id).and_then(|p| p.over_usb)
  }

  /// An open app said it is around.
  pub fn on_presence(&self, peer_id: &str) {
    self
      .present
      .lock()
      .unwrap_or_else(|e| e.into_inner())
      .insert(peer_id.to_string(), Instant::now());
  }

  /// The phone's app is open, connected or not.
  pub fn online(&self, peer_id: &str) -> bool {
    self
      .present
      .lock()
      .unwrap_or_else(|e| e.into_inner())
      .get(peer_id)
      .is_some_and(|seen| seen.elapsed() < PRESENT)
  }

  /// Some phone is streaming.
  pub fn any_connected(&self) -> bool {
    let now = self.now_us();
    let guard = self.peers.lock().unwrap_or_else(|e| e.into_inner());
    guard
      .values()
      .any(|p| p.last_ping_us != 0 && now.saturating_sub(p.last_ping_us) < CONNECTED_US)
  }

  /// How loud the phone's microphone is right now, 0..1.
  pub fn mic_level(&self, id: &[u8; 8]) -> f32 {
    let now = self.now_us();
    let guard = self.peers.lock().unwrap_or_else(|e| e.into_inner());
    guard.get(id).map_or(0.0, |p| p.level_at(now))
  }

  /// Drops what was measured on a connection that has ended.
  pub fn remove(&self, id: &[u8; 8]) {
    self
      .peers
      .lock()
      .unwrap_or_else(|e| e.into_inner())
      .remove(id);
  }

  /// A mic packet of `payload_bytes` s16le samples with sequence `seq` arrived at `now_us`.
  pub fn on_mic_packet(&self, id: &[u8; 8], seq: u32, payload_bytes: usize, now_us: u64) {
    let rate = self.mic.sample_rate.load(Ordering::Relaxed).max(1) as u64;
    let frame_us = ((payload_bytes / 2) as u64 * 1_000_000 / rate) as u32;
    self.with_peer(id, |p| {
      p.uplink.on_packet(seq, now_us, frame_us);
      p.last_mic_us = now_us;
      p.uplink_gaps.on_arrival(now_us);
    });
  }

  /// Queue "please connect" for a device; its next heartbeat within 20 s picks it up.
  pub fn request_connect(&self, peer_id: &str) {
    let mut guard = self
      .connect_requests
      .lock()
      .unwrap_or_else(|e| e.into_inner());
    guard.insert(peer_id.to_string(), Instant::now());
  }

  /// True once for a device with a request still waiting.
  pub fn take_connect_request(&self, peer_id: &str) -> bool {
    let mut guard = self
      .connect_requests
      .lock()
      .unwrap_or_else(|e| e.into_inner());
    guard
      .remove(peer_id)
      .is_some_and(|asked| asked.elapsed() <= CONNECT_REQUEST_TTL)
  }

  pub fn on_mic_level(&self, id: &[u8; 8], level: f32) {
    self.with_peer(id, |p| p.mic_level = level);
  }

  /// The previous packet (`seq`) was rebuilt from the piggybacked copy.
  pub fn on_recovered(&self, id: &[u8; 8], seq: u32) {
    self.with_peer(id, |p| {
      p.uplink.on_recovered(seq);
    });
  }

  /// True while some phone is streaming mic audio (a self-test must not collide with it).
  pub fn mic_live(&self) -> bool {
    let now = self.now_us();
    let guard = self.peers.lock().unwrap_or_else(|e| e.into_inner());
    guard
      .values()
      .any(|p| p.last_mic_us != 0 && now.saturating_sub(p.last_mic_us) < MIC_LIVE_US)
  }

  fn uplink_report(&self, p: &PeerLink) -> LinkReport {
    let m = self.mic.snapshot();
    LinkReport {
      received: p.uplink.received(),
      lost: p.uplink.lost(),
      recovered: p.uplink.recovered(),
      jitter_us: p.uplink.jitter_us(),
      buffer_us: m.fill_us,
      target_us: m.target_us,
      underruns: m.underruns,
      fixed_us: m.pipeline_est_us,
    }
  }

  /// Record a ping received at `t1_us` and build the plaintext of the pong.
  pub fn on_ping(&self, id: &[u8; 8], ping: &Ping, t1_us: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(sonduit_link::protocol::wire::PONG_LEN);
    let mut pong = Pong {
      seq: ping.seq,
      t0_us: ping.t0_us,
      t1_us,
      t2_us: t1_us,
      report: LinkReport::default(),
    };
    self.with_peer(id, |p| {
      p.phone = Some(ping.report);
      p.rtt_us = ping.rtt_us;
      p.last_ping_us = t1_us;
      p.pings = p.pings.saturating_add(1);
      pong.report = self.uplink_report(p);
    });
    pong.t2_us = self.now_us().max(t1_us);
    encode_pong(&pong, &mut out);
    out
  }

  /// Everything the host knows, for `GET /api/stats`. `name` maps a peer id to its display name.
  pub fn snapshot_json(&self, name: impl Fn(&[u8; 8]) -> Option<String>) -> Value {
    let now = self.now_us();
    let m = self.mic.snapshot();
    let cap = self.mic.capture();
    let guard = self.peers.lock().unwrap_or_else(|e| e.into_inner());
    let peers: Vec<Value> = guard
            .iter()
            .map(|(id, p)| {
                let uplink = self.uplink_report(p);
                let one_way = p.rtt_us / 2;
                // Mic path as the host sees it: network + buffer + pipeline (the phone's input device and
                // packetizing are on the phone and shown there).
                let mic_path = one_way.saturating_add(m.fill_us).saturating_add(m.pipeline_est_us);
                json!({
                    "id": hex::encode(id),
                    "name": name(id),
                    "overUsb": p.over_usb,
                    "rttMs": ms(p.rtt_us),
                    "pings": p.pings,
                    "pingAgeMs": if p.last_ping_us == 0 { Value::Null } else { json!(now.saturating_sub(p.last_ping_us) / 1000) },
                    "micAgeMs": if p.last_mic_us == 0 { Value::Null } else { json!(now.saturating_sub(p.last_mic_us) / 1000) },
                    "micLevel": (f64::from(p.level_at(now)) * 1000.0).round() / 1000.0,
                    "uplink": report_json(&uplink),
                    "uplinkReordered": p.uplink.reordered(),
                    "uplinkDuplicates": p.uplink.duplicates(),
                    "uplinkMaxGapMs": p.uplink_gaps.max_us() / 1000,
                    "uplinkStalls": p.uplink_gaps.stalls(),
                    "downlink": p.phone.as_ref().map(report_json),
                    "micPathMs": ms(mic_path),
                })
            })
            .collect();
    json!({
        "uptimeMs": now / 1000,
        "mic": {
            "frameMs": ms(m.frame_us),
            "pipelineEstMs": ms(m.pipeline_est_us),
            "fillMs": ms(m.fill_us),
            "targetMs": ms(m.target_us),
            "jitterMs": ms(m.jitter_us),
            "underruns": m.underruns,
            "trims": m.trims,
            "overflows": m.overflows,
            "frames": m.frames,
            "lateTicks": m.late_ticks,
            "maxLateMs": ms(m.max_late_us),
            "squeezes": m.squeezes,
            "selftestMs": if m.selftest_us == 0 { Value::Null } else { json!(ms(m.selftest_us)) },
        },
        "capture": {
            "chunks": cap.chunks,
            "intervalMs": ms(cap.interval_us),
            "jitterMs": ms(cap.jitter_us),
            "maxGapMs": ms(cap.max_gap_us),
            "burstPct": cap.burst_pct,
        },
        "peers": peers,
    })
  }
}
