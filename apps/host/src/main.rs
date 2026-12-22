use clap::{Args, Parser, Subcommand};
use sonduit::audio::{AudioBridge, AudioConfig};
use tracing::{error, info};

#[derive(Parser)]
#[command(name = "sonduit", version, about = env!("CARGO_PKG_DESCRIPTION"))]
struct Cli {
  #[command(subcommand)]
  command: Command,
}

#[derive(Subcommand)]
enum Command {
  /// Create the virtual devices and run until stopped
  Serve(ServeArgs),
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
}

#[tokio::main]
async fn main() {
  tracing_subscriber::fmt()
    .with_env_filter(
      tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "sonduit=info".into()),
    )
    .init();

  let result = match Cli::parse().command {
    Command::Serve(args) => serve(args).await,
  };
  if let Err(e) = result {
    error!("{e}");
    std::process::exit(1);
  }
}

async fn serve(args: ServeArgs) -> Result<(), String> {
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
  wait_for_shutdown().await;
  info!("Shutting down");
  bridge.shutdown().await;
  Ok(())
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
