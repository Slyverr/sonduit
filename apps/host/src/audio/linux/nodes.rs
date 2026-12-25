//! The virtual PipeWire devices, created and removed with PipeWire's own command line tools.

use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

async fn run(tool: &str, args: &[&str]) -> Result<(), String> {
  let out = Command::new(tool)
    .args(args)
    .stdout(Stdio::null())
    .output()
    .await
    .map_err(|e| format!("could not run {tool}: {e}"))?;
  if out.status.success() {
    Ok(())
  } else {
    Err(format!(
      "{tool} failed: {}",
      String::from_utf8_lossy(&out.stderr).trim()
    ))
  }
}

/// Creates a null node of the given media class that outlives this call. `channels` is its layout,
/// such as `MONO` or `FL FR`.
pub async fn create(
  name: &str,
  description: &str,
  media_class: &str,
  channels: &str,
) -> Result<(), String> {
  let description = description.replace(['"', '\\'], "");
  let props = format!(
    "{{ factory.name=support.null-audio-sink node.name={name} node.description=\"{description}\" media.class={media_class} audio.position=[{channels}] object.linger=true }}"
  );
  run("pw-cli", &["create-node", "adapter", &props]).await
}

/// Removes a node. A node that does not exist is not an error.
pub async fn destroy(name: &str) {
  let _ = run("pw-cli", &["destroy", name]).await;
}

/// Whether there is a node called `name`. `pw-cli` succeeds either way, but describes only one that
/// exists.
pub async fn exists(name: &str) -> bool {
  let described = Command::new("pw-cli").args(["info", name]).output().await;

  described.is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains("node.name"))
}

/// Connects the output of a mono stream to the input of a mono node. Waits for the session manager
/// to give both their ports, which takes it a moment.
pub async fn link(from: &str, to: &str) -> Result<(), String> {
  const TRIES: u32 = 40;
  const BETWEEN: Duration = Duration::from_millis(50);

  let (from, to) = (format!("{from}:output_MONO"), format!("{to}:input_MONO"));

  let mut result = run("pw-link", &[&from, &to]).await;
  for _ in 1..TRIES {
    if result.is_ok() {
      break;
    }
    tokio::time::sleep(BETWEEN).await;
    result = run("pw-link", &[&from, &to]).await;
  }
  result
}
