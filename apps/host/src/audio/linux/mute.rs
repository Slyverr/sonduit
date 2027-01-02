//! Watches the mute state of the PipeWire output sink that Sonduit captures, without polling.
//! PipeWire monitors stay unmuted when a sink is muted, so the stream itself cannot tell.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use pipewire as pw;
use pw::metadata::{Metadata, MetadataListener};
use pw::node::{Node, NodeListener};
use pw::registry::{Listener as RegistryListener, RegistryRc};
use pw::spa;
use pw::types::ObjectType;
use spa::param::ParamType;
use spa::pod::Pod;
use spa::utils::Id;

use crate::audio::Setup;

// Fields drop in order: a listener unhooks itself from its proxy, so it has to go first.
struct WatchedSink {
  name: String,
  muted: bool,
  _listener: NodeListener,
  _proxy: Node,
}

struct WatchedMetadata {
  _listener: MetadataListener,
  _proxy: Metadata,
}

struct State {
  /// Fixed sink name when capturing a specific output; `None` follows `default.audio.sink`.
  fixed_target: Option<String>,
  default_sink: Option<String>,
  sinks: HashMap<u32, WatchedSink>,
  metadata: HashMap<u32, WatchedMetadata>,
  setup: Arc<Setup>,
}

impl State {
  fn publish(&self) {
    let target = self
      .fixed_target
      .as_deref()
      .or(self.default_sink.as_deref());
    let muted = target
      .and_then(|name| self.sinks.values().find(|sink| sink.name == name))
      .is_some_and(|sink| sink.muted);
    self.setup.system_muted.store(muted, Ordering::Relaxed);
  }
}

/// Keeps all PipeWire proxies and listeners alive until dropped.
pub struct Watcher {
  _listener: RegistryListener,
  _registry: RegistryRc,
}

/// Parses PipeWire's `default.audio.sink` JSON metadata value (`{"name":"..."}`).
fn parse_default_sink(value: &str) -> Option<String> {
  let parsed: serde_json::Value = serde_json::from_str(value).ok()?;
  parsed.get("name")?.as_str().map(str::to_string)
}

/// Reads `SPA_PROP_mute` from a node's `Props` parameter pod.
fn parse_mute_pod(pod: &Pod) -> Option<bool> {
  let object = pod.as_object().ok()?;
  let prop = object.find_prop(Id(spa::sys::SPA_PROP_mute))?;
  prop.value().get_bool().ok()
}

/// Tracks whether the captured output sink is muted in PipeWire, writing the result to
/// `setup.system_muted`.
pub fn watch(
  core: &pw::core::CoreRc,
  fixed_target: Option<String>,
  setup: Arc<Setup>,
) -> Result<Watcher, String> {
  setup.system_muted.store(false, Ordering::Relaxed);
  let registry = core
    .get_registry_rc()
    .map_err(|e| format!("registry: {e}"))?;
  let state = Rc::new(RefCell::new(State {
    fixed_target,
    default_sink: None,
    sinks: HashMap::new(),
    metadata: HashMap::new(),
    setup,
  }));

  let registry_for_bind = registry.clone();
  let state_add = Rc::clone(&state);
  let state_rm = Rc::clone(&state);
  let listener = registry
    .add_listener_local()
    .global(move |global| {
      let Some(props) = global.props else { return };
      match global.type_ {
        ObjectType::Metadata if props.get("metadata.name") == Some("default") => {
          let Ok(meta) = registry_for_bind.bind::<Metadata, _>(global) else {
            return;
          };
          let state_cb = Rc::downgrade(&state_add);
          let meta_listener = meta
            .add_listener_local()
            .property(move |subject, key, _, value| {
              if subject == 0
                && key == Some("default.audio.sink")
                && let Some(state_cb) = state_cb.upgrade()
              {
                let mut state = state_cb.borrow_mut();
                state.default_sink = value.and_then(parse_default_sink);
                state.publish();
              }
              0
            })
            .register();
          state_add.borrow_mut().metadata.insert(
            global.id,
            WatchedMetadata {
              _proxy: meta,
              _listener: meta_listener,
            },
          );
        }
        ObjectType::Node if props.get("media.class") == Some("Audio/Sink") => {
          let Some(name) = props.get("node.name").map(str::to_string) else {
            return;
          };
          let Ok(node) = registry_for_bind.bind::<Node, _>(global) else {
            return;
          };
          let id = global.id;
          let state_cb = Rc::downgrade(&state_add);
          let node_listener = node
            .add_listener_local()
            .param(move |_, param_id, _, _, pod| {
              if param_id != ParamType::Props {
                return;
              }
              let Some(muted) = pod.and_then(parse_mute_pod) else {
                return;
              };
              let Some(state_cb) = state_cb.upgrade() else {
                return;
              };
              let mut state = state_cb.borrow_mut();
              if let Some(sink) = state.sinks.get_mut(&id) {
                sink.muted = muted;
                state.publish();
              }
            })
            .register();
          node.subscribe_params(&[ParamType::Props]);
          node.enum_params(0, Some(ParamType::Props), 0, u32::MAX);
          state_add.borrow_mut().sinks.insert(
            id,
            WatchedSink {
              name,
              muted: false,
              _proxy: node,
              _listener: node_listener,
            },
          );
        }
        _ => {}
      }
    })
    .global_remove(move |id| {
      let mut state = state_rm.borrow_mut();
      state.metadata.remove(&id);
      if state.sinks.remove(&id).is_some() {
        state.publish();
      }
    })
    .register();

  Ok(Watcher {
    _listener: listener,
    _registry: registry,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use spa::pod::{Object, Property, PropertyFlags, Value, serialize::PodSerializer};
  use spa::utils::SpaTypes;

  fn props_pod(properties: Vec<Property>) -> Vec<u8> {
    let object = Object {
      type_: SpaTypes::ObjectParamProps.as_raw(),
      id: ParamType::Props.as_raw(),
      properties,
    };
    PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &Value::Object(object))
      .expect("serialize props pod")
      .0
      .into_inner()
  }

  #[test]
  fn parses_default_sink_metadata_json() {
    assert_eq!(
      parse_default_sink(r#"{"name":"alsa_output.pci-0.analog-stereo"}"#),
      Some("alsa_output.pci-0.analog-stereo".to_string())
    );
    assert_eq!(parse_default_sink("not json"), None);
    assert_eq!(parse_default_sink(r#"{"other":"x"}"#), None);
  }

  #[test]
  fn parses_mute_property_from_props_pod() {
    for expected in [true, false] {
      let bytes = props_pod(vec![Property {
        key: spa::sys::SPA_PROP_mute,
        flags: PropertyFlags::empty(),
        value: Value::Bool(expected),
      }]);
      let pod = Pod::from_bytes(&bytes).expect("valid pod");
      assert_eq!(parse_mute_pod(pod), Some(expected));
    }
    let without_mute = props_pod(vec![Property {
      key: spa::sys::SPA_PROP_volume,
      flags: PropertyFlags::empty(),
      value: Value::Float(1.0),
    }]);
    let pod = Pod::from_bytes(&without_mute).expect("valid pod");
    assert_eq!(parse_mute_pod(pod), None);
  }
}
