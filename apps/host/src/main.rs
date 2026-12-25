use std::sync::{Arc, RwLock};

use clap::{Args, Parser, Subcommand};
use sonduit::addresses;
use sonduit::audio::{AudioBridge, AudioConfig};
use sonduit::cli::{Client, commands};
use sonduit::media;
use sonduit::media::covers::Covers;
use sonduit::security::SecurityStore;
use sonduit::server::{self, Context};
use sonduit::stats::LinkHub;
use sonduit::udp;
use sonduit_link::protocol::packet::AUDIO_PORT_OFFSET;
use sonduit_link::protocol::pairing::DEFAULT_PORT;
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tracing::{info, warn};

#[derive(Parser)]
#[command(name = "sonduit", version, about = env!("CARGO_PKG_DESCRIPTION"))]
struct Cli {
  /// Port of the host, for pairing and control (audio uses this + 2)
  #[arg(long, short, global = true, default_value_t = DEFAULT_PORT, value_parser = clap::value_parser!(u16).range(1..=65533))]
  port: u16,
  #[command(subcommand)]
  command: Command,
}

#[derive(Subcommand)]
enum Command {
  /// Create the virtual devices and serve paired phones until stopped
  Serve(ServeArgs),
  /// Pair a phone with the running host
  Pair,
  /// List the paired devices
  Devices,
  /// Stop trusting a device
  Forget {
    /// The id shown by `sonduit devices`
    id: String,
  },
}

#[derive(Args)]
struct ServeArgs {
  /// Name of the virtual microphone
  #[arg(long, default_value = "Sonduit Mic")]
  mic_name: String,
  /// Name of the separate speaker output (with --virtual-speaker)
  #[arg(long, default_value = "Sonduit Speaker")]
  speaker_name: String,
  /// Add a separate output and send only what is routed to it, instead of mirroring the default one
  #[arg(long)]
  virtual_speaker: bool,
  /// Run without creating audio devices
  #[arg(long)]
  no_audio: bool,
  /// Name phones see for this computer [default: its hostname]
  #[arg(long)]
  name: Option<String>,
  /// Extra host name the server may be reached by, such as a VPN name (repeatable).
  /// IP addresses and local names are always accepted
  #[arg(long = "allow-host", value_name = "NAME")]
  allow_hosts: Vec<String>,
}

#[tokio::main]
async fn main() {
  tracing_subscriber::fmt()
    .with_env_filter(
      tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "sonduit=info".into()),
    )
    .init();

  let cli = Cli::parse();
  let client = Client::new(cli.port);
  let result = match cli.command {
    Command::Serve(args) => serve(cli.port, args).await,
    Command::Pair => commands::pair(client).await,
    Command::Devices => commands::devices(client).await,
    Command::Forget { id } => commands::forget(client, &id).await,
  };
  if let Err(e) = result {
    eprintln!("error: {e}");
    std::process::exit(1);
  }
}

async fn serve(port: u16, args: ServeArgs) -> Result<(), String> {
  // Taking the port first means a second host stops before it touches the audio devices.
  let listener = TcpListener::bind(("0.0.0.0", port))
    .await
    .map_err(|e| format!("cannot listen on port {port} (is Sonduit already running?): {e}"))?;
  let audio_port = port + AUDIO_PORT_OFFSET;
  let audio_socket = udp::bind(audio_port)
    .await
    .map_err(|e| format!("cannot listen on UDP port {audio_port}: {e}"))?;
  let security = SecurityStore::load(SecurityStore::default_path()?)?;
  let mut bridge = if args.no_audio {
    AudioBridge::silent()
  } else {
    AudioBridge::start(AudioConfig {
      mic_name: args.mic_name,
      speaker_name: args.speaker_name,
      virtual_speaker: args.virtual_speaker,
    })
    .await?
  };

  let (disconnect, disconnect_rx) = broadcast::channel(16);
  let security = Arc::new(RwLock::new(security));
  let stats = LinkHub::new(Arc::clone(&bridge.mic_stats));
  let covers = Arc::new(Covers::default());
  tokio::spawn(udp::serve(
    audio_socket,
    udp::Links {
      security: Arc::clone(&security),
      stats: Arc::clone(&stats),
      mic_tx: bridge.mic_tx.clone(),
      mic_profile: Arc::clone(&bridge.mic_profile),
      speaker_tx: bridge.speaker_tx.clone(),
      disconnect: disconnect_rx,
      media: media::watch(Arc::clone(&stats), Arc::clone(&covers)),
      interfaces: addresses::watch(),
    },
  ));
  let context = Context {
    security: Arc::clone(&security),
    name: args.name.unwrap_or_else(hostname),
    disconnect,
    stats,
    covers,
  };
  info!("Listening on port {port} (audio on UDP {audio_port}). Pair a phone with `sonduit pair`.");
  let served = server::serve(listener, context, args.allow_hosts, wait_for_shutdown()).await;
  info!("Shutting down");
  bridge.shutdown().await;
  // Settings changed just now may still be on their way to the disk.
  let saved = security
    .read()
    .expect("the trust store lock is never poisoned")
    .save();
  if let Err(e) = saved {
    warn!("{e}");
  }
  served.map_err(|e| format!("server failed: {e}"))
}

fn hostname() -> String {
  std::fs::read_to_string("/etc/hostname")
    .map(|name| name.trim().to_string())
    .ok()
    .filter(|name| !name.is_empty())
    .unwrap_or_else(|| "Sonduit".to_string())
}

/// Resolves on Ctrl-C or on SIGTERM, which is what `kill` and systemd send.
async fn wait_for_shutdown() {
  use tokio::signal::unix::{SignalKind, signal};
  let Ok(mut terminate) = signal(SignalKind::terminate()) else {
    let _ = tokio::signal::ctrl_c().await;
    return;
  };
  tokio::select! {
    _ = tokio::signal::ctrl_c() => {}
    _ = terminate.recv() => {}
  }
}
