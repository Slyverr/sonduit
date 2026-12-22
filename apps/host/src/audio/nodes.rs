//! The virtual PipeWire devices, created and removed with PipeWire's own command line tools.

use std::process::Stdio;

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

/// Connects the monitor of one mono node to the input of another.
pub async fn link(from: &str, to: &str) -> Result<(), String> {
  run(
    "pw-link",
    &[&format!("{from}:monitor_MONO"), &format!("{to}:input_MONO")],
  )
  .await
}
